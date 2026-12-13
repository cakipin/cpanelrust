import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Download,
  FileArchive,
  FileCode2,
  Loader2,
  Upload,
  X,
} from "lucide-react";
import { useRef, useState, type ChangeEvent, type DragEvent, type FormEvent } from "react";
import { api, type DbImportDumpResult, type DbResourceItem } from "../api";
import { ConfirmModal, type ToastKind } from "./UiPrimitives";

const MAX_DUMP_BYTES = 50 * 1024 * 1024;
const ALLOWED_EXT = [".sql", ".sql.gz", ".gz", ".txt"];

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function hasAllowedExt(name: string): boolean {
  const lower = name.toLowerCase();
  return ALLOWED_EXT.some((ext) => lower.endsWith(ext));
}

export function DatabaseDumpTab({
  target,
  onToast,
  onImported,
}: {
  target: DbResourceItem;
  onToast: (kind: ToastKind, msg: string) => void;
  onImported: () => Promise<void>;
}) {
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [dragActive, setDragActive] = useState(false);
  const [cleanBeforeImport, setCleanBeforeImport] = useState(false);
  const [confirmCleanOpen, setConfirmCleanOpen] = useState(false);
  const [uploading, setUploading] = useState(false);
  const [uploadPct, setUploadPct] = useState(0);
  const [dumpResult, setDumpResult] = useState<DbImportDumpResult | null>(null);
  const [dumpError, setDumpError] = useState("");

  // Card 3: Quick Paste SQL (<= 2 MB)
  const [pasteOpen, setPasteOpen] = useState(false);
  const [pasteSql, setPasteSql] = useState("");
  const [pasteSubmitting, setPasteSubmitting] = useState(false);

  const engineTool = target.engine === "mariadb" ? "mysqldump" : "pg_dump";
  const importTool = target.engine === "mariadb" ? "mariadb" : "psql";

  function acceptFile(file: File | undefined) {
    if (!file) return;
    setDumpResult(null);
    setDumpError("");
    if (!hasAllowedExt(file.name)) {
      const msg = "Format file tidak didukung. Gunakan file .sql atau .sql.gz.";
      setDumpError(msg);
      onToast("error", msg);
      return;
    }
    if (file.size === 0) {
      const msg = "File SQL dump kosong (0 B).";
      setDumpError(msg);
      onToast("error", msg);
      return;
    }
    if (file.size > MAX_DUMP_BYTES) {
      const msg = `Ukuran file (${formatBytes(file.size)}) melebihi batas maksimal 50 MB.`;
      setDumpError(msg);
      onToast("error", msg);
      return;
    }
    setSelectedFile(file);
  }

  function handleFileInput(e: ChangeEvent<HTMLInputElement>) {
    acceptFile(e.target.files?.[0]);
    e.target.value = "";
  }

  function handleDrop(e: DragEvent<HTMLDivElement>) {
    e.preventDefault();
    setDragActive(false);
    if (uploading) return;
    acceptFile(e.dataTransfer.files?.[0]);
  }

  async function executeDumpImport() {
    if (!selectedFile) return;
    setConfirmCleanOpen(false);
    setUploading(true);
    setUploadPct(0);
    setDumpResult(null);
    setDumpError("");
    try {
      const res = await api.databaseImportDump(
        target.id,
        selectedFile,
        { clean: cleanBeforeImport },
        (pct) => setUploadPct(pct),
      );
      setDumpResult(res);
      setSelectedFile(null);
      setCleanBeforeImport(false);
      onToast("success", res.message || `Import dump ke ${target.db_name} berhasil.`);
      await onImported();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Gagal mengimpor file SQL dump.";
      setDumpError(msg);
      onToast("error", msg);
    } finally {
      setUploading(false);
    }
  }

  function handleStartImportClick() {
    if (!selectedFile || uploading) return;
    if (cleanBeforeImport) {
      setConfirmCleanOpen(true);
    } else {
      void executeDumpImport();
    }
  }

  async function handlePasteImport(e: FormEvent) {
    e.preventDefault();
    if (!pasteSql.trim() || pasteSubmitting) return;
    setPasteSubmitting(true);
    try {
      const res = await api.databaseImport(target.id, pasteSql);
      onToast("success", res.message || `Import SQL ke ${target.db_name} berhasil (${res.bytes} B).`);
      setPasteSql("");
      await onImported();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal import script SQL");
    } finally {
      setPasteSubmitting(false);
    }
  }

  const isSelectedGz = selectedFile ? selectedFile.name.toLowerCase().endsWith(".gz") : false;

  return (
    <div className="grid grid-cols-1 gap-4">
      {/* Card 1: Export SQL Dump Riil */}
      <div
        className="rounded-xl border p-5 flex flex-wrap items-center justify-between gap-3"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="space-y-1 min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <h3 className="text-sm font-semibold">Export SQL Dump Riil</h3>
            <span
              className="px-2 py-0.5 rounded-full text-[11px] font-mono"
              style={{ background: "var(--bg-canvas)", color: "var(--text-secondary)", border: "1px solid var(--border-subtle)" }}
            >
              {engineTool}
            </span>
          </div>
          <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
            Mengunduh dump skema &amp; data langsung dari {engineTool} (siap di-import ulang tanpa bentrok tabel).
          </p>
        </div>
        <a
          href={api.databaseExportUrl(target.id)}
          className="min-h-10 px-4 rounded-lg inline-flex items-center gap-2 text-xs font-medium shrink-0 transition active:scale-[0.98]"
          style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
        >
          <Download className="w-4 h-4" /> Download {target.db_name}.sql
        </a>
      </div>

      {/* Card 2: Import SQL Dump Riil (.sql / .sql.gz <= 50 MB) */}
      <div
        className="rounded-xl border p-5 space-y-4"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <h3 className="text-sm font-semibold">Import SQL Dump Riil</h3>
              <span
                className="px-2 py-0.5 rounded-full text-[11px] font-mono"
                style={{ background: "var(--bg-canvas)", color: "var(--text-secondary)", border: "1px solid var(--border-subtle)" }}
              >
                .sql / .sql.gz &middot; maks. 50 MB
              </span>
            </div>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Unggah file dump hasil <code className="font-mono">{engineTool}</code> secara streaming hemat RAM langsung ke{" "}
              <code className="font-mono">{importTool}</code> (mendukung format PostgreSQL 18 <code className="font-mono">COPY</code> &amp; GZIP).
            </p>
          </div>
        </div>

        <input
          ref={fileInputRef}
          type="file"
          accept=".sql,.gz,.sql.gz,.txt"
          onChange={handleFileInput}
          className="hidden"
          disabled={uploading}
        />

        {/* Dropzone / File Selected */}
        {!selectedFile ? (
          <div
            onDragOver={(e) => {
              e.preventDefault();
              if (!uploading) setDragActive(true);
            }}
            onDragLeave={() => setDragActive(false)}
            onDrop={handleDrop}
            onClick={() => !uploading && fileInputRef.current?.click()}
            role="button"
            tabIndex={0}
            onKeyDown={(e) => {
              if ((e.key === "Enter" || e.key === " ") && !uploading) {
                e.preventDefault();
                fileInputRef.current?.click();
              }
            }}
            className="rounded-xl border-2 border-dashed p-6 text-center cursor-pointer transition flex flex-col items-center justify-center gap-2"
            style={{
              background: "var(--bg-canvas)",
              borderColor: dragActive ? "var(--accent-primary)" : "var(--border-strong)",
            }}
          >
            <div
              className="w-10 h-10 rounded-full flex items-center justify-center"
              style={{ background: "var(--bg-surface)", border: "1px solid var(--border-subtle)" }}
            >
              <Upload className="w-5 h-5" style={{ color: "var(--accent-primary)" }} />
            </div>
            <div className="space-y-0.5">
              <p className="text-xs font-medium" style={{ color: "var(--text-primary)" }}>
                Tarik &amp; lepas file dump di sini, atau klik untuk memilih file
              </p>
              <p className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                Mendukung <span className="font-mono">.sql</span> dan <span className="font-mono">.sql.gz</span> hingga 50 MB (dekompresi maks. 128 MB)
              </p>
            </div>
          </div>
        ) : (
          <div
            className="rounded-lg border p-3.5 flex flex-wrap items-center justify-between gap-3"
            style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)" }}
          >
            <div className="flex items-center gap-3 min-w-0">
              {isSelectedGz ? (
                <FileArchive className="w-5 h-5 shrink-0" style={{ color: "var(--accent-primary)" }} />
              ) : (
                <FileCode2 className="w-5 h-5 shrink-0" style={{ color: "var(--accent-primary)" }} />
              )}
              <div className="min-w-0">
                <p className="text-xs font-mono font-semibold truncate">{selectedFile.name}</p>
                <div className="flex items-center gap-2 mt-0.5 text-[11px]" style={{ color: "var(--text-secondary)" }}>
                  <span>{formatBytes(selectedFile.size)}</span>
                  <span>&middot;</span>
                  <span className="font-mono uppercase">{isSelectedGz ? "GZIP SQL" : "PLAIN SQL"}</span>
                </div>
              </div>
            </div>
            <button
              type="button"
              disabled={uploading}
              onClick={() => {
                setSelectedFile(null);
                setDumpError("");
              }}
              aria-label="Hapus file terpilih"
              className="min-h-9 min-w-9 px-2.5 rounded-lg border inline-flex items-center justify-center text-xs cursor-pointer disabled:opacity-50"
              style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        )}

        {/* Mode Clean Replace */}
        <label
          className="flex items-start gap-2.5 p-3 rounded-lg border cursor-pointer select-none"
          style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
        >
          <input
            type="checkbox"
            checked={cleanBeforeImport}
            disabled={uploading}
            onChange={(e) => setCleanBeforeImport(e.target.checked)}
            className="mt-0.5 cursor-pointer"
          />
          <div className="text-xs space-y-0.5">
            <span className="font-medium block" style={{ color: "var(--text-primary)" }}>
              Bersihkan seluruh tabel lama sebelum import (Clean Replace)
            </span>
            <span className="block text-[11px]" style={{ color: "var(--text-secondary)" }}>
              Hapus seluruh tabel/schema lama di <code className="font-mono">{target.db_name}</code> terlebih dahulu agar dump lama tidak bentrok dengan tabel yang sudah ada.
            </span>
          </div>
        </label>

        {/* Progress Bar */}
        {uploading && (
          <div
            className="rounded-lg border p-3.5 space-y-2"
            style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)" }}
          >
            <div className="flex items-center justify-between text-xs">
              <span className="inline-flex items-center gap-2 font-medium">
                <Loader2 className="w-4 h-4 animate-spin" style={{ color: "var(--accent-primary)" }} />
                {uploadPct < 100
                  ? `Mengunggah file dump (${uploadPct}%)...`
                  : `Mengeksekusi SQL di server (${importTool})...`}
              </span>
              <span className="font-mono text-[11px]" style={{ color: "var(--text-secondary)" }}>
                {uploadPct}%
              </span>
            </div>
            <div className="w-full h-2 rounded-full overflow-hidden" style={{ background: "var(--border-subtle)" }}>
              <div
                className="h-full transition-all duration-200"
                style={{ width: `${uploadPct}%`, background: "var(--accent-primary)" }}
              />
            </div>
          </div>
        )}

        {/* Success / Error Result Banners */}
        {dumpResult && (
          <div
            className="rounded-lg border p-3.5 flex items-start gap-2.5 text-xs"
            style={{
              background: "var(--status-safe-bg, var(--bg-canvas))",
              borderColor: "var(--status-safe-border, var(--border-strong))",
              color: "var(--status-safe-text, var(--text-primary))",
            }}
          >
            <CheckCircle2 className="w-4 h-4 shrink-0 mt-0.5" />
            <div className="space-y-0.5 min-w-0">
              <p className="font-semibold">{dumpResult.message}</p>
              <p className="text-[11px] opacity-90">
                Upload: {formatBytes(dumpResult.uploaded_bytes)} &middot; SQL diproses: {formatBytes(dumpResult.sql_bytes)}
                {dumpResult.compressed ? " (GZIP)" : ""} &middot; Waktu: {(dumpResult.duration_ms / 1000).toFixed(2)}s
              </p>
            </div>
          </div>
        )}

        {dumpError && (
          <div
            className="rounded-lg border p-3.5 flex items-start gap-2.5 text-xs"
            style={{
              background: "var(--status-danger-bg, var(--bg-canvas))",
              borderColor: "var(--status-danger-border, var(--border-strong))",
              color: "var(--status-danger-text, var(--text-primary))",
            }}
          >
            <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" />
            <p className="font-mono break-words min-w-0">{dumpError}</p>
          </div>
        )}

        <div className="flex flex-wrap items-center justify-end gap-2">
          {!selectedFile && (
            <button
              type="button"
              disabled={uploading}
              onClick={() => fileInputRef.current?.click()}
              className="min-h-10 px-4 rounded-lg border inline-flex items-center gap-2 text-xs font-medium cursor-pointer disabled:opacity-50"
              style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              <Upload className="w-4 h-4" /> Pilih File Dump
            </button>
          )}
          <button
            type="button"
            disabled={uploading || !selectedFile}
            onClick={handleStartImportClick}
            className="min-h-10 px-5 rounded-lg inline-flex items-center gap-2 text-xs font-medium cursor-pointer disabled:opacity-50 transition active:scale-[0.98]"
            style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
          >
            <Upload className="w-4 h-4" />
            {uploading ? "Mengimpor Dump..." : "Mulai Import Dump"}
          </button>
        </div>
      </div>

      {/* Card 3: Paste Script SQL Singkat (<= 2 MB) */}
      <div
        className="rounded-xl border"
        style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
      >
        <button
          type="button"
          onClick={() => setPasteOpen((v) => !v)}
          className="w-full p-4 flex items-center justify-between gap-2 text-left cursor-pointer"
        >
          <div>
            <h3 className="text-sm font-semibold">Paste Script SQL Singkat (≤ 2 MB)</h3>
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              Opsional: tempel langsung query DDL/DML singkat tanpa mengunggah file.
            </p>
          </div>
          {pasteOpen ? (
            <ChevronUp className="w-4 h-4 shrink-0" style={{ color: "var(--text-secondary)" }} />
          ) : (
            <ChevronDown className="w-4 h-4 shrink-0" style={{ color: "var(--text-secondary)" }} />
          )}
        </button>

        {pasteOpen && (
          <form onSubmit={(e) => void handlePasteImport(e)} className="px-4 pb-4 space-y-3 border-t pt-3" style={{ borderColor: "var(--border-subtle)" }}>
            <textarea
              rows={7}
              required
              placeholder="-- Tempel query SQL di sini..."
              value={pasteSql}
              onChange={(e) => setPasteSql(e.target.value)}
              className="w-full p-3 rounded-lg border font-mono text-xs"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
            <div className="flex justify-end">
              <button
                type="submit"
                disabled={pasteSubmitting || !pasteSql.trim()}
                className="min-h-10 px-5 rounded-lg inline-flex items-center gap-2 text-xs font-medium cursor-pointer disabled:opacity-50"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                <Upload className="w-4 h-4" />
                {pasteSubmitting ? "Mengimpor SQL..." : "Jalankan Script SQL"}
              </button>
            </div>
          </form>
        )}
      </div>

      <ConfirmModal
        open={confirmCleanOpen}
        title={`Bersihkan & Timpa Database ${target.db_name}?`}
        description={`Opsi Clean Replace aktif. Seluruh tabel yang ada saat ini di database "${target.db_name}" akan DIHAPUS sebelum file "${selectedFile?.name ?? ""}" diimpor. Pastikan Anda sudah memiliki backup.`}
        confirmLabel="Ya, Bersihkan & Import"
        cancelLabel="Batal"
        busy={uploading}
        onConfirm={() => void executeDumpImport()}
        onCancel={() => setConfirmCleanOpen(false)}
      />
    </div>
  );
}
