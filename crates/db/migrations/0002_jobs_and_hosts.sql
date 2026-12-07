-- CPanelRust 0002: hosts, persisted jobs, job attempts, resource locks

CREATE TABLE hosts (
    id              UUID PRIMARY KEY,
    display_name    TEXT NOT NULL UNIQUE,
    status          TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','offline','maintenance')),
    agent_version   TEXT,
    last_seen_at    TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE jobs (
    id              UUID PRIMARY KEY,
    tenant_id       UUID REFERENCES tenants(id),
    actor_id        UUID REFERENCES users(id),
    host_id         UUID REFERENCES hosts(id),
    operation_type  TEXT NOT NULL,
    resource_type   TEXT NOT NULL,
    resource_id     TEXT NOT NULL,
    idempotency_key TEXT NOT NULL UNIQUE,
    lock_key        TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','running','retry_wait','succeeded','failed','needs_reconciliation')),
    attempt_count   INTEGER NOT NULL DEFAULT 0,
    max_attempts    INTEGER NOT NULL DEFAULT 3,
    payload         JSONB NOT NULL DEFAULT '{}'::jsonb,
    last_error      TEXT,
    correlation_id  TEXT NOT NULL,
    deadline_at     TIMESTAMPTZ NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX jobs_status_created_idx ON jobs (status, created_at);
CREATE INDEX jobs_tenant_idx ON jobs (tenant_id, created_at DESC);

CREATE TABLE job_attempts (
    id          BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    job_id      UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    attempt_no  INTEGER NOT NULL,
    status      TEXT NOT NULL CHECK (status IN ('running','succeeded','retry_wait','failed','needs_reconciliation')),
    error_msg   TEXT,
    started_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at TIMESTAMPTZ
);
CREATE INDEX job_attempts_job_idx ON job_attempts (job_id, attempt_no);

CREATE TABLE resource_locks (
    lock_key    TEXT PRIMARY KEY,
    job_id      UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    acquired_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at  TIMESTAMPTZ NOT NULL
);
