//! Live grocery lists: list and item editing, ticking off, and generating
//! aggregated ingredients from meals or foods with source traceability.

use std::collections::HashMap;
use std::time::Instant;

use chrono::{NaiveDate, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::catalog::{Agg, Catalog, Leaf};
use super::{Error, Metrics, Result, fold, invalid};
use crate::store::grocery::{self as store, Item, ItemUpdate, List, ListSummary, NewItem, NewSource};
use crate::units;

pub const GENERATED_LIST: &str = "Generated list";
/// Notes written by aggregation start with this; the UI flags such lines.
pub const REVIEW_PREFIX: &str = "Check the amounts";

pub fn needs_review(item: &Item) -> bool {
    item.note.starts_with(REVIEW_PREFIX)
}

pub struct ListView {
    pub list: List,
    pub open: Vec<Item>,
    pub done: Vec<Item>,
    /// Each ingredient's first tag, alphabetically, for grouping.
    pub tags: HashMap<Uuid, String>,
}

/// One contribution to a grocery line: why it is on the list.
pub struct Source {
    /// Meal title or its primary food; "" when not from a meal.
    pub meal: String,
    pub meal_date: Option<NaiveDate>,
    pub recipe: String,
    pub amount: f64,
    pub unit: String,
    pub variant: String,
}

pub struct ItemView {
    pub item: Item,
    pub sources: Vec<Source>,
    /// Units the line can be converted to.
    pub targets: Vec<&'static str>,
}

/// An owner's edit of a line. `cost` is the total paid for `amount` `unit`.
pub struct ItemEdit<'a> {
    pub name: &'a str,
    pub amount: f64,
    pub unit: &'a str,
    pub variant: &'a str,
    pub note: &'a str,
    pub cost: Option<f64>,
}

/// What to generate ingredients from (FR11).
pub enum Target {
    Range { from: Option<NaiveDate>, to: Option<NaiveDate> },
    Meal(Option<Uuid>),
    /// A food by id or name, at `servings`.
    Food { food: String, servings: Option<f64> },
}

pub async fn lists(db: &PgPool, hh: Uuid) -> Result<Vec<ListSummary>> {
    Ok(store::lists(db, hh).await?)
}

pub async fn list(db: &PgPool, hh: Uuid, id: Uuid) -> Result<ListView> {
    let list = store::list(db, hh, id).await?.ok_or(Error::NotFound)?;
    let (done, open) = store::items(db, id).await?.into_iter().partition(|i| i.checked);
    let mut tags = HashMap::new();
    // Sorted by tag, so the first one per food wins.
    for t in crate::store::foods::tags(db, hh).await? {
        tags.entry(t.food_id).or_insert(t.text);
    }
    Ok(ListView { list, open, done, tags })
}

fn list_name(name: &str) -> Result<&str> {
    match name.trim() {
        "" => invalid("Give the list a name"),
        n => Ok(n),
    }
}

pub async fn create_list(db: &PgPool, hh: Uuid, actor: Uuid, name: &str) -> Result<Uuid> {
    Ok(store::create_list(db, hh, list_name(name)?, actor).await?)
}

pub async fn rename_list(db: &PgPool, hh: Uuid, actor: Uuid, id: Uuid, name: &str) -> Result<()> {
    if store::rename_list(db, hh, id, list_name(name)?, actor).await? { Ok(()) } else { Err(Error::NotFound) }
}

pub async fn delete_list(db: &PgPool, hh: Uuid, actor: Uuid, id: Uuid) -> Result<()> {
    if store::delete_list(db, hh, id, actor).await? { Ok(()) } else { Err(Error::NotFound) }
}

/// Adds a hand-written line. A name matching a catalog food links to it so
/// its cost can feed estimates.
pub async fn add_item(db: &PgPool, hh: Uuid, actor: Uuid, list: Uuid, name: &str, amount: Option<f64>, unit: &str) -> Result<()> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return invalid("What do you need? Type an item name");
    }
    let amount = amount.unwrap_or(0.0);
    if amount < 0.0 {
        return invalid("The amount can't be negative");
    }
    store::list(db, hh, list).await?.ok_or(Error::NotFound)?;
    let cat = Catalog::load(db, hh).await?;
    let mut unit = units::normalize(unit);
    let (ingredient, name) = match cat.find(&name) {
        Some(f) => {
            if amount > 0.0 && unit.is_empty() {
                unit = f.unit.clone();
            }
            (Some(f.id), f.name.clone())
        }
        None => (None, name),
    };
    let n = NewItem {
        list,
        ingredient,
        name: &name,
        amount,
        unit: &unit,
        variant: "",
        note: "",
        source_type: "adhoc",
        actor,
    };
    store::create_item(db, &n).await?;
    Ok(())
}

