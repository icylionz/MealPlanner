use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{FromRow, PgExecutor};
use uuid::Uuid;

#[derive(Clone, Debug, FromRow)]
pub struct ListSummary {
    pub id: Uuid,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub total: i64,
    pub checked: i64,
}

#[derive(Clone, Debug, FromRow)]
pub struct List {
    pub id: Uuid,
    pub name: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct Item {
    pub id: Uuid,
    pub list_id: Uuid,
    pub list_name: String,
    pub ingredient_id: Option<Uuid>,
    pub name: String,
    pub amount: f64,
    pub unit: String,
    pub variant_text: String,
    pub note: String,
    pub cost: Option<f64>,
    pub cost_recorded_at: Option<DateTime<Utc>>,
    pub checked: bool,
    pub source_type: String,
}

pub struct NewItem<'a> {
    pub list: Uuid,
    pub ingredient: Option<Uuid>,
    pub name: &'a str,
    pub amount: f64,
    pub unit: &'a str,
    pub variant: &'a str,
    pub note: &'a str,
    pub source_type: &'a str,
    pub actor: Uuid,
}

pub struct ItemUpdate<'a> {
    pub name: &'a str,
    pub amount: f64,
    pub unit: &'a str,
    pub variant: &'a str,
    pub note: &'a str,
    pub cost: Option<f64>,
    pub cost_recorded_at: Option<DateTime<Utc>>,
    pub actor: Uuid,
}

pub struct NewSource<'a> {
    pub item: Uuid,
    pub meal: Option<Uuid>,
    pub recipe: Uuid,
    pub line: Option<Uuid>,
    pub amount: f64,
    pub unit: &'a str,
    pub variant: &'a str,
    pub recipe_name: &'a str,
}

