//! Uji isolasi tenant (`SEC-T03`) pada tabel `sites` terhadap PostgreSQL asli.
use db::sites;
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
async fn sec_t03_cross_tenant_site_isolation() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let ta = sites::create_tenant(&pool, &format!("ta_{}", Uuid::new_v4().simple()))
        .await
        .unwrap();
    let tb = sites::create_tenant(&pool, &format!("tb_{}", Uuid::new_v4().simple()))
        .await
        .unwrap();

    let domain_a = format!("a-{}.example.com", Uuid::new_v4().simple());
    let site_a = sites::create_site(
        &pool,
        ta.id,
        &domain_a,
        "/var/www/ta/public",
        "php",
        Some("8.3"),
        None,
    )
    .await
    .unwrap();

    // Tenant A bisa membaca & update miliknya
    assert!(sites::get_site(&pool, site_a, Some(ta.id))
        .await
        .unwrap()
        .is_some());
    assert!(
        sites::update_site_status(&pool, site_a, Some(ta.id), "active")
            .await
            .unwrap()
    );

    // Tenant B GAGAL membaca, update, atau menghapus site milik Tenant A
    assert!(sites::get_site(&pool, site_a, Some(tb.id))
        .await
        .unwrap()
        .is_none());
    assert!(
        !sites::update_site_status(&pool, site_a, Some(tb.id), "error")
            .await
            .unwrap()
    );
    assert!(!sites::delete_site(&pool, site_a, Some(tb.id))
        .await
        .unwrap());
    assert!(!sites::list_sites(&pool, Some(tb.id))
        .await
        .unwrap()
        .iter()
        .any(|s| s.id == site_a));

    // Bersihkan
    assert!(sites::delete_site(&pool, site_a, Some(ta.id))
        .await
        .unwrap());
}
