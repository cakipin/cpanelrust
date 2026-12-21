# Proses Bisnis & Arsitektur: Mini-BaaS CPanelRust

- **Versi:** 1.0
- **Tanggal:** 2026-12-21

---

## 1. Aktor & Hak Akses
| Aktor | Peran | Batasan |
| :--- | :--- | :--- |
| **Host Admin / Tenant Owner** | Mengaktifkan Mini-BaaS, mengelola tabel, SQL, dan API Key | Hanya bisa mengakses database milik tenant-nya |
| **Client App (Public/Auth)** | Mengakses Auto-REST API (`/baas/v1/...`) | Dibatasi oleh `anon_key` / JWT & aturan RLS PostgreSQL |

---

## 2. Proses Bisnis Utama (Use Cases)

### UC-01: Aktivasi Mini-BaaS pada Database
1. User memilih database PostgreSQL yang sudah ada di menu **Databases**.
2. User mengklik **"Enable Mini-BaaS"**.
3. Sistem membuat record `baas_projects` dan men-generate `anon_key` serta `service_role_key` (hanya ditampilkan penuh 1x saat dibuat).
4. Status project berubah menjadi `active`.

### UC-02: Eksplorasi Tabel & SQL Runner
1. User membuka tab **Table Browser** pada project Mini-BaaS.
2. `panel-api` mengambil metadata `information_schema.tables` & `columns` dari database target.
3. User dapat melihat data tabel (dengan limit & cursor/offset) atau menjalankan query di **SQL Runner**.

### UC-03: Konsumsi Auto-REST API oleh Client App
1. Client App mengirim request `GET /baas/v1/{project_id}/posts` dengan header `apikey` / `Authorization: Bearer <jwt>`.
2. `panel-api` memvalidasi API Key/JWT, memilih role PostgreSQL yang sesuai (`anon` atau `authenticated`), lalu mengeksekusi query terparameterisasi ke database target.
3. Hasil dikembalikan dalam format JSON.

---

## 3. State Machine: `baas_projects`

```mermaid
stateDiagram-v2
    [*] --> inactive
    inactive --> active: Enable Mini-BaaS & Generate Keys
    active --> suspended: Suspend / Revoke Access
    suspended --> active: Re-activate
    active --> [*]: Disable / Delete DB
    suspended --> [*]: Delete DB
```

---

## 4. Arsitektur Aliran Data

```mermaid
flowchart LR
    Client["Client App / Browser"] -->|HTTPS + apikey/JWT| API["panel-api (Axum)<br/>/baas/v1/*"]
    Admin["CPanelRust UI"] -->|Session Cookie| API
    API -->|Parameterized Query + SET ROLE| PG[("PostgreSQL<br/>(Database Tenant)")]
```

---

## 5. Business Invariants (Aturan Mutlak)
1. **Isolasi Database:** Satu `project_id` hanya boleh terhubung ke satu database milik tenant yang sama.
2. **Keamanan Key:** `service_role_key` tidak boleh diekspos ke frontend publik; hanya `anon_key` yang aman untuk client.
3. **Bounded Query:** Setiap endpoint `GET` Auto-REST wajib memiliki batas `limit` maksimum (misal `100` baris per request) untuk mencegah *memory spike* pada VPS kecil.
