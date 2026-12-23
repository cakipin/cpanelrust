export type MfaState = "none" | "enroll" | "required" | "verified";

export interface UserInfo {
  id: string;
  username: string;
  role: string;
}

export interface SessionInfo {
  csrf: string;
  user: UserInfo;
  mfa: MfaState;
  server_ip?: string | null;
}

export interface SystemStats {
  hostname: string | null;
  os: string | null;
  uptime_secs: number;
  cpu_percent: number;
  cpu_count: number;
  mem_used: number;
  mem_total: number;
  load: [number, number, number];
  disks: Array<{ mount: string; total: number; available: number }>;
  agent_connected?: boolean;
  agent_version?: string;
}

export interface JobItem {
  id: string;
  operation_type: string;
  resource_type: string;
  resource_id: string;
  status: string;
  attempt_count: number;
  last_error: string | null;
  created_at: string;
  updated_at: string;
}

export interface TenantItem {
  id: string;
  name: string;
  status: string;
  linux_uid: number | null;
  created_at: string;
}

export interface DbImportDumpResult {
  ok: boolean;
  uploaded_bytes: number;
  sql_bytes: number;
  compressed: boolean;
  clean_applied: boolean;
  duration_ms: number;
  message: string;
}

export interface BaasProject {
  id: string;
  tenant_id: string;
  database_id: string;
  db_name: string;
  db_user: string;
  engine: string;
  status: "active" | "suspended";
  allowed_origins: string[];
  max_rows_per_request: number;
  rest_base_path: string;
  created_at: string;
  updated_at: string;
}

export interface BaasApiKey {
  id: string;
  project_id: string;
  name: string;
  role: "anon" | "service_role";
  key_prefix: string;
  revoked_at: string | null;
  created_at: string;
}

export interface SiteItem {
  id: string;
  tenant_id: string;
  tenant_name: string;
  domain: string;
  doc_root: string;
  runtime_type: "static" | "php" | "wordpress" | "nodejs" | "rust" | "python" | "proxy" | string;
  php_version: string | null;
  proxy_port: number | null;
  ssl_mode: string;
  ssl_expires_at: string | null;
  status: string;
  created_at: string;
}

export interface DnsProviderItem {
  id: string;
  tenant_id: string | null;
  provider_type: string;
  name: string;
  status: string;
  created_at: string;
}

export interface PhpSettings {
  memory_limit: string;
  max_execution_time: number;
  max_input_time: number;
  max_input_vars: number;
  post_max_size: string;
  upload_max_filesize: string;
  extra_directives: string;
}

export interface SiteDetail extends SiteItem {
  php_settings: PhpSettings;
}

export interface DbResourceItem {
  id: string;
  tenant_id: string;
  site_id: string | null;
  engine: string;
  db_name: string;
  db_user: string;
  status: string;
  created_at: string;
}

export interface FileEntryItem {
  name: string;
  is_dir: boolean;
  size: number;
  owner: string;
  permissions: string;
  modified_at: number;
}

export interface SiteSecurityConfig {
  basic_auth_enabled: boolean;
  basic_auth_user: string;
  has_basic_auth_password: boolean;
  blocked_ips: string[];
  blocked_bots: string[];
}

export interface SiteFtpUserItem {
  id: string;
  username: string;
  home_subpath: string;
  status?: string;
  expires_at?: string | null;
  created_at: string;
}

export interface AdminUserItem {
  id: string;
  username: string;
  status: string;
  role: string;
  tenant_id: string | null;
  assigned_site_ids?: string[];
  created_at: string;
}

export interface InstanceServiceItem {
  name: string;
  status: string;
  detail: string;
}

export interface InstanceInfo {
  timezone: string;
  panel_domain: string;
  services: InstanceServiceItem[];
}

export interface BackupTargetItem {
  id: string;
  name: string;
  target_type: "local" | "s3" | "sftp";
  endpoint: string;
  retention_days: number;
  schedule_cron: string;
  created_at: string;
}

export interface BackupRunItem {
  id: string;
  target_id: string;
  target_name: string;
  status: string;
  size_bytes: number;
  sha256_manifest: string;
  notes: string;
  created_at: string;
}

export interface AlertChannelItem {
  id: string;
  name: string;
  channel_type: "webhook" | "discord" | "slack" | "telegram";
  enabled: boolean;
  created_at: string;
}

export interface ApiTokenItem {
  id: string;
  name: string;
  token_prefix: string;
  scopes: string[];
  expires_at: string;
  created_at: string;
}

