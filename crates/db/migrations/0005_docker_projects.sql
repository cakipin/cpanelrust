-- CPanelRust 0005: Docker Compose projects & private registry credentials

CREATE TABLE registry_credentials (
    id           UUID PRIMARY KEY,
    tenant_id    UUID REFERENCES tenants(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    registry_url TEXT NOT NULL,
    username     TEXT NOT NULL,
    secret_id    UUID NOT NULL REFERENCES secrets(id),
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX registry_credentials_tenant_idx ON registry_credentials (tenant_id);

CREATE TABLE container_projects (
    id               UUID PRIMARY KEY,
    tenant_id        UUID NOT NULL REFERENCES tenants(id) ON DELETE RESTRICT,
    project_name     TEXT NOT NULL,
    compose_yaml     TEXT NOT NULL,
    internal_network TEXT NOT NULL,
    status           TEXT NOT NULL DEFAULT 'validated' CHECK (status IN ('validated','deployed','stopped','error')),
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, project_name)
);
CREATE INDEX container_projects_tenant_idx ON container_projects (tenant_id, created_at DESC);
