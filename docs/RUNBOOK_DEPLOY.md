# Runbook Deploy & Operasi CPanelRust (Staging → Production)

> **Guardrail 1:** deploy Production hanya setelah QA Staging disetujui tertulis oleh User.

## 1. Prasyarat Server
Ubuntu 22.04/24.04 atau Debian 12, root, port 80/443 bebas, domain panel menunjuk ke server.

## 2. Build Artefak (mesin build Linux)
```bash
cargo build --release --bin agentd --bin panel-api --bin panel-cli
(cd frontend && npm ci && npm test && npm run build)
mkdir -p dist-pkg/bin && cp target/release/{agentd,panel-api,panel-cli} dist-pkg/bin/
cp -r frontend/dist dist-pkg/frontend-dist && cp -r deploy dist-pkg/deploy
sha256sum dist-pkg/bin/* > dist-pkg/SHA256SUMS
```

## 3. Instalasi
```bash
cd dist-pkg && sudo CPR_SRC=$PWD deploy/install.sh     # idempotent
sudo cp deploy/nginx/panel.conf /etc/nginx/sites-available/panel.conf   # ganti domain
sudo ln -sf /etc/nginx/sites-available/panel.conf /etc/nginx/sites-enabled/ && sudo nginx -t
sudo certbot certonly --nginx -d panel.example.com && sudo systemctl reload nginx
sudo -u rustpanel env $(grep -E '^(DATABASE_URL|PANEL_MASTER_KEY_FILE)=' /etc/cpanelrust/panel.env | xargs) \
  panel-cli create-admin <username>
```
Verifikasi: `curl -fsS https://panel.example.com/readyz`, login, aktifkan TOTP.

## 4. Backup
- Panel state: `pg_dump rustpanel | gzip > /var/backups/rustpanel-$(date +%F).sql.gz` (cron harian).
- **Master key** `/var/lib/cpanelrust/master.key`: backup offline terpisah (tanpa kunci, secret tidak bisa didekripsi).
- Restore: hentikan `cpanelrust-api`, `gunzip -c file | psql rustpanel`, pulihkan master key, start.

## 5. Upgrade & Rollback
1. Backup (langkah 4). 2. Simpan binary lama: `cp /usr/local/bin/panel-api{,.prev}` (juga `agentd`).
3. Ganti binary, `panel-cli migrate`, `systemctl restart cpanelrust-agentd cpanelrust-api`, cek `/readyz`.
4. **Rollback:** kembalikan `*.prev`, restore dump bila skema berubah (rollback skema tidak otomatis), restart.

## 6. Hardening Wajib
- `PANEL_COOKIE_SECURE=true`, panel hanya bind `127.0.0.1` (publik via Nginx TLS).
- Rate limit aktif: login 10/mnt/IP, API 300/mnt/IP (HTTP 429). Nginx wajib mengirim `X-Real-IP`.
- `agentd.env` mode `0600`; `AGENT_ALLOWED_UID` = uid `rustpanel`.
- Firewall: buka hanya 22/80/443; jangan expose 8080/5432/3306.

## 7. Troubleshooting
`systemctl status cpanelrust-api cpanelrust-agentd`, `journalctl -u cpanelrust-api -n 100`, socket: `ls -l /run/cpanelrust/agentd.sock` (harus `0660 root:rustpanel`). Lihat RB-01..RB-10 di `08_DEPLOYMENT_OPERATIONS.md`.
