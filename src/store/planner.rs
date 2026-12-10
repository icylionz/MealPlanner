use chrono::NaiveDate;
use sqlx::{FromRow, PgExecutor};
use uuid::Uuid;

#[derive(Clone, Debug, FromRow)]
pub struct MealRow {
    pub id: Uuid,
    pub plan_date: NaiveDate,
    pub plan_time: String,
    pub food_id: Uuid,
    pub servings: f64,
    pub series_id: Option<Uuid>,
    pub title: String,
    pub notes: String,
    pub link_url: String,
    pub version: i32,
    pub created_by: Option<Uuid>,
}

#[derive(Clone, Debug, FromRow)]
pub struct ExtraRow {
    pub meal_id: Uuid,
    pub food_id: Uuid,
    pub servings_override: Option<f64>,
}

#[derive(Clone, Debug, FromRow)]
pub struct SeriesRow {
    pub id: Uuid,
    pub freq: String,
    pub byweekday: String,
    pub start_date: NaiveDate,
    pub until_date: NaiveDate,
}

/// The editable fields of one meal row.
pub struct Fields<'a> {
    pub date: NaiveDate,
    pub time: &'a str,
    pub food: Uuid,
    pub servings: f64,
    pub title: &'a str,
    pub notes: &'a str,
    pub link: &'a str,
}

const MEAL_COLS: &str = "id, plan_date, plan_time, food_id, servings, series_id, title, notes, link_url, version, created_by";

/// Live meals between two dates, inclusive, in chronological order.
pub async fn range(e: impl PgExecutor<'_>, hh: Uuid, from: NaiveDate, to: NaiveDate) -> sqlx::Result<Vec<MealRow>> {
    sqlx::query_as(&format!(
        "SELECT {MEAL_COLS} FROM meal_plan
         WHERE household_id = $1 AND plan_date BETWEEN $2 AND $3 AND deleted_at IS NULL
         ORDER BY plan_date, plan_time, id"
    ))
    .bind(hh)
    .bind(from)
    .bind(to)
    .fetch_all(e)
    .await
}

pub async fn get(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid) -> sqlx::Result<Option<MealRow>> {
    sqlx::query_as(&format!("SELECT {MEAL_COLS} FROM meal_plan WHERE id = $1 AND household_id = $2 AND deleted_at IS NULL"))
        .bind(id)
        .bind(hh)
        .fetch_optional(e)
        .await
}

pub async fn extras(e: impl PgExecutor<'_>, meals: &[Uuid]) -> sqlx::Result<Vec<ExtraRow>> {
    sqlx::query_as(
        "SELECT meal_id, food_id, servings_override FROM scheduled_meal_recipes
         WHERE meal_id = ANY($1) ORDER BY meal_id, sort_order, id",
    )
    .bind(meals)
    .fetch_all(e)
    .await
}

pub async fn create(e: impl PgExecutor<'_>, hh: Uuid, f: &Fields<'_>, series: Option<Uuid>, actor: Uuid) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO meal_plan (household_id, plan_date, plan_time, food_id, servings, series_id, title, notes, link_url,
                                created_by, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $10) RETURNING id",
    )
    .bind(hh)
    .bind(f.date)
    .bind(f.time)
    .bind(f.food)
    .bind(f.servings)
    .bind(series)
    .bind(f.title)
    .bind(f.notes)
    .bind(f.link)
    .bind(actor)
    .fetch_one(e)
    .await
}