async fn density(db: &PgPool, hh: Uuid, item: &Item) -> Result<Option<f64>> {
    Ok(match item.ingredient_id {
        Some(f) => store::density(db, hh, f).await?,
        None => None,
    })
}

pub async fn item(db: &PgPool, hh: Uuid, id: Uuid) -> Result<ItemView> {
    let item = store::item(db, hh, id).await?.ok_or(Error::NotFound)?;
    let sources = store::sources(db, id)
        .await?
        .into_iter()
        .map(|r| Source {
            meal: r.meal_title.filter(|t| !t.is_empty()).or(r.meal_food_name).unwrap_or_default(),
            meal_date: r.plan_date,
            recipe: if r.line_recipe_name.is_empty() { r.recipe_name.unwrap_or_default() } else { r.line_recipe_name },
            amount: r.quantity_contributed,
            unit: r.unit_contributed,
            variant: r.variant_text,
        })
        .collect();
    let targets = units::targets(&item.unit, density(db, hh, &item).await?);
    Ok(ItemView { item, sources, targets })
}

/// Edits a line on its list only; source foods and meals are untouched.
pub async fn update_item(db: &PgPool, hh: Uuid, actor: Uuid, id: Uuid, e: &ItemEdit<'_>) -> Result<()> {
    let name = e.name.trim();
    if name.is_empty() {
        return invalid("Give the item a name");
    }
    if e.amount < 0.0 || !e.amount.is_finite() {
        return invalid("The amount can't be negative");
    }
    if e.cost.is_some_and(|c| c < 0.0 || !c.is_finite()) {
        return invalid("The cost can't be negative");
    }
    let unit = units::normalize(e.unit);
    let mut tx = db.begin().await?;
    let cur = store::item(&mut *tx, hh, id).await?.ok_or(Error::NotFound)?;
    // The cost date moves only when what was paid, or what it paid for, changes.
    let recorded = match e.cost {
        None => None,
        Some(c) if cur.cost != Some(c) || cur.amount != e.amount || cur.unit != unit || cur.cost_recorded_at.is_none() => {
            Some(Utc::now())
        }
        Some(_) => cur.cost_recorded_at,
    };
    let u = ItemUpdate {
        name,
        amount: e.amount,
        unit: &unit,
        variant: e.variant.trim(),
        note: e.note.trim(),
        cost: e.cost,
        cost_recorded_at: recorded,
        actor,
    };
    store::update_item(&mut *tx, id, &u).await?;
    tx.commit().await?;
    Ok(())
}

/// Sets what was paid for a line as it stands; `None` clears it. Returns the list.
pub async fn set_cost(db: &PgPool, hh: Uuid, actor: Uuid, id: Uuid, cost: Option<f64>) -> Result<Uuid> {
    let cur = store::item(db, hh, id).await?.ok_or(Error::NotFound)?;
    let edit = ItemEdit {
        name: &cur.name,
        amount: cur.amount,
        unit: &cur.unit,
        variant: &cur.variant_text,
        note: &cur.note,
        cost,
    };
    update_item(db, hh, actor, id, &edit).await?;
    Ok(cur.list_id)
}

/// Re-expresses a line in another unit, using the food's density for volume
/// to weight. It refuses rather than guesses.
pub async fn convert_item(db: &PgPool, hh: Uuid, actor: Uuid, id: Uuid, to: &str) -> Result<()> {
    let cur = store::item(db, hh, id).await?.ok_or(Error::NotFound)?;
    let to = units::normalize(to);
    let Ok(amount) = units::convert(cur.amount, &cur.unit, &to, density(db, hh, &cur).await?) else {
        return invalid(format!(
            "{} can't be converted to {to} here. Set a density on the food to convert between volume and weight",
            cur.name
        ));
    };
    Ok(store::set_amount(db, id, amount, &to, actor).await?)
}

