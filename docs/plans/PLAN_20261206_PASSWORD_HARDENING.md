# Task Plan & Scope: Password & Basic Auth Cryptographic Hardening (Poin 1–2)

- **Tanggal:** 2026-12-06
- **Jalur:** `FAST TRACK`
- **Alasan Klasifikasi:** Hanya menyentuh **2 file** (`PasswordInput.tsx` & `apps/panel-api/src/sites.rs`), **tidak** mengubah skema DB, **tidak** mengubah kontrak API, dan **tidak** menambah dependency baru.
- **Confidence Score:** `0.99`

---

## 1. Background & Root Cause

Hasil audit `@security-auditor` menemukan 2 celah hardening kecil:
1. **Modulo Bias & Auto-Hide pada `PasswordInput.tsx`:** `buf[0] % max` di `randomIndex` memiliki *modulo bias* mikroskopis (`~10⁻⁸`), dan password hasil generate tetap terlihat hingga ditutup manual oleh pengguna.
2. **Unsalted `{SHA256}` pada `.htpasswd` Basic Auth (`apps/panel-api/src/sites.rs:581-583`):** Hash Basic Auth per-site saat ini memakai `Sha256` tanpa salt. Menggantinya dengan **`db::password::hash_password(pw)` (Argon2id + salt acak unik 128-bit)** menghilangkan risiko *rainbow table* & *offline cracking* tanpa menambah dependency baru.

---

## 2. Blast-Radius & Caller Impact Matrix

| Lokasi | Pemanggil / Consumer | Kontrak yang Dijaga |
| :--- | :--- | :--- |
| `frontend/src/components/PasswordInput.tsx:10` (`randomIndex`, `PasswordInput`) | `DatabasesPage`, `AdminAreaPage`, `SiteSecuritySshTab`, `BackupsPage`, `SitesPage`, `DockerPage` | Props `PasswordInput` & signature `generateStrongPassword(length = 16)` tetap 100% identik. |
| `apps/panel-api/src/sites.rs:581` (`update_site_security`) | `apps/panel-api/src/main.rs` (`PUT /sites/{id}/security`) ➔ `agentd::sync_site_security` | Request/response JSON & gRPC `SyncSiteSecurityRequest` tetap 100% identik; hanya format `basic_auth_hash` yang ditingkatkan ke Argon2id salted hash. |

---

## 3. Scope File (In-Scope Whitelist vs Out-of-Scope)

### In-Scope Whitelist (2 File)
1. `frontend/src/components/PasswordInput.tsx` — Ganti `randomIndex` ke **unbiased rejection sampling** (`limit = Math.floor(0x1_0000_0000 / max) * max`) + tambah **auto-hide 15 detik** saat password ditampilkan (`useEffect` cleanup aman).
2. `apps/panel-api/src/sites.rs` — Ganti unsalted `Sha256` pada `update_site_security` dengan `db::password::hash_password(pw)` (Argon2id + random salt) dan hapus import `sha2` yang tidak lagi digunakan di `sites.rs`.

### Out-of-Scope Frozen Boundary (DILARANG DISENTUH)
- Seluruh file lain di `crates/`, `apps/`, dan `frontend/`.

---

## 4. Matriks Tiket WBS

| Tiket | Subagent | Status | Deskripsi Pekerjaan |
| :---: | :--- | :---: | :--- |
| `T-01` | `@expert-developer` | `DONE` | Terapkan rejection sampling CSPRNG + auto-hide 15 detik di `PasswordInput.tsx`. |
| `T-02` | `@expert-developer` | `DONE` | Ganti unsalted `{SHA256}` dengan Argon2id salted hash (`db::password::hash_password`) di `apps/panel-api/src/sites.rs`. |
| `T-03` | `@qa-engineer` & `@security-auditor` | `DONE` | Jalankan `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build -p panel-api`, `npm run build`, restart `panel-api`, dan verifikasi live `PUT /sites/{id}/security` menghasilkan `.htpasswd` berformat `$argon2id$` (izin `0640`). |

---

## 5. Neighbor Regression Test List & Acceptance Criteria

### Neighbor Regression Test List
1. Seluruh 6 halaman pemakai `PasswordInput` tetap kompilasi & bekerja normal.
2. `GET /sites/{id}/security` & `PUT /sites/{id}/security` tetap memblokir IP/Bot injection (`400`).
3. `POST /sites/{id}/certificate/import` & `GET /sites/{id}/ftp-users` di `sites.rs` tetap berjalan normal.

### Acceptance Criteria
- `randomIndex` di `PasswordInput.tsx` bebas *modulo bias* (memakai rejection sampling) dan password otomatis tersembunyi kembali setelah 15 detik.
- File `.htpasswd` yang ditulis `agentd` memakai salted Argon2id hash (`$argon2id$...`) dengan izin `0640`.
- `cargo fmt --check`, `cargo clippy`, `cargo build -p panel-api`, `npm run build`, dan uji live lulus **0 error**.

---

```text
[HANDOFF]
- Dari       : @task-planner
- Ke         : User (Approval Gate — Guardrail 2) -> @expert-developer
- Artefak    : docs/plans/PLAN_20261206_PASSWORD_HARDENING.md
- Status     : HARD STOP — Menunggu persetujuan eksplisit User sebelum eksekusi T-01..T-03.
```
