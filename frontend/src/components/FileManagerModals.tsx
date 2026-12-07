import { Save, Shield, X } from "lucide-react";
import { useEffect, useState, type FormEvent, type ReactNode } from "react";

export type PromptModalState =
  | { kind: "new_file" }
  | { kind: "new_folder" }
  | { kind: "rename"; path: string; name: string }
  | { kind: "move"; path: string }
  | { kind: "copy"; path: string }
  | { kind: "compress"; path: string; name: string }
  | { kind: "extract"; path: string };

function ModalShell({
  title,
  onClose,
  children,
  wide = false,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  wide?: boolean;
}) {
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4"
      style={{ background: "rgba(0, 0, 0, 0.55)" }}
    >
      <div
        className={`w-full ${wide ? "max-w-3xl" : "max-w-md"} rounded-xl border p-5 space-y-4 shadow-xl`}
        style={{
          background: "var(--bg-surface-elevated)",
          borderColor: "var(--border-strong)",
          color: "var(--text-primary)",
        }}
      >
        <div className="flex items-center justify-between gap-3">
          <h3 className="text-base font-semibold truncate">{title}</h3>
          <button
            type="button"
            onClick={onClose}
            aria-label="Tutup modal"
            className="p-1.5 rounded-lg cursor-pointer hover:opacity-80"
            style={{ color: "var(--text-secondary)" }}
          >
            <X className="w-4 h-4" />
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

export function FileEditorModal({
  path,
  initialContent,
  busy,
  onSave,
  onClose,
}: {
  path: string;
  initialContent: string;
  busy: boolean;
  onSave: (content: string) => Promise<void>;
  onClose: () => void;
}) {
  const [content, setContent] = useState(initialContent);

  useEffect(() => {
    setContent(initialContent);
  }, [initialContent, path]);

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        if (!busy) void onSave(content);
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, content, onSave]);

  return (
    <ModalShell title={`Editor: ${path}`} onClose={onClose} wide>
      <form
        onSubmit={(e: FormEvent) => {
          e.preventDefault();
          void onSave(content);
        }}
        className="space-y-3"
      >
        <textarea
          rows={16}
          value={content}
          onChange={(e) => setContent(e.target.value)}
          spellCheck={false}
          className="w-full p-3 rounded-lg border font-mono text-xs leading-relaxed focus-visible:outline-none"
          style={{
            background: "var(--bg-canvas)",
            borderColor: "var(--border-strong)",
            color: "var(--text-primary)",
          }}
        />
        <div className="flex items-center justify-between gap-3">
          <span className="text-xs" style={{ color: "var(--text-muted)" }}>
            Tip: Tekan Ctrl+S / Cmd+S untuk menyimpan.
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              className="h-10 px-4 rounded-lg border text-sm font-medium cursor-pointer"
              style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
            >
              Batal
            </button>
            <button
              type="submit"
              disabled={busy}
              className="h-10 px-4 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer disabled:opacity-50"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              <Save className="w-4 h-4" /> Simpan
            </button>
          </div>
        </div>
      </form>
    </ModalShell>
  );
}

