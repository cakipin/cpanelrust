# 03 — Security Design & Threat Model

**Produk:** RustPanel  
**Versi:** 2.1 (Selaras dengan PRD v2.1)  
**Status:** Baseline Phase 0 — Wajib Direview Sebelum Implementasi Privileged  
**Klasifikasi:** Internal Engineering Security Design  

---

## 1. Tujuan

Dokumen ini mendefinisikan aset kritis, trust boundary, asumsi ancaman, analisis STRIDE, abuse cases (`AC-01` s.d. `AC-14`), kontrol mitigasi wajib, serta security gates. Threat model ini wajib diperbarui setiap kali fitur menambah RPC privileged, integrasi eksternal, atau batas tenant baru.

---

## 2. Scope & Asumsi Keamanan

### In Scope (v1.0)
- Browser/API `/api/v1`, Scoped PAT, Git Webhooks, authentication, 2FA, RBAC, dan tenant isolation.
- Agent lokal (UDS peer auth) dan remote (gRPC/mTLS).
- Operasi OS, filesystem (`privilege drop`), `systemd`, `cgroup v2`, Nginx/Caddy, PHP-FPM, Firewall (`nftables`/`ufw`), SSH, cron, dan database.
- Docker Engine API (`bollard`), Compose policy, pencegahan bypass `iptables`, terminal/exec, volume, network.
- Secrets (AES-256-GCM), DNS API tokens, SSH keys, ACME private keys, S3/registry credentials, dan Alerting webhooks (SSRF guard).

### Out of Scope (v1.0)
- Kompromi kernel/firmware/fisik host atau administrator root host yang malicious.
- Keamanan multi-cluster Kubernetes (ditangani pada review Fase 6).
- Mail server penuh dan sistem billing.

### Asumsi Dasar
1. Tenant dianggap berpotensi malicious terhadap tenant lain dan terhadap host.
2. Browser client, input API, webhook eksternal, dan response upstream dianggap tidak tepercaya.
3. Host OS menerima patch keamanan rutin dan berada pada daftar *Compatibility Matrix*.

---

## 3. Aset & Klasifikasi Keamanan

| Aset | Klasifikasi | Dampak Jika Bocor / Dimanipulasi |
|---|---|---|
| Admin credentials / 2FA / Sessions / PAT | Critical | Pengambilalihan penuh control plane. |
| Master Encryption Key (AES-256-GCM) | Critical | Dekripsi seluruh secrets, token DNS, dan kredensial backup. |
| Agent identity / UDS socket / mTLS private key | Critical | Eksekusi operasi privileged palsu pada host. |
| Docker socket (`/var/run/docker.sock`) | Critical | Pengambilalihan penuh host Linux. |
| Konfigurasi Firewall & SSH (`authorized_keys`) | Critical | Eksposur layanan internal atau penguncian total akses admin. |
| DNS Provider API Tokens (Cloudflare, dll.) | Critical | Pengambilalihan domain, DNS hijacking, dan penerbitan SSL palsu. |
| TLS/ACME private keys | Critical | Impersonasi situs dan intersepsi trafik HTTPS. |
| Git Webhook Secrets & S3/Registry Credentials | High/Critical | Deploy kode berbahaya atau pencurian/perusakan backup & image. |
| Tenant files, databases, dan backup artifacts | High | Kebocoran atau kehilangan data pelanggan. |
| State Store (DB) & Audit Events | High | Manipulasi kepemilikan tenant dan penghilangan jejak forensik. |

---

## 4. Trust Boundaries

```text
[TB1: Untrusted Zone]
  Browser / Internet / Git Providers / Webhook Targets
         | HTTPS (Auth + CSRF / HMAC / SSRF Guard)
         v
[TB2: Control Plane Zone — Non-Root User: rustpanel]
  panel-api <---> State Store + Master Key (0600)
         | Typed gRPC (UDS SO_PEERCRED / mTLS)
         v
[TB3: Privileged Host Zone]
  agentd (Security Gateway + Allowlist + Privilege Drop)
         |
         +---> [TB4: Tenant Isolated Workloads]
               (UID/GID, PHP-FPM pool, cgroup v2, Docker internal net)
```

---

## 5. Analisis Ancaman STRIDE