/// Saves one meal if `version` still matches; returns rows changed.
pub async fn update(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid, version: i32, f: &Fields<'_>, actor: Uuid) -> sqlx::Result<u64> {
    sqlx::query(
        "UPDATE meal_plan SET plan_date = $4, plan_time = $5, food_id = $6, servings = $7, title = $8, notes = $9,
                link_url = $10, updated_by = $11, version = version + 1
         WHERE id = $1 AND household_id = $2 AND version = $3 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(hh)
    .bind(version)
    .bind(f.date)
    .bind(f.time)
    .bind(f.food)
    .bind(f.servings)
    .bind(f.title)
    .bind(f.notes)
    .bind(f.link)
    .bind(actor)
    .execute(e)
    .await
    .map(|r| r.rows_affected())
}

/// Applies a series-wide edit to one occurrence, keeping its own date.
pub async fn update_occurrence(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid, f: &Fields<'_>, actor: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE meal_plan SET plan_time = $3, food_id = $4, servings = $5, title = $6, notes = $7, link_url = $8,
                updated_by = $9, version = version + 1
         WHERE id = $1 AND household_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(hh)
    .bind(f.time)
    .bind(f.food)
    .bind(f.servings)
    .bind(f.title)
    .bind(f.notes)
    .bind(f.link)
    .bind(actor)
    .execute(e)
    .await
    .map(|_| ())
}

pub async fn soft_delete(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid, actor: Uuid) -> sqlx::Result<u64> {
    sqlx::query("UPDATE meal_plan SET deleted_at = now(), updated_by = $3 WHERE id = $1 AND household_id = $2 AND deleted_at IS NULL")
        .bind(id)
        .bind(hh)
        .bind(actor)
        .execute(e)
        .await
        .map(|r| r.rows_affected())
}

/// Live occurrences of a series on or after `from` (every one when `None`).
pub async fn series_meals(e: impl PgExecutor<'_>, hh: Uuid, series: Uuid, from: Option<NaiveDate>) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT id FROM meal_plan
         WHERE series_id = $1 AND household_id = $2 AND ($3::date IS NULL OR plan_date >= $3) AND deleted_at IS NULL
         ORDER BY plan_date",
    )
    .bind(series)
    .bind(hh)
    .bind(from)
    .fetch_all(e)
    .await
}

pub async fn soft_delete_series(e: impl PgExecutor<'_>, hh: Uuid, series: Uuid, from: Option<NaiveDate>, actor: Uuid) -> sqlx::Result<u64> {
    sqlx::query(
        "UPDATE meal_plan SET deleted_at = now(), updated_by = $4
         WHERE series_id = $1 AND household_id = $2 AND ($3::date IS NULL OR plan_date >= $3) AND deleted_at IS NULL",
    )
    .bind(series)
    .bind(hh)
    .bind(from)
    .bind(actor)
    .execute(e)
    .await
    .map(|r| r.rows_affected())
}

pub async fn delete_extras(e: impl PgExecutor<'_>, meal: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM scheduled_meal_recipes WHERE meal_id = $1").bind(meal).execute(e).await.map(|_| ())
}

pub async fn insert_extra(e: impl PgExecutor<'_>, meal: Uuid, food: Uuid, servings: Option<f64>, sort: i32, actor: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO scheduled_meal_recipes (meal_id, food_id, servings_override, sort_order, created_by, updated_by)
         VALUES ($1, $2, $3, $4, $5, $5)",
    )
    .bind(meal)
    .bind(food)
    .bind(servings)
    .bind(sort)
    .bind(actor)
    .execute(e)
    .await
    .map(|_| ())
}

#[allow(clippy::too_many_arguments)]
pub async fn create_series(
    e: impl PgExecutor<'_>,
    hh: Uuid,
    food: Uuid,
    time: &str,
    servings: f64,
    freq: &str,
    byweekday: &str,
    start: NaiveDate,
    until: NaiveDate,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO meal_series (household_id, food_id, plan_time, servings, freq, byweekday, start_date, until_date)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
    )
    .bind(hh)
    .bind(food)
    .bind(time)
    .bind(servings)
    .bind(freq)
    .bind(byweekday)
    .bind(start)
    .bind(until)
    .fetch_one(e)
    .await
}

pub async fn get_series(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid) -> sqlx::Result<Option<SeriesRow>> {
    sqlx::query_as("SELECT id, freq, byweekday, start_date, until_date FROM meal_series WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(hh)
        .fetch_optional(e)
        .await
}

pub async fn touch_series(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid, food: Uuid, time: &str, servings: f64) -> sqlx::Result<()> {
    sqlx::query("UPDATE meal_series SET food_id = $3, plan_time = $4, servings = $5, version = version + 1 WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(hh)
        .bind(food)
        .bind(time)
        .bind(servings)
        .execute(e)
        .await
        .map(|_| ())
}
