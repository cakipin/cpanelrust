# PLAN_20261208_FILE_MANAGER_DROPDOWN_POLISH

- **Tanggal:** 2026-12-08
- **Track:** `FAST TRACK` (UI/UX Polish, 1 file in-scope)
- **Agen:** `@task-planner` → `@expert-developer` + `@ui-ux-engineer`
- **Status:** `DONE (DEPLOYED TO VPS 139.190.105.108)`

---

## 1. Masalah Visual (Dari Screenshot)
Pada menu dropdown aksi (`...`) di [frontend/src/pages/SiteFileManager.tsx](file:///Users/cakiphin/projects/CPanelRust/frontend/src/pages/SiteFileManager.tsx#L605-L706):
1. Semua `<button>` kehilangan `flex items-center gap-2.5 text-left` sehingga teks berada di tengah (`Edit File`, `Rename`, `Copy`, `Move`, `Permissions (Chmod)`, `Compress (.tar.gz)`, `Delete`), sedangkan `<a>Download</a>` rata kiri sendiri — terlihat berantakan & tidak sejajar.
2. Item menu belum memakai ikon `lucide-react` dan belum memakai pembatas (`border-subtle`) sebelum aksi `Delete`.
3. Dropdown pada 3 baris terbawah berisiko terpotong container tabel (`overflow-hidden`/`overflow-x-auto`) karena selalu membuka ke bawah.

## 2. Scope File (In-Scope)
- [frontend/src/pages/SiteFileManager.tsx](file:///Users/cakiphin/projects/CPanelRust/frontend/src/pages/SiteFileManager.tsx):
  - Rapikan dropdown `...` tiap baris menjadi rata kiri (`flex items-center gap-2.5 text-left`), dilengkapi ikon `lucide-react` (`Edit3`, `Download`, `Pencil`, `Copy`, `FolderInput`, `Shield`, `Archive`, `PackageOpen`, `Trash2`), hover surface token (`hover:bg-[var(--bg-canvas)]`), divider halus sebelum `Delete`, dan auto-flip ke atas pada 3 baris terakhir.
  - Samakan style hover/rounded pada dropdown `Add New`.
  - Seluruh warna tetap menggunakan CSS design tokens (0 hardcoded hex).

## 3. Verifikasi
- `cd frontend && npm run build` (`tsc --noEmit && vite build`) ➔ 0 error.
- Deploy `frontend/dist` ke `/var/lib/cpanelrust/frontend/` di VPS `139.190.105.108` & cek live.
