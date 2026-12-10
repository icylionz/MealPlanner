//! SQL for JSON export/import: whole-household reads and id-preserving
//! upserts. Every upsert only touches a row whose id already belongs to the
//! same parent; it returns `None` when the id is owned elsewhere, otherwise
//! `Some(true)` for a new row and `Some(false)` for an overwrite.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{FromRow, PgConnection, PgExecutor};
use uuid::Uuid;

#[derive(Clone, Debug, FromRow)]
pub struct StepRow {
    pub food_id: Uuid,
    pub instruction: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct SeriesRow {
    pub id: Uuid,
    pub food_id: Uuid,
    pub plan_time: String,
    pub servings: f64,
    pub freq: String,
    pub byweekday: String,
    pub start_date: NaiveDate,
    pub until_date: NaiveDate,
}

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
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, FromRow)]
pub struct ExtraRow {
    pub meal_id: Uuid,
    pub food_id: Uuid,
    pub servings_override: Option<f64>,
}

#[derive(Clone, Debug, FromRow)]
pub struct ListRow {
    pub id: Uuid,
    pub name: String,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, FromRow)]
pub struct ItemRow {
    pub id: Uuid,
    pub list_id: Uuid,
    pub ingredient_id: Option<Uuid>,
    pub name: String,
    pub amount: f64,
    pub unit: String,
    pub variant_text: String,
    pub note: String,
    pub sort_order: i32,
    pub cost: Option<f64>,
    pub cost_recorded_at: Option<DateTime<Utc>>,
    pub checked: bool,
    pub source_type: String,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, FromRow)]
