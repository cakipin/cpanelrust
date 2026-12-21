# PRD: Mini-BaaS (Backend-as-a-Service) untuk CPanelRust

- **Versi:** 1.1 (Revisi)
- **Tanggal:** 2026-12-21
- **Status:** Siap Implementasi (Menunggu Approval Action Plan)

---

## 1. Latar Belakang & Tujuan
Pengguna `CPanelRust` saat ini sudah dapat membuat database PostgreSQL, namun belum memiliki antarmuka visual untuk mengelola tabel/data serta belum bisa mengekspos database menjadi REST API siap pakai seperti Supabase.
**Mini-BaaS** bertujuan menghadirkan fitur BaaS ringan (*lightweight*) yang berjalan native/minimalis di VPS kecil (1–2 GB RAM) tanpa membebani server seperti stack penuh Supabase.

---

## 2. Target Pengguna (Personas)
1. **Host Admin / Developer:** Membuat project BaaS di atas database PostgreSQL yang ada, mengelola skema tabel, menjalankan query SQL, dan mengatur API Key.
2. **Client Application (Frontend/Mobile):** Mengonsumsi data melalui Auto-REST API dengan otentikasi JWT / API Key.

---

## 3. Ruang Lingkup Fitur (Scope)

### MVP (Phase 1)
1. **Project & API Key Manager:**
   - Mengaktifkan mode Mini-BaaS pada database PostgreSQL tertentu.
   - Generate & revoke `anon_key` dan `service_role_key` (JWT).
2. **Table Browser & SQL Runner UI:**
   - Melihat daftar tabel, kolom, tipe data, dan isi baris (pagination).
   - Menjalankan query SQL ad-hoc (dibatasi hak akses user database tersebut).
3. **Auto-REST API Gateway (`/baas/v1/{db_id}/{table}`):**
   - Mendukung `GET` (list/filter/limit), `POST` (insert), `PATCH` (update), dan `DELETE`.
   - Terproteksi oleh API Key / JWT + PostgreSQL Row-Level Security (RLS) bila diaktifkan.

### Out-of-Scope (Phase 1)
- Realtime WebSocket subscriptions.
- Edge Functions / Serverless Deno runtime.
- Full GoTrue OAuth provider suite (cukup JWT auth dasar).

---

## 4. Non-Functional Requirements
- **Efisiensi Resource:** Overhead RAM tambahan < 50 MB (menggunakan Axum di `panel-api` tanpa container tambahan).
- **Keamanan & Guardrails:**
  - Semua query terparameterisasi (anti-SQL injection) dan batas `limit` maksimal 100 baris per request `GET`.
  - API Key (`anon_key` & `service_role_key`) disimpan dalam bentuk hash SHA-256 di database.
  - **CORS & Rate Limit:** Konfigurasi `allowed_origins` per-project serta rate limiting per-IP/key untuk mencegah abuse.
  - **Isolasi:** Ketat per-tenant dan per-database (`database_id` FK).
- **UI/UX:** Mengikuti semantic design tokens (`--bg-surface`, `--text-primary`, Dark/Light mode) di `CPanelRust`.