### 5.1 Spoofing
| ID | Ancaman | Mitigasi Wajib | Verifikasi |
|---|---|---|---|
| **S-01** | Penyerang meniru user/admin | Argon2id, 2FA admin, rate limit, secure cookie, session revoke. | `AUTH-T01..T08` |
| **S-02** | Proses lokal menyambung ke UDS Agent | Izin direktori socket ketat + verifikasi `SO_PEERCRED` (UID `rustpanel`). | `SEC-T02` |
| **S-03** | Rogue remote Agent/API (Fase 5) | mTLS, identity binding, cert rotation & revocation. | `MN-T01` |
| **S-04** | Pemalsuan Git Webhook untuk trigger deploy | Verifikasi **HMAC-SHA256** constant-time + validasi event/branch. | `SEC-T10` |

### 5.2 Tampering
| ID | Ancaman | Mitigasi Wajib | Verifikasi |
|---|---|---|---|
| **T-01** | Tenant mengubah resource tenant lain (IDOR) | Verifikasi `tenant_id` di lapisan service dan repository query. | `SEC-T03` |
| **T-02** | Manipulasi Compose YAML (privileged/host mount) | Validasi skema + default-deny policy di API dan diulang di Agent. | `SEC-T05` |
| **T-03** | Path traversal / symlink race di File Manager & Git | **Privilege drop ke UID/GID tenant** + validasi path kanonik + `O_NOFOLLOW`. | `SEC-T04`, `SEC-T11` |
| **T-04** | Konfigurasi Proxy/SSH/Firewall setengah tertulis | Atomic write + validasi sintaks (`nginx -t`, `sshd -t`, `nft -c`) sebelum reload. | `REL-06`, `FW-T01` |
| **T-05** | Tampering backup artifact | Manifest + verifikasi SHA-256 checksum sebelum restore. | `BKP-T01` |

### 5.3 Repudiation
| ID | Ancaman | Mitigasi Wajib | Verifikasi |
|---|---|---|---|
| **R-01** | Penyangkal aksi sensitif (login, firewall, terminal) | Audit append-only dengan `actor`, `tenant`, `target`, `job_id`, `correlation_id`. | `AUD-T01` |
| **R-02** | Operasi Agent tidak terlacak ke request API | Propagasi `correlation_id` dan `job_id` wajib pada seluruh envelope RPC. | `AUD-T01` |

### 5.4 Information Disclosure
| ID | Ancaman | Mitigasi Wajib | Verifikasi |
|---|---|---|---|
| **I-01** | Kebocoran secret/token/env pada log atau error | Wrapper tipe `SecretString`, redaction terpusat, error response publik aman. | `SEC-T07` |
| **I-02** | Kebocoran data lintas tenant (file/backup/log) | Scope ownership ketat, direktori per tenant, izin POSIX `0750`/`0640`. | `SEC-T03` |
| **I-03** | Pencurian kredensial dari dump database | Envelope encryption **AES-256-GCM** dengan master key terpisah dari DB. | `SEC-T07` |
| **I-04** | SSRF via Alerting Webhook (akses metadata cloud/localhost) | **SSRF Guard:** blokir IP privat, loopback, link-local (`169.254.169.254`), dan redirect tak aman. | `SEC-T10` |

### 5.5 Denial of Service
| ID | Ancaman | Mitigasi Wajib | Verifikasi |
|---|---|---|---|
| **D-01** | Brute force login / SSH / API | Rate limiting API + integrasi ban list `nftables`/Fail2ban. | `AUTH-T01`, `FW-T01` |
| **D-02** | Exhaustion CPU/RAM/disk/process oleh tenant | Kuota tenant, `cgroup v2`, batas upload, concurrency job, idle timeout terminal. | `PERF-T02` |
| **D-03** | Archive bomb saat ekstrak file/restore backup | Batas jumlah file, ukuran ekspansi maksimum, dan timeout ekstraksi. | `FILE-T01` |
| **D-04** | Self-lockout admin saat mengubah Firewall / SSH | **Anti-Lockout Safeguard** (port SSH & panel dilindungi) + `sshd -t`. | `FW-T01` |

### 5.6 Elevation of Privilege
| ID | Ancaman | Mitigasi Wajib | Verifikasi |
|---|---|---|---|
| **E-01** | Kompromi `panel-api` menjadi root via Agent | Typed allowlist RPC, no arbitrary shell, fixed executable + `argv`. | `SEC-T01`, `SEC-T06` |
| **E-02** | Docker API / `iptables` membypass keamanan host | Docker socket Agent-only; paksa bind `127.0.0.1`/internal network; default-deny Compose. | `SEC-T05`, `SEC-T09` |
| **E-03** | Escape proses tenant antar situs | Dedicated UID/GID, PHP-FPM pool terpisah, `cgroup v2`, AppArmor/SELinux. | `WEB-T01` |
| **E-04** | Binary update palsu saat Self-Update | Verifikasi signature/checksum rilis sebelum atomic binary swap. | `UPG-T01` |

