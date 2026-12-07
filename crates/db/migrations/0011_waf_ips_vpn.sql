-- CPanelRust 0011: Native Nginx WAF, IPS Banned IPs, & WireGuard VPN Peers

CREATE TABLE IF NOT EXISTS waf_config (
    id               INTEGER PRIMARY KEY CHECK (id = 1),
    enabled          BOOLEAN NOT NULL DEFAULT TRUE,
    block_sqli       BOOLEAN NOT NULL DEFAULT TRUE,
    block_xss        BOOLEAN NOT NULL DEFAULT TRUE,
    block_lfi        BOOLEAN NOT NULL DEFAULT TRUE,
    block_scanners   BOOLEAN NOT NULL DEFAULT TRUE,
    rate_limit_login BOOLEAN NOT NULL DEFAULT TRUE,
    rate_limit_rpm   INTEGER NOT NULL DEFAULT 15 CHECK (rate_limit_rpm BETWEEN 5 AND 600),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO waf_config (id) VALUES (1) ON CONFLICT (id) DO NOTHING;

CREATE TABLE IF NOT EXISTS ips_banned_ips (
    id         UUID PRIMARY KEY,
    ip_cidr    TEXT NOT NULL UNIQUE,
    reason     TEXT NOT NULL DEFAULT '',
    source     TEXT NOT NULL DEFAULT 'manual' CHECK (source IN ('manual','ips_auto')),
    expires_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS vpn_peers (
    id         UUID PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE,
    public_key TEXT NOT NULL UNIQUE,
    allowed_ip TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
