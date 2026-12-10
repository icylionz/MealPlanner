use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};
use uuid::Uuid;

#[derive(Clone, Debug, FromRow)]
pub struct ApiToken {
    pub id: Uuid,
    pub account_id: Uuid,
    pub name: String,
    pub active_household_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

const COLS: &str = "id, account_id, name, active_household_id, created_at, last_used_at";

pub async fn create(e: impl PgExecutor<'_>, account: Uuid, name: &str, hash: &str) -> sqlx::Result<Uuid> {
    sqlx::query_scalar("INSERT INTO api_tokens (account_id, name, token_hash) VALUES ($1, $2, $3) RETURNING id")
        .bind(account)
        .bind(name)
        .bind(hash)
        .fetch_one(e)
        .await
}

pub async fn list(e: impl PgExecutor<'_>, account: Uuid) -> sqlx::Result<Vec<ApiToken>> {
    sqlx::query_as(&format!("SELECT {COLS} FROM api_tokens WHERE account_id = $1 ORDER BY created_at"))
        .bind(account)
        .fetch_all(e)
        .await
}

pub async fn delete(e: impl PgExecutor<'_>, account: Uuid, id: Uuid) -> sqlx::Result<u64> {
    sqlx::query("DELETE FROM api_tokens WHERE account_id = $1 AND id = $2")
        .bind(account)
        .bind(id)
        .execute(e)
        .await
        .map(|r| r.rows_affected())
}

/// Looks a token up by its hash and stamps it as used.
pub async fn touch(e: impl PgExecutor<'_>, hash: &str) -> sqlx::Result<Option<ApiToken>> {
    sqlx::query_as(&format!("UPDATE api_tokens SET last_used_at = now() WHERE token_hash = $1 RETURNING {COLS}"))
        .bind(hash)
        .fetch_optional(e)
        .await
}

pub async fn set_household(e: impl PgExecutor<'_>, id: Uuid, hh: Option<Uuid>) -> sqlx::Result<()> {
    sqlx::query("UPDATE api_tokens SET active_household_id = $2 WHERE id = $1")
        .bind(id)
        .bind(hh)
        .execute(e)
        .await
        .map(|_| ())
}