/// The one grocery change every household member may make. Returns the list.
pub async fn set_checked(db: &PgPool, hh: Uuid, actor: Uuid, id: Uuid, checked: bool) -> Result<Uuid> {
    let cur = store::item(db, hh, id).await?.ok_or(Error::NotFound)?;
    store::set_checked(db, id, checked, actor).await?;
    Ok(cur.list_id)
}

/// Soft-deletes a line. Returns its list.
pub async fn delete_item(db: &PgPool, hh: Uuid, actor: Uuid, id: Uuid) -> Result<Uuid> {
    let cur = store::item(db, hh, id).await?.ok_or(Error::NotFound)?;
    store::delete_item(db, id, actor).await?;
    Ok(cur.list_id)
}

/// Upcoming meals for the generation picker, plus `with` if it is elsewhere.
pub async fn meal_choices(db: &PgPool, hh: Uuid, today: NaiveDate, with: Option<Uuid>) -> Result<Vec<store::Meal>> {
    let mut meals = store::upcoming_meals(db, hh, today, 200).await?;
    if let Some(id) = with.filter(|id| !meals.iter().any(|m| m.id == *id))
        && let Some(m) = store::meal(db, hh, id).await?
    {
        meals.insert(0, m);
    }
    Ok(meals)
}

/// Expands meals into leaves: the primary food at the meal's servings plus
/// each additional recipe at its override or the meal's servings (FR5, FR11 AC2).
async fn meal_leaves(db: &mut sqlx::PgConnection, cat: &Catalog, meals: &[store::Meal]) -> Result<Vec<Leaf>> {
    let ids: Vec<Uuid> = meals.iter().map(|m| m.id).collect();
    let extras = store::extras(&mut *db, &ids).await?;
    let mut out = vec![];
    for m in meals {
        let mut leaves = cat.expand(m.food_id, m.servings);
        for e in extras.iter().filter(|e| e.meal_id == m.id) {
            leaves.extend(cat.expand(e.food_id, e.servings_override.unwrap_or(m.servings)));
        }
        out.extend(leaves.into_iter().map(|l| Leaf { meal_id: Some(m.id), ..l }));
    }
    Ok(out)
}

/// An open generated line on the list that `a` can top up, and `a`'s amount
/// in that line's unit. Checked or priced lines are left alone.
fn merge_target(existing: &[Item], a: &Agg, density: Option<f64>) -> Option<(Uuid, f64)> {
    existing
        .iter()
        .filter(|e| {
            e.source_type == "generated"
                && e.ingredient_id == Some(a.food_id)
                && !e.checked
                && e.cost.is_none()
                && fold(&e.variant_text) == fold(&a.variant)
        })
        .find_map(|e| units::convert(a.amount, &a.unit, &e.unit, density).ok().map(|v| (e.id, v)))
}

/// Adds aggregated ingredients to a live list (a new "Generated list" when
/// `list` is None). Returns the list and how many lines were added or topped up.
pub async fn generate(
    db: &PgPool,
    metrics: &Metrics,
    hh: Uuid,
    actor: Uuid,
    what: Target,
    list: Option<Uuid>,
) -> Result<(Uuid, usize)> {
    let start = Instant::now();
    let r = generate_tx(db, hh, actor, what, list).await;
    metrics.add("grocery_generation_seconds_sum", start.elapsed().as_secs_f64());
    metrics.inc("grocery_generation_seconds_count");
    if let Err(e) = &r
        && !matches!(e, Error::Invalid(_))
    {
        tracing::error!(household = %hh, error = ?e, "grocery generation failed");
        metrics.inc("grocery_generation_failures_total");
    }
    r
}

