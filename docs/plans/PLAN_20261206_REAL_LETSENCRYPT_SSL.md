# Action Plan & Scope: Real 1-Click Let's Encrypt SSL (HTTP-01) & Nginx IPv6/PHP-FPM Template

- **Tanggal:** 2026-12-06
- **Jalur:** `FULL TRACK`
- **Status:** `DONE` *(Real `certbot --webroot` + auto Nginx HTTPS reload terverifikasi di staging; `POST /api/v1/sites/{id}/certificate/issue` ➔ `200 OK`, `https://teswp.webmu.dev` live merender WordPress Installation dengan HTTP/2 TLS Let's Encrypt)*

## Tiket WBS
- **S-01:** Upgrade `issue_certificate` di `crates/proxy-mgr/src/acme.rs` menjalankan `certbot certonly --webroot -w /var/www/acme` nyata saat `dry_run == false`, lalu menyalin `fullchain.pem` (`0644`) & `privkey.pem` (`0600`) secara atomik.
- **S-02:** Perbarui template Nginx (`crates/templates/src/lib.rs`) untuk `listen [::]:80;`, `listen 443 ssl; listen [::]:443 ssl; http2 on;` (dengan path sertifikat di `config_base/cpanelrust/ssl/<domain>/`), serta `fastcgi_pass unix:/run/php/php{ver}-fpm.sock;`.
- **S-03:** Perbarui `deploy/install.sh` memasang `certbot python3-certbot-nginx` & membuat `/var/www/acme`.
- **S-04:** Deploy `agentd` ke Staging (`139.190.105.108`), terbitkan SSL untuk `teswp.webmu.dev` via `POST /api/v1/sites/{id}/certificate/issue`, dan verifikasi `https://teswp.webmu.dev` di browser.
