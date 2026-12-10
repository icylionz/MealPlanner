use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgExecutor};
use uuid::Uuid;

#[derive(Clone, Debug, FromRow)]
pub struct FoodRow {
    pub id: Uuid,
    pub household_id: Uuid,
    pub name: String,
    pub description: String,
    pub prep_time_min: i32,
    pub cook_time_min: i32,
    pub servings: f64,
    pub yield_amount: Option<f64>,
    pub default_unit: String,
    pub density_g_per_ml: Option<f64>,
    pub density_source: String,
    pub source_url: String,
    pub source_last_imported_at: Option<DateTime<Utc>>,
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, FromRow)]
pub struct ComponentRow {
    pub id: Uuid,
    pub parent_food_id: Uuid,
    pub child_food_id: Uuid,
    pub amount: f64,
    pub unit: String,
    pub variant_text: String,
    pub sort_order: i32,
}

#[derive(Clone, Debug, FromRow)]
pub struct FoodText {
    pub food_id: Uuid,
    pub text: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct CostRow {
    pub ingredient_id: Uuid,
    pub cost: f64,
    pub amount: f64,
    pub unit: String,
}

const FOOD_COLS: &str = "id, household_id, name, description, prep_time_min, cook_time_min, servings, yield_amount,
    default_unit, density_g_per_ml, density_source, source_url, source_last_imported_at, version,
    created_at, updated_at, deleted_at";

/// Every food in the household, soft-deleted ones included, so historical
/// references stay readable.
pub async fn list(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<FoodRow>> {
    sqlx::query_as(&format!("SELECT {FOOD_COLS} FROM foods WHERE household_id = $1 ORDER BY lower(name), id"))
        .bind(hh)
        .fetch_all(e)
        .await
}

pub async fn components(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<ComponentRow>> {
    sqlx::query_as(
        "SELECT c.id, c.parent_food_id, c.child_food_id, c.amount, c.unit, c.variant_text, c.sort_order
         FROM food_components c JOIN foods f ON f.id = c.parent_food_id
         WHERE f.household_id = $1 ORDER BY c.parent_food_id, c.sort_order, c.id",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn aliases(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<FoodText>> {
    sqlx::query_as(
        "SELECT a.food_id, a.alias AS text FROM food_aliases a JOIN foods f ON f.id = a.food_id
         WHERE f.household_id = $1 ORDER BY a.created_at, a.id",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn tags(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<FoodText>> {
    sqlx::query_as(
        "SELECT t.food_id, t.tag AS text FROM food_tags t JOIN foods f ON f.id = t.food_id
         WHERE f.household_id = $1 ORDER BY t.tag",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

/// The most recent recorded cost per food; earlier costs stay on their items.
pub async fn latest_costs(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<CostRow>> {
    sqlx::query_as(
        "SELECT DISTINCT ON (i.ingredient_id) i.ingredient_id, i.cost, i.amount, i.unit
         FROM grocery_items i JOIN grocery_lists l ON l.id = i.list_id
         WHERE l.household_id = $1 AND i.cost IS NOT NULL AND i.ingredient_id IS NOT NULL
         ORDER BY i.ingredient_id, i.cost_recorded_at DESC NULLS LAST",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

/// A food's method, in order. Empty for foods outside the household.
pub async fn steps(e: impl PgExecutor<'_>, hh: Uuid, food: Uuid) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT s.instruction FROM food_steps s JOIN foods f ON f.id = s.food_id
         WHERE s.food_id = $1 AND f.household_id = $2 ORDER BY s.step_number",
    )
    .bind(food)
    .bind(hh)
    .fetch_all(e)
    .await
}

/// The editable columns of a food, for create and update.
#[derive(Clone, Debug, Default)]
pub struct FoodWrite {
    pub name: String,
    pub description: String,
    pub prep_time_min: i32,
    pub cook_time_min: i32,
    pub servings: f64,
    pub yield_amount: Option<f64>,
    pub default_unit: String,
    pub density_g_per_ml: Option<f64>,
    pub density_source: String,
    pub source_url: String,
    pub source_last_imported_at: Option<DateTime<Utc>>,
}

pub async fn create(e: impl PgExecutor<'_>, hh: Uuid, actor: Uuid, f: &FoodWrite) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO foods (household_id, name, description, prep_time_min, cook_time_min, servings, yield_amount,
             default_unit, density_g_per_ml, density_source, source_url, source_last_imported_at, created_by, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $13) RETURNING id",
    )
    .bind(hh)
    .bind(&f.name)
    .bind(&f.description)
    .bind(f.prep_time_min)
    .bind(f.cook_time_min)
    .bind(f.servings)
    .bind(f.yield_amount)
    .bind(&f.default_unit)
    .bind(f.density_g_per_ml)
    .bind(&f.density_source)
    .bind(&f.source_url)
    .bind(f.source_last_imported_at)
    .bind(actor)
    .fetch_one(e)
    .await
}

/// Updates a live food if `version` is still current; returns rows changed
/// (0 = stale version, deleted or not in the household).
pub async fn update(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid, version: i32, actor: Uuid, f: &FoodWrite) -> sqlx::Result<u64> {
    sqlx::query(
        "UPDATE foods SET name = $4, description = $5, prep_time_min = $6, cook_time_min = $7, servings = $8,
             yield_amount = $9, default_unit = $10, density_g_per_ml = $11, density_source = $12, source_url = $13,
             source_last_imported_at = $14, updated_by = $15, updated_at = now(), version = version + 1
         WHERE id = $1 AND household_id = $2 AND version = $3 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(hh)
    .bind(version)
    .bind(&f.name)
    .bind(&f.description)
    .bind(f.prep_time_min)
    .bind(f.cook_time_min)
    .bind(f.servings)
    .bind(f.yield_amount)
    .bind(&f.default_unit)
    .bind(f.density_g_per_ml)
    .bind(&f.density_source)
    .bind(&f.source_url)
    .bind(f.source_last_imported_at)
    .bind(actor)
    .execute(e)
    .await
    .map(|r| r.rows_affected())
}

pub async fn soft_delete(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid, actor: Uuid) -> sqlx::Result<u64> {
    sqlx::query(
        "UPDATE foods SET deleted_at = now(), updated_by = $3, updated_at = now(), version = version + 1
         WHERE id = $1 AND household_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(hh)
    .bind(actor)
    .execute(e)
    .await
    .map(|r| r.rows_affected())
}

// The child-row writers below take a food id the caller has already checked
// belongs to the household.

pub async fn delete_components(e: impl PgExecutor<'_>, food: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM food_components WHERE parent_food_id = $1").bind(food).execute(e).await.map(|_| ())
}

pub async fn insert_component(
    e: impl PgExecutor<'_>,
    parent: Uuid,
    child: Uuid,
    amount: f64,
    unit: &str,
    variant: &str,
    sort: i32,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO food_components (parent_food_id, child_food_id, amount, unit, variant_text, sort_order)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(parent)
    .bind(child)
    .bind(amount)
    .bind(unit)
    .bind(variant)
    .bind(sort)
    .execute(e)
    .await
    .map(|_| ())
}

pub async fn delete_steps(e: impl PgExecutor<'_>, food: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM food_steps WHERE food_id = $1").bind(food).execute(e).await.map(|_| ())
}

pub async fn insert_step(e: impl PgExecutor<'_>, food: Uuid, n: i32, text: &str) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO food_steps (food_id, step_number, instruction) VALUES ($1, $2, $3)")
        .bind(food)
        .bind(n)
        .bind(text)
        .execute(e)
        .await
        .map(|_| ())
}

pub async fn delete_tags(e: impl PgExecutor<'_>, food: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM food_tags WHERE food_id = $1").bind(food).execute(e).await.map(|_| ())
}

pub async fn insert_tag(e: impl PgExecutor<'_>, food: Uuid, tag: &str) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO food_tags (food_id, tag) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(food)
        .bind(tag)
        .execute(e)
        .await
        .map(|_| ())
}

pub async fn delete_aliases(e: impl PgExecutor<'_>, food: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM food_aliases WHERE food_id = $1").bind(food).execute(e).await.map(|_| ())
}

/// Stamped with `clock_timestamp()` so aliases saved together keep their order.
pub async fn insert_alias(e: impl PgExecutor<'_>, food: Uuid, alias: &str, actor: Uuid) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO food_aliases (food_id, alias, created_by, created_at) VALUES ($1, $2, $3, clock_timestamp())")
        .bind(food)
        .bind(alias)
        .bind(actor)
        .execute(e)
        .await
        .map(|_| ())
}