export interface WafConfig {
  enabled: boolean;
  block_sqli: boolean;
  block_xss: boolean;
  block_lfi: boolean;
  block_scanners: boolean;
  rate_limit_login: boolean;
  rate_limit_rpm: number;
  ssh_port: number;
  auto_ban_login: boolean;
  login_fail_threshold: number;
  login_ban_mins: number;
  auto_ban_ssh: boolean;
  ssh_fail_threshold: number;
  ssh_ban_mins: number;
  updated_at?: string;
}

export interface BannedIpItem {
  id: string;
  ip_cidr: string;
  reason: string;
  source: string;
  expires_at: string | null;
  created_at: string;
}

export interface VpnStatus {
  installed: boolean;
  active: boolean;
  interface_name: string;
  listen_port: number;
  subnet: string;
  server_public_key: string;
  active_peers: number;
  detail: string;
}

export interface VpnPeerItem {
  id: string;
  name: string;
  public_key: string;
  allowed_ip: string;
  created_at: string;
}

export interface CloudflareConfigStatus {
  configured: boolean;
  has_token: boolean;
  zone_id_masked: string;
  zone_name: string;
  account_id_masked: string;
  sync_ips_to_edge: boolean;
  auto_dns_proxied: boolean;
  security_level?: string | null;
  updated_at: string;
}

export interface CronJobItem {
  id: string;
  schedule: string;
  command: string;
  enabled: boolean;
  created_at: string;
}

export interface FirewallRuleItem {
  id: string;
  action: "allow" | "deny";
  protocol: "tcp" | "udp";
  port: number;
  source_cidr: string;
  comment: string;
  is_protected: boolean;
}

export interface SshKeyItem {
  id: string;
  label: string;
  fingerprint: string;
  expires_at?: string | null;
  created_at: string;
}

export interface ComposeProjectItem {
  id: string;
  tenant_id: string;
  tenant_name: string;
  project_name: string;
  compose_yaml: string;
  internal_network: string;
  status: string;
  created_at: string;
}

export interface ContainerItem {
  id: string;
  name: string;
  image: string;
  state: string;
  status: string;
  tenant: string;
  project: string;
}

export interface RegistryItem {
  id: string;
  tenant_id: string | null;
  name: string;
  registry_url: string;
  username: string;
  created_at: string;
}

export interface AuditItem {
  id: number;
  occurred_at: string;
  actor_id: string | null;
  action: string;
  target_type: string | null;
  target_id: string | null;
  outcome: "success" | "failure" | "denied" | string;
}

export interface AuditResponse {
  items: AuditItem[];
  next_before: number | null;
}

export class ApiClientError extends Error {
  status: number;
  code: string;
  constructor(status: number, code: string) {
    super(code);
    this.status = status;
    this.code = code;
  }
}

let csrfToken = "";

export function setCsrfToken(token: string) {
  csrfToken = token;
}

export function clearCsrfToken() {
  csrfToken = "";
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const method = (init.method ?? "GET").toUpperCase();
  const headers = new Headers(init.headers);
  if (init.body && !headers.has("content-type")) {
    headers.set("content-type", "application/json");
  }
  if (!["GET", "HEAD", "OPTIONS"].includes(method) && csrfToken) {
    headers.set("x-csrf-token", csrfToken);
  }

  const res = await fetch(path, {
    ...init,
    method,
    headers,
    credentials: "include",
  });

  const data = await res.json().catch(() => ({}));
  if (!res.ok) {
    const errCode = typeof data?.error === "string" ? data.error : `http_${res.status}`;
    throw new ApiClientError(res.status, errCode);
  }
  return data as T;
}

