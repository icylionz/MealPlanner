use chrono::NaiveDate;
use sqlx::{FromRow, PgExecutor};
use uuid::Uuid;

#[derive(Clone, Debug, FromRow)]
pub struct Session {
    pub id: Uuid,
    pub name: String,
    pub session_date: NaiveDate,
}

#[derive(Clone, Debug, FromRow)]
pub struct SessionSummary {
    pub id: Uuid,
    pub name: String,
    pub session_date: NaiveDate,
    pub food_count: i64,
}

#[derive(Clone, Debug, FromRow)]
pub struct SessionFood {
    pub food_id: Uuid,
    pub servings: f64,
}

#[derive(Clone, Debug, FromRow)]
pub struct Step {
    pub food_id: Uuid,
    pub instruction: String,
}

/// Upcoming sessions soonest first, then past ones most recent first.
pub async fn list(e: impl PgExecutor<'_>, hh: Uuid, today: NaiveDate) -> sqlx::Result<Vec<SessionSummary>> {
    sqlx::query_as(
        "SELECT p.id, p.name, p.session_date,
                (SELECT count(*) FROM prep_session_meals m WHERE m.session_id = p.id) AS food_count
         FROM prep_sessions p WHERE p.household_id = $1
         ORDER BY p.session_date < $2,
                  CASE WHEN p.session_date >= $2 THEN p.session_date END,
                  p.session_date DESC, p.created_at DESC",
    )
    .bind(hh)
    .bind(today)
    .fetch_all(e)
    .await
}

pub async fn get(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid) -> sqlx::Result<Session> {
    sqlx::query_as("SELECT id, name, session_date FROM prep_sessions WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(hh)
        .fetch_one(e)
        .await
}

pub async fn create(e: impl PgExecutor<'_>, hh: Uuid, name: &str, date: NaiveDate) -> sqlx::Result<Uuid> {
    sqlx::query_scalar("INSERT INTO prep_sessions (household_id, name, session_date) VALUES ($1, $2, $3) RETURNING id")
        .bind(hh)
        .bind(name)
        .bind(date)
        .fetch_one(e)
        .await
}

pub async fn update(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid, name: &str, date: NaiveDate) -> sqlx::Result<u64> {
    let r = sqlx::query("UPDATE prep_sessions SET name = $3, session_date = $4 WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(hh)
        .bind(name)
        .bind(date)
        .execute(e)
        .await?;
    Ok(r.rows_affected())
}

pub async fn delete(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid) -> sqlx::Result<u64> {
    let r = sqlx::query("DELETE FROM prep_sessions WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(hh)
        .execute(e)
        .await?;
    Ok(r.rows_affected())
}

pub async fn foods(e: impl PgExecutor<'_>, session: Uuid) -> sqlx::Result<Vec<SessionFood>> {
    sqlx::query_as("SELECT food_id, servings FROM prep_session_meals WHERE session_id = $1 ORDER BY sort_order, food_id")
        .bind(session)
        .fetch_all(e)
        .await
}

/// Adds a food at the end of the session, or changes its servings.
pub async fn upsert_food(e: impl PgExecutor<'_>, session: Uuid, food: Uuid, servings: f64) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO prep_session_meals (session_id, food_id, servings, sort_order)
         VALUES ($1, $2, $3, (SELECT coalesce(max(sort_order), 0) + 1 FROM prep_session_meals WHERE session_id = $1))
         ON CONFLICT (session_id, food_id) DO UPDATE SET servings = EXCLUDED.servings",
    )
    .bind(session)
    .bind(food)
    .bind(servings)
    .execute(e)
    .await?;
    Ok(())
}

pub async fn remove_food(e: impl PgExecutor<'_>, session: Uuid, food: Uuid) -> sqlx::Result<u64> {
    let r = sqlx::query("DELETE FROM prep_session_meals WHERE session_id = $1 AND food_id = $2")
        .bind(session)
        .bind(food)
        .execute(e)
        .await?;
    Ok(r.rows_affected())
}

/// The steps of every food in a session, in order.
pub async fn steps(e: impl PgExecutor<'_>, session: Uuid) -> sqlx::Result<Vec<Step>> {
    sqlx::query_as(
        "SELECT s.food_id, s.instruction FROM food_steps s
         JOIN prep_session_meals m ON m.food_id = s.food_id
         WHERE m.session_id = $1 ORDER BY s.food_id, s.step_number",
    )
    .bind(session)
    .fetch_all(e)
    .await
}
