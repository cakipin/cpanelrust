# Skema Database: Mini-BaaS (`0016_mini_baas.sql`)

- **Tanggal:** 2026-12-21
- **Engine:** PostgreSQL (`sqlx` migrations di `crates/db/migrations/0016_mini_baas.sql`)

---

## 1. Tabel `baas_projects`
Menyimpan konfigurasi Mini-BaaS yang terikat 1-ke-1 dengan database PostgreSQL milik tenant.

```sql
CREATE TABLE IF NOT EXISTS baas_projects (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    database_id UUID NOT NULL UNIQUE REFERENCES databases(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'suspended')),
    allowed_origins TEXT[] NOT NULL DEFAULT ARRAY['*']::TEXT[],
    max_rows_per_request INTEGER NOT NULL DEFAULT 100 CHECK (max_rows_per_request BETWEEN 1 AND 1000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_baas_projects_tenant_id ON baas_projects(tenant_id);
```

---

## 2. Tabel `baas_api_keys`
Menyimpan API Key (`anon` dan `service_role`) dalam bentuk **SHA-256 hash** (bukan plaintext).

```sql
CREATE TABLE IF NOT EXISTS baas_api_keys (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    project_id UUID NOT NULL REFERENCES baas_projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('anon', 'service_role')),
    key_prefix TEXT NOT NULL,
    key_hash TEXT NOT NULL UNIQUE,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_baas_api_keys_project_id ON baas_api_keys(project_id);
CREATE INDEX IF NOT EXISTS idx_baas_api_keys_hash_active ON baas_api_keys(key_hash) WHERE revoked_at IS NULL;
```

---

## 3. Catatan Keamanan & Performa
- **Zero Plaintext Secret:** `key_hash` menggunakan SHA-256; `key_prefix` (8 karakter awal) hanya untuk identifikasi di UI.
- **Cascading Delete:** Jika `database` atau `tenant` dihapus, `baas_projects` dan `baas_api_keys` otomatis ikut terhapus (*zero orphan*).
- **Partial Index:** `idx_baas_api_keys_hash_active` mempercepat verifikasi API Key pada setiap request `/baas/v1/*`.
