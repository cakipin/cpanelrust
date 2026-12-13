# PLAN_20261213_DASHBOARD_SECURITY_INDICATOR

- **Tanggal:** 2026-12-13
- **Jalur:** `FULL TRACK` (Design System semantic tokens + komponen Dashboard baru + sinkronisasi warna tab AI Security Audit)
- **Confidence Score:** `0.98`
- **Agen Penyusun:** `@task-planner` + `@ui-ux-engineer`
- **Status:** `DONE (DEPLOYED & VERIFIED ON VPS 139.190.105.108)`

---

## 1. Tujuan & Desain Indikator 3-Level (Hijau / Kuning / Merah)
- **🟢 HIJAU (`Aman`):** `agentd` tersambung, UFW aktif, WAF aktif, `0` file mencurigakan/*world-writable*, `0` temuan `critical`, dan skor AI Audit terakhir `>= 80`.
- **🟡 KUNING (`Waspada`):** Belum pernah menjalankan AI Audit, atau skor AI Audit `55–79`, atau ada site tanpa SSL, atau `panel_failed_auth_24h >= 10`, atau Cloudflare Edge belum dikonfigurasi.
- **🔴 MERAH (`Bahaya`):** `agentd` terputus, atau UFW mati, atau WAF mati, atau ada file webshell/*world-writable*, atau ada temuan `critical`, atau skor AI Audit `< 55`.
- **Zero Resource Overhead:** Mengambil data dari endpoint DB eksisting (`securityWafGet`, `aiAuditRunsList`, `cloudflareConfigGet`) hanya pada initial mount dan saat tombol **Refresh** ditekan (tidak memicu polling 10 detik dan tidak membakar kuota Neurons Cloudflare).

---

## 2. Blast-Radius & Caller Impact Matrix

| Simbol / File | Callers | Dampak |
|---|---|---|
| `frontend/src/index.css` | Seluruh aplikasi frontend | Additive tokens (`--status-safe*`, `--status-warn*`, `--status-danger*`); token lama tidak berubah. |
| `DashboardPage` | `frontend/src/App.tsx#L111` | Prop opsional `onOpenSecurity?: () => void` (100% backward-compatible). |
| `AiSecurityAuditTab` | `frontend/src/pages/FirewallSshPage.tsx` | Props tidak berubah; hanya menyelaraskan warna skor & badge severity ke token semantic baru. |

---

## 3. Scope File (Whitelist vs Frozen Boundary)

### ✅ In-Scope Whitelist (6 File — Seluruh File `< 1.000` Baris)
1. `frontend/src/index.css`
2. `frontend/src/components/SecurityOverviewCard.tsx` *(BARU)*
3. `frontend/src/pages/DashboardPage.tsx`
4. `frontend/src/App.tsx`
5. `frontend/src/pages/AiSecurityAuditTab.tsx`
6. `docs/plans/PLAN_20261213_DASHBOARD_SECURITY_INDICATOR.md`

### ❄️ Out-of-Scope (Frozen Boundary)
- Seluruh backend Rust (`apps/*`, `crates/*`), skema DB, `frontend/src/api.ts`, `frontend/src/components/UiPrimitives.tsx`, dan situs tenant live (`teswp.webmu.dev`, `tesnode.webmu.dev`).

---

## 4. Matriks Tiket WBS

| ID | Spesialis | Deskripsi | Status |
|---|---|---|---|
| **WBS-1** | `@expert-developer` | Tambah Semantic Traffic-Light Tokens WCAG AA (`--status-safe*`, `--status-warn*`, `--status-danger*`) di `frontend/src/index.css`. | `DONE` |
| **WBS-2** | `@expert-developer` | Buat komponen modular `frontend/src/components/SecurityOverviewCard.tsx` (indikator Hijau/Kuning/Merah + 5 metrik keamanan + 4 UI States). | `DONE` |
| **WBS-3** | `@expert-developer` | Integrasikan `SecurityOverviewCard` ke `DashboardPage.tsx` dan hubungkan `onOpenSecurity` di `App.tsx`. | `DONE` |
| **WBS-4** | `@expert-developer` | Selaraskan warna skor & severity badge di `AiSecurityAuditTab.tsx` memakai token semantic Hijau/Kuning/Merah. | `DONE` |
| **WBS-5** | `@qa-engineer` + `@security-auditor` | Audit 0 hardcoded hex/alert, line count `< 1000`, `npm run build` (`tsc --noEmit && vite build`), `npm audit` (`0 CVE`). | `DONE` |
| **WBS-6** | `@infra-engineer` | Deploy `frontend/dist` ke VPS `139.190.105.108`, verifikasi live bundle & neighbor sites, commit & push `main`. | `DONE` |
