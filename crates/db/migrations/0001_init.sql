-- RustPanel 0001: identitas, sesi, MFA, secrets, audit (PostgreSQL)

CREATE TABLE tenants (
    id          UUID PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE,
    status      TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','suspended','deleted')),
    linux_uid   INTEGER UNIQUE CHECK (linux_uid IS NULL OR linux_uid >= 10000),
    linux_gid   INTEGER CHECK (linux_gid IS NULL OR linux_gid >= 10000),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE users (
    id             UUID PRIMARY KEY,
    username       TEXT NOT NULL CHECK (username = lower(username)),
    email          TEXT,
    password_hash  TEXT NOT NULL,
    status         TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','locked','disabled')),
    failed_logins  INTEGER NOT NULL DEFAULT 0,
    locked_until   TIMESTAMPTZ,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX users_username_uq ON users (username);

CREATE TABLE user_roles (
    user_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role       TEXT NOT NULL CHECK (role IN ('system_admin','reseller','tenant_admin','tenant_member')),
    tenant_id  UUID REFERENCES tenants(id),
    PRIMARY KEY (user_id),
    -- peran tenant wajib punya tenant; system_admin tidak boleh terikat tenant
    CHECK ((role = 'system_admin' AND tenant_id IS NULL) OR (role <> 'system_admin' AND tenant_id IS NOT NULL))
);
CREATE INDEX user_roles_tenant_idx ON user_roles (tenant_id);

CREATE TABLE secrets (
    id          UUID PRIMARY KEY,
    tenant_id   UUID REFERENCES tenants(id),
    purpose     TEXT NOT NULL,
    ciphertext  BYTEA NOT NULL,
    nonce       BYTEA NOT NULL CHECK (octet_length(nonce) = 12),
    key_version INTEGER NOT NULL DEFAULT 1,
    rotated_at  TIMESTAMPTZ,
    revoked_at  TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX secrets_tenant_idx ON secrets (tenant_id);

CREATE TABLE mfa_factors (
    id          UUID PRIMARY KEY,
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    type        TEXT NOT NULL DEFAULT 'totp' CHECK (type IN ('totp')),
    secret_id   UUID NOT NULL REFERENCES secrets(id),
    enabled_at  TIMESTAMPTZ,
    last_used_step BIGINT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX mfa_factors_user_uq ON mfa_factors (user_id, type);

CREATE TABLE sessions (
    id              UUID PRIMARY KEY,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash      BYTEA NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    csrf_hash       BYTEA NOT NULL CHECK (octet_length(csrf_hash) = 32),
    mfa_verified    BOOLEAN NOT NULL DEFAULT FALSE,
    expires_at      TIMESTAMPTZ NOT NULL,
    revoked_at      TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX sessions_user_idx ON sessions (user_id);

CREATE TABLE audit_events (
    id              BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    occurred_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    actor_id        UUID,
    tenant_id       UUID,
    action          TEXT NOT NULL,
    target_type     TEXT,
    target_id       TEXT,
    outcome         TEXT NOT NULL CHECK (outcome IN ('success','failure','denied')),
    correlation_id  TEXT,
    metadata        JSONB NOT NULL DEFAULT '{}'::jsonb
);
CREATE INDEX audit_events_time_idx ON audit_events (occurred_at DESC);
CREATE INDEX audit_events_actor_idx ON audit_events (actor_id, occurred_at DESC);

-- Append-only: tolak UPDATE/DELETE/TRUNCATE
CREATE FUNCTION audit_events_immutable() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'audit_events bersifat append-only';
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER audit_events_no_update_delete
    BEFORE UPDATE OR DELETE ON audit_events
    FOR EACH ROW EXECUTE FUNCTION audit_events_immutable();
CREATE TRIGGER audit_events_no_truncate
    BEFORE TRUNCATE ON audit_events
    FOR EACH STATEMENT EXECUTE FUNCTION audit_events_immutable();
