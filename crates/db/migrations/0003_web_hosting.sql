-- CPanelRust 0003: dns_providers & sites (Web Hosting + SSL)

CREATE TABLE dns_providers (
    id                    UUID PRIMARY KEY,
    tenant_id             UUID REFERENCES tenants(id) ON DELETE CASCADE,
    provider_type         TEXT NOT NULL CHECK (provider_type IN ('cloudflare')),
    name                  TEXT NOT NULL,
    credential_secret_id  UUID NOT NULL REFERENCES secrets(id),
    status                TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','disabled')),
    created_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX dns_providers_tenant_idx ON dns_providers (tenant_id);

CREATE TABLE sites (
    id              UUID PRIMARY KEY,
    tenant_id       UUID NOT NULL REFERENCES tenants(id) ON DELETE RESTRICT,
    domain          TEXT NOT NULL UNIQUE,
    doc_root        TEXT NOT NULL,
    runtime_type    TEXT NOT NULL CHECK (runtime_type IN ('static','php','proxy')),
    php_version     TEXT,
    proxy_port      INTEGER,
    ssl_mode        TEXT NOT NULL DEFAULT 'none' CHECK (ssl_mode IN ('none','http01','dns01_wildcard')),
    dns_provider_id UUID REFERENCES dns_providers(id) ON DELETE SET NULL,
    ssl_expires_at  TIMESTAMPTZ,
    status          TEXT NOT NULL DEFAULT 'provisioning' CHECK (status IN ('provisioning','active','error','deleting')),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX sites_tenant_idx ON sites (tenant_id, created_at DESC);
