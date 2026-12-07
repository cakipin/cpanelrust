-- CPanelRust 0006: Custom SSL mode, Per-Site Security settings, & Per-Site SSH/FTP Users

ALTER TABLE sites DROP CONSTRAINT IF EXISTS sites_ssl_mode_check;
ALTER TABLE sites
    ADD CONSTRAINT sites_ssl_mode_check
    CHECK (ssl_mode IN ('none', 'http01', 'dns01_wildcard', 'custom'));

ALTER TABLE sites
    ADD COLUMN IF NOT EXISTS security_settings JSONB NOT NULL DEFAULT '{}'::jsonb;

CREATE TABLE IF NOT EXISTS site_ftp_users (
    id           UUID PRIMARY KEY,
    tenant_id    UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    site_id      UUID NOT NULL REFERENCES sites(id) ON DELETE CASCADE,
    username     TEXT NOT NULL UNIQUE,
    home_subpath TEXT NOT NULL DEFAULT '',
    secret_id    UUID NOT NULL REFERENCES secrets(id),
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS site_ftp_users_site_idx ON site_ftp_users (site_id, created_at DESC);
