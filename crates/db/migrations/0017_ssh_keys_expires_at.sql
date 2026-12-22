ALTER TABLE ssh_keys
  ADD COLUMN IF NOT EXISTS expires_at TIMESTAMPTZ;

CREATE INDEX IF NOT EXISTS idx_ssh_keys_expires_at
  ON ssh_keys(expires_at) WHERE expires_at IS NOT NULL;
