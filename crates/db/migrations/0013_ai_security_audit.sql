-- CPanelRust 0013: AI Security Audit powered by Cloudflare Workers AI

ALTER TABLE cloudflare_config
    ADD COLUMN IF NOT EXISTS ai_token_secret_id UUID REFERENCES secrets(id) ON DELETE SET NULL;

ALTER TABLE cloudflare_config
    ADD COLUMN IF NOT EXISTS ai_model TEXT NOT NULL DEFAULT '@cf/meta/llama-3.1-8b-instruct-fast';

CREATE TABLE IF NOT EXISTS ai_security_audits (
    id                   UUID PRIMARY KEY,
    score                INTEGER NOT NULL CHECK (score >= 0 AND score <= 100),
    model                TEXT NOT NULL,
    summary              TEXT NOT NULL,
    findings_json        JSONB NOT NULL DEFAULT '[]'::jsonb,
    signals_summary_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    duration_ms          INTEGER NOT NULL DEFAULT 0,
    status               TEXT NOT NULL CHECK (status IN ('succeeded', 'fallback', 'failed')),
    created_by           UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS ai_security_audits_created_idx
    ON ai_security_audits (created_at DESC);
