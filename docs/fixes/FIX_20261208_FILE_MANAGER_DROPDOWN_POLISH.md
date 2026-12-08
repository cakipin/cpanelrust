# FIX_20261208_FILE_MANAGER_DROPDOWN_POLISH

- **Tanggal:** 2026-12-08
- **Severity:** P2 (UI Dropdown aksi baris File Manager rata tengah / tidak sejajar dengan `Download` & tanpa ikon)
- **Plan:** `docs/plans/PLAN_20261208_FILE_MANAGER_DROPDOWN_POLISH.md`
- **Agen:** `@expert-developer` + `@ui-ux-engineer`
- **Status:** `DEPLOYED & VERIFIED ON VPS 139.190.105.108`

---

## 1. Gejala & Akar Masalah (Before)
- `<button>` pada dropdown `...` di [SiteFileManager.tsx](file:///Users/cakiphin/projects/CPanelRust/frontend/src/pages/SiteFileManager.tsx) tidak memiliki `flex items-center gap-2.5 text-left` sehingga seluruh tombol rata tengah sementara `<a>Download</a>` (`block`) menempel di kiri.
- Belum ada ikon per item, belum ada divider sebelum `Delete`, dan 3 baris terakhir membuka ke bawah sehingga rawan terpotong container tabel.

## 2. Perubahan (Surgical Diff)
- [frontend/src/pages/SiteFileManager.tsx](file:///Users/cakiphin/projects/CPanelRust/frontend/src/pages/SiteFileManager.tsx) (**788 baris**, `< 1000`):
  - Seluruh item dropdown (`Edit File`, `Download`, `Rename`, `Copy`, `Move`, `Permissions (Chmod)`, `Compress (.tar.gz)`, `Extract Archive`, `Delete`) diseragamkan dengan `flex items-center gap-2.5 text-left`, ikon `lucide-react` 14px, hover `var(--bg-canvas)`, divider halus, serta auto-flip ke atas (`bottom-full mb-1`) pada 3 baris terakhir.
  - Dropdown `Add New` disamakan padding, radius, dan semantic tokens-nya (0 hardcoded hex).

## 3. Verifikasi (After)
- `cd frontend && npm run build` (`tsc --noEmit && vite build`): `✓ built in 99ms`, 0 error.
- Deploy ke `/var/lib/cpanelrust/frontend/` di `139.190.105.108` + `https://cpanelrust.webmu.dev/healthz` = `{"status":"ok"}`.
- **Security Self-Check (Guardrail 11):** `SAFE (7/7)` — hanya perubahan class & struktur JSX presentasional, 0 perubahan logika auth/API.
