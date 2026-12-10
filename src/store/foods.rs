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
