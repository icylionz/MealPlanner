//! Saving and removing foods: validation, component resolution (new names
//! become ingredients), cycle and depth checks, optimistic locking.

use std::collections::HashMap;

use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use super::catalog::{Catalog, Food, NESTING_WARN_DEPTH};
use super::{Error, Metrics, Result, fold, invalid};
use crate::store::foods::{self as store, FoodWrite};
use crate::units;

/// An attempted save from the food editor or an import review.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FoodInput {
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub aliases: Vec<String>,
    pub servings: f64,
    pub prep_min: i32,
    pub cook_min: i32,
    pub yield_amount: Option<f64>,
    pub unit: String,
    pub density: Option<f64>,
    pub source_url: String,
    /// Stamps `source_last_imported_at` with the time of this save.
    pub imported: bool,
    pub lines: Vec<LineInput>,
    pub steps: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineInput {
    pub amount: f64,
    pub unit: String,
    pub name: String,
    pub variant: String,
}

impl FoodInput {
    /// The current state of a saved food, as editor input.
    pub fn from_food(f: &Food, cat: &Catalog, steps: Vec<String>) -> FoodInput {
        FoodInput {
            name: f.name.clone(),
            description: f.description.clone(),
            tags: f.tags.clone(),
            aliases: f.aliases.clone(),
            servings: f.servings,
            prep_min: f.prep_min,
            cook_min: f.cook_min,
            yield_amount: f.yield_amount,
            unit: f.unit.clone(),
            density: f.density,
            source_url: f.source_url.clone(),
            imported: false,
            lines: f
                .components
                .iter()
                .map(|c| LineInput { amount: c.amount, unit: c.unit.clone(), name: cat.name(c.child_id), variant: c.variant.clone() })
                .collect(),
            steps,
        }
    }
}

pub struct Saved {
    pub id: Uuid,
    /// Set when the recipe nests deeper than `NESTING_WARN_DEPTH` (FR8 AC3).
    pub warning: Option<String>,
}

pub async fn steps(db: &PgPool, hh: Uuid, id: Uuid) -> Result<Vec<String>> {
    Ok(store::steps(db, hh, id).await?)
}

/// Creates a food (`existing` = None) or updates one at the given version.
pub async fn save(
    db: &PgPool,
    metrics: &Metrics,
    hh: Uuid,
    actor: Uuid,
    existing: Option<(Uuid, i32)>,
    mut input: FoodInput,
) -> Result<Saved> {
    let res = save_inner(db, hh, actor, existing, &mut input).await;
    if matches!(res, Err(Error::Conflict)) {
        metrics.inc("edit_conflicts_total{entity=\"food\"}");
    }
    res
}

