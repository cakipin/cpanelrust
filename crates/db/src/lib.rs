//! Data layer RustPanel (PostgreSQL via SQLx) + envelope encryption.
pub mod crypto;
pub mod docker;
pub mod hosting;
pub mod jobs;
pub mod password;
pub mod repo;
pub mod security;
pub mod sites;

pub use sqlx::Error as DbError;
pub use sqlx::PgPool;

pub async fn connect(url: &str) -> Result<PgPool, sqlx::Error> {
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(10)
        .connect(url)
        .await
}

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}