export function FilePromptModal({
  state,
  currentDir,
  busy,
  onSubmit,
  onClose,
}: {
  state: PromptModalState;
  currentDir: string;
  busy: boolean;
  onSubmit: (value: string) => Promise<void>;
  onClose: () => void;
}) {
  const defaultVal = (() => {
    switch (state.kind) {
      case "new_file":
        return "index.php";
      case "new_folder":
        return "assets";
      case "rename":
        return state.name;
      case "move":
        return state.path;
      case "copy":
        return `${state.path}.copy`;
      case "compress":
        return `${state.path}.tar.gz`;
      case "extract":
        return currentDir;
    }
  })();

  const [value, setValue] = useState(defaultVal);

  const meta = (() => {
    switch (state.kind) {
      case "new_file":
        return { title: "Buat File Baru", label: "Nama file", action: "Buat File" };
      case "new_folder":
        return { title: "Buat Folder Baru", label: "Nama folder", action: "Buat Folder" };
      case "rename":
        return { title: `Rename: ${state.name}`, label: "Nama baru", action: "Rename" };
      case "move":
        return { title: `Pindah: ${state.path}`, label: "Path tujuan relatif ke /public", action: "Pindahkan" };
      case "copy":
        return { title: `Salin: ${state.path}`, label: "Path salinan relatif ke /public", action: "Salin" };
      case "compress":
        return { title: `Kompres: ${state.name}`, label: "Nama arsip (.tar.gz / .tgz)", action: "Kompres" };
      case "extract":
        return { title: `Ekstrak: ${state.path}`, label: "Folder tujuan (kosong = /public)", action: "Ekstrak" };
    }
  })();

  return (
    <ModalShell title={meta.title} onClose={onClose}>
      <form
        onSubmit={(e: FormEvent) => {
          e.preventDefault();
          void onSubmit(value.trim());
        }}
        className="space-y-4"
      >
        <div className="space-y-1.5">
          <label className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
            {meta.label}
          </label>
          <input
            type="text"
            autoFocus
            value={value}
            onChange={(e) => setValue(e.target.value)}
            className="w-full h-10 px-3 rounded-lg border font-mono text-sm"
            style={{
              background: "var(--bg-canvas)",
              borderColor: "var(--border-strong)",
              color: "var(--text-primary)",
            }}
          />
        </div>
        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="h-10 px-4 rounded-lg border text-sm font-medium cursor-pointer"
            style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
          >
            Batal
          </button>
          <button
            type="submit"
            disabled={busy || (state.kind !== "extract" && !value.trim())}
            className="h-10 px-4 rounded-lg text-sm font-medium cursor-pointer disabled:opacity-50"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            {meta.action}
          </button>
        </div>
      </form>
    </ModalShell>
  );
}

const GROUPS = ["Owner", "Group", "Public"] as const;
const BITS = [
  { label: "Read", val: 4 },
  { label: "Write", val: 2 },
  { label: "Execute", val: 1 },
] as const;

export function ChmodModal({
  path,
  initialMode,
  busy,
  onSave,
  onClose,
}: {
  path: string;
  initialMode: string;
  busy: boolean;
  onSave: (mode: string) => Promise<void>;
  onClose: () => void;
}) {
  const cleanInitial = /^[0-7]{3,4}$/.test(initialMode)
    ? initialMode.slice(-3).padStart(4, "0")
    : "0644";
  const [mode, setMode] = useState(cleanInitial);
  const digits = mode.slice(-3).padStart(3, "0");

  function toggleBit(groupIdx: number, bitVal: number) {
    const arr = digits.split("").map((d) => parseInt(d, 8) || 0);
    arr[groupIdx] ^= bitVal;
    setMode(`0${arr.map((n) => n.toString(8)).join("")}`);
  }

  return (
    <ModalShell title={`Permissions: ${path}`} onClose={onClose}>
      <form
        onSubmit={(e: FormEvent) => {
          e.preventDefault();
          void onSave(mode);
        }}
        className="space-y-4"
      >
        <div className="grid grid-cols-3 gap-3 text-xs">
          {GROUPS.map((grp, idx) => {
            const val = parseInt(digits[idx] ?? "0", 8) || 0;
            return (
              <div
                key={grp}
                className="p-3 rounded-lg border space-y-2"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
              >
                <div className="font-semibold flex items-center gap-1.5">
                  <Shield className="w-3.5 h-3.5" style={{ color: "var(--accent-primary)" }} />
                  {grp}
                </div>
                {BITS.map((b) => (
                  <label key={b.label} className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={(val & b.val) === b.val}
                      onChange={() => toggleBit(idx, b.val)}
                    />
                    <span>{b.label}</span>
                  </label>
                ))}
              </div>
            );
          })}
        </div>

        <div className="flex items-center justify-between gap-3">
          <label className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
            Nilai Oktal (0000–0777)
          </label>
          <input
            type="text"
            value={mode}
            onChange={(e) => setMode(e.target.value.replace(/[^0-7]/g, "").slice(0, 4))}
            className="h-10 w-28 px-3 rounded-lg border font-mono text-sm text-center"
            style={{
              background: "var(--bg-canvas)",
              borderColor: "var(--border-strong)",
              color: "var(--text-primary)",
            }}
          />
        </div>

        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="h-10 px-4 rounded-lg border text-sm font-medium cursor-pointer"
            style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
          >
            Batal
          </button>
          <button
            type="submit"
            disabled={busy || !/^[0-7]{3,4}$/.test(mode)}
            className="h-10 px-4 rounded-lg text-sm font-medium cursor-pointer disabled:opacity-50"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            Simpan Permissions
          </button>
        </div>
      </form>
    </ModalShell>
  );
}
