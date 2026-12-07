-- CPanelRust 0010: Role site_manager & per-domain user_site_assignments (CloudPanel-style RBAC)

ALTER TABLE user_roles DROP CONSTRAINT IF EXISTS user_roles_role_check;
ALTER TABLE user_roles
    ADD CONSTRAINT user_roles_role_check
    CHECK (role IN ('system_admin','reseller','tenant_admin','site_manager','tenant_member'));

CREATE TABLE IF NOT EXISTS user_site_assignments (
    user_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    site_id    UUID NOT NULL REFERENCES sites(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, site_id)
);

CREATE INDEX IF NOT EXISTS idx_user_site_assignments_site_id
    ON user_site_assignments (site_id);
