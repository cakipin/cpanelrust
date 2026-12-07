-- Ephemeral SFTP/SSH Access: batas waktu aktif (TTL) & status kedaluwarsa otomatis
ALTER TABLE site_ftp_users
    ADD COLUMN IF NOT EXISTS expires_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS status TEXT NOT NULL DEFAULT 'active';

CREATE INDEX IF NOT EXISTS idx_site_ftp_users_expires
    ON site_ftp_users (status, expires_at)
    WHERE expires_at IS NOT NULL;