function toB64Url(input: string): string {
  const bytes = new TextEncoder().encode(input);
  let bin = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    bin += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export const api = {
  me: () => request<SessionInfo>("/api/v1/me"),
  login: (username: string, password: string) =>
    request<SessionInfo>("/api/v1/auth/login", {
      method: "POST",
      body: JSON.stringify({ username, password }),
    }),
  logout: () => request<{ ok: boolean }>("/api/v1/auth/logout", { method: "POST" }),
  totpEnroll: () =>
    request<{ otpauth_url: string; secret_base32: string }>("/api/v1/auth/totp/enroll", {
      method: "POST",
    }),
  totpVerify: (code: string) =>
    request<{ mfa: MfaState }>("/api/v1/auth/totp/verify", {
      method: "POST",
      body: JSON.stringify({ code }),
    }),
  systemStats: () => request<SystemStats>("/api/v1/system/stats"),
  systemStatsHistory: (limit = 60) =>
    request<{
      items: Array<{
        ts: number;
        cpu_percent: number;
        mem_used: number;
        mem_total: number;
        load_one: number;
      }>;
    }>(`/api/v1/system/stats/history?limit=${limit}`),
  jobsList: (limit = 10) => request<{ items: JobItem[] }>(`/api/v1/jobs?limit=${limit}`),
  tenantsList: () => request<{ items: TenantItem[] }>("/api/v1/tenants"),
  createTenant: (name: string) =>
    request<TenantItem>("/api/v1/tenants", { method: "POST", body: JSON.stringify({ name }) }),
  sitesList: () => request<{ items: SiteItem[] }>("/api/v1/sites"),
  createSite: (body: {
    tenant_id?: string;
    domain: string;
    runtime_type: string;
    php_version?: string;
    proxy_port?: number;
    auto_install?: boolean;
    auto_cloudflare_dns?: boolean;
  }) => request<{ id: string; job_id: string; status: string }>("/api/v1/sites", {
    method: "POST",
    body: JSON.stringify(body),
  }),
  deleteSite: (id: string) => request<{ ok: boolean }>(`/api/v1/sites/${id}`, { method: "DELETE" }),
  issueCert: (id: string, ssl_mode: string, dns_provider_id?: string) =>
    request<{ ssl_mode: string; ssl_expires_at: string }>(`/api/v1/sites/${id}/certificate/issue`, {
      method: "POST",
      body: JSON.stringify({ ssl_mode, dns_provider_id }),
    }),
  dnsProvidersList: () => request<{ items: DnsProviderItem[] }>("/api/v1/dns-providers"),
  createDnsProvider: (name: string, api_token: string, tenant_id?: string) =>
    request<{ id: string; name: string }>("/api/v1/dns-providers", {
      method: "POST",
      body: JSON.stringify({ name, api_token, tenant_id }),
    }),
  deleteDnsProvider: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/dns-providers/${id}`, { method: "DELETE" }),
  siteGet: (id: string) => request<SiteDetail>(`/api/v1/sites/${id}`),
  siteUpdateSettings: (
    id: string,
    body: { doc_root: string; php_version?: string; php_settings?: PhpSettings },
  ) =>
    request<{ ok: boolean }>(`/api/v1/sites/${id}/settings`, {
      method: "PATCH",
      body: JSON.stringify(body),
    }),
  siteInstallApp: (
    id: string,
    body: {
      preset?: string;
      overwrite?: boolean;
      auto_create_db?: boolean;
      run_post_install?: boolean;
    },
  ) =>
    request<{
      ok: boolean;
      preset: string;
      files_created: string[];
      message: string;
      db_created: boolean;
      db_name: string | null;
      db_user: string | null;
    }>(`/api/v1/sites/${id}/install-app`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  siteWpStatus: (id: string) =>
    request<{
      installed_version: string | null;
      latest_version: string | null;
      update_available: boolean;
    }>(`/api/v1/sites/${id}/wp-status`),
  siteVhost: (id: string) => request<{ vhost: string }>(`/api/v1/sites/${id}/vhost`),
  siteUpdateVhost: (id: string, vhost: string) =>
    request<{ ok: boolean }>(`/api/v1/sites/${id}/vhost`, {
      method: "PUT",
      body: JSON.stringify({ vhost }),
    }),
  siteLogs: (
    id: string,
    logType: "nginx_access" | "nginx_error" | "php_fpm_error",
    lines = 200,
  ) =>
    request<{ log_type: string; log_path: string; content: string; lines: number }>(
      `/api/v1/sites/${id}/logs?log_type=${logType}&lines=${lines}`,
    ),
  siteImportCert: (
    id: string,
    body: { cert_pem: string; key_pem: string; chain_pem?: string },
  ) =>
    request<{ ssl_mode: string; ssl_expires_at: string }>(`/api/v1/sites/${id}/certificate/import`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  siteSecurityGet: (id: string) => request<SiteSecurityConfig>(`/api/v1/sites/${id}/security`),
  siteSecurityUpdate: (
    id: string,
    body: {
      basic_auth_enabled: boolean;
      basic_auth_user: string;
      basic_auth_password?: string;
      blocked_ips: string[];
      blocked_bots: string[];
    },
  ) =>
    request<{ ok: boolean }>(`/api/v1/sites/${id}/security`, {
      method: "PUT",
      body: JSON.stringify(body),
    }),
  siteFtpList: (id: string) =>
    request<{ items: SiteFtpUserItem[] }>(`/api/v1/sites/${id}/ftp-users`),
  siteFtpCreate: (
    id: string,
    body: { username: string; home_subpath: string; password: string; ttl_hours: number },
  ) =>
    request<{ id: string; username: string; status?: string; expires_at?: string; message?: string }>(
      `/api/v1/sites/${id}/ftp-users`,
      {
        method: "POST",
        body: JSON.stringify(body),
      },
    ),
  siteFtpDelete: (siteId: string, ftpId: string) =>
    request<{ ok: boolean }>(`/api/v1/sites/${siteId}/ftp-users/${ftpId}`, { method: "DELETE" }),
  databasesList: (siteId?: string) =>
    request<{ items: DbResourceItem[] }>(
      siteId ? `/api/v1/databases?site_id=${siteId}` : "/api/v1/databases",
    ),
  createDatabase: (body: {
    tenant_id?: string;
    site_id?: string;
    engine: string;
    db_name: string;
    db_user: string;
    password: string;
  }) =>
    request<{ id: string; db_name: string }>("/api/v1/databases", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  deleteDatabase: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/databases/${id}`, { method: "DELETE" }),
  databaseExportUrl: (id: string) => `/api/v1/databases/${id}/export`,
  databaseImport: (id: string, sql: string) =>
    request<{ ok: boolean; bytes: number; message?: string }>(`/api/v1/databases/${id}/import`, {
      method: "POST",
      body: JSON.stringify({ sql }),
    }),
  databaseImportDump: (
    id: string,
    file: File,
    opts: { clean: boolean },
    onProgress?: (pct: number) => void,
  ): Promise<DbImportDumpResult> =>
    new Promise((resolve, reject) => {
      const xhr = new XMLHttpRequest();
      const q = opts.clean ? "?clean=true" : "?clean=false";
      xhr.open("POST", `/api/v1/databases/${id}/import-dump${q}`);
      xhr.withCredentials = true;
      if (csrfToken) xhr.setRequestHeader("x-csrf-token", csrfToken);
      xhr.setRequestHeader("Content-Type", "application/octet-stream");
      xhr.setRequestHeader(
        "X-Dump-Filename",
        file.name.replace(/[^\w.-]/g, "_").slice(0, 120) || "dump.sql",
      );
      xhr.upload.onprogress = (ev) => {
        if (onProgress && ev.lengthComputable && ev.total > 0) {
          onProgress(Math.min(100, Math.round((ev.loaded / ev.total) * 100)));
        }
      };
      xhr.onload = () => {
        let data: Record<string, unknown> = {};
        try {
          data = JSON.parse(xhr.responseText || "{}") as Record<string, unknown>;
        } catch {
          data = {};
        }
        if (xhr.status >= 200 && xhr.status < 300) {
          resolve(data as unknown as DbImportDumpResult);
        } else {
          const msg =
            typeof data.error === "string" && data.error.trim()
              ? data.error
              : `http_${xhr.status}`;
          reject(new Error(msg));
        }
      };
      xhr.onerror = () => reject(new Error("Koneksi terputus saat mengunggah file dump."));
      xhr.onabort = () => reject(new Error("Unggahan file dump dibatalkan."));
      xhr.send(file);
    }),
  databaseInspect: (id: string) =>
    request<{
      id: string;
      engine: string;
      db_name: string;
      db_user: string;
      total_size_bytes: number;
      table_count: number;
      tables: Array<{ name: string; rows: number; size_bytes: number; engine: string }>;
    }>(`/api/v1/databases/${id}/inspect`),
  databaseOptimize: (id: string) =>
    request<{ ok: boolean; tables_optimized: number; message: string }>(
      `/api/v1/databases/${id}/optimize`,
      { method: "POST" },
    ),
  databaseChangePassword: (id: string, password: string) =>
    request<{ ok: boolean; message: string }>(`/api/v1/databases/${id}/password`, {
      method: "PATCH",
      body: JSON.stringify({ password }),
    }),
  baasGetByDatabase: (dbId: string) =>
    request<{ project: BaasProject | null; keys: BaasApiKey[] }>(`/api/v1/baas/databases/${dbId}`),
  baasEnable: (dbId: string, body?: { allowed_origins?: string[]; max_rows_per_request?: number }) =>
    request<{
      project: BaasProject;
      initial_keys: Array<{ id: string; name: string; role: "anon" | "service_role"; key: string }>;
    }>(`/api/v1/baas/databases/${dbId}/enable`, {
      method: "POST",
      body: JSON.stringify(body ?? {}),
    }),
  baasUpdateProject: (
    projectId: string,
    body: { status: "active" | "suspended"; allowed_origins: string[]; max_rows_per_request: number },
  ) =>
    request<{ project: BaasProject }>(`/api/v1/baas/projects/${projectId}`, {
      method: "PATCH",
      body: JSON.stringify(body),
    }),
  baasDisableProject: (projectId: string) =>
    request<{ ok: boolean }>(`/api/v1/baas/projects/${projectId}`, { method: "DELETE" }),
  baasCreateKey: (projectId: string, body: { name: string; role: "anon" | "service_role" }) =>
    request<{ key_meta: BaasApiKey; key: string }>(`/api/v1/baas/projects/${projectId}/keys`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  baasRevokeKey: (projectId: string, keyId: string) =>
    request<{ ok: boolean }>(`/api/v1/baas/projects/${projectId}/keys/${keyId}`, {
      method: "DELETE",
    }),
  databaseQuery: (id: string, sql: string, max_rows = 100) =>
    request<{
      columns: string[];
      rows: string[][];
      row_count: number;
      truncated: boolean;
      elapsed_ms: number;
      message: string;
    }>(`/api/v1/databases/${id}/query`, {
      method: "POST",
      body: JSON.stringify({ sql, max_rows }),
    }),
  fileList: (siteId: string, path = "") =>
    request<{ items: FileEntryItem[] }>(
      `/api/v1/sites/${siteId}/files?path_b64=${toB64Url(path)}`,
    ),
  fileRead: (siteId: string, path: string) =>
    request<{ content: string }>(
      `/api/v1/sites/${siteId}/files/content?path_b64=${toB64Url(path)}`,
    ),
  fileWrite: (siteId: string, path: string, content: string) =>
    request<{ ok: boolean }>(`/api/v1/sites/${siteId}/files/content`, {
      method: "POST",
      body: JSON.stringify({ path_b64: toB64Url(path), content_b64: toB64Url(content) }),
    }),
  fileDelete: (siteId: string, path: string) =>
    request<{ ok: boolean }>(
      `/api/v1/sites/${siteId}/files?path_b64=${toB64Url(path)}`,
      { method: "DELETE" },
    ),
  fileMkdir: (siteId: string, path: string) =>
    request<{ ok: boolean }>(`/api/v1/sites/${siteId}/files/mkdir`, {
      method: "POST",
      body: JSON.stringify({ path_b64: toB64Url(path) }),
    }),
  fileRename: (siteId: string, from_path: string, to_path: string) =>
    request<{ ok: boolean }>(`/api/v1/sites/${siteId}/files/rename`, {
      method: "POST",
      body: JSON.stringify({ from_path_b64: toB64Url(from_path), to_path_b64: toB64Url(to_path) }),
    }),
  fileCopy: (siteId: string, from_path: string, to_path: string) =>
    request<{ ok: boolean }>(`/api/v1/sites/${siteId}/files/copy`, {
      method: "POST",
      body: JSON.stringify({ from_path_b64: toB64Url(from_path), to_path_b64: toB64Url(to_path) }),
    }),
  fileChmod: (siteId: string, path: string, mode: string) =>
    request<{ ok: boolean }>(`/api/v1/sites/${siteId}/files/chmod`, {
      method: "POST",
      body: JSON.stringify({ path_b64: toB64Url(path), mode }),
    }),
  fileCompress: (siteId: string, source_path: string, archive_path: string) =>
    request<{ ok: boolean }>(`/api/v1/sites/${siteId}/files/compress`, {
      method: "POST",
      body: JSON.stringify({
        source_path_b64: toB64Url(source_path),
        archive_path_b64: toB64Url(archive_path),
      }),
    }),
  fileExtract: (siteId: string, archive_path: string, dest_path: string) =>
    request<{ ok: boolean }>(`/api/v1/sites/${siteId}/files/extract`, {
      method: "POST",
      body: JSON.stringify({
        archive_path_b64: toB64Url(archive_path),
        dest_path_b64: toB64Url(dest_path),
      }),
    }),
  fileDownloadUrl: (siteId: string, path: string) =>
    `/api/v1/sites/${siteId}/files/download?path_b64=${toB64Url(path)}`,
  cronsList: (siteId: string) =>
    request<{ items: CronJobItem[] }>(`/api/v1/sites/${siteId}/crons`),
  createCron: (siteId: string, schedule: string, command: string) =>
    request<{ id: string }>(`/api/v1/sites/${siteId}/crons`, {
      method: "POST",
      body: JSON.stringify({ schedule, command }),
    }),
  deleteCron: (siteId: string, cronId: string) =>
    request<{ ok: boolean }>(`/api/v1/sites/${siteId}/crons/${cronId}`, { method: "DELETE" }),
  firewallList: () => request<{ items: FirewallRuleItem[] }>("/api/v1/firewall-rules"),
  createFirewall: (body: {
    action: "allow" | "deny";
    protocol: "tcp" | "udp";
    port: number;
    source_cidr: string;
    comment?: string;
  }) =>
    request<{ id: string }>("/api/v1/firewall-rules", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  deleteFirewall: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/firewall-rules/${id}`, { method: "DELETE" }),
  resetSafeFirewall: () =>
    request<{ ok: boolean }>("/api/v1/firewall-rules/reset-safe", { method: "POST" }),
  sshKeysList: () => request<{ items: SshKeyItem[] }>("/api/v1/ssh-keys"),
  createSshKey: (label: string, public_key: string, ttl_hours?: number | null) =>
    request<{ id: string; fingerprint: string; expires_at?: string | null }>("/api/v1/ssh-keys", {
      method: "POST",
      body: JSON.stringify({
        label,
        public_key,
        ...(ttl_hours && ttl_hours > 0 ? { ttl_hours } : {}),
      }),
    }),
  deleteSshKey: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/ssh-keys/${id}`, { method: "DELETE" }),
  composeProjectsList: () => request<{ items: ComposeProjectItem[] }>("/api/v1/container-projects"),
  validateCompose: (compose_yaml: string, tenant_id?: string) =>
    request<{ valid: boolean; services: string[] }>("/api/v1/container-projects/validate", {
      method: "POST",
      body: JSON.stringify({ compose_yaml, tenant_id }),
    }),
  deployCompose: (project_name: string, compose_yaml: string, tenant_id?: string) =>
    request<{ id: string; status: string; containers: string[] }>("/api/v1/container-projects", {
      method: "POST",
      body: JSON.stringify({ project_name, compose_yaml, tenant_id }),
    }),
  deleteComposeProject: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/container-projects/${id}`, { method: "DELETE" }),
  containersList: () => request<{ items: ContainerItem[] }>("/api/v1/containers"),
  containerAction: (id: string, action: "start" | "stop" | "restart" | "remove") =>
    request<{ ok: boolean }>(`/api/v1/containers/${encodeURIComponent(id)}/action`, {
      method: "POST",
      body: JSON.stringify({ action }),
    }),
  registriesList: () => request<{ items: RegistryItem[] }>("/api/v1/registries"),
  createRegistry: (body: {
    tenant_id?: string;
    name: string;
    registry_url: string;
    username: string;
    password: string;
  }) =>
    request<{ id: string }>("/api/v1/registries", { method: "POST", body: JSON.stringify(body) }),
  deleteRegistry: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/registries/${id}`, { method: "DELETE" }),
  auditList: (before?: number | null, limit = 25) => {
    const params = new URLSearchParams({ limit: String(limit) });
    if (before != null) params.set("before", String(before));
    return request<AuditResponse>(`/api/v1/audit?${params.toString()}`);
  },
  adminUsersList: () => request<{ items: AdminUserItem[] }>("/api/v1/admin/users"),
  adminUserCreate: (body: {
    username: string;
    password: string;
    role: string;
    tenant_id?: string | null;
    assigned_site_ids?: string[];
  }) =>
    request<{ id: string; username: string; role: string }>("/api/v1/admin/users", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  adminUserUpdateSites: (id: string, site_ids: string[]) =>
    request<{ ok: boolean; assigned_site_ids: string[] }>(`/api/v1/admin/users/${id}/sites`, {
      method: "PUT",
      body: JSON.stringify({ site_ids }),
    }),
  adminUserPassword: (id: string, password: string) =>
    request<{ ok: boolean }>(`/api/v1/admin/users/${id}/password`, {
      method: "PATCH",
      body: JSON.stringify({ password }),
    }),
  adminUserDelete: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/admin/users/${id}`, { method: "DELETE" }),
  adminInstanceGet: () => request<InstanceInfo>("/api/v1/admin/instance"),
  adminInstanceUpdate: (timezone: string, panel_domain: string) =>
    request<{ ok: boolean; ssl_issued?: boolean; panel_url?: string; message?: string }>(
      "/api/v1/admin/instance/settings",
      {
        method: "PATCH",
        body: JSON.stringify({ timezone, panel_domain }),
      },
    ),
  adminServiceRestart: (name: string, action: "start" | "stop" | "restart" = "restart") =>
    request<{ ok: boolean; message: string }>(
      `/api/v1/admin/instance/services/${encodeURIComponent(name)}/restart`,
      { method: "POST", body: JSON.stringify({ action }) },
    ),
  adminPhpVersions: () =>
    request<{
      items: Array<{
        version: string;
        installed: boolean;
        service_status: string;
        socket_path: string;
        eol: boolean;
      }>;
    }>("/api/v1/admin/php-versions"),
  adminInstallPhpVersion: (ver: string) =>
    request<{ ok: boolean; version: string; message: string }>(
      `/api/v1/admin/php-versions/${encodeURIComponent(ver)}/install`,
      { method: "POST" },
    ),
  backupTargetsList: () => request<{ items: BackupTargetItem[] }>("/api/v1/backups/targets"),
  backupTargetCreate: (body: {
    name: string;
    target_type: "local" | "s3" | "sftp";
    endpoint: string;
    retention_days: number;
    schedule_cron: string;
    credential?: string;
  }) =>
    request<{ id: string }>("/api/v1/backups/targets", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  backupTargetUpdate: (
    id: string,
    body: {
      name: string;
      target_type: "local" | "s3" | "sftp";
      endpoint: string;
      retention_days: number;
      schedule_cron: string;
      credential?: string;
    },
  ) =>
    request<{ ok: boolean }>(`/api/v1/backups/targets/${id}`, {
      method: "PUT",
      body: JSON.stringify(body),
    }),
  backupTargetDelete: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/backups/targets/${id}`, { method: "DELETE" }),
  backupRunsList: () => request<{ items: BackupRunItem[] }>("/api/v1/backups/runs"),
  backupRunTrigger: (target_id: string) =>
    request<{ id: string; status: string; sha256_manifest: string }>("/api/v1/backups/runs", {
      method: "POST",
      body: JSON.stringify({ target_id }),
    }),
  backupRunDelete: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/backups/runs/${id}`, { method: "DELETE" }),
  backupRunRestore: (id: string) =>
    request<{ ok: boolean; message: string }>(`/api/v1/backups/runs/${id}/restore`, {
      method: "POST",
    }),
  alertChannelsList: () => request<{ items: AlertChannelItem[] }>("/api/v1/alerts/channels"),
  alertChannelCreate: (body: {
    name: string;
    channel_type: "webhook" | "discord" | "slack" | "telegram";
    target_url: string;
  }) =>
    request<{ id: string }>("/api/v1/alerts/channels", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  alertChannelTest: (id: string) =>
    request<{ ok: boolean; message: string }>(`/api/v1/alerts/channels/${id}/test`, {
      method: "POST",
    }),
  alertChannelDelete: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/alerts/channels/${id}`, { method: "DELETE" }),
  apiTokensList: () => request<{ items: ApiTokenItem[] }>("/api/v1/tokens"),
  apiTokenCreate: (body: { name: string; scopes: string[]; expires_days: number }) =>
    request<{ id: string; token: string; token_prefix: string; expires_at: string }>("/api/v1/tokens", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  apiTokenRevoke: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/tokens/${id}`, { method: "DELETE" }),
  securityWafGet: () =>
    request<{ config: WafConfig; banned_ips: BannedIpItem[] }>("/api/v1/security/waf"),
  securityWafUpdate: (body: Omit<WafConfig, "updated_at" | "ssh_port">) =>
    request<{ ok: boolean; message: string }>("/api/v1/security/waf", {
      method: "PUT",
      body: JSON.stringify(body),
    }),
  securityUpdateSshPort: (port: number) =>
    request<{ ok: boolean; ssh_port: number; message: string }>("/api/v1/security/ssh-port", {
      method: "PUT",
      body: JSON.stringify({ port }),
    }),
  securityIpsBan: (ip_cidr: string, reason: string) =>
    request<{ id: string; ip_cidr: string; message: string }>("/api/v1/security/ips/ban", {
      method: "POST",
      body: JSON.stringify({ ip_cidr, reason }),
    }),
  securityIpsUnban: (id: string) =>
    request<{ ok: boolean; message: string }>(`/api/v1/security/ips/ban/${id}`, {
      method: "DELETE",
    }),
  securityVpnGet: () =>
    request<{ status: VpnStatus; peers: VpnPeerItem[] }>("/api/v1/security/vpn"),
  securityVpnToggle: (enable: boolean) =>
    request<{ ok: boolean; active: boolean; server_public_key: string; detail: string }>(
      "/api/v1/security/vpn/toggle",
      { method: "POST", body: JSON.stringify({ enable }) },
    ),
  securityVpnCreatePeer: (name: string, endpoint_host?: string) =>
    request<{
      id: string;
      name: string;
      allowed_ip: string;
      public_key: string;
      client_config: string;
    }>("/api/v1/security/vpn/peers", {
      method: "POST",
      body: JSON.stringify({ name, endpoint_host }),
    }),
  securityVpnDeletePeer: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/security/vpn/peers/${id}`, { method: "DELETE" }),
  cloudflareConfigGet: () => request<CloudflareConfigStatus>("/api/v1/cloudflare/config"),
  cloudflareConfigSave: (body: {
    zone_id?: string;
    zone_name?: string;
    account_id?: string;
    api_token?: string;
    sync_ips_to_edge: boolean;
    auto_dns_proxied: boolean;
  }) =>
    request<{ ok: boolean; configured: boolean; zone_id_masked: string; account_id_masked: string }>(
      "/api/v1/cloudflare/config",
      { method: "PUT", body: JSON.stringify(body) },
    ),
  cloudflareTest: () =>
    request<{ ok: boolean; zone_name: string; status: string; plan: string }>("/api/v1/cloudflare/test", {
      method: "POST",
    }),
  cloudflareSecurityLevel: (level: "under_attack" | "high" | "medium" | "low" | "essentially_off") =>
    request<{ ok: boolean; level: string; message: string }>("/api/v1/cloudflare/security-level", {
      method: "POST",
      body: JSON.stringify({ level }),
    }),
  cloudflarePurgeCache: () =>
    request<{ ok: boolean; message: string }>("/api/v1/cloudflare/purge-cache", { method: "POST" }),
  aiAuditConfigGet: () => request<AiAuditConfigStatus>("/api/v1/security/ai-audit/config"),
  aiAuditConfigSave: (body: {
    account_id?: string;
    ai_api_token?: string;
    clear_dedicated_token?: boolean;
    model: string;
  }) =>
    request<{
      ok: boolean;
      configured: boolean;
      account_id_masked: string;
      has_dedicated_ai_token: boolean;
      model: string;
    }>("/api/v1/security/ai-audit/config", {
      method: "PUT",
      body: JSON.stringify(body),
    }),
  aiAuditRunsList: () => request<{ items: AiAuditRunItem[] }>("/api/v1/security/ai-audit/runs"),
  aiAuditTrigger: () =>
    request<AiAuditRunItem>("/api/v1/security/ai-audit/runs", { method: "POST" }),
  aiAuditDelete: (id: string) =>
    request<{ ok: boolean }>(`/api/v1/security/ai-audit/runs/${id}`, { method: "DELETE" }),
  siteRuntimeStatus: (siteId: string) =>
    request<SiteRuntimeStatus>(`/api/v1/sites/${siteId}/runtime/status`),
  siteRuntimeAction: (siteId: string, action: "start" | "restart" | "stop" | "install_deps") =>
    request<SiteRuntimeActionResult>(`/api/v1/sites/${siteId}/runtime/action`, {
      method: "POST",
      body: JSON.stringify({ action }),
    }),
};

export interface SiteRuntimeStatus {
  site_id: string;
  domain: string;
  runtime_type: string;
  service_name: string;
  active_state: string;
  proxy_port: number;
  has_package_json: boolean;
  message: string;
}

export interface SiteRuntimeActionResult {
  ok: boolean;
  action: string;
  active_state: string;
  output: string;
  message: string;
}

export interface AiAuditModelOption {
  id: string;
  label: string;
}

export interface AiAuditConfigStatus {
  configured: boolean;
  account_id_masked: string;
  has_shared_cf_token: boolean;
  has_dedicated_ai_token: boolean;
  model: string;
  available_models: AiAuditModelOption[];
}

export interface AiAuditFinding {
  severity: "critical" | "high" | "medium" | "low" | "info" | string;
  category: string;
  title: string;
  evidence: string;
  recommendation: string;
  suggested_ban_ip?: string;
}

export interface AiAuditRunItem {
  id: string;
  score: number;
  model: string;
  summary: string;
  findings: AiAuditFinding[];
  signals_summary: Record<string, unknown>;
  duration_ms: number;
  status: string;
  created_at: string;
}
