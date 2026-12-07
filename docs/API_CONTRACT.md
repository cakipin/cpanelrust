# API Contract — CPanelRust (Batch 1)

Base path: `/api/v1` (plus `/healthz` dan `/readyz`).
Auth: Cookie `rp_session` (`HttpOnly; SameSite=Strict`; `Secure` default `true`).
Mutasi (`POST`/`PUT`/`DELETE`): wajib header `Origin` sesuai `PANEL_ALLOWED_ORIGINS` dan header `x-csrf-token`.

| Method & Path | Auth | Request JSON | Response `200` | Error Codes |
|---|---|---|---|---|
| `GET /healthz` | Publik | — | `{"status":"ok"}` | — |
| `GET /readyz` | Publik | — | `{"status":"ready"}` | `500` |
| `POST /api/v1/auth/login` | Publik + Origin | `{"username","password"}` (`deny_unknown_fields`) | `{"csrf","user":{"id","username","role"},"mfa":"none\|enroll\|required"}` + `Set-Cookie` | `401`, `403`, `429` |
| `POST /api/v1/auth/logout` | Session + CSRF | — | `{"ok":true}` + clear cookie | `401`, `403` |
| `GET /api/v1/me` | Session | — | `{"csrf","user","mfa"}` | `401` |
| `POST /api/v1/auth/totp/enroll` | Session + CSRF | — | `{"otpauth_url","secret_base32"}` | `400`, `401`, `403` |
| `POST /api/v1/auth/totp/verify` | Session + CSRF | `{"code":"000000"}` (`deny_unknown_fields`) | `{"mfa":"verified"}` | `400`, `401`, `403` |
| `GET /api/v1/system/stats` | `SystemAdmin` + 2FA | — | `{hostname,os,uptime_secs,cpu_percent,cpu_count,mem_used,mem_total,load,disks,agent_connected,agent_version}` (via UDS `agentd`) | `401`, `403`, `500` |
| `GET /api/v1/audit?before=&limit=` | `SystemAdmin` + 2FA | — | `{"items":[...],"next_before":i64\|null}` | `401`, `403` |
| `GET /api/v1/jobs?limit=` | `SystemAdmin` + 2FA | — | `{"items":[...]}` | `401`, `403` |
| `GET /api/v1/jobs/{id}` | `SystemAdmin` + 2FA | — | `{id,operation_type,resource_type,resource_id,status,attempt_count,max_attempts,last_error,correlation_id,created_at,updated_at}` | `400`, `401`, `403` |
| `GET /api/v1/tenants` / `POST /api/v1/tenants` | `SystemAdmin` + 2FA | `{"name"}` | `{id,name,status,linux_uid}` | `400`, `401`, `403` |
| `GET /api/v1/sites` / `POST /api/v1/sites` | Tenant / Admin | `{tenant_id?,domain,runtime_type("php"\|"wordpress"\|"nodejs"\|"rust"\|"python"\|"static"\|"proxy"),php_version?,proxy_port?}` + `Idempotency-Key` | `{id,job_id,status,written_files}` | `400`, `401`, `403` |
| `DELETE /api/v1/sites/{id}` | Tenant / Admin | — | `{"ok":true}` | `400`, `401`, `403` |
| `POST /api/v1/sites/{id}/certificate/issue` & `POST .../certificate/import` | Tenant / Admin | `{ssl_mode,dns_provider_id?}` / `{cert_pem,key_pem,chain_pem?}` | `{ssl_mode,ssl_expires_at}` | `400`, `401`, `403` |
| `GET / PUT /api/v1/sites/{id}/security` | Tenant / Admin | `{basic_auth_enabled,basic_auth_user,basic_auth_password?,blocked_ips,blocked_bots}` | `{basic_auth_enabled,...}` / `{"ok":true}` | `400`, `401`, `403` |
| `GET / POST / DELETE /api/v1/sites/{id}/ftp-users` | Tenant / Admin | `{username,home_subpath?,password}` | `{"items":[...]}` / `{id,username}` | `400`, `401`, `403` |
| `GET / POST / DELETE /api/v1/dns-providers` | Tenant / Admin | `{tenant_id?,name,api_token}` | `{id,name,provider_type}` | `400`, `401`, `403` |
| `GET /api/v1/sites/{id}` & `PATCH /api/v1/sites/{id}/settings` | Tenant / Admin | `{doc_root,php_version?,php_settings?}` | `{id,...,php_settings}` / `{"ok":true}` | `400`, `401`, `403` |
| `GET / PUT /api/v1/sites/{id}/vhost` | Tenant / Admin | `{vhost}` (`PUT`) | `{"vhost":"..."}` / `{"ok":true}` | `400`, `401`, `403` |
| `GET /api/v1/sites/{id}/logs?log_type=&lines=` | Tenant / Admin | `log_type` (`nginx_access\|nginx_error\|php_fpm_error`), `lines` (`1..500`) | `{log_type,log_path,content,lines}` | `400`, `401`, `403` |
| `GET / DELETE /api/v1/sites/{id}/files` & `GET / POST .../files/content` | Tenant / Admin | `path` / `{path,content}` | `{"items":[{name,is_dir,size,owner,permissions,modified_at}]}` / `{"content":"..."}` | `400`, `401`, `403` |
| `POST /api/v1/sites/{id}/files/{mkdir,rename,copy,chmod,compress,extract}` & `GET .../files/download` | Tenant / Admin | `{path}` / `{from_path,to_path}` / `{path,mode}` / `{source_path,archive_path}` / `{archive_path,dest_path}` | `{"ok":true}` / binary attachment | `400`, `401`, `403` |
| `GET / POST / DELETE /api/v1/sites/{id}/crons` | Tenant / Admin | `{schedule,command}` | `{"items":[...]}` / `{id}` | `400`, `401`, `403` |
| `GET / POST / DELETE /api/v1/databases` & `GET .../export`, `POST .../import` | Tenant / Admin | `{tenant_id?,site_id?,engine,db_name,db_user,password}` / `{sql}` | `{"items":[...]}` / `.sql` / `{"ok":true}` | `400`, `401`, `403` |
| `GET / POST / DELETE /api/v1/firewall-rules` & `POST .../reset-safe` | `SystemAdmin` + 2FA | `{action,protocol,port,source_cidr,comment?}` | `{"items":[...]}` / `{"ok":true}` | `400`, `401`, `403` |
| `GET / POST / DELETE /api/v1/ssh-keys` | `SystemAdmin` + 2FA | `{label,public_key}` | `{"items":[...]}` / `{id,fingerprint}` | `400`, `401`, `403` |
| `GET / POST / DELETE /api/v1/container-projects` & `POST .../validate` | Tenant / Admin | `{tenant_id?,project_name,compose_yaml}` | `{"items":[...]}` / `{id,status,containers}` | `400`, `401`, `403` |
| `GET /api/v1/containers` & `POST /api/v1/containers/{id}/action` | Tenant / Admin | `{action: "start\|stop\|restart\|remove"}` | `{"items":[...]}` / `{"ok":true}` | `400`, `401`, `403` |
| `GET / POST / DELETE /api/v1/registries` | Tenant / Admin | `{tenant_id?,name,registry_url,username,password}` | `{"items":[...]}` / `{id}` | `400`, `401`, `403` |
| `GET / POST / DELETE /api/v1/admin/users` & `PATCH .../password` | `SystemAdmin` + 2FA | `{username,password,role,tenant_id?}` / `{password}` | `{"items":[...]}` / `{id,username,role}` | `400`, `401`, `403` |
| `GET /api/v1/admin/instance`, `PATCH .../settings`, `POST .../services/{name}/restart` | `SystemAdmin` + 2FA | `{timezone,panel_domain?}` | `{timezone,panel_domain,services}` / `{"ok":true}` | `400`, `401`, `403` |
| `GET / POST / DELETE /api/v1/backups/targets` & `GET / POST /api/v1/backups/runs` | `SystemAdmin` + 2FA | `{name,target_type,endpoint,retention_days,schedule_cron,credential?}` / `{target_id}` | `{"items":[...]}` / `{id,sha256_manifest}` | `400`, `401`, `403` |
| `GET / POST / DELETE /api/v1/alerts/channels` & `POST .../test` | `SystemAdmin` + 2FA | `{name,channel_type,target_url}` (SSRF Guard `SEC-T10`) | `{"items":[...]}` / `{id}` / `{"ok":true}` | `400`, `401`, `403` |
| `GET / POST / DELETE /api/v1/tokens` | `SystemAdmin` + 2FA | `{name,scopes,expires_days}` | `{"items":[...]}` / `{id,token,token_prefix,expires_at}` | `400`, `401`, `403` |

