# PLAN: Real Cloudflare R2 & Local Backup Engine

- **Tanggal:** 2026-12-07
- **Jalur:** `FULL TRACK` *(RPC `ExecuteBackup` baru, engine arsip + dump DB + upload `rclone` S3 SigV4 ke Cloudflare R2, dekripsi AES-256-GCM di `panel-api`, form 2 kunci R2 di `BackupsPage.tsx`)*
- **Status:** `DONE`

---

## 1. Arsitektur & Kontrol Keamanan
1. **Zero Plaintext Secret on Disk / CLI:** `Access Key ID` & `Secret Access Key` dienkripsi AES-256-GCM di `secrets`, lalu dikirim ke `rclone` hanya lewat environment variables (`RCLONE_CONFIG_R2_*`) — 0 file config di disk, 0 kredensial di `ps aux`.
2. **Real Archive & Real Checksum:** `mysqldump --single-transaction` + `pg_dump` + `tar -czf` `/var/www/` menghasilkan file `.tar.gz` riil dengan SHA-256 & `size_bytes` asli.
3. **Auto Cleanup & Retention:** Setelah upload ke R2 sukses, file `.tar.gz` sementara di VPS langsung dihapus (hemat disk) dan retensi `rclone delete --min-age <days>d` dijalankan.

## 2. In-Scope Whitelist
- `docs/plans/PLAN_20261207_REAL_CLOUDFLARE_R2_BACKUP.md`
- `crates/proto/proto/agent.proto`
- `apps/agentd/src/{backup_mgr.rs,main.rs,service.rs}`
- `crates/db/src/repo.rs`
- `apps/panel-api/src/{agent_client.rs,admin.rs}`
- `frontend/src/pages/BackupsPage.tsx`

## 3. Matriks Tiket WBS
| ID | Spesialis | Deskripsi | Status |
| :--- | :--- | :--- | :---: |
| **R2-01** | `@expert-developer` | RPC `ExecuteBackup` + `apps/agentd/src/backup_mgr.rs` (dump MariaDB/PG + tar `/var/www` + SHA-256 + `rclone` R2 upload + retensi) | `DONE` |
| **R2-02** | `@expert-developer` | Dekripsi secret & eksekusi real backup di `panel-api/src/admin.rs` + `db::repo::get_backup_target_secret` | `DONE` |
| **R2-03** | `@ui-ux-engineer` | Input terpisah `Access Key ID` & `Secret Access Key` pada tipe `S3 / R2 / Wasabi` di `BackupsPage.tsx` | `DONE` |
| **R2-04** | `@qa-engineer` + `@infra-engineer` | Test, cross-compile, pasang `rclone` di VPS, deploy `agentd` + `panel-api` + UI, QA live real `.tar.gz` backup | `DONE` |
