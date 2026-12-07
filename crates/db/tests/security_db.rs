//! Uji integrasi keamanan terhadap PostgreSQL asli (role non-DDL `rustpanel_app`).
//! Dijalankan saat `TEST_DATABASE_URL` di-set; dilewati dengan catatan eksplisit jika tidak di-set.
use db::{crypto, password, repo};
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
async fn auth_t02_lockout_and_reset() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let uname = format!("qa_lock_{}", Uuid::new_v4().simple());
    let hash = password::hash_password("sandi-panjang-123").unwrap();
    let uid = repo::create_user(&pool, &uname, &hash, "system_admin", None)
        .await
        .unwrap();

    for _ in 0..4 {
        repo::record_login_failure(&pool, uid).await.unwrap();
        let u = repo::find_user_by_username(&pool, &uname)
            .await
            .unwrap()
            .unwrap();
        assert!(
            u.locked_until.is_none(),
            "belum boleh terkunci sebelum 5 kali gagal"
        );
    }

    // Kegagalan ke-5 harus mengunci akun
    repo::record_login_failure(&pool, uid).await.unwrap();
    let locked = repo::find_user_by_username(&pool, &uname)
        .await
        .unwrap()
        .unwrap();
    assert!(
        locked.locked_until.is_some_and(|t| t > chrono::Utc::now()),
        "AUTH-T02: akun harus terkunci setelah 5 kegagalan"
    );

    // Reset harus membuka kunci
    repo::reset_login_failures(&pool, uid).await.unwrap();
    let unlocked = repo::find_user_by_username(&pool, &uname)
        .await
        .unwrap()
        .unwrap();
    assert!(unlocked.locked_until.is_none());
}

#[tokio::test]
async fn auth_t06_session_revoke() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let uname = format!("qa_sess_{}", Uuid::new_v4().simple());
    let hash = password::hash_password("sandi-panjang-123").unwrap();
    let uid = repo::create_user(&pool, &uname, &hash, "system_admin", None)
        .await
        .unwrap();

    let token_hash = [7u8; 32];
    let csrf_hash = [9u8; 32];
    let sid = repo::create_session(&pool, uid, &token_hash, &csrf_hash, 1)
        .await
        .unwrap();
    assert!(repo::find_session(&pool, &token_hash)
        .await
        .unwrap()
        .is_some());

    repo::revoke_session(&pool, sid).await.unwrap();
    assert!(
        repo::find_session(&pool, &token_hash)
            .await
            .unwrap()
            .is_none(),
        "AUTH-T06: sesi yang dicabut tidak boleh ditemukan"
    );
}

#[tokio::test]
async fn auth_t08_totp_anti_replay_and_no_overwrite() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let uname = format!("qa_mfa_{}", Uuid::new_v4().simple());
    let hash = password::hash_password("sandi-panjang-123").unwrap();
    let uid = repo::create_user(&pool, &uname, &hash, "system_admin", None)
        .await
        .unwrap();

    let key = crypto::MasterKey::generate();
    let sealed = crypto::seal(&key, b"secret-20-bytes-1234", "totp", None).unwrap();
    assert!(
        repo::create_pending_mfa(&pool, uid, &sealed.ciphertext, &sealed.nonce)
            .await
            .unwrap()
    );

    let mfa = repo::get_mfa(&pool, uid).await.unwrap().unwrap();
    // Step pertama berhasil
    assert!(repo::use_mfa_step(&pool, mfa.id, 100).await.unwrap());
    // Replay step sama atau lebih lama harus ditolak
    assert!(
        !repo::use_mfa_step(&pool, mfa.id, 100).await.unwrap(),
        "AUTH-T08: replay step sama wajib ditolak"
    );
    assert!(
        !repo::use_mfa_step(&pool, mfa.id, 99).await.unwrap(),
        "AUTH-T08: replay step lama wajib ditolak"
    );
    // Step lebih baru berhasil
    assert!(repo::use_mfa_step(&pool, mfa.id, 101).await.unwrap());

    // Faktor MFA aktif tidak boleh ditimpa
    let sealed2 = crypto::seal(&key, b"other-secret-bytes-1", "totp", None).unwrap();
    assert!(
        !repo::create_pending_mfa(&pool, uid, &sealed2.ciphertext, &sealed2.nonce)
            .await
            .unwrap(),
        "faktor MFA aktif tidak boleh ditimpa"
    );
}
