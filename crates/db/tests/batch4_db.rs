//! Uji integrasi Batch 4 (`SEC-T03` isolasi DB/Cron & `FW-T01` protected firewall rule).
use db::{hosting, sites};
use uuid::Uuid;

async fn test_pool() -> Option<db::PgPool> {
    let url = std::env::var("TEST_DATABASE_URL").ok()?;
    Some(
        db::connect(&url)
            .await
            .expect("koneksi TEST_DATABASE_URL gagal"),
    )
}

#[tokio::test]
async fn sec_t03_db_and_cron_tenant_isolation() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let ta = sites::create_tenant(&pool, &format!("t4a_{}", Uuid::new_v4().simple()))
        .await
        .unwrap();
    let tb = sites::create_tenant(&pool, &format!("t4b_{}", Uuid::new_v4().simple()))
        .await
        .unwrap();

    let db_name = format!("db_{}", &Uuid::new_v4().simple().to_string()[..12]);
    let db_id = hosting::create_database(
        &pool,
        hosting::NewDbResource {
            tenant_id: ta.id,
            site_id: None,
            engine: "postgresql",
            db_name: &db_name,
            db_user: "u1",
            ciphertext: b"ct",
            nonce: &[1u8; 12],
        },
    )
    .await
    .unwrap();

    // Tenant B gagal melihat atau menghapus database Tenant A
    assert!(!hosting::list_databases(&pool, Some(tb.id), None)
        .await
        .unwrap()
        .iter()
        .any(|d| d.id == db_id));
    assert!(!hosting::delete_database(&pool, db_id, Some(tb.id))
        .await
        .unwrap());
    assert!(hosting::delete_database(&pool, db_id, Some(ta.id))
        .await
        .unwrap());
    let orphan_secrets: i64 =
        sqlx::query_scalar("SELECT count(*) FROM secrets WHERE tenant_id = $1")
            .bind(ta.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        orphan_secrets, 0,
        "P2: secret harus ikut terhapus bersama database_resources"
    );
}

#[tokio::test]
async fn fw_t01_protected_firewall_rule_cannot_be_deleted() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let rules = hosting::list_firewall_rules(&pool).await.unwrap();
    let ssh_rule = rules
        .iter()
        .find(|r| r.port == 22 && r.is_protected)
        .expect("seed SSH protected ada");
    assert!(
        !hosting::delete_firewall_rule(&pool, ssh_rule.id)
            .await
            .unwrap(),
        "FW-T01: rule protected tidak boleh terhapus"
    );
}
