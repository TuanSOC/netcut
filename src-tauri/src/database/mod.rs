//! SQLite access. Every statement binds its parameters.

pub mod access;
pub mod alerts;
pub mod cut;
pub mod devices;
pub mod dns;
pub mod misc;
pub mod schedules;
pub mod traffic;

use std::path::Path;

use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    SqlitePool,
};

use crate::utils::error::AppResult;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

pub async fn open(path: &Path) -> AppResult<SqlitePool> {
    let opts = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(std::time::Duration::from_secs(5));
    let pool = SqlitePoolOptions::new().max_connections(4).connect_with(opts).await?;
    match MIGRATOR.run(&pool).await {
        Ok(()) => {}
        Err(sqlx::migrate::MigrateError::VersionMismatch(4)) => {
            // Migration 4 changed between commits (original cut table vs removed placeholder).
            // Re-apply idempotently (`CREATE TABLE IF NOT EXISTS cuts`) so existing databases recover.
            sqlx::query("DELETE FROM _sqlx_migrations WHERE version = 4").execute(&pool).await?;
            MIGRATOR.run(&pool).await?;
        }
        Err(e) => return Err(e.into()),
    }
    Ok(pool)
}

#[cfg(test)]
pub(crate) async fn memory() -> SqlitePool {
    let opts = SqliteConnectOptions::new().in_memory(true).foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect_with(opts)
        .await
        .unwrap();
    MIGRATOR.run(&pool).await.unwrap();
    pool
}