## Agent gRPC Contract (`crates/proto/proto/agent.proto`)
- Transport: Unix Domain Socket (`0660`, verifikasi `peer_cred` UID).
- RPC allowlist: `GetAgentInfo`, `GetHostMetrics`, `Ping`, `ProvisionSite`, `DeleteSite`, `IssueCertificate`, `ImportCustomCertificate`, `SyncSiteSecurity`, `GetSiteVhost`, `UpdateSiteVhost`, `GetSiteLogs`, `FileList`, `FileRead`, `FileWrite`, `FileDelete`, `FileMkdir`, `FileRename`, `FileCopy`, `FileChmod`, `FileCompress`, `FileExtract`, `SyncCron`, `SyncFirewallRules`, `SyncSshKeys`, `ValidateCompose`, `DeployCompose`, `ListContainers`, `ContainerAction`, `ListServices`, `RestartService`. Dilarang ada RPC shell/exec atau `ProxyDockerRequest`.


---

## 1-Click App Installer & Runtime Bootstrapper (`2026-12-06`)

### `POST /api/v1/sites/{id}/install-app`
Memasang WordPress Core resmi (`https://wordpress.org/latest.tar.gz`, tervalidasi anti zip-slip & symlink `SEC-T04`, cached di `agentd`) + Auto-Create MariaDB Database (`secrets` AES-256-GCM) + `wp-config.php` (`0640`, 8 CSPRNG salts), atau memasang starter proyek lengkap untuk `nodejs`, `rust`, `python`, `php`, dan `static`.

