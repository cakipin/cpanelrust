import {
  Archive,
  ChevronDown,
  ChevronRight,
  Copy,
  Download,
  Edit3,
  FileCode2,
  FilePlus2,
  Folder,
  FolderInput,
  FolderOpen,
  FolderPlus,
  MoreHorizontal,
  PackageOpen,
  Pencil,
  Plus,
  RefreshCw,
  Shield,
  Trash2,
  Upload,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState, type ChangeEvent } from "react";
import { api, type FileEntryItem } from "../api";
import {
  ChmodModal,
  FileEditorModal,
  FilePromptModal,
  type PromptModalState,
} from "../components/FileManagerModals";
import { ConfirmModal, EmptyState, ErrorState, SkeletonCard, type ToastKind } from "../components/UiPrimitives";

function formatSize(bytes: number, isDir: boolean): string {
  if (isDir) return "";
  if (bytes < 1024) return `${bytes} b`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatEpoch(sec: number): string {
  if (!sec) return "—";
  const d = new Date(sec * 1000);
  return d.toLocaleString("id-ID", {
    month: "short",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  });
}

function isArchiveName(name: string): boolean {
  return name.endsWith(".tar.gz") || name.endsWith(".tgz");
}

export function SiteFilesTab({
  siteId,
  onToast,
}: {
  siteId: string;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const [relPath, setRelPath] = useState("");
  const [entries, setEntries] = useState<FileEntryItem[]>([]);
  const [treeDirs, setTreeDirs] = useState<Record<string, FileEntryItem[]>>({});
  const [expanded, setExpanded] = useState<Record<string, boolean>>({ "": true });
  const [selectedName, setSelectedName] = useState<string | null>(null);
  const [addMenuOpen, setAddMenuOpen] = useState(false);
  const [rowMenuName, setRowMenuName] = useState<string | null>(null);

  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const [editor, setEditor] = useState<{ path: string; content: string } | null>(null);
  const [prompt, setPrompt] = useState<PromptModalState | null>(null);
  const [chmodTarget, setChmodTarget] = useState<{ path: string; mode: string } | null>(null);
  const [delPath, setDelPath] = useState<string | null>(null);
  const uploadRef = useRef<HTMLInputElement>(null);

  const loadDir = useCallback(
    async (pathToLoad = relPath) => {
      setLoading(true);
      setError("");
      try {
        const res = await api.fileList(siteId, pathToLoad);
        setEntries(res.items);
        setTreeDirs((prev) => ({
          ...prev,
          [pathToLoad]: res.items.filter((item) => item.is_dir),
        }));
      } catch (err) {
        setError(err instanceof Error ? err.message : "Gagal membuka direktori");
      } finally {
        setLoading(false);
      }
    },
    [siteId, relPath],
  );

  useEffect(() => {
    setSelectedName(null);
    setRowMenuName(null);
    void loadDir(relPath);
  }, [relPath, loadDir]);

  async function toggleTreeNode(nodePath: string) {
    const nextOpen = !expanded[nodePath];
    setExpanded((prev) => ({ ...prev, [nodePath]: nextOpen }));
    if (nextOpen && !treeDirs[nodePath]) {
      try {
        const res = await api.fileList(siteId, nodePath);
        setTreeDirs((prev) => ({
          ...prev,
          [nodePath]: res.items.filter((i) => i.is_dir),
        }));
      } catch {
        // abaikan gagal lazy load tree
      }
    }
  }

  async function openEditor(name: string) {
    const target = relPath ? `${relPath}/${name}` : name;
    try {
      const res = await api.fileRead(siteId, target);
      setEditor({ path: target, content: res.content });
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal membaca file");
    }
  }

  async function handleUploadFile(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    if (file.size > 512 * 1024) {
      onToast("error", "Ukuran file maksimal 512 KB.");
      return;
    }
    setBusy(true);
    try {
      const content = await file.text();
      const target = relPath ? `${relPath}/${file.name}` : file.name;
      await api.fileWrite(siteId, target, content);
      onToast("success", `File ${file.name} diunggah.`);
      await loadDir(relPath);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal mengunggah file");
    } finally {
      setBusy(false);
    }
  }

  async function handlePromptSubmit(val: string) {
    if (!prompt) return;
    setBusy(true);
    try {
      const prefix = relPath ? `${relPath}/` : "";
      if (prompt.kind === "new_file") {
        const target = `${prefix}${val}`;
        await api.fileWrite(siteId, target, "");
        setPrompt(null);
        setEditor({ path: target, content: "" });
      } else if (prompt.kind === "new_folder") {
        await api.fileMkdir(siteId, `${prefix}${val}`);
        setPrompt(null);
        onToast("success", `Folder ${val} dibuat.`);
      } else if (prompt.kind === "rename") {
        await api.fileRename(siteId, prompt.path, `${prefix}${val}`);
        setPrompt(null);
        onToast("success", `Diubah menjadi ${val}.`);
      } else if (prompt.kind === "move") {
        await api.fileRename(siteId, prompt.path, val);
        setPrompt(null);
        onToast("success", `Dipindahkan ke ${val}.`);
      } else if (prompt.kind === "copy") {
        await api.fileCopy(siteId, prompt.path, val);
        setPrompt(null);
        onToast("success", `Disalin ke ${val}.`);
      } else if (prompt.kind === "compress") {
        await api.fileCompress(siteId, prompt.path, val);
        setPrompt(null);
        onToast("success", `Arsip ${val} dibuat.`);
      } else if (prompt.kind === "extract") {
        await api.fileExtract(siteId, prompt.path, val);
        setPrompt(null);
        onToast("success", `Arsip diekstrak ke ${val || "/public"}.`);
      }
      await loadDir(relPath);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Operasi gagal");
    } finally {
      setBusy(false);
    }
  }

  async function handleSaveEditor(content: string) {
    if (!editor) return;
    setBusy(true);
    try {
      await api.fileWrite(siteId, editor.path, content);
      onToast("success", `File ${editor.path} disimpan.`);
      setEditor(null);
      await loadDir(relPath);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menyimpan file");
    } finally {
      setBusy(false);
    }
  }

  async function handleSaveChmod(mode: string) {
    if (!chmodTarget) return;
    setBusy(true);
    try {
      await api.fileChmod(siteId, chmodTarget.path, mode);
      onToast("success", `Permissions ${chmodTarget.path} diubah ke ${mode}.`);
      setChmodTarget(null);
      await loadDir(relPath);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal mengubah permissions");
    } finally {
      setBusy(false);
    }
  }

  async function confirmDelete() {
    if (!delPath) return;
    setBusy(true);
    try {
      await api.fileDelete(siteId, delPath);
      onToast("info", `${delPath} dihapus.`);
      setDelPath(null);
      setSelectedName(null);
      await loadDir(relPath);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menghapus");
    } finally {
      setBusy(false);
    }
  }

  function renderTreeBranch(parentPath: string, depth: number) {
    const children = treeDirs[parentPath] ?? [];
    if (!expanded[parentPath] || children.length === 0) return null;
    return (
      <div className="space-y-0.5">
        {children.map((dir) => {
          const full = parentPath ? `${parentPath}/${dir.name}` : dir.name;
          const isOpen = !!expanded[full];
          const isActive = relPath === full;
          return (
            <div key={full}>
              <div
                className="flex items-center gap-1 py-1 pr-2 rounded-md text-xs cursor-pointer"
                style={{
                  paddingLeft: `${depth * 14 + 6}px`,
                  background: isActive ? "var(--bg-canvas)" : "transparent",
                  color: isActive ? "var(--accent-primary)" : "var(--text-primary)",
                }}
              >
                <button
                  type="button"
                  onClick={() => void toggleTreeNode(full)}
                  aria-label={`Toggle ${dir.name}`}
                  className="p-0.5 rounded cursor-pointer"
                >
                  {isOpen ? <ChevronDown className="w-3.5 h-3.5" /> : <ChevronRight className="w-3.5 h-3.5" />}
                </button>
                <button
                  type="button"
                  onClick={() => setRelPath(full)}
                  className="flex items-center gap-1.5 min-w-0 flex-1 text-left truncate cursor-pointer"
                >
                  <Folder className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--accent-primary)" }} />
                  <span className="truncate font-medium">{dir.name}</span>
                </button>
              </div>
              {renderTreeBranch(full, depth + 1)}
            </div>
          );
        })}
      </div>
    );
  }

  const selectedEntry = entries.find((e) => e.name === selectedName) ?? null;
  const selectedFull = selectedEntry ? (relPath ? `${relPath}/${selectedEntry.name}` : selectedEntry.name) : "";

  if (loading && entries.length === 0) return <SkeletonCard rows={5} />;
  if (error) return <ErrorState message={error} onRetry={() => void loadDir(relPath)} />;

  return (
    <div className="grid grid-cols-1 lg:grid-cols-[235px_1fr] gap-4 items-start">
      {/* Panel Kiri: Add New + Directory Tree */}
      <aside
        className="rounded-xl border p-3 space-y-3"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="relative">
          <button
            type="button"
            disabled={busy}
            onClick={() => setAddMenuOpen((v) => !v)}
            className="w-full h-10 px-3 rounded-lg inline-flex items-center justify-center gap-2 text-sm font-medium cursor-pointer"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Plus className="w-4 h-4" /> Add New
          </button>
          {addMenuOpen && (
            <div
              className="absolute left-0 right-0 mt-1.5 rounded-xl border p-1 z-20 shadow-lg"
              style={{ background: "var(--bg-surface-elevated)", borderColor: "var(--border-strong)" }}
            >
              <button
                type="button"
                onClick={() => {
                  setAddMenuOpen(false);
                  setPrompt({ kind: "new_file" });
                }}
                className="w-full px-2.5 py-2 rounded-lg text-left text-xs flex items-center gap-2.5 transition-colors hover:bg-[var(--bg-canvas)] cursor-pointer"
                style={{ color: "var(--text-primary)" }}
              >
                <FilePlus2 className="w-4 h-4 shrink-0" style={{ color: "var(--text-secondary)" }} />
                <span>New File</span>
              </button>
              <button
                type="button"
                onClick={() => {
                  setAddMenuOpen(false);
                  setPrompt({ kind: "new_folder" });
                }}
                className="w-full px-2.5 py-2 rounded-lg text-left text-xs flex items-center gap-2.5 transition-colors hover:bg-[var(--bg-canvas)] cursor-pointer"
                style={{ color: "var(--text-primary)" }}
              >
                <FolderPlus className="w-4 h-4 shrink-0" style={{ color: "var(--text-secondary)" }} />
                <span>New Folder</span>
              </button>
              <button
                type="button"
                onClick={() => {
                  setAddMenuOpen(false);
                  uploadRef.current?.click();
                }}
                className="w-full px-2.5 py-2 rounded-lg text-left text-xs flex items-center gap-2.5 transition-colors hover:bg-[var(--bg-canvas)] cursor-pointer"
                style={{ color: "var(--text-primary)" }}
              >
                <Upload className="w-4 h-4 shrink-0" style={{ color: "var(--text-secondary)" }} />
                <span>Upload File (≤ 512 KB)</span>
              </button>
            </div>
          )}
          <input ref={uploadRef} type="file" hidden onChange={(e) => void handleUploadFile(e)} />
        </div>

        <div className="space-y-0.5 max-h-[420px] overflow-y-auto">
          <div
            className="flex items-center gap-1 py-1.5 px-2 rounded-md text-xs font-semibold cursor-pointer"
            style={{
              background: relPath === "" ? "var(--bg-canvas)" : "transparent",
              color: relPath === "" ? "var(--accent-primary)" : "var(--text-primary)",
            }}
          >
            <button
              type="button"
              onClick={() => void toggleTreeNode("")}
              aria-label="Toggle root tree"
              className="p-0.5 cursor-pointer"
            >
              {expanded[""] ? <ChevronDown className="w-3.5 h-3.5" /> : <ChevronRight className="w-3.5 h-3.5" />}
            </button>
            <button
              type="button"
              onClick={() => setRelPath("")}
              className="flex items-center gap-1.5 flex-1 text-left cursor-pointer"
            >
              <FolderOpen className="w-4 h-4 shrink-0" style={{ color: "var(--accent-primary)" }} />
              <span>Files</span>
            </button>
          </div>
          {renderTreeBranch("", 1)}
        </div>
      </aside>

      {/* Panel Kanan: Header + Breadcrumb + Quick Actions + Tabel 5 Kolom */}
      <div
        className="rounded-xl border overflow-hidden"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div
          className="px-4 py-3 border-b flex flex-wrap items-center justify-between gap-2"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div className="flex flex-wrap items-center gap-2 text-xs font-mono">
            <button
              type="button"
              onClick={() => void loadDir(relPath)}
              aria-label="Muat ulang direktori"
              className="p-1.5 rounded-md border cursor-pointer hover:opacity-80"
              style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              <RefreshCw className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              onClick={() => setRelPath("")}
              className="font-semibold hover:underline cursor-pointer"
              style={{ color: "var(--accent-primary)" }}
            >
              Files
            </button>
            {relPath
              .split("/")
              .filter(Boolean)
              .map((seg, idx, arr) => {
                const target = arr.slice(0, idx + 1).join("/");
                return (
                  <span key={target} className="inline-flex items-center gap-1.5">
                    <span style={{ color: "var(--text-muted)" }}>/</span>
                    <button
                      type="button"
                      onClick={() => setRelPath(target)}
                      className="hover:underline cursor-pointer"
                      style={{ color: "var(--accent-primary)" }}
                    >
                      {seg}
                    </button>
                  </span>
                );
              })}
          </div>

          {selectedEntry && (
            <div className="flex flex-wrap items-center gap-1.5 text-xs">
              {!selectedEntry.is_dir && (
                <>
                  <button
                    type="button"
                    onClick={() => void openEditor(selectedEntry.name)}
                    className="h-8 px-2.5 rounded-md border inline-flex items-center gap-1 cursor-pointer"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    <Edit3 className="w-3.5 h-3.5" /> Edit
                  </button>
                  <a
                    href={api.fileDownloadUrl(siteId, selectedFull)}
                    className="h-8 px-2.5 rounded-md border inline-flex items-center gap-1"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    <Download className="w-3.5 h-3.5" /> Download
                  </a>
                </>
              )}
              <button
                type="button"
                onClick={() => setPrompt({ kind: "rename", path: selectedFull, name: selectedEntry.name })}
                className="h-8 px-2.5 rounded-md border inline-flex items-center gap-1 cursor-pointer"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                <Pencil className="w-3.5 h-3.5" /> Rename
              </button>
              <button
                type="button"
                onClick={() => setPrompt({ kind: "copy", path: selectedFull })}
                className="h-8 px-2.5 rounded-md border inline-flex items-center gap-1 cursor-pointer"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                <Copy className="w-3.5 h-3.5" /> Copy
              </button>
              <button
                type="button"
                onClick={() => setPrompt({ kind: "move", path: selectedFull })}
                className="h-8 px-2.5 rounded-md border inline-flex items-center gap-1 cursor-pointer"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                <FolderInput className="w-3.5 h-3.5" /> Move
              </button>
              <button
                type="button"
                onClick={() => setChmodTarget({ path: selectedFull, mode: selectedEntry.permissions })}
                className="h-8 px-2.5 rounded-md border inline-flex items-center gap-1 cursor-pointer"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                <Shield className="w-3.5 h-3.5" /> Chmod
              </button>
              <button
                type="button"
                onClick={() => setPrompt({ kind: "compress", path: selectedFull, name: selectedEntry.name })}
                className="h-8 px-2.5 rounded-md border inline-flex items-center gap-1 cursor-pointer"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                <Archive className="w-3.5 h-3.5" /> Compress
              </button>
              {!selectedEntry.is_dir && isArchiveName(selectedEntry.name) && (
                <button
                  type="button"
                  onClick={() => setPrompt({ kind: "extract", path: selectedFull })}
                  className="h-8 px-2.5 rounded-md border inline-flex items-center gap-1 cursor-pointer"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  <PackageOpen className="w-3.5 h-3.5" /> Extract
                </button>
              )}
              <button
                type="button"
                onClick={() => setDelPath(selectedFull)}
                className="h-8 px-2.5 rounded-md border inline-flex items-center gap-1 cursor-pointer"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
              >
                <Trash2 className="w-3.5 h-3.5" /> Delete
              </button>
            </div>
          )}
        </div>

        {entries.length === 0 ? (
          <div className="p-6">
            <EmptyState
              icon={<Folder className="w-6 h-6" />}
              title="Direktori kosong"
              description="Gunakan tombol Add New di sebelah kiri untuk membuat file, folder, atau mengunggah file."
            />
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse text-xs">
              <thead>
                <tr className="border-b" style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}>
                  <th className="py-2.5 px-4 font-medium">Name</th>
                  <th className="py-2.5 px-3 font-medium">Owner</th>
                  <th className="py-2.5 px-3 font-medium">Permissions</th>
                  <th className="py-2.5 px-3 font-medium">Size</th>
                  <th className="py-2.5 px-3 font-medium">Date</th>
                  <th className="py-2.5 px-3 text-right font-medium">Aksi</th>
                </tr>
              </thead>
              <tbody className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
                {entries.map((entry, idx) => {
                  const full = relPath ? `${relPath}/${entry.name}` : entry.name;
                  const selected = selectedName === entry.name;
                  const openUp = entries.length > 4 && idx >= entries.length - 3;
                  const itemCls =
                    "w-full px-2.5 py-1.5 rounded-lg text-left text-xs flex items-center gap-2.5 transition-colors hover:bg-[var(--bg-canvas)] cursor-pointer";
                  return (
                    <tr
                      key={entry.name}
                      onClick={() => setSelectedName(entry.name)}
                      onDoubleClick={() => (entry.is_dir ? setRelPath(full) : void openEditor(entry.name))}
                      className="cursor-pointer transition-colors"
                      style={{
                        background: selected ? "var(--bg-canvas)" : "transparent",
                        borderLeft: selected ? "3px solid var(--accent-primary)" : "3px solid transparent",
                      }}
                    >
                      <td className="py-2.5 px-4 font-mono">
                        <div className="flex items-center gap-2.5 min-w-0">
                          {entry.is_dir ? (
                            <Folder className="w-4 h-4 shrink-0" style={{ color: "var(--accent-primary)" }} />
                          ) : (
                            <FileCode2 className="w-4 h-4 shrink-0" style={{ color: "var(--text-secondary)" }} />
                          )}
                          <button
                            type="button"
                            onClick={(ev) => {
                              ev.stopPropagation();
                              if (entry.is_dir) setRelPath(full);
                              else void openEditor(entry.name);
                            }}
                            className="truncate text-left hover:underline cursor-pointer"
                            style={{ color: "var(--text-primary)" }}
                          >
                            {entry.name}
                          </button>
                        </div>
                      </td>
                      <td className="py-2.5 px-3 font-mono" style={{ color: "var(--text-secondary)" }}>
                        {entry.owner || "—"}
                      </td>
                      <td className="py-2.5 px-3 font-mono">
                        <button
                          type="button"
                          onClick={(ev) => {
                            ev.stopPropagation();
                            setChmodTarget({ path: full, mode: entry.permissions });
                          }}
                          className="underline cursor-pointer"
                          style={{ color: "var(--text-secondary)" }}
                        >
                          {entry.permissions || "0644"}
                        </button>
                      </td>
                      <td className="py-2.5 px-3 font-mono" style={{ color: "var(--text-secondary)" }}>
                        {formatSize(entry.size, entry.is_dir)}
                      </td>
                      <td className="py-2.5 px-3 whitespace-nowrap" style={{ color: "var(--text-muted)" }}>
                        {formatEpoch(entry.modified_at)}
                      </td>
                      <td className="py-2.5 px-3 text-right relative">
                        <button
                          type="button"
                          aria-label={`Menu ${entry.name}`}
                          onClick={(ev) => {
                            ev.stopPropagation();
                            setSelectedName(entry.name);
                            setRowMenuName((cur) => (cur === entry.name ? null : entry.name));
                          }}
                          className="p-1.5 rounded-md cursor-pointer hover:opacity-80"
                          style={{ color: "var(--text-secondary)" }}
                        >
                          <MoreHorizontal className="w-4 h-4" />
                        </button>
                        {rowMenuName === entry.name && (
                          <div
                            onClick={(ev) => ev.stopPropagation()}
                            className={`absolute right-3 w-48 rounded-xl border p-1 z-30 text-left shadow-xl ${
                              openUp ? "bottom-full mb-1" : "top-full mt-1"
                            }`}
                            style={{ background: "var(--bg-surface-elevated)", borderColor: "var(--border-strong)" }}
                          >
                            {!entry.is_dir && (
                              <>
                                <button
                                  type="button"
                                  onClick={() => {
                                    setRowMenuName(null);
                                    void openEditor(entry.name);
                                  }}
                                  className={itemCls}
                                  style={{ color: "var(--text-primary)" }}
                                >
                                  <Edit3 className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--text-secondary)" }} />
                                  <span>Edit File</span>
                                </button>
                                <a
                                  href={api.fileDownloadUrl(siteId, full)}
                                  onClick={() => setRowMenuName(null)}
                                  className={itemCls}
                                  style={{ color: "var(--text-primary)" }}
                                >
                                  <Download className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--text-secondary)" }} />
                                  <span>Download</span>
                                </a>
                                <div className="my-1 border-t" style={{ borderColor: "var(--border-subtle)" }} />
                              </>
                            )}
                            <button
                              type="button"
                              onClick={() => {
                                setRowMenuName(null);
                                setPrompt({ kind: "rename", path: full, name: entry.name });
                              }}
                              className={itemCls}
                              style={{ color: "var(--text-primary)" }}
                            >
                              <Pencil className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--text-secondary)" }} />
                              <span>Rename</span>
                            </button>
                            <button
                              type="button"
                              onClick={() => {
                                setRowMenuName(null);
                                setPrompt({ kind: "copy", path: full });
                              }}
                              className={itemCls}
                              style={{ color: "var(--text-primary)" }}
                            >
                              <Copy className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--text-secondary)" }} />
                              <span>Copy</span>
                            </button>
                            <button
                              type="button"
                              onClick={() => {
                                setRowMenuName(null);
                                setPrompt({ kind: "move", path: full });
                              }}
                              className={itemCls}
                              style={{ color: "var(--text-primary)" }}
                            >
                              <FolderInput className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--text-secondary)" }} />
                              <span>Move</span>
                            </button>
                            <button
                              type="button"
                              onClick={() => {
                                setRowMenuName(null);
                                setChmodTarget({ path: full, mode: entry.permissions });
                              }}
                              className={itemCls}
                              style={{ color: "var(--text-primary)" }}
                            >
                              <Shield className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--text-secondary)" }} />
                              <span>Permissions (Chmod)</span>
                            </button>
                            <button
                              type="button"
                              onClick={() => {
                                setRowMenuName(null);
                                setPrompt({ kind: "compress", path: full, name: entry.name });
                              }}
                              className={itemCls}
                              style={{ color: "var(--text-primary)" }}
                            >
                              <Archive className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--text-secondary)" }} />
                              <span>Compress (.tar.gz)</span>
                            </button>
                            {!entry.is_dir && isArchiveName(entry.name) && (
                              <button
                                type="button"
                                onClick={() => {
                                  setRowMenuName(null);
                                  setPrompt({ kind: "extract", path: full });
                                }}
                                className={itemCls}
                                style={{ color: "var(--text-primary)" }}
                              >
                                <PackageOpen className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--text-secondary)" }} />
                                <span>Extract Archive</span>
                              </button>
                            )}
                            <div className="my-1 border-t" style={{ borderColor: "var(--border-subtle)" }} />
                            <button
                              type="button"
                              onClick={() => {
                                setRowMenuName(null);
                                setDelPath(full);
                              }}
                              className={itemCls}
                              style={{ color: "var(--danger, var(--text-secondary))" }}
                            >
                              <Trash2 className="w-3.5 h-3.5 shrink-0" />
                              <span>Delete</span>
                            </button>
                          </div>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {editor && (
        <FileEditorModal
          path={editor.path}
          initialContent={editor.content}
          busy={busy}
          onSave={handleSaveEditor}
          onClose={() => setEditor(null)}
        />
      )}

      {prompt && (
        <FilePromptModal
          state={prompt}
          currentDir={relPath}
          busy={busy}
          onSubmit={handlePromptSubmit}
          onClose={() => setPrompt(null)}
        />
      )}

      {chmodTarget && (
        <ChmodModal
          path={chmodTarget.path}
          initialMode={chmodTarget.mode}
          busy={busy}
          onSave={handleSaveChmod}
          onClose={() => setChmodTarget(null)}
        />
      )}

      <ConfirmModal
        open={delPath != null}
        title={`Hapus ${delPath ?? ""}?`}
        description="Aksi ini menghapus file/folder dari direktori site secara permanen."
        confirmLabel="Hapus"
        busy={busy}
        onCancel={() => setDelPath(null)}
        onConfirm={confirmDelete}
      />
    </div>
  );
}