async fn save_inner(db: &PgPool, hh: Uuid, actor: Uuid, existing: Option<(Uuid, i32)>, input: &mut FoodInput) -> Result<Saved> {
    input.name = squash(&input.name);
    if input.name.is_empty() {
        return invalid("Give the food a name.");
    }
    if !positive(input.servings) {
        input.servings = 1.0;
    }
    if input.prep_min < 0 || input.cook_min < 0 {
        return invalid("Times can't be negative.");
    }
    input.yield_amount = input.yield_amount.filter(|y| positive(*y));
    input.density = input.density.filter(|d| positive(*d));
    input.unit = units::normalize(&input.unit);
    input.source_url = input.source_url.trim().to_string();
    if !valid_url(&input.source_url) {
        return invalid("The source link must start with http:// or https://.");
    }

    let cat = Catalog::load(db, hh).await?;
    let current = match existing {
        Some((id, version)) => {
            let f = cat.get(id).filter(|f| !f.deleted).ok_or(Error::NotFound)?;
            if f.version != version {
                return Err(Error::Conflict);
            }
            Some(f)
        }
        None => None,
    };
    let self_id = current.map(|f| f.id);
    if let Some(other) = cat.find(&input.name)
        && Some(other.id) != self_id
        && fold(&other.name) == fold(&input.name)
    {
        return invalid(format!("You already have a food called {}.", other.name));
    }

    let mut tx = db.begin().await?;
    // Resolve every line to a food; unknown names become new ingredients.
    let mut lines: Vec<(Uuid, &LineInput)> = vec![];
    let mut created: HashMap<String, Uuid> = HashMap::new();
    let mut depth = 0;
    for l in &mut input.lines {
        l.name = squash(&l.name);
        l.unit = units::normalize(&l.unit);
        l.variant = l.variant.trim().to_string();
    }
    for l in input.lines.iter().filter(|l| !l.name.is_empty()) {
        if !positive(l.amount) {
            return invalid(format!("Give {} an amount above zero.", l.name));
        }
        let child = if let Some(f) = cat.find(&l.name) {
            if let Some(id) = self_id {
                if f.id == id {
                    return invalid("A recipe can't contain itself.");
                }
                if cat.reaches(f.id, id) {
                    return invalid(format!("{} already contains this recipe, so adding it would make a loop.", f.name));
                }
            }
            depth = depth.max(cat.depth(f.id));
            f.id
        } else if let Some(&id) = created.get(&fold(&l.name)) {
            id
        } else {
            let unit = if matches!(l.unit.as_str(), "serving" | "batch") { String::new() } else { l.unit.clone() };
            let new = FoodWrite {
                name: l.name.clone(),
                servings: 1.0,
                default_unit: unit,
                density_source: "none".into(),
                ..Default::default()
            };
            let id = store::create(&mut *tx, hh, actor, &new).await?;
            created.insert(fold(&l.name), id);
            id
        };
        lines.push((child, l));
    }
    let warning = (!lines.is_empty() && depth + 1 > NESTING_WARN_DEPTH).then(|| {
        "Saved. This recipe nests other recipes more than three levels deep, so amounts get harder to follow.".to_string()
    });

    let density_source = match (input.density, current) {
        (None, _) => "none",
        (Some(d), Some(f)) if f.density_source == "starter" && f.density == Some(d) => "starter",
        (Some(_), _) => "custom",
    };
    let imported_at = if input.imported { Some(Utc::now()) } else { current.and_then(|f| f.imported_at) };
    let row = FoodWrite {
        name: input.name.clone(),
        description: input.description.trim().to_string(),
        prep_time_min: input.prep_min,
        cook_time_min: input.cook_min,
        servings: input.servings,
        yield_amount: input.yield_amount,
        default_unit: input.unit.clone(),
        density_g_per_ml: input.density,
        density_source: density_source.into(),
        source_url: input.source_url.clone(),
        source_last_imported_at: imported_at,
    };
    let id = match existing {
        None => store::create(&mut *tx, hh, actor, &row).await?,
        Some((id, version)) => {
            if store::update(&mut *tx, hh, id, version, actor, &row).await? == 0 {
                return Err(Error::Conflict);
            }
            id
        }
    };

    store::delete_components(&mut *tx, id).await?;
    for (i, (child, l)) in lines.iter().enumerate() {
        store::insert_component(&mut *tx, id, *child, l.amount, &l.unit, &l.variant, i as i32).await?;
    }
    store::delete_steps(&mut *tx, id).await?;
    for (i, s) in input.steps.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).enumerate() {
        store::insert_step(&mut *tx, id, i as i32 + 1, s).await?;
    }
    store::delete_tags(&mut *tx, id).await?;
    for t in clean_list(&input.tags, true) {
        store::insert_tag(&mut *tx, id, &t).await?;
    }
    store::delete_aliases(&mut *tx, id).await?;
    for a in clean_list(&input.aliases, false) {
        store::insert_alias(&mut *tx, id, &a, actor).await?;
    }
    tx.commit().await?;
    Ok(Saved { id, warning })
}

/// Soft-deletes a food; meals and lists that used it keep its name.
pub async fn delete(db: &PgPool, hh: Uuid, actor: Uuid, id: Uuid) -> Result<()> {
    match store::soft_delete(db, hh, id, actor).await? {
        0 => Err(Error::NotFound),
        _ => Ok(()),
    }
}

/// Splits a comma or line separated field into trimmed, non-blank values.
pub fn split_list(s: &str) -> Vec<String> {
    clean_list(&s.split([',', '\n']).map(str::to_string).collect::<Vec<_>>(), false)
}

/// Trims, drops blanks and de-duplicates case-insensitively.
fn clean_list(items: &[String], lower: bool) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for v in items {
        let v = squash(v);
        let v = if lower { v.to_lowercase() } else { v };
        if !v.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(&v)) {
            out.push(v);
        }
    }
    out
}

fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn valid_url(s: &str) -> bool {
    s.is_empty()
        || ((s.starts_with("http://") || s.starts_with("https://")) && !s.contains(|c: char| c.is_whitespace() || "\"<>".contains(c)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_split_and_dedupe() {
        assert_eq!(split_list(" Scallion, green onion\nscallion,, "), vec!["Scallion", "green onion"]);
        assert_eq!(clean_list(&["Veg".into(), "veg ".into(), "Quick  meal".into()], true), vec!["veg", "quick meal"]);
    }

    #[test]
    fn urls_validate() {
        assert!(valid_url(""));
        assert!(valid_url("https://example.com/r"));
        assert!(!valid_url("javascript:alert(1)"));
        assert!(!valid_url("https://x.com/a b"));
    }
}
