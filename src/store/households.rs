use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};
use uuid::Uuid;

pub const TEMPLATE_ID: Uuid = Uuid::from_u128(1);

#[derive(Clone, Debug, FromRow)]
pub struct HouseholdRef {
    pub id: Uuid,
    pub name: String,
    pub role: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct Member {
    pub id: Uuid,
    pub household_id: Uuid,
    pub account_id: Uuid,
    pub role: String,
    pub initials: String,
    pub color: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct MemberRow {
    pub id: Uuid,
    pub account_id: Uuid,
    pub role: String,
    pub initials: String,
    pub color: String,
    pub name: String,
    pub email: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct Invite {
    pub id: Uuid,
    pub household_id: Uuid,
    pub code: String,
    pub expires_at: DateTime<Utc>,
    pub max_uses: Option<i32>,
    pub use_count: i32,
    pub created_at: DateTime<Utc>,
}

pub async fn create(e: impl PgExecutor<'_>, name: &str) -> sqlx::Result<Uuid> {
    sqlx::query_scalar("INSERT INTO households (name) VALUES ($1) RETURNING id").bind(name).fetch_one(e).await
}

pub async fn rename(e: impl PgExecutor<'_>, id: Uuid, name: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE households SET name = $2 WHERE id = $1 AND NOT is_template").bind(id).bind(name).execute(e).await.map(|_| ())
}

pub async fn for_account(e: impl PgExecutor<'_>, account: Uuid) -> sqlx::Result<Vec<HouseholdRef>> {
    sqlx::query_as(
        "SELECT h.id, h.name, m.role FROM household_members m JOIN households h ON h.id = m.household_id
         WHERE m.account_id = $1 AND NOT h.is_template ORDER BY m.created_at",
    )
    .bind(account)
    .fetch_all(e)
    .await
}

pub async fn member(e: impl PgExecutor<'_>, hh: Uuid, account: Uuid) -> sqlx::Result<Option<Member>> {
    sqlx::query_as("SELECT id, household_id, account_id, role, initials, color FROM household_members WHERE household_id = $1 AND account_id = $2")
        .bind(hh)
        .bind(account)
        .fetch_optional(e)
        .await
}

pub async fn members(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<MemberRow>> {
    sqlx::query_as(
        "SELECT m.id, m.account_id, m.role, m.initials, m.color, a.name, a.email
         FROM household_members m JOIN accounts a ON a.id = m.account_id
         WHERE m.household_id = $1 ORDER BY m.created_at, m.id",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn count_members(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM household_members WHERE household_id = $1").bind(hh).fetch_one(e).await
}

pub async fn create_member(e: impl PgExecutor<'_>, hh: Uuid, account: Uuid, role: &str, initials: &str, color: &str) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO household_members (household_id, account_id, role, initials, color) VALUES ($1, $2, $3, $4, $5)")
        .bind(hh)
        .bind(account)
        .bind(role)
        .bind(initials)
        .bind(color)
        .execute(e)
        .await
        .map(|_| ())
}

/// Deletes a non-owner member, returning their account id.
pub async fn delete_member(e: impl PgExecutor<'_>, hh: Uuid, member: Uuid) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("DELETE FROM household_members WHERE id = $1 AND household_id = $2 AND role <> 'owner' RETURNING account_id")
        .bind(member)
        .bind(hh)
        .fetch_optional(e)
        .await
}

pub async fn set_role(e: impl PgExecutor<'_>, hh: Uuid, account: Uuid, role: &str) -> sqlx::Result<u64> {
    sqlx::query("UPDATE household_members SET role = $3 WHERE household_id = $1 AND account_id = $2")
        .bind(hh)
        .bind(account)
        .bind(role)
        .execute(e)
        .await
        .map(|r| r.rows_affected())
}

pub async fn update_initials(e: impl PgExecutor<'_>, account: Uuid, initials: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE household_members SET initials = $2 WHERE account_id = $1").bind(account).bind(initials).execute(e).await.map(|_| ())
}

pub async fn clear_sessions_household(e: impl PgExecutor<'_>, account: Uuid, hh: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE sessions SET active_household_id = NULL WHERE account_id = $1 AND active_household_id = $2")
        .bind(account)
        .bind(hh)
        .execute(e)
        .await
        .map(|_| ())
}

pub async fn create_invite(
    e: impl PgExecutor<'_>,
    hh: Uuid,
    code: &str,
    expires: DateTime<Utc>,
    max_uses: Option<i32>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO invites (household_id, code, expires_at, max_uses, created_by) VALUES ($1, $2, $3, $4, $5)")
        .bind(hh)
        .bind(code)
        .bind(expires)
        .bind(max_uses)
        .bind(by)
        .execute(e)
        .await
        .map(|_| ())
}

pub async fn invites(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<Invite>> {
    sqlx::query_as(
        "SELECT id, household_id, code, expires_at, max_uses, use_count, created_at FROM invites
         WHERE household_id = $1 AND revoked_at IS NULL AND expires_at > now()
           AND (max_uses IS NULL OR use_count < max_uses)
         ORDER BY created_at DESC",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn revoke_invite(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE invites SET revoked_at = now() WHERE id = $1 AND household_id = $2").bind(id).bind(hh).execute(e).await.map(|_| ())
}

/// Consumes one use of a live invite, returning its household.
pub async fn use_invite(e: impl PgExecutor<'_>, code: &str) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "UPDATE invites SET use_count = use_count + 1
         WHERE lower(code) = lower($1) AND revoked_at IS NULL AND expires_at > now()
           AND (max_uses IS NULL OR use_count < max_uses)
         RETURNING household_id",
    )
    .bind(code)
    .fetch_optional(e)
    .await
}

/// Copies the Starter Template's foods, aliases and tags into a household.
/// Ids are derived deterministically from the template food and household.
pub async fn clone_template(conn: &mut sqlx::PgConnection, hh: Uuid) -> sqlx::Result<()> {
    const NEW_ID: &str = "md5(f.id::text || $1::uuid::text)::uuid";
    sqlx::query(&format!(
        "INSERT INTO foods (id, household_id, name, description, prep_time_min, cook_time_min, servings,
                            yield_amount, default_unit, density_g_per_ml, density_source)
         SELECT {NEW_ID}, $1, f.name, f.description, f.prep_time_min, f.cook_time_min, f.servings,
                f.yield_amount, f.default_unit, f.density_g_per_ml, f.density_source
         FROM foods f WHERE f.household_id = $2 AND f.deleted_at IS NULL"
    ))
    .bind(hh)
    .bind(TEMPLATE_ID)
    .execute(&mut *conn)
    .await?;
    sqlx::query(&format!(
        "INSERT INTO food_aliases (food_id, alias) SELECT {NEW_ID}, a.alias
         FROM food_aliases a JOIN foods f ON f.id = a.food_id WHERE f.household_id = $2 AND f.deleted_at IS NULL"
    ))
    .bind(hh)
    .bind(TEMPLATE_ID)
    .execute(&mut *conn)
    .await?;
    sqlx::query(&format!(
        "INSERT INTO food_tags (food_id, tag) SELECT {NEW_ID}, t.tag
         FROM food_tags t JOIN foods f ON f.id = t.food_id WHERE f.household_id = $2 AND f.deleted_at IS NULL"
    ))
    .bind(hh)
    .bind(TEMPLATE_ID)
    .execute(&mut *conn)
    .await
    .map(|_| ())
}
