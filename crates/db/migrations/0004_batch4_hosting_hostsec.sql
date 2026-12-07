-- CPanelRust 0004: PHP settings pada sites, database_resources, cron_jobs, firewall_rules, ssh_keys

ALTER TABLE sites ADD COLUMN IF NOT EXISTS php_settings JSONB NOT NULL DEFAULT '{}'::jsonb;

CREATE TABLE database_resources (
    id         UUID PRIMARY KEY,
    tenant_id  UUID NOT NULL REFERENCES tenants(id) ON DELETE RESTRICT,
    site_id    UUID REFERENCES sites(id) ON DELETE SET NULL,
    engine     TEXT NOT NULL CHECK (engine IN ('postgresql','mariadb')),
    db_name    TEXT NOT NULL UNIQUE,
    db_user    TEXT NOT NULL,
    secret_id  UUID NOT NULL REFERENCES secrets(id),
    status     TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','disabled')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX database_resources_tenant_idx ON database_resources (tenant_id, created_at DESC);

CREATE TABLE cron_jobs (
    id         UUID PRIMARY KEY,
    tenant_id  UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    site_id    UUID NOT NULL REFERENCES sites(id) ON DELETE CASCADE,
    schedule   TEXT NOT NULL,
    command    TEXT NOT NULL,
    enabled    BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX cron_jobs_site_idx ON cron_jobs (site_id, created_at DESC);

CREATE TABLE firewall_rules (
    id           UUID PRIMARY KEY,
    direction    TEXT NOT NULL DEFAULT 'in' CHECK (direction IN ('in')),
    action       TEXT NOT NULL CHECK (action IN ('allow','deny')),
    protocol     TEXT NOT NULL CHECK (protocol IN ('tcp','udp')),
    port         INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    source_cidr  TEXT NOT NULL DEFAULT '0.0.0.0/0',
    comment      TEXT NOT NULL DEFAULT '',
    is_protected BOOLEAN NOT NULL DEFAULT FALSE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Seed 4 port kritis terproteksi Anti-Lockout (`FW-T01`)
INSERT INTO firewall_rules (id, action, protocol, port, source_cidr, comment, is_protected) VALUES
    ('00000000-0000-0000-0000-000000000022', 'allow', 'tcp', 22,   '0.0.0.0/0', 'SSH (Protected)', TRUE),
    ('00000000-0000-0000-0000-000000000080', 'allow', 'tcp', 80,   '0.0.0.0/0', 'HTTP (Protected)', TRUE),
    ('00000000-0000-0000-0000-000000000443', 'allow', 'tcp', 443,  '0.0.0.0/0', 'HTTPS (Protected)', TRUE),
    ('00000000-0000-0000-0000-000000008080', 'allow', 'tcp', 8080, '0.0.0.0/0', 'Panel API (Protected)', TRUE);

CREATE TABLE ssh_keys (
    id          UUID PRIMARY KEY,
    label       TEXT NOT NULL,
    public_key  TEXT NOT NULL,
    fingerprint TEXT NOT NULL UNIQUE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
