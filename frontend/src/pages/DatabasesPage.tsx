import {
  ArrowLeft,
  Database,
  Download,
  Eye,
  KeyRound,
  Play,
  Plus,
  RefreshCw,
  Settings2,
  Sparkles,
  Table2,
  Terminal,
  Trash2,
  Upload,
} from "lucide-react";
import { useCallback, useEffect, useState, type ChangeEvent, type FormEvent, type ReactNode } from "react";
import { api, type DbResourceItem, type TenantItem } from "../api";
import { PasswordInput } from "../components/PasswordInput";
import {
  ConfirmModal,
  EmptyState,
  ErrorState,
  SkeletonCard,
  StatusBadge,
  type ToastKind,
} from "../components/UiPrimitives";

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function sanitizeDbIdent(raw: string): string {
  return raw
    .toLowerCase()
    .replace(/[\s-]+/g, "_")
    .replace(/[^a-z0-9_]/g, "")
    .replace(/^_+/, "")
    .slice(0, 63);
}

const TABLES_PER_PAGE = 50;
const ROWS_PER_PAGE = 50;

function getSqlTemplates(engine: string): Array<{ id: string; label: string; sql: string }> {
  const isPg = engine === "postgresql";
  return [
    {
      id: "create_table",
      label: "Buat Tabel Baru (CREATE TABLE)",
      sql: isPg
        ? `CREATE TABLE IF NOT EXISTS contoh_tabel (\n  id SERIAL PRIMARY KEY,\n  nama VARCHAR(120) NOT NULL,\n  created_at TIMESTAMPTZ DEFAULT NOW()\n);`
        : `CREATE TABLE IF NOT EXISTS contoh_tabel (\n  id INT AUTO_INCREMENT PRIMARY KEY,\n  nama VARCHAR(120) NOT NULL,\n  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP\n) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;`,
    },
    {
      id: "wp_list_users",
      label: "WordPress: Lihat Daftar User (wp_users)",
      sql: `SELECT ID, user_login, user_email, display_name, user_registered FROM wp_users LIMIT 50;`,
    },
    {
      id: "wp_reset_pass",
      label: "WordPress: Ganti Password Admin (MD5 auto-upgrade)",
      sql: `UPDATE wp_users\nSET user_pass = MD5('GantiPasswordKuat123!')\nWHERE user_login = 'admin';`,
    },
    {
      id: "wp_add_admin",
      label: "WordPress: Tambah User Administrator Baru",
      sql: `INSERT INTO wp_users (user_login, user_pass, user_nicename, user_email, user_status, display_name)\nVALUES ('admin_darurat', MD5('GantiPasswordKuat123!'), 'admin_darurat', 'admin@domain.com', 0, 'Admin Darurat');\nINSERT INTO wp_usermeta (user_id, meta_key, meta_value)\nVALUES (LAST_INSERT_ID(), 'wp_capabilities', 'a:1:{s:13:"administrator";b:1;}'),\n       (LAST_INSERT_ID(), 'wp_user_level', '10');`,
    },
    {
      id: "wp_change_url",
      label: "WordPress: Ubah URL Situs (siteurl & home)",
      sql: `UPDATE wp_options\nSET option_value = 'https://domainbaru.com'\nWHERE option_name IN ('siteurl', 'home');`,
    },
  ];
}

type ManageTab = "tables" | "query" | "optimize" | "sql" | "credentials";

