#!/usr/bin/env bash
# Installer idempotent CPanelRust (Ubuntu 22.04/24.04, Debian 12). Jalankan sebagai root.
# Prasyarat: binary di ./bin (agentd panel-api panel-cli) & ./frontend-dist (hasil npm run build).
set -euo pipefail

[ "$(id -u)" -eq 0 ] || { echo "Harus root"; exit 1; }
. /etc/os-release
case "${ID}" in ubuntu|debian) ;; *) echo "OS tidak didukung: ${ID}"; exit 1;; esac
HERE="$(cd "$(dirname "$0")" && pwd)"
SRC="${CPR_SRC:-$HERE/..}"
for f in agentd panel-api panel-cli; do [ -x "$SRC/bin/$f" ] || { echo "Binary $f tidak ada di $SRC/bin"; exit 1; }; done
[ -d "$SRC/frontend-dist" ] || { echo "frontend-dist tidak ada"; exit 1; }
DRY=${CPR_ASSUME_YES:-no}
if [ "$DRY" != "yes" ]; then read -r -p "Lanjut pasang CPanelRust? [y/N] " a; [ "$a" = "y" ] || exit 1; fi

export DEBIAN_FRONTEND=noninteractive
apt-get update -y
apt-get install -y nginx postgresql mariadb-server php-fpm php-mysql php-curl php-gd php-mbstring php-xml php-zip nodejs npm python3-venv certbot python3-certbot-nginx rclone redis-server docker.io wireguard-tools ufw curl tar openssl
install -d -m 0755 /var/www/acme
echo 'include /var/lib/cpanelrust/agent/nginx/sites-enabled/*.conf;' > /etc/nginx/conf.d/cpanelrust-sites.conf

id rustpanel >/dev/null 2>&1 || useradd --system --home /var/lib/cpanelrust --shell /usr/sbin/nologin rustpanel
install -d -o rustpanel -g rustpanel -m 0751 /var/lib/cpanelrust
install -d -o root -g rustpanel -m 0750 /etc/cpanelrust
install -d -m 0755 /var/lib/cpanelrust/frontend /var/lib/cpanelrust/agent

install -m 0755 "$SRC/bin/agentd" "$SRC/bin/panel-api" "$SRC/bin/panel-cli" /usr/local/bin/
rm -rf /var/lib/cpanelrust/frontend/*
cp -r "$SRC/frontend-dist/." /var/lib/cpanelrust/frontend/

# Database panel (password acak, tidak dicetak)
if [ ! -f /etc/cpanelrust/panel.env ]; then
  DBPASS="$(openssl rand -hex 24)"
  UID_RP="$(id -u rustpanel)"
  runuser -u postgres -- psql -v ON_ERROR_STOP=1 <<SQL
DO \$\$ BEGIN IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname='rustpanel_app') THEN CREATE ROLE rustpanel_app LOGIN PASSWORD '${DBPASS}'; END IF; END \$\$;
SELECT 'CREATE DATABASE rustpanel OWNER rustpanel_app' WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname='rustpanel')\gexec
SQL
  umask 027
  sed -e "s#postgres://rustpanel_app:GANTI_PASSWORD@#postgres://rustpanel_app:${DBPASS}@#" \
      -e '/^# ---/,$d' "$HERE/env.example" > /etc/cpanelrust/panel.env
  chown root:rustpanel /etc/cpanelrust/panel.env; chmod 0640 /etc/cpanelrust/panel.env
  umask 077
  cat > /etc/cpanelrust/agentd.env <<AEOF
AGENT_SOCKET_PATH=/run/cpanelrust/agentd.sock
AGENT_CONFIG_BASE=/var/lib/cpanelrust/agent
AGENT_DRY_RUN=false
AGENT_ALLOWED_UID=${UID_RP}
RUST_LOG=info
AEOF
  chmod 0600 /etc/cpanelrust/agentd.env
fi

install -m 0644 "$HERE"/systemd/*.service /etc/systemd/system/
systemctl daemon-reload

# Migrasi sebagai rustpanel (membaca env yang sama)
runuser -u rustpanel -- env $(grep -E '^(DATABASE_URL|PANEL_MASTER_KEY_FILE)=' /etc/cpanelrust/panel.env | xargs) /usr/local/bin/panel-cli migrate

systemctl enable --now cpanelrust-agentd cpanelrust-api
sleep 2
curl -fsS http://127.0.0.1:8080/readyz && echo " <- panel-api READY"
echo "Selanjutnya: salin deploy/nginx/panel.conf, ganti domain, terbitkan TLS, lalu: panel-cli create-admin <user>"