async fn generate_tx(db: &PgPool, hh: Uuid, actor: Uuid, what: Target, list: Option<Uuid>) -> Result<(Uuid, usize)> {
    let cat = Catalog::load(db, hh).await?;
    let mut tx = db.begin().await?;
    let leaves = match what {
        Target::Range { from, to } => {
            let (Some(from), Some(to)) = (from, to) else {
                return invalid("Choose a start date and an end date");
            };
            if to < from {
                return invalid("The end date can't be before the start date");
            }
            let meals = store::meals_range(&mut *tx, hh, from, to).await?;
            if meals.is_empty() {
                return invalid("There are no meals planned between those dates");
            }
            meal_leaves(&mut tx, &cat, &meals).await?
        }
        Target::Meal(id) => {
            let meal = match id {
                Some(id) => store::meal(&mut *tx, hh, id).await?,
                None => None,
            };
            let Some(meal) = meal else { return invalid("Choose a planned meal") };
            meal_leaves(&mut tx, &cat, &[meal]).await?
        }
        Target::Food { food, servings } => {
            let f = food.trim().parse::<Uuid>().ok().and_then(|id| cat.get(id)).or_else(|| cat.find(&food));
            let Some(f) = f.filter(|f| !f.deleted) else { return invalid("Choose a food from the catalog") };
            let Some(servings) = servings.filter(|s| *s > 0.0) else { return invalid("Servings must be above zero") };
            cat.expand(f.id, servings)
        }
    };
    let aggs = cat.aggregate(leaves);
    if aggs.is_empty() {
        return invalid("Nothing to add: those recipes have no ingredients yet");
    }

    let (list, existing) = match list {
        Some(id) => {
            if store::list(&mut *tx, hh, id).await?.is_none() {
                return invalid("That list isn't available any more");
            }
            (id, store::items(&mut *tx, id).await?)
        }
        None => (store::create_list(&mut *tx, hh, GENERATED_LIST, actor).await?, vec![]),
    };

    for a in &aggs {
        let density = cat.get(a.food_id).and_then(|f| f.density);
        let item = match merge_target(&existing, a, density) {
            Some((id, amount)) => {
                store::add_amount(&mut *tx, id, amount, &a.review, actor).await?;
                id
            }
            None => {
                let n = NewItem {
                    list,
                    ingredient: Some(a.food_id),
                    name: &a.name,
                    amount: a.amount,
                    unit: &a.unit,
                    variant: &a.variant,
                    note: &a.review,
                    source_type: "generated",
                    actor,
                };
                store::create_item(&mut *tx, &n).await?
            }
        };
        for s in &a.sources {
            let src = NewSource {
                item,
                meal: s.meal_id,
                recipe: s.recipe_id,
                line: s.line_id,
                amount: s.amount,
                unit: &s.unit,
                variant: &s.variant,
                recipe_name: &s.recipe_name,
            };
            store::insert_source(&mut *tx, &src).await?;
        }
    }
    tx.commit().await?;
    Ok((list, aggs.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(food: Uuid, amount: f64, unit: &str) -> Item {
        Item {
            id: Uuid::new_v4(),
            list_id: Uuid::nil(),
            list_name: String::new(),
            ingredient_id: Some(food),
            name: "Milk".into(),
            amount,
            unit: unit.into(),
            variant_text: String::new(),
            note: String::new(),
            cost: None,
            cost_recorded_at: None,
            checked: false,
            source_type: "generated".into(),
        }
    }

    fn agg(food: Uuid, amount: f64, unit: &str, variant: &str) -> Agg {
        Agg {
            food_id: food,
            name: "Milk".into(),
            variant: variant.into(),
            amount,
            unit: unit.into(),
            review: String::new(),
            sources: vec![],
        }
    }

    #[test]
    fn merges_into_convertible_open_generated_line() {
        let milk = Uuid::new_v4();
        let line = item(milk, 500.0, "ml");
        let (id, v) = merge_target(std::slice::from_ref(&line), &agg(milk, 1.0, "l", ""), None).unwrap();
        assert_eq!(id, line.id);
        assert!((v - 1000.0).abs() < 1e-9);
        // weight needs a density to merge into a volume line
        assert!(merge_target(std::slice::from_ref(&line), &agg(milk, 100.0, "g", ""), None).is_none());
        assert!(merge_target(std::slice::from_ref(&line), &agg(milk, 103.0, "g", ""), Some(1.03)).is_some());
    }

    #[test]
    fn skips_other_variants_foods_and_closed_lines() {
        let milk = Uuid::new_v4();
        let a = agg(milk, 1.0, "ml", " Warm ");
        let mut line = item(milk, 1.0, "ml");
        assert!(merge_target(std::slice::from_ref(&line), &a, None).is_none());
        line.variant_text = "warm".into();
        assert!(merge_target(std::slice::from_ref(&line), &a, None).is_some());
        for change in [
            |i: &mut Item| i.checked = true,
            |i: &mut Item| i.cost = Some(1.0),
            |i: &mut Item| i.source_type = "adhoc".into(),
            |i: &mut Item| i.ingredient_id = Some(Uuid::new_v4()),
        ] {
            let mut l = line.clone();
            change(&mut l);
            assert!(merge_target(&[l], &a, None).is_none());
        }
    }
}
