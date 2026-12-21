CREATE TABLE IF NOT EXISTS baas_projects (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    database_id UUID NOT NULL UNIQUE REFERENCES database_resources(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'suspended')),
    allowed_origins TEXT[] NOT NULL DEFAULT ARRAY['*']::TEXT[],
    max_rows_per_request INTEGER NOT NULL DEFAULT 100 CHECK (max_rows_per_request BETWEEN 1 AND 1000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_baas_projects_tenant_id ON baas_projects(tenant_id);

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
