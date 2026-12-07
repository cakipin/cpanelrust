-- Setup role aplikasi non-DDL (hak minimum) untuk runtime panel-api.
-- Jalankan sebagai superuser/owner setelah migrasi selesai.
-- Catatan: Ganti password di produksi dengan kredensial acak dari secrets store.

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'rustpanel_app') THEN
        CREATE ROLE rustpanel_app WITH NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT LOGIN PASSWORD 'qa_app_pass';
    END IF;
END
$$;

REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO rustpanel_app;

-- Tabel operasional: CRUD tanpa hak DDL/TRUNCATE
GRANT SELECT, INSERT, UPDATE, DELETE ON TABLE
    tenants,
    users,
    user_roles,
    secrets,
    mfa_factors,
    sessions,
    hosts,
    jobs,
    job_attempts,
    resource_locks,
    dns_providers,
    sites,
    database_resources,
    cron_jobs,
    firewall_rules,
    ssh_keys,
    registry_credentials,
    container_projects
TO rustpanel_app;
GRANT USAGE, SELECT ON SEQUENCE job_attempts_id_seq TO rustpanel_app;

-- Audit log: murni append-only (hanya SELECT & INSERT)
REVOKE ALL ON TABLE audit_events FROM rustpanel_app;
GRANT SELECT, INSERT ON TABLE audit_events TO rustpanel_app;
GRANT USAGE, SELECT ON SEQUENCE audit_events_id_seq TO rustpanel_app;