---

## 6. Kontrol Desain Wajib Tambahan (v2.1)

### 6.1 Privilege Drop pada Operasi Filesystem & Git (Wajib)
Karena `agentd` berjalan dengan hak akses tinggi, **setiap** operasi yang membaca, menulis, mengekstrak arsip, mengubah izin (`chmod`), atau menjalankan `git pull` di dalam direktori tenant WAJIB dijalankan pada *child worker* atau thread yang telah menurunkan hak akses efektifnya (`setgid`/`setuid` + `setgroups` kosong) ke UID/GID milik tenant target sebelum membuka path.

### 6.2 Perlindungan Anti-Bypass Firewall Docker (Wajib)
- `agentd` menolak definisi port Compose yang memetakan langsung ke `0.0.0.0:<port>` untuk tenant non-admin.
- Eksposur HTTP/HTTPS kontainer diarahkan melalui Docker internal network atau `127.0.0.1:<port>` ke `proxy-mgr`.
- Jika aturan `DOCKER-USER` di `nftables`/`iptables` dikelola, panel menjamin trafik eksternal ke port kontainer diblokir secara default.

### 6.3 Perlindungan SSRF Outbound (Alerting & DNS API)
- Klien HTTP keluar pada `panel-api` memvalidasi alamat IP hasil resolusi DNS *sebelum* membuka koneksi TCP (mencegah DNS rebinding).
- Rentang CIDR `127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`, `169.254.0.0/16`, `::1`, `fc00::/7`, dan `fe80::/10` diblokir secara default.

---

## 7. Katalog Abuse Cases Prioritas (`AC-01` – `AC-14`)

| ID | Abuse Case | Risiko | Gate Uji |
|---|---|---|---|
| **AC-01** | Tenant membuat Compose mount `/` atau `/etc` | Host takeover | `SEC-T05` (P0) |
| **AC-02** | Tenant memasang `/var/run/docker.sock` ke container | Host takeover | `SEC-T05` (P0) |
| **AC-03** | User mengubah ID resource di URL untuk akses tenant lain | Data breach | `SEC-T03` (P0) |
| **AC-04** | User mengirim `../../etc/shadow` pada file manager | Host file read/write | `SEC-T04` (P0) |
| **AC-05** | Shell metacharacter pada domain/cron/process arg | Command injection | `SEC-T06` (P0) |
| **AC-06** | API compromised memanggil operasi ilegal ke Agent | Root compromise | `SEC-T01/T02` (P0) |
| **AC-07** | Backup archive mengandung path traversal | Arbitrary overwrite | `BKP-T01` (P0) |
| **AC-08** | User read-only mencoba membuka web terminal | Privilege escalation | `DCK-T01` (P0) |
| **AC-09** | S3/DNS/DB secret bocor melalui log/error | Credential theft | `SEC-T07` (P0) |
| **AC-10** | Retry job menjalankan mutasi non-idempotent dua kali | Resource corruption | `REL-01..03` (P0) |
| **AC-11** | Kontainer publish port ke `0.0.0.0` membypass firewall host | Firewall bypass | `SEC-T09` (P0) |
| **AC-12** | Spoofing Git Webhook atau SSRF via Alerting Webhook URL | RCE / Internal recon | `SEC-T10` (P0) |
| **AC-13** | Symlink race pada File Manager / `git pull` saat Agent root | Host file overwrite | `SEC-T11` (P0) |
| **AC-14** | Perubahan aturan firewall/SSH mengunci akses admin | Self-lockout DoS | `FW-T01` (P1) |

---

## 8. Residual Risks

- Kompromi proses `agentd` tetap berisiko tinggi pada host; hardening `systemd`, minimisasi dependensi, dan allowlist meminimalkan permukaan serang namun tidak meniadakan risiko total.
- Isolasi kontainer Linux tidak setara dengan isolasi hardware VM untuk beban kerja *untrusted* ekstrem.
- Administrator root host tetap berada di dalam trust boundary fisik/OS.
