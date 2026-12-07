-- CPanelRust 0007: Instance Settings, Backup Targets, & Backup Runs

CREATE TABLE IF NOT EXISTS instance_settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO instance_settings (key, value) VALUES
    ('timezone', 'Asia/Jakarta'),
    ('panel_domain', '')
ON CONFLICT (key) DO NOTHING;

CREATE TABLE IF NOT EXISTS backup_targets (
    id             UUID PRIMARY KEY,
    name           TEXT NOT NULL UNIQUE,
    target_type    TEXT NOT NULL CHECK (target_type IN ('local', 's3', 'sftp')),
    endpoint       TEXT NOT NULL,
    retention_days INTEGER NOT NULL DEFAULT 7 CHECK (retention_days BETWEEN 1 AND 365),
    schedule_cron  TEXT NOT NULL DEFAULT '0 2 * * *',
    secret_id      UUID REFERENCES secrets(id),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS backup_runs (
    id              UUID PRIMARY KEY,
    target_id       UUID NOT NULL REFERENCES backup_targets(id) ON DELETE CASCADE,
    status          TEXT NOT NULL CHECK (status IN ('running', 'succeeded', 'failed')),
    size_bytes      BIGINT NOT NULL DEFAULT 0,
    sha256_manifest TEXT NOT NULL DEFAULT '',
    notes           TEXT NOT NULL DEFAULT '',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS backup_runs_created_idx ON backup_runs (created_at DESC);