**Request Body:**
```json
{
  "preset": "wordpress",
  "overwrite": true,
  "auto_create_db": true,
  "run_post_install": false
}
```
- `preset` (opsional, default mengikuti `site.runtime_type`): `"wordpress" | "nodejs" | "rust" | "python" | "php" | "static"`.
- `overwrite` (default `false`): menimpa file starter lama jika `true`.
- `auto_create_db` (default `true`): khusus `wordpress`, otomatis membuat entri `database_resources` + secret terenkripsi bila site belum punya DB.
- `run_post_install` (default `false`): opsional menjalankan `npm install --no-audit --no-fund` (`nodejs`) atau `python3 -m venv .venv` (`python`) saat non-dry-run.

**Response `200 OK`:**
```json
{
  "ok": true,
  "preset": "wordpress",
  "files_created": ["WordPress Core (3000+ entries)", "wp-config.php"],
  "message": "WordPress Core berhasil dipasang ke teswp.local ...",
  "db_created": true,
  "db_name": "wp_teswp_local_a1b2c3",
  "db_user": "u_teswp_local_a1b2c3"
}
```

### gRPC Internal: `AgentService.InstallSiteApp`
- Request: `InstallSiteAppRequest { envelope, tenant_name, domain, preset, overwrite, run_post_install, db_name, db_user, db_password, db_host }`
- Response: `InstallSiteAppResponse { code, preset, files_created, message }`
- Dilindungi `SecurityGateway` (`SEC-T02`) dan `site_root` canonical path guard (`SEC-T04`).

---

## Public Readiness Hardening (`2026-12-06`)

### gRPC Internal baru
- `AgentService.ProvisionDatabase { envelope, engine("mariadb"|"postgresql"), db_name, db_user, db_password }` → `CREATE DATABASE/USER` + `GRANT` nyata (idempotent). SQL dikirim via stdin (tanpa shell), identifier `^[a-z0-9_]{3,32}$`, password 12–128 char tanpa newline; password tidak masuk argv/log.
- `AgentService.DropDatabase { envelope, engine, db_name, db_user }` → `DROP DATABASE/USER IF EXISTS`.
- `POST /api/v1/databases`: provision nyata dulu setelah insert; bila gagal baris + secret di-rollback (`500`). `DELETE /api/v1/databases/{id}`: drop nyata sebelum hapus baris.
- `POST /api/v1/sites/{id}/install-app` (WordPress): DB eksisting dibaca (password didekripsi server-side) dan di-provision ulang idempotent sebelum `wp-config.php` ditulis.

### Rate Limit & Header
- Per-IP fixed window 60 dtk: `POST /api/v1/auth/login` 10 req, API lain 300 req → `429 {"error":"rate_limited"}` + `Retry-After`. `X-Real-IP` hanya dipercaya bila peer loopback (Nginx lokal).
- Header respons: `Content-Security-Policy: default-src 'none'; frame-ancestors 'none'`, `Referrer-Policy: no-referrer`, `Permissions-Policy`, serta `Strict-Transport-Security` bila `PANEL_COOKIE_SECURE=true`.
