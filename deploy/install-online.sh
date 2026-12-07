#!/usr/bin/env bash
# CPanelRust 1-Line Online SSH Installer (Ubuntu 22.04/24.04/26.04, Debian 12, x86_64)
# Usage: curl -fsSL https://raw.githubusercontent.com/cakipin/cpanelrust/main/deploy/install-online.sh | sudo bash
set -euo pipefail

REPO="${CPR_REPO:-cakipin/cpanelrust}"
ASSET="cpanelrust-linux-x86_64.tar.gz"

[ "$(id -u)" -eq 0 ] || { echo "Error: jalankan installer ini sebagai root (sudo bash)."; exit 1; }

ARCH="$(uname -m)"
[ "$ARCH" = "x86_64" ] || { echo "Error: arsitektur $ARCH belum didukung (wajib x86_64)."; exit 1; }

. /etc/os-release
case "${ID:-}" in
  ubuntu|debian) ;;
  *) echo "Error: OS ${ID:-unknown} belum didukung (wajib Ubuntu/Debian)."; exit 1 ;;
esac

if ! command -v curl >/dev/null 2>&1; then
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -y && apt-get install -y curl ca-certificates tar
fi

if [ -n "${CPR_VERSION:-}" ]; then
  VERSION="$CPR_VERSION"
else
  echo "Mencari rilis terbaru dari github.com/${REPO}..."
  VERSION="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
    | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n1)"
fi

if [ -z "$VERSION" ]; then
  echo "Error: tidak dapat menemukan tag rilis di https://github.com/${REPO}/releases."
  echo "Pastikan workflow Release sudah selesai atau set CPR_VERSION=v1.0.0."
  exit 1
fi

BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
TMP="$(mktemp -d /tmp/cpanelrust-install.XXXXXX)"
trap 'rm -rf "$TMP"' EXIT

echo "Mengunduh CPanelRust ${VERSION} (${ASSET})..."
curl -fL --progress-bar "${BASE_URL}/${ASSET}" -o "${TMP}/${ASSET}"
curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "${TMP}/SHA256SUMS.txt"

echo "Memverifikasi integritas SHA-256..."
(cd "$TMP" && sha256sum -c SHA256SUMS.txt)

echo "Mengekstrak paket..."
tar -xzf "${TMP}/${ASSET}" -C "$TMP"

echo "Menjalankan installer utama CPanelRust..."
CPR_ASSUME_YES=yes CPR_SRC="${TMP}/pkg" bash "${TMP}/pkg/deploy/install.sh"

echo ""
echo "=========================================================="
echo " CPanelRust ${VERSION} selesai dipasang!"
echo " 1. Buat akun admin: sudo panel-cli create-admin admin"
echo " 2. Konfigurasi Nginx domain: deploy/nginx/panel.conf"
echo "=========================================================="