#[derive(Clone, Debug, FromRow)]
pub struct SourceRow {
    pub plan_date: Option<NaiveDate>,
    pub meal_title: Option<String>,
    pub meal_food_name: Option<String>,
    pub recipe_name: Option<String>,
    pub line_recipe_name: String,
    pub quantity_contributed: f64,
    pub unit_contributed: String,
    pub variant_text: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct Meal {
    pub id: Uuid,
    pub plan_date: NaiveDate,
    pub plan_time: String,
    pub food_id: Uuid,
    pub food_name: String,
    pub servings: f64,
    pub title: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct Extra {
    pub meal_id: Uuid,
    pub food_id: Uuid,
    pub servings_override: Option<f64>,
}

pub async fn lists(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<ListSummary>> {
    sqlx::query_as(
        "SELECT l.id, l.name, l.created_at, count(i.id) AS total, count(i.id) FILTER (WHERE i.checked) AS checked
         FROM grocery_lists l LEFT JOIN grocery_items i ON i.list_id = l.id AND i.deleted_at IS NULL
         WHERE l.household_id = $1 AND l.deleted_at IS NULL
         GROUP BY l.id ORDER BY l.created_at DESC, l.id",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn list(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid) -> sqlx::Result<Option<List>> {
    sqlx::query_as("SELECT id, name FROM grocery_lists WHERE id = $1 AND household_id = $2 AND deleted_at IS NULL")
        .bind(id)
        .bind(hh)
        .fetch_optional(e)
        .await
}

pub async fn create_list(e: impl PgExecutor<'_>, hh: Uuid, name: &str, actor: Uuid) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO grocery_lists (household_id, name, created_by, updated_by) VALUES ($1, $2, $3, $3) RETURNING id",
    )
    .bind(hh)
    .bind(name)
    .bind(actor)
    .fetch_one(e)
    .await
}

/// Returns false when no live list matched.
pub async fn rename_list(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid, name: &str, actor: Uuid) -> sqlx::Result<bool> {
    sqlx::query(
        "UPDATE grocery_lists SET name = $3, updated_by = $4 WHERE id = $1 AND household_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(hh)
    .bind(name)
    .bind(actor)
    .execute(e)
    .await
    .map(|r| r.rows_affected() > 0)
}

pub async fn delete_list(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid, actor: Uuid) -> sqlx::Result<bool> {
    sqlx::query(
        "UPDATE grocery_lists SET deleted_at = now(), updated_by = $3
         WHERE id = $1 AND household_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(hh)
    .bind(actor)
    .execute(e)
    .await
    .map(|r| r.rows_affected() > 0)
}

const ITEM_COLS: &str = "i.id, i.list_id, l.name AS list_name, i.ingredient_id, i.name, i.amount, i.unit, i.variant_text,
    i.note, i.cost, i.cost_recorded_at, i.checked, i.source_type";

/// Live items of a list the caller has already checked belongs to the household.
pub async fn items(e: impl PgExecutor<'_>, list: Uuid) -> sqlx::Result<Vec<Item>> {
    sqlx::query_as(&format!(
        "SELECT {ITEM_COLS} FROM grocery_items i JOIN grocery_lists l ON l.id = i.list_id
         WHERE i.list_id = $1 AND i.deleted_at IS NULL ORDER BY i.sort_order, i.id"
    ))
    .bind(list)
    .fetch_all(e)
    .await
}

/// A live item on a live list of the household.
pub async fn item(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid) -> sqlx::Result<Option<Item>> {
    sqlx::query_as(&format!(
        "SELECT {ITEM_COLS} FROM grocery_items i JOIN grocery_lists l ON l.id = i.list_id
         WHERE i.id = $1 AND l.household_id = $2 AND i.deleted_at IS NULL AND l.deleted_at IS NULL"
    ))
    .bind(id)
    .bind(hh)
    .fetch_optional(e)
    .await
}

pub async fn create_item(e: impl PgExecutor<'_>, n: &NewItem<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO grocery_items (list_id, ingredient_id, name, amount, unit, variant_text, note, sort_order,
                                    source_type, created_by, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7,
                 (SELECT coalesce(max(sort_order), 0) + 1 FROM grocery_items WHERE list_id = $1), $8, $9, $9)
         RETURNING id",
    )
    .bind(n.list)
    .bind(n.ingredient)
    .bind(n.name)
    .bind(n.amount)
    .bind(n.unit)
    .bind(n.variant)
    .bind(n.note)
    .bind(n.source_type)
    .bind(n.actor)
    .fetch_one(e)
    .await
}

/// Tops up a line; `note` is kept only when the line has none.
pub async fn add_amount(e: impl PgExecutor<'_>, id: Uuid, amount: f64, note: &str, actor: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE grocery_items SET amount = amount + $2, note = CASE WHEN note = '' THEN $3 ELSE note END, updated_by = $4
         WHERE id = $1",
    )
    .bind(id)
    .bind(amount)
    .bind(note)
    .bind(actor)
    .execute(e)
    .await
    .map(|_| ())
}

pub async fn update_item(e: impl PgExecutor<'_>, id: Uuid, u: &ItemUpdate<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE grocery_items SET name = $2, amount = $3, unit = $4, variant_text = $5, note = $6, cost = $7,
                cost_recorded_at = $8, updated_by = $9
         WHERE id = $1",
    )
    .bind(id)
    .bind(u.name)
    .bind(u.amount)
    .bind(u.unit)
    .bind(u.variant)
    .bind(u.note)
    .bind(u.cost)
    .bind(u.cost_recorded_at)
    .bind(u.actor)
    .execute(e)
    .await
    .map(|_| ())
}

pub async fn set_amount(e: impl PgExecutor<'_>, id: Uuid, amount: f64, unit: &str, actor: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE grocery_items SET amount = $2, unit = $3, updated_by = $4 WHERE id = $1")
        .bind(id)
        .bind(amount)
        .bind(unit)
        .bind(actor)
        .execute(e)
        .await
        .map(|_| ())
}

pub async fn set_checked(e: impl PgExecutor<'_>, id: Uuid, checked: bool, actor: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE grocery_items SET checked = $2, updated_by = $3 WHERE id = $1")
        .bind(id)
        .bind(checked)
        .bind(actor)
        .execute(e)
        .await
        .map(|_| ())
}

pub async fn delete_item(e: impl PgExecutor<'_>, id: Uuid, actor: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE grocery_items SET deleted_at = now(), updated_by = $2 WHERE id = $1")
        .bind(id)
        .bind(actor)
        .execute(e)
        .await
        .map(|_| ())
}

pub async fn insert_source(e: impl PgExecutor<'_>, s: &NewSource<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO grocery_item_sources (grocery_item_id, scheduled_meal_id, recipe_id, recipe_ingredient_line_id,
                                           quantity_contributed, unit_contributed, variant_text, line_recipe_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(s.item)
    .bind(s.meal)
    .bind(s.recipe)
    .bind(s.line)
    .bind(s.amount)
    .bind(s.unit)
    .bind(s.variant)
    .bind(s.recipe_name)
    .execute(e)
    .await
    .map(|_| ())
}

/// Joins ignore soft deletes on purpose: provenance stays readable (FR12 AC5).
pub async fn sources(e: impl PgExecutor<'_>, item: Uuid) -> sqlx::Result<Vec<SourceRow>> {
    sqlx::query_as(
        "SELECT m.plan_date, m.title AS meal_title, mf.name AS meal_food_name, rf.name AS recipe_name,
                s.line_recipe_name, s.quantity_contributed, s.unit_contributed, s.variant_text
         FROM grocery_item_sources s
         LEFT JOIN meal_plan m ON m.id = s.scheduled_meal_id
         LEFT JOIN foods mf ON mf.id = m.food_id
         LEFT JOIN foods rf ON rf.id = s.recipe_id
         WHERE s.grocery_item_id = $1
         ORDER BY m.plan_date NULLS LAST, m.plan_time, s.id",
    )
    .bind(item)
    .fetch_all(e)
    .await
}

/// The density of a household food, for unit conversion.
pub async fn density(e: impl PgExecutor<'_>, hh: Uuid, food: Uuid) -> sqlx::Result<Option<f64>> {
    sqlx::query_scalar("SELECT density_g_per_ml FROM foods WHERE id = $1 AND household_id = $2")
        .bind(food)
        .bind(hh)
        .fetch_optional(e)
        .await
        .map(Option::flatten)
}

const MEAL_COLS: &str = "m.id, m.plan_date, m.plan_time, m.food_id, f.name AS food_name, m.servings, m.title";

/// Live meals between two dates, inclusive, in order.
pub async fn meals_range(e: impl PgExecutor<'_>, hh: Uuid, from: NaiveDate, to: NaiveDate) -> sqlx::Result<Vec<Meal>> {
    sqlx::query_as(&format!(
        "SELECT {MEAL_COLS} FROM meal_plan m JOIN foods f ON f.id = m.food_id
         WHERE m.household_id = $1 AND m.deleted_at IS NULL AND m.plan_date BETWEEN $2 AND $3
         ORDER BY m.plan_date, m.plan_time, m.id"
    ))
    .bind(hh)
    .bind(from)
    .bind(to)
    .fetch_all(e)
    .await
}

pub async fn meal(e: impl PgExecutor<'_>, hh: Uuid, id: Uuid) -> sqlx::Result<Option<Meal>> {
    sqlx::query_as(&format!(
        "SELECT {MEAL_COLS} FROM meal_plan m JOIN foods f ON f.id = m.food_id
         WHERE m.id = $1 AND m.household_id = $2 AND m.deleted_at IS NULL"
    ))
    .bind(id)
    .bind(hh)
    .fetch_optional(e)
    .await
}

/// Live meals from `from` on, for the generation picker.
pub async fn upcoming_meals(e: impl PgExecutor<'_>, hh: Uuid, from: NaiveDate, limit: i64) -> sqlx::Result<Vec<Meal>> {
    sqlx::query_as(&format!(
        "SELECT {MEAL_COLS} FROM meal_plan m JOIN foods f ON f.id = m.food_id
         WHERE m.household_id = $1 AND m.deleted_at IS NULL AND m.plan_date >= $2
         ORDER BY m.plan_date, m.plan_time, m.id LIMIT $3"
    ))
    .bind(hh)
    .bind(from)
    .bind(limit)
    .fetch_all(e)
    .await
}

/// Additional recipes of the given meals.
pub async fn extras(e: impl PgExecutor<'_>, meals: &[Uuid]) -> sqlx::Result<Vec<Extra>> {
    sqlx::query_as(
        "SELECT meal_id, food_id, servings_override FROM scheduled_meal_recipes
         WHERE meal_id = ANY($1) ORDER BY meal_id, sort_order, id",
    )
    .bind(meals)
    .fetch_all(e)
    .await
}
