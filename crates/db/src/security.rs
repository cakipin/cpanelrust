//! Repository untuk WAF config, IPS banned IPs, dan WireGuard VPN peers.
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Result, Row};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct WafConfigRow {
    pub enabled: bool,
    pub block_sqli: bool,
    pub block_xss: bool,
    pub block_lfi: bool,
    pub block_scanners: bool,
    pub rate_limit_login: bool,
    pub rate_limit_rpm: i32,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct BannedIpRow {
    pub id: Uuid,
    pub ip_cidr: String,
    pub reason: String,
    pub source: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct VpnPeerRow {
    pub id: Uuid,
    pub name: String,
    pub public_key: String,
    pub allowed_ip: String,
    pub created_at: DateTime<Utc>,
}

pub async fn get_waf_config(pool: &PgPool) -> Result<WafConfigRow> {
    sqlx::query("INSERT INTO waf_config (id) VALUES (1) ON CONFLICT (id) DO NOTHING")
        .execute(pool)
        .await?;
    let r = sqlx::query(
        "SELECT enabled, block_sqli, block_xss, block_lfi, block_scanners, rate_limit_login, rate_limit_rpm, updated_at \
         FROM waf_config WHERE id = 1",
    )
    .fetch_one(pool)
    .await?;
    Ok(WafConfigRow {
        enabled: r.get("enabled"),
        block_sqli: r.get("block_sqli"),
        block_xss: r.get("block_xss"),
        block_lfi: r.get("block_lfi"),
        block_scanners: r.get("block_scanners"),
        rate_limit_login: r.get("rate_limit_login"),
        rate_limit_rpm: r.get("rate_limit_rpm"),
        updated_at: r.get("updated_at"),
    })
}

pub async fn update_waf_config(pool: &PgPool, cfg: &WafConfigRow) -> Result<WafConfigRow> {
    sqlx::query(
        "UPDATE waf_config SET enabled=$1, block_sqli=$2, block_xss=$3, block_lfi=$4, \
         block_scanners=$5, rate_limit_login=$6, rate_limit_rpm=$7, updated_at=now() WHERE id=1",
    )
    .bind(cfg.enabled)
    .bind(cfg.block_sqli)
    .bind(cfg.block_xss)
    .bind(cfg.block_lfi)
    .bind(cfg.block_scanners)
    .bind(cfg.rate_limit_login)
    .bind(cfg.rate_limit_rpm)
    .execute(pool)
    .await?;
    get_waf_config(pool).await
}

pub async fn list_banned_ips(pool: &PgPool) -> Result<Vec<BannedIpRow>> {
    let rows = sqlx::query(
        "SELECT id, ip_cidr, reason, source, expires_at, created_at \
         FROM ips_banned_ips ORDER BY created_at DESC LIMIT 200",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| BannedIpRow {
            id: r.get("id"),
            ip_cidr: r.get("ip_cidr"),
            reason: r.get("reason"),
            source: r.get("source"),
            expires_at: r.get("expires_at"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn ban_ip(
    pool: &PgPool,
    ip_cidr: &str,
    reason: &str,
    source: &str,
    expires_at: Option<DateTime<Utc>>,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO ips_banned_ips (id, ip_cidr, reason, source, expires_at) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(ip_cidr)
    .bind(reason)
    .bind(source)
    .bind(expires_at)
    .execute(pool)
    .await?;
    Ok(id)
}

pub async fn unban_ip(pool: &PgPool, id: Uuid) -> Result<Option<String>> {
    let ip: Option<String> =
        sqlx::query_scalar("DELETE FROM ips_banned_ips WHERE id = $1 RETURNING ip_cidr")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(ip)
}

pub async fn list_vpn_peers(pool: &PgPool) -> Result<Vec<VpnPeerRow>> {
    let rows = sqlx::query(
        "SELECT id, name, public_key, allowed_ip, created_at \
         FROM vpn_peers ORDER BY created_at ASC LIMIT 100",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| VpnPeerRow {
            id: r.get("id"),
            name: r.get("name"),
            public_key: r.get("public_key"),
            allowed_ip: r.get("allowed_ip"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn create_vpn_peer(
    pool: &PgPool,
    name: &str,
    public_key: &str,
    allowed_ip: &str,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO vpn_peers (id, name, public_key, allowed_ip) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(name)
        .bind(public_key)
        .bind(allowed_ip)
        .execute(pool)
        .await?;
    Ok(id)
}

pub async fn delete_vpn_peer(pool: &PgPool, id: Uuid) -> Result<Option<String>> {
    let name: Option<String> =
        sqlx::query_scalar("DELETE FROM vpn_peers WHERE id = $1 RETURNING name")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(name)
}

#[derive(Debug, Clone)]
pub struct CloudflareConfigRow {
    pub zone_id: String,
    pub zone_name: String,
    pub account_id: String,
    pub token_secret_id: Option<Uuid>,
    pub sync_ips_to_edge: bool,
    pub auto_dns_proxied: bool,
    pub updated_at: DateTime<Utc>,
}

pub async fn get_cloudflare_config(pool: &PgPool) -> Result<CloudflareConfigRow> {
    sqlx::query("INSERT INTO cloudflare_config (id) VALUES (1) ON CONFLICT (id) DO NOTHING")
        .execute(pool)
        .await?;
    let r = sqlx::query(
        "SELECT zone_id, zone_name, account_id, token_secret_id, sync_ips_to_edge, auto_dns_proxied, updated_at \
         FROM cloudflare_config WHERE id = 1",
    )
    .fetch_one(pool)
    .await?;
    Ok(CloudflareConfigRow {
        zone_id: r.get("zone_id"),
        zone_name: r.get("zone_name"),
        account_id: r.get("account_id"),
        token_secret_id: r.get("token_secret_id"),
        sync_ips_to_edge: r.get("sync_ips_to_edge"),
        auto_dns_proxied: r.get("auto_dns_proxied"),
        updated_at: r.get("updated_at"),
    })
}

pub async fn upsert_cloudflare_config(
    pool: &PgPool,
    zone_id: &str,
    zone_name: &str,
    account_id: &str,
    new_sealed_token: Option<(&[u8], &[u8])>,
    sync_ips_to_edge: bool,
    auto_dns_proxied: bool,
) -> Result<CloudflareConfigRow> {
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO cloudflare_config (id) VALUES (1) ON CONFLICT (id) DO NOTHING")
        .execute(&mut *tx)
        .await?;
    let prev_secret: Option<Uuid> =
        sqlx::query_scalar("SELECT token_secret_id FROM cloudflare_config WHERE id = 1")
            .fetch_one(&mut *tx)
            .await?;

    let token_secret_id = if let Some((ct, nonce)) = new_sealed_token {
        let sid = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO secrets (id, tenant_id, purpose, ciphertext, nonce) \
             VALUES ($1, NULL, 'cloudflare_api_token', $2, $3)",
        )
        .bind(sid)
        .bind(ct)
        .bind(nonce)
        .execute(&mut *tx)
        .await?;
        Some(sid)
    } else {
        prev_secret
    };

    sqlx::query(
        "UPDATE cloudflare_config \
         SET zone_id = $1, zone_name = $2, account_id = $3, token_secret_id = $4, \
             sync_ips_to_edge = $5, auto_dns_proxied = $6, updated_at = now() \
         WHERE id = 1",
    )
    .bind(zone_id)
    .bind(zone_name)
    .bind(account_id)
    .bind(token_secret_id)
    .bind(sync_ips_to_edge)
    .bind(auto_dns_proxied)
    .execute(&mut *tx)
    .await?;

    if new_sealed_token.is_some() {
        if let Some(old_sid) = prev_secret {
            let _ = sqlx::query("DELETE FROM secrets WHERE id = $1")
                .bind(old_sid)
                .execute(&mut *tx)
                .await;
        }
    }
    tx.commit().await?;
    get_cloudflare_config(pool).await
}

pub async fn get_cloudflare_secret(pool: &PgPool) -> Result<Option<(Vec<u8>, Vec<u8>)>> {
    let row = sqlx::query(
        "SELECT s.ciphertext, s.nonce \
         FROM cloudflare_config c \
         JOIN secrets s ON s.id = c.token_secret_id \
         WHERE c.id = 1 AND s.revoked_at IS NULL",
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| (r.get("ciphertext"), r.get("nonce"))))
}