pub struct SourceRow {
    pub grocery_item_id: Uuid,
    pub scheduled_meal_id: Option<Uuid>,
    pub recipe_id: Option<Uuid>,
    pub recipe_ingredient_line_id: Option<Uuid>,
    pub quantity_contributed: f64,
    pub unit_contributed: String,
    pub variant_text: String,
    pub line_recipe_name: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct SessionRow {
    pub id: Uuid,
    pub name: String,
    pub session_date: NaiveDate,
}

#[derive(Clone, Debug, FromRow)]
pub struct PrepFoodRow {
    pub session_id: Uuid,
    pub food_id: Uuid,
    pub servings: f64,
    pub sort_order: i32,
}

// ---------- reads ----------

pub async fn steps(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<StepRow>> {
    sqlx::query_as(
        "SELECT s.food_id, s.instruction FROM food_steps s JOIN foods f ON f.id = s.food_id
         WHERE f.household_id = $1 ORDER BY s.food_id, s.step_number",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn series(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<SeriesRow>> {
    sqlx::query_as(
        "SELECT id, food_id, plan_time, servings, freq, byweekday, start_date, until_date
         FROM meal_series WHERE household_id = $1 ORDER BY start_date, id",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn meals(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<MealRow>> {
    sqlx::query_as(
        "SELECT id, plan_date, plan_time, food_id, servings, series_id, title, notes, link_url, deleted_at
         FROM meal_plan WHERE household_id = $1 ORDER BY plan_date, plan_time, id",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn extras(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<ExtraRow>> {
    sqlx::query_as(
        "SELECT r.meal_id, r.food_id, r.servings_override FROM scheduled_meal_recipes r
         JOIN meal_plan m ON m.id = r.meal_id WHERE m.household_id = $1 ORDER BY r.meal_id, r.sort_order, r.id",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn lists(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<ListRow>> {
    sqlx::query_as("SELECT id, name, deleted_at FROM grocery_lists WHERE household_id = $1 ORDER BY created_at, id")
        .bind(hh)
        .fetch_all(e)
        .await
}

pub async fn items(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<ItemRow>> {
    sqlx::query_as(
        "SELECT i.id, i.list_id, i.ingredient_id, i.name, i.amount, i.unit, i.variant_text, i.note, i.sort_order,
                i.cost, i.cost_recorded_at, i.checked, i.source_type, i.deleted_at
         FROM grocery_items i JOIN grocery_lists l ON l.id = i.list_id
         WHERE l.household_id = $1 ORDER BY i.list_id, i.sort_order, i.id",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn sources(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<SourceRow>> {
    sqlx::query_as(
        "SELECT s.grocery_item_id, s.scheduled_meal_id, s.recipe_id, s.recipe_ingredient_line_id,
                s.quantity_contributed, s.unit_contributed, s.variant_text, s.line_recipe_name
         FROM grocery_item_sources s JOIN grocery_items i ON i.id = s.grocery_item_id
         JOIN grocery_lists l ON l.id = i.list_id
         WHERE l.household_id = $1 ORDER BY s.grocery_item_id, s.id",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn sessions(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<SessionRow>> {
    sqlx::query_as(
        "SELECT id, name, session_date FROM prep_sessions WHERE household_id = $1 ORDER BY session_date DESC, created_at DESC",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn prep_foods(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<PrepFoodRow>> {
    sqlx::query_as(
        "SELECT m.session_id, m.food_id, m.servings, m.sort_order FROM prep_session_meals m
         JOIN prep_sessions p ON p.id = m.session_id WHERE p.household_id = $1 ORDER BY m.session_id, m.sort_order",
    )
    .bind(hh)
    .fetch_all(e)
    .await
}

pub async fn meal_ids(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT id FROM meal_plan WHERE household_id = $1").bind(hh).fetch_all(e).await
}

pub async fn series_ids(e: impl PgExecutor<'_>, hh: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT id FROM meal_series WHERE household_id = $1").bind(hh).fetch_all(e).await
}

// ---------- foods ----------

pub struct FoodIn<'a> {
    pub id: Uuid,
    pub hh: Uuid,
    pub name: &'a str,
    pub description: &'a str,
    pub prep_min: i32,
    pub cook_min: i32,
    pub servings: f64,
    pub yield_amount: Option<f64>,
    pub unit: &'a str,
    pub density: Option<f64>,
    pub density_source: &'a str,
    pub source_url: &'a str,
    pub imported_at: Option<DateTime<Utc>>,
    pub by: Uuid,
    pub deleted_at: Option<DateTime<Utc>>,
}

pub async fn upsert_food(e: impl PgExecutor<'_>, f: &FoodIn<'_>) -> sqlx::Result<Option<bool>> {
    sqlx::query_scalar(
        "INSERT INTO foods (id, household_id, name, description, prep_time_min, cook_time_min, servings,
                            yield_amount, default_unit, density_g_per_ml, density_source, source_url,
                            source_last_imported_at, created_by, updated_by, deleted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $14, $15)
         ON CONFLICT (id) DO UPDATE
         SET name = EXCLUDED.name, description = EXCLUDED.description,
             prep_time_min = EXCLUDED.prep_time_min, cook_time_min = EXCLUDED.cook_time_min,
             servings = EXCLUDED.servings, yield_amount = EXCLUDED.yield_amount,
             default_unit = EXCLUDED.default_unit, density_g_per_ml = EXCLUDED.density_g_per_ml,
             density_source = EXCLUDED.density_source, source_url = EXCLUDED.source_url,
             source_last_imported_at = EXCLUDED.source_last_imported_at, updated_by = EXCLUDED.updated_by,
             deleted_at = EXCLUDED.deleted_at, updated_at = now(), version = foods.version + 1
         WHERE foods.household_id = EXCLUDED.household_id
         RETURNING (xmax = 0)",
    )
    .bind(f.id)
    .bind(f.hh)
    .bind(f.name)
    .bind(f.description)
    .bind(f.prep_min)
    .bind(f.cook_min)
    .bind(f.servings)
    .bind(f.yield_amount)
    .bind(f.unit)
    .bind(f.density)
    .bind(f.density_source)
    .bind(f.source_url)
    .bind(f.imported_at)
    .bind(f.by)
    .bind(f.deleted_at)
    .fetch_optional(e)
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_component(
    e: impl PgExecutor<'_>,
    id: Uuid,
    parent: Uuid,
    child: Uuid,
    amount: f64,
    unit: &str,
    variant: &str,
    sort: i32,
) -> sqlx::Result<Option<bool>> {
    sqlx::query_scalar(
        "INSERT INTO food_components (id, parent_food_id, child_food_id, amount, unit, variant_text, sort_order)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (id) DO UPDATE
         SET child_food_id = EXCLUDED.child_food_id, amount = EXCLUDED.amount, unit = EXCLUDED.unit,
             variant_text = EXCLUDED.variant_text, sort_order = EXCLUDED.sort_order
         WHERE food_components.parent_food_id = EXCLUDED.parent_food_id
         RETURNING (xmax = 0)",
    )
    .bind(id)
    .bind(parent)
    .bind(child)
    .bind(amount)
    .bind(unit)
    .bind(variant)
    .bind(sort)
    .fetch_optional(e)
    .await
}

pub async fn delete_components_except(e: impl PgExecutor<'_>, parent: Uuid, keep: &[Uuid]) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM food_components WHERE parent_food_id = $1 AND NOT (id = ANY($2))")
        .bind(parent)
        .bind(keep)
        .execute(e)
        .await
        .map(|_| ())
}

/// Replaces a food's steps, tags and aliases with the given ones.
pub async fn replace_food_texts(
    conn: &mut PgConnection,
    food: Uuid,
    steps: &[String],
    tags: &[String],
    aliases: &[String],
    by: Uuid,
) -> sqlx::Result<()> {
    for table in ["food_steps", "food_tags", "food_aliases"] {
        sqlx::query(&format!("DELETE FROM {table} WHERE food_id = $1")).bind(food).execute(&mut *conn).await?;
    }
    sqlx::query(
        "INSERT INTO food_steps (food_id, step_number, instruction)
         SELECT $1, n, s FROM unnest($2::text[]) WITH ORDINALITY AS t (s, n)",
    )
    .bind(food)
    .bind(steps)
    .execute(&mut *conn)
    .await?;
    sqlx::query("INSERT INTO food_tags (food_id, tag) SELECT $1, unnest($2::text[]) ON CONFLICT DO NOTHING")
        .bind(food)
        .bind(tags)
        .execute(&mut *conn)
        .await?;
    sqlx::query("INSERT INTO food_aliases (food_id, alias, created_by) SELECT $1, unnest($2::text[]), $3")
        .bind(food)
        .bind(aliases)
        .bind(by)
        .execute(&mut *conn)
        .await
        .map(|_| ())
}

// ---------- plan ----------

#[allow(clippy::too_many_arguments)]
pub async fn upsert_series(
    e: impl PgExecutor<'_>,
    id: Uuid,
    hh: Uuid,
    food: Uuid,
    time: &str,
    servings: f64,
    freq: &str,
    byweekday: &str,
    start: NaiveDate,
    until: NaiveDate,
) -> sqlx::Result<Option<bool>> {
    sqlx::query_scalar(
        "INSERT INTO meal_series (id, household_id, food_id, plan_time, servings, freq, byweekday, start_date, until_date)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (id) DO UPDATE
         SET food_id = EXCLUDED.food_id, plan_time = EXCLUDED.plan_time, servings = EXCLUDED.servings,
             freq = EXCLUDED.freq, byweekday = EXCLUDED.byweekday, start_date = EXCLUDED.start_date,
             until_date = EXCLUDED.until_date, version = meal_series.version + 1
         WHERE meal_series.household_id = EXCLUDED.household_id
         RETURNING (xmax = 0)",
    )
    .bind(id)
    .bind(hh)
    .bind(food)
    .bind(time)
    .bind(servings)
    .bind(freq)
    .bind(byweekday)
    .bind(start)
    .bind(until)
    .fetch_optional(e)
    .await
}

pub struct MealIn<'a> {
    pub id: Uuid,
    pub hh: Uuid,
    pub date: NaiveDate,
    pub time: &'a str,
    pub food: Uuid,
    pub servings: f64,
    pub series: Option<Uuid>,
    pub title: &'a str,
    pub notes: &'a str,
    pub link: &'a str,
    pub by: Uuid,
    pub deleted_at: Option<DateTime<Utc>>,
}

pub async fn upsert_meal(e: impl PgExecutor<'_>, m: &MealIn<'_>) -> sqlx::Result<Option<bool>> {
    sqlx::query_scalar(
        "INSERT INTO meal_plan (id, household_id, plan_date, plan_time, food_id, servings, series_id, title,
                               notes, link_url, created_by, updated_by, deleted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $11, $12)
         ON CONFLICT (id) DO UPDATE
         SET plan_date = EXCLUDED.plan_date, plan_time = EXCLUDED.plan_time, food_id = EXCLUDED.food_id,
             servings = EXCLUDED.servings, series_id = EXCLUDED.series_id, title = EXCLUDED.title,
             notes = EXCLUDED.notes, link_url = EXCLUDED.link_url, updated_by = EXCLUDED.updated_by,
             deleted_at = EXCLUDED.deleted_at, version = meal_plan.version + 1
         WHERE meal_plan.household_id = EXCLUDED.household_id
         RETURNING (xmax = 0)",
    )
    .bind(m.id)
    .bind(m.hh)
    .bind(m.date)
    .bind(m.time)
    .bind(m.food)
    .bind(m.servings)
    .bind(m.series)
    .bind(m.title)
    .bind(m.notes)
    .bind(m.link)
    .bind(m.by)
    .bind(m.deleted_at)
    .fetch_optional(e)
    .await
}

/// Replaces a meal's additional recipes, in order.
pub async fn replace_extras(conn: &mut PgConnection, meal: Uuid, foods: &[Uuid], servings: &[Option<f64>], by: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM scheduled_meal_recipes WHERE meal_id = $1").bind(meal).execute(&mut *conn).await?;
    sqlx::query(
        "INSERT INTO scheduled_meal_recipes (meal_id, food_id, servings_override, sort_order, created_by, updated_by)
         SELECT $1, f, s, (n - 1)::int, $4, $4 FROM unnest($2::uuid[], $3::float8[]) WITH ORDINALITY AS t (f, s, n)",
    )
    .bind(meal)
    .bind(foods)
    .bind(servings)
    .bind(by)
    .execute(&mut *conn)
    .await
    .map(|_| ())
}

// ---------- grocery ----------

pub async fn upsert_list(e: impl PgExecutor<'_>, id: Uuid, hh: Uuid, name: &str, by: Uuid, deleted_at: Option<DateTime<Utc>>) -> sqlx::Result<Option<bool>> {
    sqlx::query_scalar(
        "INSERT INTO grocery_lists (id, household_id, name, created_by, updated_by, deleted_at)
         VALUES ($1, $2, $3, $4, $4, $5)
         ON CONFLICT (id) DO UPDATE
         SET name = EXCLUDED.name, updated_by = EXCLUDED.updated_by, deleted_at = EXCLUDED.deleted_at
         WHERE grocery_lists.household_id = EXCLUDED.household_id
         RETURNING (xmax = 0)",
    )
    .bind(id)
    .bind(hh)
    .bind(name)
    .bind(by)
    .bind(deleted_at)
    .fetch_optional(e)
    .await
}

pub async fn upsert_item(e: impl PgExecutor<'_>, i: &ItemRow, by: Uuid) -> sqlx::Result<Option<bool>> {
    sqlx::query_scalar(
        "INSERT INTO grocery_items (id, list_id, ingredient_id, name, amount, unit, variant_text, note,
                                   sort_order, cost, cost_recorded_at, checked, source_type, created_by,
                                   updated_by, deleted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $14, $15)
         ON CONFLICT (id) DO UPDATE
         SET ingredient_id = EXCLUDED.ingredient_id, name = EXCLUDED.name, amount = EXCLUDED.amount,
             unit = EXCLUDED.unit, variant_text = EXCLUDED.variant_text, note = EXCLUDED.note,
             sort_order = EXCLUDED.sort_order, cost = EXCLUDED.cost,
             cost_recorded_at = EXCLUDED.cost_recorded_at, checked = EXCLUDED.checked,
             source_type = EXCLUDED.source_type, updated_by = EXCLUDED.updated_by,
             deleted_at = EXCLUDED.deleted_at
         WHERE grocery_items.list_id = EXCLUDED.list_id
         RETURNING (xmax = 0)",
    )
    .bind(i.id)
    .bind(i.list_id)
    .bind(i.ingredient_id)
    .bind(&i.name)
    .bind(i.amount)
    .bind(&i.unit)
    .bind(&i.variant_text)
    .bind(&i.note)
    .bind(i.sort_order)
    .bind(i.cost)
    .bind(i.cost_recorded_at)
    .bind(i.checked)
    .bind(&i.source_type)
    .bind(by)
    .bind(i.deleted_at)
    .fetch_optional(e)
    .await
}

pub async fn delete_sources(e: impl PgExecutor<'_>, item: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM grocery_item_sources WHERE grocery_item_id = $1").bind(item).execute(e).await.map(|_| ())
}

pub async fn insert_source(e: impl PgExecutor<'_>, s: &SourceRow) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO grocery_item_sources (grocery_item_id, scheduled_meal_id, recipe_id, recipe_ingredient_line_id,
                                          quantity_contributed, unit_contributed, variant_text, line_recipe_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(s.grocery_item_id)
    .bind(s.scheduled_meal_id)
    .bind(s.recipe_id)
    .bind(s.recipe_ingredient_line_id)
    .bind(s.quantity_contributed)
    .bind(&s.unit_contributed)
    .bind(&s.variant_text)
    .bind(&s.line_recipe_name)
    .execute(e)
    .await
    .map(|_| ())
}

// ---------- prep ----------

pub async fn upsert_session(e: impl PgExecutor<'_>, id: Uuid, hh: Uuid, name: &str, date: NaiveDate) -> sqlx::Result<Option<bool>> {
    sqlx::query_scalar(
        "INSERT INTO prep_sessions (id, household_id, name, session_date) VALUES ($1, $2, $3, $4)
         ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, session_date = EXCLUDED.session_date
         WHERE prep_sessions.household_id = EXCLUDED.household_id
         RETURNING (xmax = 0)",
    )
    .bind(id)
    .bind(hh)
    .bind(name)
    .bind(date)
    .fetch_optional(e)
    .await
}

pub async fn upsert_prep_food(e: impl PgExecutor<'_>, f: &PrepFoodRow) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO prep_session_meals (session_id, food_id, servings, sort_order) VALUES ($1, $2, $3, $4)
         ON CONFLICT (session_id, food_id) DO UPDATE SET servings = EXCLUDED.servings, sort_order = EXCLUDED.sort_order",
    )
    .bind(f.session_id)
    .bind(f.food_id)
    .bind(f.servings)
    .bind(f.sort_order)
    .execute(e)
    .await
    .map(|_| ())
}
