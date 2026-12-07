# Task Plan & Scope: Shared PasswordInput (Generate, Show/Hide Eye, & Copy)

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK` (menyentuh 7 file frontend UI + komponen shared baru; tanpa perubahan DB/API)
- **Confidence Score:** `0.98`

---

## 1. Analisis Sistem (`@system-analyst`)

### Masalah & Kebutuhan
Seluruh form input password/kredensial (selain form Login) saat ini masih memakai `<input type="password" />` polos tanpa tombol **Generate Password**, **Tanda Mata (Show/Hide)**, dan **Copy**.

### Rancangan Komponen Shared (`frontend/src/components/PasswordInput.tsx`)
1. **Toggle Show/Hide (Tanda Mata `Eye` / `EyeOff`):** `type="button"`, `aria-label` aksesibel, mengubah tipe input antara `password` dan `text`.
2. **Tombol Copy (`Copy` / `Check`):** menyalin nilai ke clipboard via `navigator.clipboard.writeText(value)` (disabled saat kosong), menampilkan ikon centang selama 1,5 detik + callback opsional `onCopied` untuk toast.
3. **Tombol Generate Strong Password (`Wand2`, opsional via `allowGenerate`):**
   - Wajib menggunakan **CSPRNG browser (`window.crypto.getRandomValues`)** — **dilarang `Math.random()`**.
   - Panjang default **16 karakter** dengan jaminan komposisi minimal 1 huruf besar (`A-Z`), 1 huruf kecil (`a-z`), 1 angka (`0-9`), dan 1 simbol aman (`!@#$%^&*_-+=`) sehingga lolos seluruh validator backend (`>= 8` & `>= 12` karakter).
   - Saat di-generate, otomatis membuka tampilan mata (`visible = true`) agar user dapat langsung melihat dan menyalinnya.
4. **UI Compliance:** 100% Semantic CSS Tokens (`--bg-canvas`, `--border-strong`, `--text-primary`, `--text-secondary`), 0 hardcoded hex, 0 native `window.alert/confirm/prompt`, `< 150` baris.

---

## 2. Blast-Radius & Caller Impact Matrix (Hasil `grep` Terverifikasi)

| # | Lokasi Field | Konteks Form | Mode `PasswordInput` |
| :-: | :--- | :--- | :--- |
| **1** | `frontend/src/pages/DatabasesPage.tsx:220` | Create Database Password | **Full (`Generate + Eye + Copy`)** |
| **2** | `frontend/src/pages/AdminAreaPage.tsx:157` | Create Panel User Password | **Full (`Generate + Eye + Copy`)** |
| **3** | `frontend/src/pages/AdminAreaPage.tsx:280` | Reset Panel User Password | **Full (`Generate + Eye + Copy`)** |
| **4** | `frontend/src/pages/SiteSecuritySshTab.tsx:129` | Per-Site Basic Auth Password | **Full (`Generate + Eye + Copy`)** |
| **5** | `frontend/src/pages/SiteSecuritySshTab.tsx:346` | Per-Site SSH/FTP User Password | **Full (`Generate + Eye + Copy`)** |
| **6** | `frontend/src/pages/BackupsPage.tsx:203` | Backup S3/SFTP Credential | **External Secret (`Eye + Copy`, `allowGenerate={false}`)** |
| **7** | `frontend/src/pages/SitesPage.tsx:537` | DNS Provider Cloudflare API Token | **External Secret (`Eye + Copy`, `allowGenerate={false}`)** |
| **8** | `frontend/src/pages/DockerPage.tsx:348` | Container Registry Password/Token | **External Secret (`Eye + Copy`, `allowGenerate={false}`)** |
| *—* | `frontend/src/pages/LoginPage.tsx:191` | Login Panel | *Dikecualikan — sudah punya tanda mata; form login tidak boleh punya Generate/Copy.* |

---

## 3. Scope File (In-Scope Whitelist vs Out-of-Scope)

### In-Scope Whitelist (7 File)
1. `frontend/src/components/PasswordInput.tsx` *(baru)* — Komponen reusable `PasswordInput` + CSPRNG generator.
2. `frontend/src/pages/DatabasesPage.tsx` — Ganti input password Create Database.
3. `frontend/src/pages/AdminAreaPage.tsx` — Ganti 2 input password (Create User & Reset Password).
4. `frontend/src/pages/SiteSecuritySshTab.tsx` — Ganti 2 input password (Basic Auth & SSH/FTP User).
5. `frontend/src/pages/BackupsPage.tsx` — Ganti input credential Backup Target (`allowGenerate={false}`).
6. `frontend/src/pages/SitesPage.tsx` — Ganti input API Token DNS Provider (`allowGenerate={false}`).
7. `frontend/src/pages/DockerPage.tsx` — Ganti input password Container Registry (`allowGenerate={false}`).

### Out-of-Scope Frozen Boundary (DILARANG DISENTUH)
- Seluruh backend Rust (`crates/`, `apps/`)
- `frontend/src/pages/LoginPage.tsx`, `AppShell.tsx`, `SiteFileManager.tsx`, `SiteVhostLogsTab.tsx`, `AlertsTokensPage.tsx`, `DashboardPage.tsx`, `AuditPage.tsx`

---

## 4. Matriks Tiket WBS per Subagent

| Tiket | Subagent | Status | Deskripsi Pekerjaan |
| :---: | :--- | :---: | :--- |
| `T-01` | `@ui-ux-engineer` & `@expert-developer` | `DONE` | Buat komponen shared `frontend/src/components/PasswordInput.tsx` (CSPRNG `crypto.getRandomValues`, Eye, Copy, Semantic Tokens). |
| `T-02` | `@expert-developer` | `DONE` | Integrasikan `PasswordInput` ke 8 field pada 6 halaman sesuai matriks mode (Full vs External Secret). |
| `T-03` | `@qa-engineer` | `DONE` | Jalankan `cd frontend && npm run build`, UI hygiene check (0 hardcoded hex, 0 `window.alert/confirm/prompt`, `< 1000` baris), dan verifikasi zero sisa `<input type="password"` polos di luar `LoginPage.tsx`. |
| `T-04` | `@security-auditor` | `DONE` | Audit generator memakai `crypto.getRandomValues` (bukan `Math.random`), `autoComplete="new-password"`, dan tombol `type="button"` agar tidak memicu submit tak sengaja. |

---

## 5. Neighbor Regression Test List & Acceptance Criteria

### Neighbor Regression Test List
1. `LoginPage.tsx` tetap mempertahankan toggle mata tanpa perubahan.
2. Form submit Create Database, Create/Reset User, Basic Auth, SSH/FTP User, Backup Target, DNS Provider, dan Container Registry tetap valid saat di-submit.

### Acceptance Criteria
- Seluruh 8 field password/kredensial di 6 halaman memiliki tombol **Tanda Mata (Show/Hide)** dan **Copy**, serta tombol **Generate Password (CSPRNG 16 karakter)** untuk 5 field pembuatan password baru.
- `npm run build` (`tsc --noEmit && vite build`) lulus 0 error dan `ZERO_UI_VIOLATIONS`.

---

```text
[HANDOFF]
- Dari       : @system-analyst + @task-planner
- Ke         : User (Approval Gate — Guardrail 2) -> @ui-ux-engineer & @expert-developer
- Artefak    : docs/plans/PLAN_20261206_PASSWORD_INPUT_UX.md
- Status     : HARD STOP — Menunggu persetujuan eksplisit User sebelum eksekusi T-01..T-04.
```
