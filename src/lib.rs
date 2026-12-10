//! Meals: a household meal planner. Server-rendered, Postgres-backed.

pub mod assets;
pub mod cofid;
pub mod config;
pub mod core;
pub mod store;
pub mod units;
pub mod views;
pub mod web;

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// Connects and brings the schema up to date.
pub async fn connect(url: &str) -> anyhow::Result<PgPool> {
    let pool = PgPoolOptions::new().max_connections(16).connect(url).await?;
    MIGRATOR.run(&pool).await?;
    Ok(pool)
}