export function DatabasesPage({
  siteId,
  fixedTenantId,
  userRole,
  onToast,
}: {
  siteId?: string;
  fixedTenantId?: string;
  userRole?: string;
  onToast: (kind: ToastKind, msg: string) => void;
}) {
  const isReadOnly = userRole === "tenant_member";
  const [items, setItems] = useState<DbResourceItem[]>([]);
  const [tenants, setTenants] = useState<TenantItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [formOpen, setFormOpen] = useState(false);

  const [tenantId, setTenantId] = useState(fixedTenantId ?? "");
  const [engine, setEngine] = useState<"postgresql" | "mariadb">("mariadb");
  const [dbName, setDbName] = useState("");
  const [dbUser, setDbUser] = useState("");
  const [password, setPassword] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [delTarget, setDelTarget] = useState<DbResourceItem | null>(null);

  // Manage DB View State
  const [manageTarget, setManageTarget] = useState<DbResourceItem | null>(null);
  const [manageTab, setManageTab] = useState<ManageTab>("tables");
  const [inspectLoading, setInspectLoading] = useState(false);
  const [inspectData, setInspectData] = useState<{
    total_size_bytes: number;
    table_count: number;
    tables: Array<{ name: string; rows: number; size_bytes: number; engine: string }>;
  } | null>(null);
  const [optimizing, setOptimizing] = useState(false);
  const [optimizeMsg, setOptimizeMsg] = useState("");
  const [importSql, setImportSql] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [sqlText, setSqlText] = useState("");
  const [queryRunning, setQueryRunning] = useState(false);
  const [queryError, setQueryError] = useState("");
  const [tableSearch, setTableSearch] = useState("");
  const [tablePage, setTablePage] = useState(1);
  const [browsingTable, setBrowsingTable] = useState<string | null>(null);
  const [rowPage, setRowPage] = useState(1);
  const [queryResult, setQueryResult] = useState<{
    columns: string[];
    rows: string[][];
    row_count: number;
    truncated: boolean;
    elapsed_ms: number;
    message: string;
  } | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const [dbs, ts] = await Promise.all([
        api.databasesList(siteId),
        fixedTenantId ? Promise.resolve({ items: [] }) : api.tenantsList(),
      ]);
      setItems(dbs.items);
      setTenants(ts.items);
      if (!fixedTenantId && ts.items.length > 0 && !tenantId) {
        setTenantId(ts.items[0].id);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Gagal memuat daftar database");
    } finally {
      setLoading(false);
    }
  }, [siteId, fixedTenantId, tenantId]);

  useEffect(() => {
    void load();
  }, [load]);

  const loadInspect = useCallback(
    async (db: DbResourceItem) => {
      setInspectLoading(true);
      try {
        const res = await api.databaseInspect(db.id);
        setInspectData({
          total_size_bytes: res.total_size_bytes,
          table_count: res.table_count,
          tables: res.tables,
        });
      } catch (err) {
        onToast("error", err instanceof Error ? err.message : "Gagal menginspeksi database");
      } finally {
        setInspectLoading(false);
      }
    },
    [onToast],
  );

  function openManage(db: DbResourceItem, tab: ManageTab = "tables") {
    setManageTarget(db);
    setManageTab(tab);
    setOptimizeMsg("");
    setImportSql("");
    setNewPassword("");
    setTableSearch("");
    setTablePage(1);
    setBrowsingTable(null);
    setRowPage(1);
    setSqlText(
      db.engine === "mariadb"
        ? "SHOW TABLES;"
        : "SELECT tablename FROM pg_tables WHERE schemaname = 'public' LIMIT 50;",
    );
    setQueryResult(null);
    setQueryError("");
    setInspectData(null);
    void loadInspect(db);
  }

  async function runSqlQuery(customSql?: string, targetDb?: DbResourceItem) {
    const db = targetDb ?? manageTarget;
    const sql = (customSql ?? sqlText).trim();
    if (!db || !sql) return;
    setQueryRunning(true);
    setQueryError("");
    try {
      const res = await api.databaseQuery(db.id, sql, 100);
      setQueryResult(res);
    } catch (err) {
      setQueryResult(null);
      setQueryError(err instanceof Error ? err.message : "Query SQL gagal dieksekusi");
    } finally {
      setQueryRunning(false);
    }
  }

  function handleBrowseTable(tableName: string, page = 1) {
    if (!manageTarget) return;
    const offset = (page - 1) * ROWS_PER_PAGE;
    const q =
      manageTarget.engine === "mariadb"
        ? `SELECT * FROM \`${tableName}\` LIMIT ${ROWS_PER_PAGE} OFFSET ${offset};`
        : `SELECT * FROM "${tableName}" LIMIT ${ROWS_PER_PAGE} OFFSET ${offset};`;
    setBrowsingTable(tableName);
    setRowPage(page);
    setSqlText(q);
    setManageTab("query");
    void runSqlQuery(q, manageTarget);
  }

  async function handleCreate(e: FormEvent) {
    e.preventDefault();
    const cleanDb = sanitizeDbIdent(dbName);
    const cleanUser = sanitizeDbIdent(dbUser);
    if (cleanDb.length < 3 || cleanUser.length < 3) {
      onToast("error", "Nama database & user minimal 3 karakter (huruf kecil, angka, _).");
      return;
    }
    if (password.length < 12) {
      onToast("error", "Password database minimal 12 karakter (klik tombol Generate).");
      return;
    }
    setSubmitting(true);
    try {
      await api.createDatabase({
        tenant_id: fixedTenantId ?? (tenantId || undefined),
        site_id: siteId,
        engine,
        db_name: cleanDb,
        db_user: cleanUser,
        password,
      });
      onToast("success", `Database ${cleanDb} (${engine}) berhasil dibuat.`);
      setDbName("");
      setDbUser("");
      setPassword("");
      setFormOpen(false);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal membuat database");
    } finally {
      setSubmitting(false);
    }
  }

  async function confirmDelete() {
    if (!delTarget) return;
    setSubmitting(true);
    try {
      await api.deleteDatabase(delTarget.id);
      onToast("info", `Database ${delTarget.db_name} dihapus.`);
      if (manageTarget?.id === delTarget.id) setManageTarget(null);
      setDelTarget(null);
      await load();
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal menghapus database");
    } finally {
      setSubmitting(false);
    }
  }

  async function handleOptimize() {
    if (!manageTarget) return;
    setOptimizing(true);
    setOptimizeMsg("");
    try {
      const res = await api.databaseOptimize(manageTarget.id);
      setOptimizeMsg(res.message);
      onToast("success", res.message);
      await loadInspect(manageTarget);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal mengoptimasi database");
    } finally {
      setOptimizing(false);
    }
  }

  async function handleImportSql(e: FormEvent) {
    e.preventDefault();
    if (!manageTarget || !importSql.trim()) return;
    setSubmitting(true);
    try {
      const res = await api.databaseImport(manageTarget.id, importSql);
      onToast("success", res.message || `Import SQL ke ${manageTarget.db_name} berhasil (${res.bytes} B).`);
      setImportSql("");
      await loadInspect(manageTarget);
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal import SQL");
    } finally {
      setSubmitting(false);
    }
  }

  async function handleSqlFileChange(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    if (file.size > 2 * 1024 * 1024) {
      onToast("error", "Ukuran file SQL maksimal 2 MB.");
      return;
    }
    setImportSql(await file.text());
  }

  async function handleChangePassword(e: FormEvent) {
    e.preventDefault();
    if (!manageTarget) return;
    if (newPassword.length < 12) {
      onToast("error", "Password baru minimal 12 karakter.");
      return;
    }
    setSubmitting(true);
    try {
      const res = await api.databaseChangePassword(manageTarget.id, newPassword);
      onToast("success", res.message);
      setNewPassword("");
    } catch (err) {
      onToast("error", err instanceof Error ? err.message : "Gagal mengganti password DB");
    } finally {
      setSubmitting(false);
    }
  }

  if (loading && items.length === 0) return <SkeletonCard rows={4} />;
  if (error && items.length === 0) return <ErrorState message={error} onRetry={load} />;

  // ---------- Manage DB Detail View ----------
  if (manageTarget) {
    const port = manageTarget.engine === "mariadb" ? "3306" : "5432";
    const tabs: Array<{ id: ManageTab; label: string; icon: ReactNode }> = [
      { id: "tables", label: `Tables & Size (${inspectData?.table_count ?? 0})`, icon: <Table2 className="w-4 h-4" /> },
      { id: "query", label: "SQL & Data", icon: <Terminal className="w-4 h-4" /> },
      { id: "optimize", label: "Optimasi DB", icon: <Sparkles className="w-4 h-4" /> },
      { id: "sql", label: "Export / Import SQL", icon: <Upload className="w-4 h-4" /> },
      { id: "credentials", label: "Kredensial & Password", icon: <KeyRound className="w-4 h-4" /> },
    ];

    return (
      <div className="space-y-5">
        <div
          className="rounded-xl border p-4 flex flex-wrap items-center justify-between gap-4"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
        >
          <div className="flex flex-wrap items-center gap-4">
            <button
              type="button"
              onClick={() => setManageTarget(null)}
              className="min-h-10 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer"
              style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              <ArrowLeft className="w-4 h-4" /> Databases
            </button>
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <span className="font-mono text-sm font-semibold">{manageTarget.db_name}</span>
                <StatusBadge label={manageTarget.engine} tone="ok" />
                {inspectData && (
                  <StatusBadge label={formatBytes(inspectData.total_size_bytes)} tone="neutral" />
                )}
              </div>
              <p className="text-xs font-mono mt-0.5" style={{ color: "var(--text-muted)" }}>
                user: {manageTarget.db_user} · 127.0.0.1:{port}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={() => void loadInspect(manageTarget)}
            className="min-h-10 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
            style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <RefreshCw className={`w-3.5 h-3.5 ${inspectLoading ? "animate-spin" : ""}`} /> Refresh
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-2" role="tablist">
          {tabs.map((t) => (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={manageTab === t.id}
              onClick={() => setManageTab(t.id)}
              className="min-h-10 px-4 rounded-lg border inline-flex items-center gap-2 text-xs font-medium cursor-pointer active:scale-[0.98]"
              style={
                manageTab === t.id
                  ? { background: "var(--accent-primary)", borderColor: "var(--accent-primary)", color: "var(--bg-surface)" }
                  : { background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }
              }
            >
              {t.icon}
              {t.label}
            </button>
          ))}
        </div>

        {manageTab === "tables" && (() => {
          const allTables = inspectData?.tables ?? [];
          const q = tableSearch.trim().toLowerCase();
          const filtered = q
            ? allTables.filter((t) => t.name.toLowerCase().includes(q))
            : allTables;
          const totalPages = Math.max(1, Math.ceil(filtered.length / TABLES_PER_PAGE));
          const safePage = Math.min(tablePage, totalPages);
          const startIdx = (safePage - 1) * TABLES_PER_PAGE;
          const pageTables = filtered.slice(startIdx, startIdx + TABLES_PER_PAGE);
          return (
          <div
            className="rounded-xl border overflow-hidden"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            {allTables.length > 0 && (
              <div
                className="px-4 py-3 border-b flex flex-wrap items-center justify-between gap-3"
                style={{ borderColor: "var(--border-subtle)" }}
              >
                <input
                  type="text"
                  value={tableSearch}
                  onChange={(e) => {
                    setTableSearch(e.target.value);
                    setTablePage(1);
                  }}
                  placeholder="Cari nama tabel..."
                  className="h-9 px-3 rounded-lg border text-xs w-full sm:w-64 font-mono"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                />
                <span className="text-xs" style={{ color: "var(--text-muted)" }}>
                  Menampilkan {filtered.length === 0 ? 0 : startIdx + 1}–{Math.min(startIdx + TABLES_PER_PAGE, filtered.length)} dari {filtered.length} tabel (50/halaman)
                </span>
              </div>
            )}
            <div className="overflow-x-auto">
            {inspectLoading && !inspectData ? (
              <div className="p-5"><SkeletonCard rows={4} /></div>
            ) : !inspectData || allTables.length === 0 ? (
              <EmptyState
                icon={<Table2 className="w-6 h-6" />}
                title="Belum ada tabel di database ini"
                description="Import file SQL di tab Export / Import SQL atau buat tabel baru di tab SQL & Data."
              />
            ) : pageTables.length === 0 ? (
              <div className="p-6 text-center text-xs" style={{ color: "var(--text-muted)" }}>
                Tidak ada tabel yang cocok dengan &ldquo;{tableSearch}&rdquo;.
              </div>
            ) : (
              <table className="w-full text-left text-sm">
                <thead>
                  <tr className="border-b" style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}>
                    <th className="px-4 py-3 font-medium">Nama Tabel</th>
                    <th className="px-4 py-3 font-medium">Est. Baris</th>
                    <th className="px-4 py-3 font-medium">Ukuran</th>
                    <th className="px-4 py-3 font-medium">Engine</th>
                    <th className="px-4 py-3 font-medium text-right">Aksi</th>
                  </tr>
                </thead>
                <tbody className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
                  {pageTables.map((tb) => (
                    <tr key={tb.name}>
                      <td className="px-4 py-2.5 font-mono text-xs font-medium">{tb.name}</td>
                      <td className="px-4 py-2.5 font-mono text-xs">{tb.rows.toLocaleString("id-ID")}</td>
                      <td className="px-4 py-2.5 font-mono text-xs">{formatBytes(tb.size_bytes)}</td>
                      <td className="px-4 py-2.5 text-xs" style={{ color: "var(--text-muted)" }}>{tb.engine || "-"}</td>
                      <td className="px-4 py-2.5 text-right">
                        <button
                          type="button"
                          onClick={() => handleBrowseTable(tb.name, 1)}
                          className="h-8 px-2.5 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                          style={{ borderColor: "var(--border-strong)", color: "var(--accent-primary)" }}
                        >
                          <Eye className="w-3.5 h-3.5" /> Lihat Data
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
            </div>
            {filtered.length > TABLES_PER_PAGE && (
              <div
                className="px-4 py-3 border-t flex items-center justify-between gap-3 text-xs"
                style={{ borderColor: "var(--border-subtle)" }}
              >
                <span style={{ color: "var(--text-muted)" }}>
                  Halaman {safePage} dari {totalPages}
                </span>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    disabled={safePage <= 1}
                    onClick={() => setTablePage((p) => Math.max(1, p - 1))}
                    className="h-8 px-3 rounded-lg border cursor-pointer disabled:opacity-40"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    &larr; Prev
                  </button>
                  <button
                    type="button"
                    disabled={safePage >= totalPages}
                    onClick={() => setTablePage((p) => Math.min(totalPages, p + 1))}
                    className="h-8 px-3 rounded-lg border cursor-pointer disabled:opacity-40"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    Next &rarr;
                  </button>
                </div>
              </div>
            )}
          </div>
          );
        })()}

        {manageTab === "query" && (
          <div className="space-y-4">
            <form
              onSubmit={(e) => {
                e.preventDefault();
                setBrowsingTable(null);
                void runSqlQuery();
              }}
              className="rounded-xl border p-4 space-y-3"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                    SQL Console ({manageTarget.engine})
                  </span>
                  <select
                    defaultValue=""
                    onChange={(e) => {
                      const tpl = getSqlTemplates(manageTarget.engine).find((t) => t.id === e.target.value);
                      if (tpl) {
                        setBrowsingTable(null);
                        setSqlText(tpl.sql);
                      }
                      e.target.value = "";
                    }}
                    className="h-8 px-2.5 rounded-lg border text-xs cursor-pointer"
                    style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    <option value="">+ Quick SQL Templates (Add Table / WP Recovery)...</option>
                    {getSqlTemplates(manageTarget.engine).map((t) => (
                      <option key={t.id} value={t.id}>{t.label}</option>
                    ))}
                  </select>
                </div>
                <button
                  type="submit"
                  disabled={queryRunning || !sqlText.trim()}
                  className="min-h-9 px-4 rounded-lg inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer disabled:opacity-50"
                  style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
                >
                  <Play className="w-3.5 h-3.5" />
                  {queryRunning ? "Menjalankan..." : "Jalankan Query"}
                </button>
              </div>
              <textarea
                rows={5}
                value={sqlText}
                onChange={(e) => setSqlText(e.target.value)}
                onKeyDown={(e) => {
                  if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
                    e.preventDefault();
                    void runSqlQuery();
                  }
                }}
                placeholder="SELECT * FROM ... LIMIT 50;"
                className="w-full p-3 rounded-lg border font-mono text-xs"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              />
            </form>

            {queryError && (
              <div
                className="rounded-xl border p-4 text-xs font-mono"
                style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--accent-primary)" }}
              >
                {queryError}
              </div>
            )}

            {queryResult && (
              <div
                className="rounded-xl border overflow-hidden"
                style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
              >
                <div
                  className="px-4 py-2.5 border-b flex flex-wrap items-center justify-between gap-2 text-xs"
                  style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}
                >
                  <span>{queryResult.message}</span>
                  <span className="font-mono">
                    {queryResult.row_count} baris · {queryResult.elapsed_ms} ms
                    {queryResult.truncated ? " (truncated)" : ""}
                  </span>
                </div>
                {browsingTable && (
                  <div
                    className="px-4 py-2 border-b flex items-center justify-between gap-2 text-xs"
                    style={{ borderColor: "var(--border-subtle)", background: "var(--bg-canvas)" }}
                  >
                    <span style={{ color: "var(--text-muted)" }}>
                      Tabel <span className="font-mono">{browsingTable}</span> · Halaman {rowPage} ({ROWS_PER_PAGE} baris/halaman)
                    </span>
                    <div className="flex items-center gap-2">
                      <button
                        type="button"
                        disabled={rowPage <= 1 || queryRunning}
                        onClick={() => handleBrowseTable(browsingTable, rowPage - 1)}
                        className="h-7 px-2.5 rounded border cursor-pointer disabled:opacity-40"
                        style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                      >
                        &larr; Prev 50
                      </button>
                      <button
                        type="button"
                        disabled={queryResult.row_count < ROWS_PER_PAGE || queryRunning}
                        onClick={() => handleBrowseTable(browsingTable, rowPage + 1)}
                        className="h-7 px-2.5 rounded border cursor-pointer disabled:opacity-40"
                        style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                      >
                        Next 50 &rarr;
                      </button>
                    </div>
                  </div>
                )}
                {queryResult.columns.length > 0 && (
                  <div className="overflow-x-auto">
                    <table className="w-full text-left text-xs">
                      <thead>
                        <tr className="border-b" style={{ borderColor: "var(--border-subtle)", color: "var(--text-secondary)" }}>
                          {queryResult.columns.map((c, idx) => (
                            <th key={idx} className="px-3 py-2 font-mono font-semibold whitespace-nowrap">
                              {c}
                            </th>
                          ))}
                        </tr>
                      </thead>
                      <tbody className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
                        {queryResult.rows.length === 0 ? (
                          <tr>
                            <td colSpan={queryResult.columns.length} className="px-3 py-4 text-center" style={{ color: "var(--text-muted)" }}>
                              0 baris hasil.
                            </td>
                          </tr>
                        ) : (
                          queryResult.rows.map((row, rIdx) => (
                            <tr key={rIdx}>
                              {queryResult.columns.map((_, cIdx) => (
                                <td key={cIdx} className="px-3 py-2 font-mono max-w-xs truncate" title={row[cIdx] ?? ""}>
                                  {row[cIdx] ?? ""}
                                </td>
                              ))}
                            </tr>
                          ))
                        )}
                      </tbody>
                    </table>
                  </div>
                )}
              </div>
            )}
          </div>
        )}

        {manageTab === "optimize" && (
          <div
            className="rounded-xl border p-5 space-y-4"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            <div className="space-y-1">
              <h3 className="text-base font-semibold">Optimasi &amp; Maintenance Database</h3>
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                {manageTarget.engine === "mariadb"
                  ? "Menjalankan mariadb-check --optimize (OPTIMIZE TABLE & ANALYZE) untuk mengurangi fragmentasi InnoDB/MyISAM dan mempercepat query."
                  : "Menjalankan VACUUM ANALYZE PostgreSQL untuk membersihkan dead tuples dan memperbarui statistik query planner."}
              </p>
            </div>
            {optimizeMsg && (
              <div
                className="rounded-lg border px-4 py-3 text-xs font-medium"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--accent-primary)", color: "var(--text-primary)" }}
              >
                {optimizeMsg}
              </div>
            )}
            <button
              type="button"
              disabled={optimizing}
              onClick={() => void handleOptimize()}
              className="min-h-11 px-5 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer disabled:opacity-50"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              <Sparkles className="w-4 h-4" />
              {optimizing ? "Mengoptimasi Database..." : "Jalankan Optimasi Sekarang"}
            </button>
          </div>
        )}

        {manageTab === "sql" && (
          <div className="grid grid-cols-1 gap-4">
            <div
              className="rounded-xl border p-5 flex flex-wrap items-center justify-between gap-3"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
            >
              <div>
                <h3 className="text-sm font-semibold">Export SQL Dump Riil</h3>
                <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                  Mengunduh dump skema &amp; data langsung dari {manageTarget.engine === "mariadb" ? "mysqldump" : "pg_dump"}.
                </p>
              </div>
              <a
                href={api.databaseExportUrl(manageTarget.id)}
                className="min-h-10 px-4 rounded-lg inline-flex items-center gap-2 text-xs font-medium"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                <Download className="w-4 h-4" /> Download {manageTarget.db_name}.sql
              </a>
            </div>

            <form
              onSubmit={(e) => void handleImportSql(e)}
              className="rounded-xl border p-5 space-y-3"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="text-sm font-semibold">Import Script SQL (≤ 2 MB)</h3>
                <input type="file" accept=".sql,.txt" onChange={(e) => void handleSqlFileChange(e)} className="text-xs" />
              </div>
              <textarea
                rows={8}
                required
                placeholder="-- Tempel query SQL atau pilih file .sql di atas..."
                value={importSql}
                onChange={(e) => setImportSql(e.target.value)}
                className="w-full p-3 rounded-lg border font-mono text-xs"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              />
              <div className="flex justify-end">
                <button
                  type="submit"
                  disabled={submitting || !importSql.trim()}
                  className="min-h-10 px-5 rounded-lg inline-flex items-center gap-2 text-xs font-medium cursor-pointer disabled:opacity-50"
                  style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
                >
                  <Upload className="w-4 h-4" />
                  {submitting ? "Mengimpor SQL..." : "Jalankan Import SQL"}
                </button>
              </div>
            </form>
          </div>
        )}

        {manageTab === "credentials" && (
          <div
            className="rounded-xl border p-5 space-y-5"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
          >
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3 text-xs">
              {[
                ["Host", "127.0.0.1"],
                ["Port", port],
                ["Database", manageTarget.db_name],
                ["Username", manageTarget.db_user],
              ].map(([k, v]) => (
                <div
                  key={k}
                  className="rounded-lg border p-3"
                  style={{ background: "var(--bg-canvas)", borderColor: "var(--border-subtle)" }}
                >
                  <p style={{ color: "var(--text-muted)" }}>{k}</p>
                  <p className="font-mono font-semibold mt-0.5">{v}</p>
                </div>
              ))}
            </div>

            <form onSubmit={(e) => void handleChangePassword(e)} className="space-y-3 max-w-md">
              <h3 className="text-sm font-semibold">Ganti Password User Database</h3>
              <PasswordInput
                required
                minLength={12}
                value={newPassword}
                onChange={setNewPassword}
                onCopied={() => onToast("success", "Password baru disalin.")}
              />
              <button
                type="submit"
                disabled={submitting}
                className="min-h-10 px-4 rounded-lg inline-flex items-center gap-2 text-xs font-medium cursor-pointer disabled:opacity-50"
                style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
              >
                <KeyRound className="w-4 h-4" />
                {submitting ? "Memperbarui..." : "Simpan Password Baru"}
              </button>
            </form>
          </div>
        )}
      </div>
    );
  }

  // ---------- Database List View ----------
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Database tenant terisolasi (MariaDB / PostgreSQL).
        </p>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={load}
            className="min-h-12 md:min-h-10 px-3 rounded-lg border inline-flex items-center gap-2 text-sm cursor-pointer"
            style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
          >
            <RefreshCw className={`w-4 h-4 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
          {!isReadOnly && (
            <button
              type="button"
              onClick={() => setFormOpen((v) => !v)}
              className="min-h-12 md:min-h-10 px-4 rounded-lg inline-flex items-center gap-2 text-sm font-medium cursor-pointer"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              <Plus className="w-4 h-4" />
              Add Database
            </button>
          )}
        </div>
      </div>

      {formOpen && (
        <form
          onSubmit={handleCreate}
          className="rounded-xl border p-5 grid grid-cols-1 md:grid-cols-2 gap-4"
          style={{ background: "var(--bg-surface)", borderColor: "var(--border-strong)" }}
        >
          {!fixedTenantId && (
            <div>
              <label className="block text-xs font-medium mb-1">Tenant</label>
              <select
                value={tenantId}
                onChange={(e) => setTenantId(e.target.value)}
                className="w-full h-12 px-3 rounded-lg border text-sm"
                style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
              >
                {tenants.map((t) => (
                  <option key={t.id} value={t.id}>{t.name}</option>
                ))}
              </select>
            </div>
          )}
          <div>
            <label className="block text-xs font-medium mb-1">Engine</label>
            <select
              value={engine}
              onChange={(e) => setEngine(e.target.value as "postgresql" | "mariadb")}
              className="w-full h-12 px-3 rounded-lg border text-sm"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              <option value="mariadb">MariaDB (MySQL)</option>
              <option value="postgresql">PostgreSQL</option>
            </select>
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Database Name (huruf kecil, angka, _)</label>
            <input
              type="text"
              required
              minLength={3}
              placeholder="app_db"
              value={dbName}
              onChange={(e) => setDbName(sanitizeDbIdent(e.target.value))}
              className="w-full h-12 px-3 rounded-lg border text-sm font-mono"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div>
            <label className="block text-xs font-medium mb-1">Database User (huruf kecil, angka, _)</label>
            <input
              type="text"
              required
              minLength={3}
              placeholder="app_user"
              value={dbUser}
              onChange={(e) => setDbUser(sanitizeDbIdent(e.target.value))}
              className="w-full h-12 px-3 rounded-lg border text-sm font-mono"
              style={{ background: "var(--bg-canvas)", borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            />
          </div>
          <div className="md:col-span-2">
            <label className="block text-xs font-medium mb-1">Password (min. 12 karakter — gunakan Generate)</label>
            <PasswordInput
              required
              minLength={12}
              value={password}
              onChange={setPassword}
              onCopied={() => onToast("success", "Password database disalin.")}
            />
          </div>
          <div className="md:col-span-2 flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setFormOpen(false)}
              className="min-h-12 px-4 rounded-lg border text-sm cursor-pointer"
              style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
            >
              Batal
            </button>
            <button
              type="submit"
              disabled={submitting}
              className="min-h-12 px-5 rounded-lg text-sm font-medium cursor-pointer"
              style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
            >
              {submitting ? "Menyimpan..." : "Buat Database"}
            </button>
          </div>
        </form>
      )}

      {items.length === 0 ? (
        <EmptyState
          icon={<Database className="w-6 h-6" />}
          title="Belum ada database"
          description="Klik Add Database untuk membuat database MariaDB atau PostgreSQL terisolasi."
        />
      ) : (
        <div className="grid grid-cols-1 gap-3">
          {items.map((d) => (
            <div
              key={d.id}
              className="rounded-xl border p-4 flex flex-wrap items-center justify-between gap-3"
              style={{ background: "var(--bg-surface)", borderColor: "var(--border-subtle)" }}
            >
              <div className="min-w-0 space-y-1">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-semibold text-sm font-mono">{d.db_name}</span>
                  <StatusBadge label={d.engine} tone="ok" />
                  <StatusBadge label={d.status} />
                </div>
                <p className="text-xs font-mono" style={{ color: "var(--text-muted)" }}>
                  user: {d.db_user}
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => openManage(d, "tables")}
                  className="min-h-11 md:min-h-9 px-3 rounded-lg inline-flex items-center gap-1.5 text-xs font-medium cursor-pointer"
                  style={{ background: "var(--accent-primary)", color: "var(--bg-surface)" }}
                >
                  <Settings2 className="w-3.5 h-3.5" />
                  Manage
                </button>
                {!isReadOnly && (
                  <button
                    type="button"
                    onClick={() => openManage(d, "optimize")}
                    className="min-h-11 md:min-h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                  >
                    <Sparkles className="w-3.5 h-3.5" />
                    Optimasi
                  </button>
                )}
                <a
                  href={api.databaseExportUrl(d.id)}
                  className="min-h-11 md:min-h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs"
                  style={{ borderColor: "var(--border-strong)", color: "var(--text-primary)" }}
                >
                  <Download className="w-3.5 h-3.5" />
                  Export SQL
                </a>
                {!isReadOnly && (
                  <button
                    type="button"
                    onClick={() => setDelTarget(d)}
                    className="min-h-11 md:min-h-9 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs cursor-pointer"
                    style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                    Hapus
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
      )}

      <ConfirmModal
        open={delTarget != null}
        title={`Hapus database ${delTarget?.db_name ?? ""}?`}
        description="Entri database dan kredensial terenkripsi akan dihapus."
        confirmLabel="Hapus Database"
        busy={submitting}
        onCancel={() => setDelTarget(null)}
        onConfirm={confirmDelete}
      />
    </div>
  );
}
