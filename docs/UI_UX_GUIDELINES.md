# UI/UX Guidelines — RustPanel

Status: Draft v0.1 (spesifikasi, belum ada implementasi). Gaya: **Modern Soft SaaS**, sederhana dan padat informasi.
Semua desain, komponen, ikon, dan teks dibuat sendiri. Dilarang menyalin kode, template, aset, atau nama produk panel lain.

## 1. Prinsip
- Satu tujuan per layar, aksi utama selalu terlihat.
- Aksi destruktif memakai modal konfirmasi di dalam sistem. Dilarang `alert()`, `confirm()`, `prompt()`.
- Umpan balik lewat toast mengambang.
- Aksi yang berjalan lama menampilkan status job (queued/running/failed) dari Job Engine.

## 2. Design Tokens
Semua komponen merujuk token, dilarang hex hardcoded di komponen. Token didefinisikan di `frontend/src/index.css`.

| Token | Terang | Gelap |
|---|---|---|
| `--bg-canvas` | `#f8fafc` | `#090d16` |
| `--bg-surface` | `#ffffff` | `#111827` |
| `--bg-surface-elevated` | `#ffffff` | `#1f2937` |
| `--border-subtle` | `#e2e8f0` | `#1e293b` |
| `--border-strong` | `#cbd5e1` | `#334155` |
| `--text-primary` | `#0f172a` | `#f8fafc` |
| `--text-secondary` | `#475569` | `#94a3b8` |
| `--text-muted` | `#64748b` | `#7c8ba1` |
| `--accent-primary` | `#b7410e` | `#f97316` |
| `--accent-hover` | `#9a3412` | `#fb923c` |

Catatan kontras: `--text-muted` gelap `#7c8ba1` lulus WCAG AA (5.61:1 di canvas, 5.12:1 di surface).

## 3. Layout & Grid
- Spasi kelipatan 4/8 px (4, 8, 12, 16, 24, 32, 48, 64). Target sentuh minimal 48x48.
- Viewport uji: 360x800 dan 1440x900, terang dan gelap.
- Teks dinamis dalam baris flex wajib `truncate`. Daftar panjang dibatasi dan dipaginasi (cursor).
- Tombol aksi bawah di mobile memakai `env(safe-area-inset-bottom)` + padding 24. Form menangani keyboard inset.
- Halaman data mendukung pull-to-refresh.

## 4. Sidebar (Dual-State Rail)
- Terbuka 240–260 px: logo, label, badge, strip profil di bawah.
- Tertutup 64–72 px: icon-only, rata tengah, tooltip saat hover/fokus.
- Transisi: `width 0.25s cubic-bezier(0.4, 0, 0.2, 1)`. Status buka/tutup disimpan di preferensi pengguna.
- Mobile: sidebar menjadi drawer.

## 5. Peta Layar

| Layar | Epic | Isi utama |
|---|---|---|
| Login + 2FA | 102 | Form, TOTP, error terkunci |
| Dashboard | 105 | Kartu CPU/RAM/disk, status layanan, job terbaru |
| Sites (daftar) | 201 | Tabel/kartu: domain, tipe, SSL, status, aksi cepat |
| Add Site (wizard 2 langkah) | 201/202 | Langkah 1 tipe & domain, langkah 2 PHP/Node & ringkasan |
| Site detail (tab) | 202–204 | Overview, SSL, Database, File, Cron, Log, Backup, Git Deploy |
| Databases | 204 | Daftar DB/user, buat, reset password |
| Docker / Compose | 301–302 | Container, status, log, validasi policy |
| Firewall & SSH | 205 | Aturan, tombol Safe Reset, status anti-lockout |
| Backups | 401 | Jadwal, riwayat, status verifikasi, restore |
| Alerts | 402 | Channel, uji kirim, riwayat |
| Users & Tokens | 102/402 | Pengguna, peran, PAT ber-scope |
| Audit Log | 105 | Daftar read-only dengan filter |
| Settings & Update | 403 | Versi, self-update, tema |

## 6. Komponen Inti (dibuat sendiri)
`AppShell`, `SidebarRail`, `PageHeader`, `DataTable` (cursor + empty/error), `StatusBadge`, `JobStatus`, `ConfirmModal`, `Toast`, `FormField`, `Tabs`, `CodeBlock` (log), `EmptyState`, `Skeleton`.

## 7. Empat State Wajib
Setiap layar data: (1) Loading skeleton, (2) Empty dengan ajakan aksi, (3) Error dengan tombol Retry, (4) Success.

## 8. Aksesibilitas
- Kontras WCAG AA: 4.5:1 body, 3:1 judul.
- `focus-visible:ring-2` pada elemen interaktif, tombol memakai `active:scale-[0.98]`.
- Semua ikon-saja punya `aria-label`. Navigasi lengkap via keyboard.

## 9. Shared Component Guard
Sebelum mengubah komponen shared: grep semua pemakai, tambahkan prop opsional dengan default kompatibel, uji teks 3x panjang dan daftar kosong.
