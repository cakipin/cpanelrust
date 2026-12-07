-- CPanelRust 0012: Cloudflare Integration (Encrypted Token via secrets, WAF Edge Sync, Auto DNS)

CREATE TABLE IF NOT EXISTS cloudflare_config (
    id               INTEGER PRIMARY KEY CHECK (id = 1),
    zone_id          TEXT NOT NULL DEFAULT '',
    zone_name        TEXT NOT NULL DEFAULT '',
    account_id       TEXT NOT NULL DEFAULT '',
    token_secret_id  UUID REFERENCES secrets(id) ON DELETE SET NULL,
    sync_ips_to_edge BOOLEAN NOT NULL DEFAULT TRUE,
    auto_dns_proxied BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO cloudflare_config (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
