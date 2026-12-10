use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};
use uuid::Uuid;

#[derive(Clone, Debug, FromRow)]
pub struct Account {
    pub id: Uuid,
    pub email: String,
    pub password_hash: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, FromRow)]
pub struct Session {
    pub token: String,
    pub account_id: Uuid,
    pub active_household_id: Option<Uuid>,
}

pub async fn create_account(e: impl PgExecutor<'_>, email: &str, hash: &str, name: &str) -> sqlx::Result<Account> {
    sqlx::query_as("INSERT INTO accounts (email, password_hash, name) VALUES ($1, $2, $3) RETURNING *")
        .bind(email)
        .bind(hash)
        .bind(name)
        .fetch_one(e)
        .await
}

pub async fn account_by_email(e: impl PgExecutor<'_>, email: &str) -> sqlx::Result<Option<Account>> {
    sqlx::query_as("SELECT * FROM accounts WHERE lower(email) = lower($1)").bind(email).fetch_optional(e).await
}

pub async fn account(e: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<Account> {
    sqlx::query_as("SELECT * FROM accounts WHERE id = $1").bind(id).fetch_one(e).await
}

pub async fn update_profile(e: impl PgExecutor<'_>, id: Uuid, name: &str, email: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE accounts SET name = $2, email = $3 WHERE id = $1")
        .bind(id)
        .bind(name)
        .bind(email)
        .execute(e)
        .await
        .map(|_| ())
}

pub async fn update_password(e: impl PgExecutor<'_>, id: Uuid, hash: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE accounts SET password_hash = $2 WHERE id = $1").bind(id).bind(hash).execute(e).await.map(|_| ())
}

pub async fn create_session(e: impl PgExecutor<'_>, token: &str, account: Uuid, expires: DateTime<Utc>) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO sessions (token, account_id, expires_at) VALUES ($1, $2, $3)")
        .bind(token)
        .bind(account)
        .bind(expires)
        .execute(e)
        .await
        .map(|_| ())
}

pub async fn session(e: impl PgExecutor<'_>, token: &str) -> sqlx::Result<Option<Session>> {
    sqlx::query_as("SELECT token, account_id, active_household_id FROM sessions WHERE token = $1 AND expires_at > now()")
        .bind(token)
        .fetch_optional(e)
        .await
}

pub async fn delete_session(e: impl PgExecutor<'_>, token: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM sessions WHERE token = $1").bind(token).execute(e).await.map(|_| ())
}

pub async fn delete_other_sessions(e: impl PgExecutor<'_>, account: Uuid, keep: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM sessions WHERE account_id = $1 AND token <> $2").bind(account).bind(keep).execute(e).await.map(|_| ())
}

pub async fn delete_expired_sessions(e: impl PgExecutor<'_>) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM sessions WHERE expires_at <= now()").execute(e).await.map(|_| ())
}

pub async fn set_session_household(e: impl PgExecutor<'_>, token: &str, hh: Option<Uuid>) -> sqlx::Result<()> {
    sqlx::query("UPDATE sessions SET active_household_id = $2 WHERE token = $1").bind(token).bind(hh).execute(e).await.map(|_| ())
}
