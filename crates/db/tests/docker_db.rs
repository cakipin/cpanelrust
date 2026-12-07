//! Uji integrasi Batch 5 (`SEC-T03` isolasi Compose project & 0 orphan `secrets` pada delete registry).
use db::{docker, sites};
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
async fn sec_t03_docker_project_isolation_and_no_orphan_secret() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let ta = sites::create_tenant(&pool, &format!("d5a_{}", Uuid::new_v4().simple()))
        .await
        .unwrap();
    let tb = sites::create_tenant(&pool, &format!("d5b_{}", Uuid::new_v4().simple()))
        .await
        .unwrap();

    let pid = docker::upsert_project(
        &pool,
        ta.id,
        "webstack",
        "services:\n  app:\n    image: nginx:alpine",
        "cr_net_a",
        "deployed",
    )
    .await
    .unwrap();
    assert!(!docker::list_projects(&pool, Some(tb.id))
        .await
        .unwrap()
        .iter()
        .any(|p| p.id == pid));
    assert!(!docker::delete_project(&pool, pid, Some(tb.id))
        .await
        .unwrap());
    assert!(docker::delete_project(&pool, pid, Some(ta.id))
        .await
        .unwrap());

    let rid = docker::create_registry(
        &pool,
        Some(ta.id),
        "ghcr",
        "ghcr.io",
        "bot",
        b"ct",
        &[2u8; 12],
    )
    .await
    .unwrap();
    assert!(docker::delete_registry(&pool, rid, Some(ta.id))
        .await
        .unwrap());
    let orphans: i64 = sqlx::query_scalar("SELECT count(*) FROM secrets WHERE tenant_id = $1")
        .bind(ta.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(orphans, 0);
}
