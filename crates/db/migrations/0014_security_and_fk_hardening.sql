-- Allow deleting users/tenants cleanly without violating historical jobs FK constraints.
ALTER TABLE jobs DROP CONSTRAINT IF EXISTS jobs_actor_id_fkey;
ALTER TABLE jobs
  ADD CONSTRAINT jobs_actor_id_fkey
  FOREIGN KEY (actor_id) REFERENCES users(id) ON DELETE SET NULL;

ALTER TABLE jobs DROP CONSTRAINT IF EXISTS jobs_tenant_id_fkey;
ALTER TABLE jobs
  ADD CONSTRAINT jobs_tenant_id_fkey
  FOREIGN KEY (tenant_id) REFERENCES tenants(id) ON DELETE SET NULL;
