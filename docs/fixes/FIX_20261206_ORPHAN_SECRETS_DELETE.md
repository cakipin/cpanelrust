# FIX — Orphan Row di Tabel `secrets` Saat Menghapus Database / DNS Provider

- **Tanggal:** 2026-12-06
- **Severity:** P2
- **Status:** FIXED & VERIFIED

## 1. Gejala & Reproduksi (Before)
- Ketika `DELETE /api/v1/databases/{id}` atau `DELETE /api/v1/dns-providers/{id}` dipanggil, baris di `database_resources` / `dns_providers` terhapus, tetapi baris di `secrets` yang direferensikan oleh `secret_id` / `credential_secret_id` tertinggal (*orphan record*).
- Akibatnya `DELETE FROM tenants` terblokir FK `secrets_tenant_id_fkey`.

## 2. Akar Masalah
- `crates/db/src/hosting.rs` (`delete_database`) hanya menjalankan `DELETE FROM database_resources ...` tanpa menghapus baris `secrets` terkait.
- `crates/db/src/sites.rs` (`delete_dns_provider`) hanya menjalankan `DELETE FROM dns_providers ...` tanpa menghapus baris `secrets` terkait.

## 3. Ringkasan Perubahan (Surgical Diff)
| File | Before | After |
|---|---|---|
| `crates/db/src/hosting.rs` | `DELETE FROM database_resources ...` tunggal | Transaksi DB: `DELETE ... RETURNING secret_id` → `DELETE FROM secrets WHERE id = $1` |
| `crates/db/src/sites.rs` | `DELETE FROM dns_providers ...` tunggal | Transaksi DB: `DELETE ... RETURNING credential_secret_id` → `DELETE FROM secrets WHERE id = $1` |
| `crates/db/tests/batch4_db.rs` | Hanya cek `delete_database == true` | Tambah asersi `SELECT count(*) FROM secrets WHERE tenant_id = $1 == 0` |

## 4. Bukti Verifikasi & Keamanan (After)
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`: **0 error/warning**.
- `TEST_DATABASE_URL` (role non-DDL `rustpanel_app`): **39/39 test PASS**, termasuk asersi `orphan_secrets == 0` pada `batch4_db`.
- **Security Self-Check:** `SAFE` — penghapusan tetap memfilter `tenant_id` (`SEC-T03`) dan dijalankan dalam transaksi atomik.
