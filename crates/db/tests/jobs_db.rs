//! Uji reliabilitas Job Engine (`REL-01..03`) terhadap PostgreSQL asli.
use db::jobs::{self, NewJob};
use domain::JobStatus;
use serde_json::json;
use tokio::sync::Mutex;
use uuid::Uuid;

static TEST_LOCK: Mutex<()> = Mutex::const_new(());

async fn test_pool() -> Option<db::PgPool> {
    let url = std::env::var("TEST_DATABASE_URL").ok()?;
    Some(
        db::connect(&url)
            .await
            .expect("koneksi TEST_DATABASE_URL gagal"),
    )
}

#[tokio::test]
async fn rel_01_idempotent_enqueue() {
    let _g = TEST_LOCK.lock().await;
    let Some(pool) = test_pool().await else {
        return;
    };
    sqlx::query("DELETE FROM jobs")
        .execute(&pool)
        .await
        .unwrap();
    let idem = format!("idem-{}", Uuid::new_v4());
    let lock = format!("site:{}", Uuid::new_v4());

    let (id1, created1) = jobs::enqueue_job(
        &pool,
        NewJob {
            tenant_id: None,
            actor_id: None,
            operation_type: "site.provision",
            resource_type: "site",
            resource_id: "s1",
            idempotency_key: &idem,
            lock_key: &lock,
            correlation_id: "c1",
            payload: json!({}),
            ttl_secs: 60,
        },
    )
    .await
    .unwrap();
    assert!(created1);

    let (id2, created2) = jobs::enqueue_job(
        &pool,
        NewJob {
            tenant_id: None,
            actor_id: None,
            operation_type: "site.provision",
            resource_type: "site",
            resource_id: "s1",
            idempotency_key: &idem,
            lock_key: &lock,
            correlation_id: "c2",
            payload: json!({}),
            ttl_secs: 60,
        },
    )
    .await
    .unwrap();
    assert!(!created2);
    assert_eq!(id1, id2);

    // Bersihkan agar tidak mengganggu claim test lain
    if let Some(j) = jobs::claim_next_job(&pool).await.unwrap() {
        let _ = jobs::complete_job(&pool, j.id, JobStatus::Succeeded, None)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn rel_02_resource_lock_blocks_parallel_mutation() {
    let _g = TEST_LOCK.lock().await;
    let Some(pool) = test_pool().await else {
        return;
    };
    sqlx::query("DELETE FROM jobs")
        .execute(&pool)
        .await
        .unwrap();
    let lock = format!("host:fw:{}", Uuid::new_v4());
    let (j1, _) = jobs::enqueue_job(
        &pool,
        NewJob {
            tenant_id: None,
            actor_id: None,
            operation_type: "fw.sync",
            resource_type: "host",
            resource_id: "h1",
            idempotency_key: &format!("k1-{}", Uuid::new_v4()),
            lock_key: &lock,
            correlation_id: "c1",
            payload: json!({}),
            ttl_secs: 60,
        },
    )
    .await
    .unwrap();
    let (j2, _) = jobs::enqueue_job(
        &pool,
        NewJob {
            tenant_id: None,
            actor_id: None,
            operation_type: "fw.sync",
            resource_type: "host",
            resource_id: "h1",
            idempotency_key: &format!("k2-{}", Uuid::new_v4()),
            lock_key: &lock,
            correlation_id: "c2",
            payload: json!({}),
            ttl_secs: 60,
        },
    )
    .await
    .unwrap();

    // Claim job 1 (mengunci `lock`)
    let claimed = jobs::claim_next_job(&pool).await.unwrap().unwrap();
    assert_eq!(claimed.id, j1);

    // Job 2 dengan lock_key sama tidak boleh ter-claim selama job 1 masih running
    let second = jobs::claim_next_job(&pool).await.unwrap();
    if let Some(other) = &second {
        assert_ne!(
            other.id, j2,
            "REL-02: job dengan lock sama tidak boleh jalan paralel"
        );
        let _ = jobs::complete_job(&pool, other.id, JobStatus::Succeeded, None)
            .await
            .unwrap();
    }

    // Setelah job 1 selesai, job 2 boleh jalan
    assert!(jobs::complete_job(&pool, j1, JobStatus::Succeeded, None)
        .await
        .unwrap());
    let claimed2 = jobs::claim_next_job(&pool).await.unwrap().unwrap();
    assert_eq!(claimed2.id, j2);
    assert!(jobs::complete_job(&pool, j2, JobStatus::Succeeded, None)
        .await
        .unwrap());
}

#[tokio::test]
async fn rel_03_crash_recovery_marks_stale_running_job() {
    let _g = TEST_LOCK.lock().await;
    let Some(pool) = test_pool().await else {
        return;
    };
    sqlx::query("DELETE FROM jobs")
        .execute(&pool)
        .await
        .unwrap();
    let lock = format!("backup:{}", Uuid::new_v4());
    let (jid, _) = jobs::enqueue_job(
        &pool,
        NewJob {
            tenant_id: None,
            actor_id: None,
            operation_type: "backup.create",
            resource_type: "host",
            resource_id: "h1",
            idempotency_key: &format!("k-rel03-{}", Uuid::new_v4()),
            lock_key: &lock,
            correlation_id: "c-rel03",
            payload: json!({}),
            ttl_secs: 60,
        },
    )
    .await
    .unwrap();

    let claimed = jobs::claim_next_job(&pool).await.unwrap().unwrap();
    assert_eq!(claimed.id, jid);

    // Simulasi crash melewati deadline_at: paksa deadline_at ke masa lalu.
    sqlx::query("UPDATE jobs SET deadline_at = now() - interval '1 minute' WHERE id = $1")
        .bind(jid)
        .execute(&pool)
        .await
        .unwrap();

    let recovered = jobs::recover_stale_jobs(&pool).await.unwrap();
    assert!(recovered >= 1, "REL-03: job stale harus ter-recover");

    let row = jobs::get_job(&pool, jid, None).await.unwrap().unwrap();
    assert_eq!(row.status, "needs_reconciliation");
}
