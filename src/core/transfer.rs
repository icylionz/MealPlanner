//! JSON export and import (FR15). The file format matches the Go build
//! (`schema_version` 1) so exports move freely between the two.
//!
//! Merge rules: an entity whose id is new is created; one whose id already
//! exists in this household is overwritten by the file; one whose id belongs
//! to another household is skipped and reported. References to foods, meals
//! or lines the household doesn't have are dropped rather than guessed.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use super::catalog::{Catalog, Component, Food};
use super::{Error, Metrics, Result, invalid, parse_date, valid_time};
use crate::store::foods as fstore;
use crate::store::transfer::{self as store, FoodIn, ItemRow, MealIn, PrepFoodRow, SourceRow};

/// The export format this build writes and reads.
pub const SCHEMA_VERSION: i64 = 1;

/// Sections of an export, in the order they are imported.
pub const SECTIONS: [&str; 4] = ["foods", "plan", "grocery", "prep"];

/// Keeps the known sections named in `values`, in import order.
pub fn pick<'a>(values: impl IntoIterator<Item = &'a str>) -> Vec<&'static str> {
    let chosen: HashSet<&str> = values.into_iter().flat_map(|v| v.split(',')).map(str::trim).collect();
    SECTIONS.into_iter().filter(|s| chosen.contains(s)).collect()
}

pub fn section_name(s: &str) -> &str {
    match s {
        "foods" => "Foods",
        "plan" => "Planned meals",
        "grocery" => "Grocery lists",
        "prep" => "Prep sessions",
        _ => s,
    }
}

fn is_zero(v: &i32) -> bool {
    *v == 0
}

fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Export {
    pub schema_version: i64,
    pub exported_at: Option<DateTime<Utc>>,
    pub household: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub foods: Vec<XFood>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub meal_series: Vec<XSeries>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub meals: Vec<XMeal>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub grocery_lists: Vec<XList>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub prep_sessions: Vec<XSession>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct XFood {
    pub id: Uuid,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub prep_time_min: i32,
    #[serde(skip_serializing_if = "is_zero")]
    pub cook_time_min: i32,
    pub servings: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yield_amount: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub default_unit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub density_g_per_ml: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub density_source: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_last_imported_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<XComponent>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct XComponent {
    pub id: Uuid,
    pub food_id: Uuid,
    pub amount: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub variant_text: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct XSeries {
    pub id: Uuid,
    pub food_id: Uuid,
    pub plan_time: String,
    pub servings: f64,
    pub freq: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub byweekday: String,
    pub start_date: String,
    pub until_date: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct XMeal {
    pub id: Uuid,
    pub plan_date: String,
    pub plan_time: String,
    pub food_id: Uuid,
    pub servings: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_id: Option<Uuid>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub link_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub additional_recipes: Vec<XExtra>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct XExtra {
    pub food_id: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub servings_override: Option<f64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct XList {
    pub id: Uuid,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<XItem>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct XItem {
    pub id: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ingredient_id: Option<Uuid>,
    pub name: String,
    pub amount: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub variant_text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub sort_order: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_recorded_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "is_false")]
    pub checked: bool,
    pub source_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<XSource>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct XSource {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheduled_meal_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe_ingredient_line_id: Option<Uuid>,
    pub quantity_contributed: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit_contributed: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub variant_text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub line_recipe_name: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct XSession {
    pub id: Uuid,
    pub name: String,
    pub session_date: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub foods: Vec<XPrepFood>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct XPrepFood {
    pub food_id: Uuid,
    pub servings: f64,
    pub sort_order: i32,
}

const DATE: &str = "%Y-%m-%d";

/// Builds one full-fidelity document of the chosen sections.
pub async fn export(db: &PgPool, hh: Uuid, household: &str, sections: &[&str]) -> Result<Export> {
    let mut out = Export {
        schema_version: SCHEMA_VERSION,
        exported_at: Some(Utc::now()),
        household: household.to_string(),
        ..Default::default()
    };
    if sections.contains(&"foods") {
        out.foods = fstore::list(db, hh)
            .await?
            .into_iter()
            .map(|f| XFood {
                id: f.id,
                name: f.name,
                description: f.description,
                prep_time_min: f.prep_time_min,
                cook_time_min: f.cook_time_min,
                servings: f.servings,
                yield_amount: f.yield_amount,
                default_unit: f.default_unit,
                density_g_per_ml: f.density_g_per_ml,
                density_source: f.density_source,
                source_url: f.source_url,
                source_last_imported_at: f.source_last_imported_at,
                deleted_at: f.deleted_at,
                ..Default::default()
            })
            .collect();
        let idx: HashMap<Uuid, usize> = out.foods.iter().enumerate().map(|(i, f)| (f.id, i)).collect();
        for c in fstore::components(db, hh).await? {
            out.foods[idx[&c.parent_food_id]].components.push(XComponent {
                id: c.id,
                food_id: c.child_food_id,
                amount: c.amount,
                unit: c.unit,
                variant_text: c.variant_text,
            });
        }
        for a in fstore::aliases(db, hh).await? {
            out.foods[idx[&a.food_id]].aliases.push(a.text);
        }
        for t in fstore::tags(db, hh).await? {
            out.foods[idx[&t.food_id]].tags.push(t.text);
        }
        for s in store::steps(db, hh).await? {
            out.foods[idx[&s.food_id]].steps.push(s.instruction);
        }
    }
    if sections.contains(&"plan") {
        out.meal_series = store::series(db, hh)
            .await?
            .into_iter()
            .map(|r| XSeries {
                id: r.id,
                food_id: r.food_id,
                plan_time: r.plan_time,
                servings: r.servings,
                freq: r.freq,
                byweekday: r.byweekday,
                start_date: r.start_date.format(DATE).to_string(),
                until_date: r.until_date.format(DATE).to_string(),
            })
            .collect();
        out.meals = store::meals(db, hh)
            .await?
            .into_iter()
            .map(|m| XMeal {
                id: m.id,
                plan_date: m.plan_date.format(DATE).to_string(),
                plan_time: m.plan_time,
                food_id: m.food_id,
                servings: m.servings,
                series_id: m.series_id,
                title: m.title,
                notes: m.notes,
                link_url: m.link_url,
                deleted_at: m.deleted_at,
                additional_recipes: vec![],
            })
            .collect();
        let idx: HashMap<Uuid, usize> = out.meals.iter().enumerate().map(|(i, m)| (m.id, i)).collect();
        for e in store::extras(db, hh).await? {
            out.meals[idx[&e.meal_id]].additional_recipes.push(XExtra { food_id: e.food_id, servings_override: e.servings_override });
        }
    }
    if sections.contains(&"grocery") {
        out.grocery_lists = store::lists(db, hh)
            .await?
            .into_iter()
            .map(|l| XList { id: l.id, name: l.name, deleted_at: l.deleted_at, items: vec![] })
            .collect();
        let lidx: HashMap<Uuid, usize> = out.grocery_lists.iter().enumerate().map(|(i, l)| (l.id, i)).collect();
        let mut iidx = HashMap::new();
        for it in store::items(db, hh).await? {
            let l = lidx[&it.list_id];
            iidx.insert(it.id, (l, out.grocery_lists[l].items.len()));
            out.grocery_lists[l].items.push(XItem {
                id: it.id,
                ingredient_id: it.ingredient_id,
                name: it.name,
                amount: it.amount,
                unit: it.unit,
                variant_text: it.variant_text,
                note: it.note,
                sort_order: it.sort_order,
                cost: it.cost,
                cost_recorded_at: it.cost_recorded_at,
                checked: it.checked,
                source_type: it.source_type,
                deleted_at: it.deleted_at,
                sources: vec![],
            });
        }
        for s in store::sources(db, hh).await? {
            let (l, i) = iidx[&s.grocery_item_id];
            out.grocery_lists[l].items[i].sources.push(XSource {
                scheduled_meal_id: s.scheduled_meal_id,
                recipe_id: s.recipe_id,
                recipe_ingredient_line_id: s.recipe_ingredient_line_id,
                quantity_contributed: s.quantity_contributed,
                unit_contributed: s.unit_contributed,
                variant_text: s.variant_text,
                line_recipe_name: s.line_recipe_name,
            });
        }
    }
    if sections.contains(&"prep") {
        out.prep_sessions = store::sessions(db, hh)
            .await?
            .into_iter()
            .map(|p| XSession { id: p.id, name: p.name, session_date: p.session_date.format(DATE).to_string(), foods: vec![] })
            .collect();
        let idx: HashMap<Uuid, usize> = out.prep_sessions.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        for f in store::prep_foods(db, hh).await? {
            out.prep_sessions[idx[&f.session_id]].foods.push(XPrepFood { food_id: f.food_id, servings: f.servings, sort_order: f.sort_order });
        }
    }
    Ok(out)
}

/// What an import did with one section.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SectionReport {
    pub section: &'static str,
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

impl SectionReport {
    fn new(section: &'static str) -> Self {
        SectionReport { section, ..Default::default() }
    }

    /// Counts an upsert outcome; false when the id belongs elsewhere.
    fn tally(&mut self, r: Option<bool>) -> bool {
        match r {
            Some(true) => self.added += 1,
            Some(false) => self.updated += 1,
            None => self.skipped += 1,
        }
        r.is_some()
    }
}

/// The outcome of an import, shown to the owner.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub sections: Vec<SectionReport>,
    /// Skipped or conflicting entities, capped at `MAX_NOTES`.
    pub notes: Vec<String>,
    /// Notes left out past the cap.
    pub more: usize,
}

const MAX_NOTES: usize = 25;

impl Report {
    fn note(&mut self, msg: String) {
        if self.notes.len() < MAX_NOTES { self.notes.push(msg) } else { self.more += 1 }
    }
}

/// Trims, collapses spaces, drops blanks and de-duplicates case-insensitively.
fn clean_list(items: &[String], lower: bool) -> Vec<String> {
    let mut seen = HashSet::new();
    items
        .iter()
        .map(|v| {
            let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
            if lower { v.to_lowercase() } else { v }
        })
        .filter(|v| !v.is_empty() && seen.insert(v.to_lowercase()))
        .collect()
}

fn valid_url(s: &str) -> bool {
    s.is_empty() || ((s.starts_with("http://") || s.starts_with("https://")) && !s.contains([' ', '\t', '\r', '\n', '"', '<', '>']))
}

fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

/// Merges an export into the household in one transaction. Any failure is
/// counted and logged.
pub async fn import(db: &PgPool, metrics: &Metrics, hh: Uuid, actor: Uuid, data: &[u8], sections: &[&str]) -> Result<Report> {
    let r = import_doc(db, hh, actor, data, sections).await;
    if let Err(e) = &r {
        metrics.inc("import_failures_total{kind=\"json\"}");
        tracing::warn!(household = %hh, error = %e, "json import failed");
    }
    r
}

/// Reads the file, refusing anything but this build's schema version.
pub fn parse(data: &[u8]) -> Result<Export> {
    #[derive(Deserialize)]
    struct Head {
        schema_version: Option<i64>,
    }
    let head: Head = serde_json::from_slice(data).map_err(|_| Error::Invalid("That file isn't a Meals export: it isn't valid JSON.".into()))?;
    match head.schema_version {
        None => invalid("That file isn't a Meals export: it has no schema_version."),
        Some(v) if v != SCHEMA_VERSION => invalid(format!(
            "That file uses schema version {v}. This app reads version {SCHEMA_VERSION}, so it can't be imported."
        )),
        Some(_) => serde_json::from_slice(data).map_err(|e| Error::Invalid(format!("That file doesn't match the export format: {e}."))),
    }
}

async fn import_doc(db: &PgPool, hh: Uuid, actor: Uuid, data: &[u8], sections: &[&str]) -> Result<Report> {
    let doc = parse(data)?;
    let mut rep = Report::default();
    let mut tx = db.begin().await?;
    let mut foods: HashSet<Uuid> = fstore::list(&mut *tx, hh).await?.into_iter().map(|f| f.id).collect();

    if sections.contains(&"foods") {
        let mut sr = SectionReport::new("foods");
        let mut ok = HashSet::new();
        for f in &doc.foods {
            let name = f.name.trim();
            let bad_opt = |v: Option<f64>| v.is_some_and(|v| !positive(v));
            if name.is_empty() || !positive(f.servings) || f.prep_time_min < 0 || f.cook_time_min < 0 || bad_opt(f.yield_amount) || bad_opt(f.density_g_per_ml) || !valid_url(&f.source_url) {
                sr.skipped += 1;
                rep.note(format!("Skipped a food with a missing name or invalid values ({})", f.id));
                continue;
            }
            let density_source = match f.density_source.as_str() {
                s @ ("starter" | "custom") => s,
                _ if f.density_g_per_ml.is_some() => "custom",
                _ => "none",
            };
            let r = store::upsert_food(
                &mut *tx,
                &FoodIn {
                    id: f.id,
                    hh,
                    name,
                    description: &f.description,
                    prep_min: f.prep_time_min,
                    cook_min: f.cook_time_min,
                    servings: f.servings,
                    yield_amount: f.yield_amount,
                    unit: &f.default_unit,
                    density: f.density_g_per_ml,
                    density_source,
                    source_url: &f.source_url,
                    imported_at: f.source_last_imported_at,
                    by: actor,
                    deleted_at: f.deleted_at,
                },
            )
            .await?;
            if !sr.tally(r) {
                rep.note(format!("Skipped food {name}: its id belongs to another household"));
                continue;
            }
            ok.insert(f.id);
            foods.insert(f.id);
        }
        for f in doc.foods.iter().filter(|f| ok.contains(&f.id)) {
            let mut keep = vec![];
            for (i, c) in f.components.iter().enumerate() {
                if !foods.contains(&c.food_id) || c.food_id == f.id || !positive(c.amount) {
                    rep.note(format!("Skipped an ingredient line of {}: its food isn't in this household", f.name.trim()));
                    continue;
                }
                let r = store::upsert_component(&mut *tx, c.id, f.id, c.food_id, c.amount, &c.unit, &c.variant_text, i as i32).await?;
                if r.is_none() {
                    rep.note(format!("Skipped an ingredient line of {}: its id belongs to another recipe", f.name.trim()));
                    continue;
                }
                keep.push(c.id);
            }
            store::delete_components_except(&mut *tx, f.id, &keep).await?;
            store::replace_food_texts(&mut tx, f.id, &f.steps, &clean_list(&f.tags, true), &clean_list(&f.aliases, false), actor).await?;
        }
        // A merge can join two acyclic graphs into a loop; refuse the lot.
        let mut all: Vec<Food> = fstore::list(&mut *tx, hh)
            .await?
            .into_iter()
            .map(|r| Food { id: r.id, name: r.name, deleted: r.deleted_at.is_some(), ..Default::default() })
            .collect();
        let pos: HashMap<Uuid, usize> = all.iter().enumerate().map(|(i, f)| (f.id, i)).collect();
        for c in fstore::components(&mut *tx, hh).await? {
            all[pos[&c.parent_food_id]].components.push(Component {
                id: c.id,
                child_id: c.child_food_id,
                amount: c.amount,
                unit: c.unit,
                variant: c.variant_text,
            });
        }
        let cat = Catalog::from_parts(all, HashMap::new());
        for id in &ok {
            if let Some(f) = cat.get(*id)
                && f.components.iter().any(|c| cat.reaches(c.child_id, *id))
            {
                return invalid(format!("Importing this file would make {} contain itself, so nothing was imported.", f.name));
            }
        }
        rep.sections.push(sr);
    }

    let mut meals: HashSet<Uuid> = HashSet::new();
    if sections.contains(&"plan") || sections.contains(&"grocery") {
        meals = store::meal_ids(&mut *tx, hh).await?.into_iter().collect();
    }
    if sections.contains(&"plan") {
        let mut sr = SectionReport::new("plan");
        let mut series: HashSet<Uuid> = store::series_ids(&mut *tx, hh).await?.into_iter().collect();
        for s in &doc.meal_series {
            let (start, until) = (parse_date(&s.start_date), parse_date(&s.until_date));
            let (Some(start), Some(until)) = (start, until) else {
                rep.note(format!("Skipped a repeating meal ({}): its dates are invalid", s.id));
                continue;
            };
            if !foods.contains(&s.food_id) || !valid_time(&s.plan_time) || !positive(s.servings) || !matches!(s.freq.as_str(), "daily" | "weekly") || until < start {
                rep.note(format!("Skipped a repeating meal ({}): its food is missing or its values are invalid", s.id));
                continue;
            }
            let r = store::upsert_series(&mut *tx, s.id, hh, s.food_id, &s.plan_time, s.servings, &s.freq, &s.byweekday, start, until).await?;
            if r.is_some() {
                series.insert(s.id);
            } else {
                rep.note(format!("Skipped a repeating meal ({}): its id belongs to another household", s.id));
            }
        }
        for m in &doc.meals {
            let date = parse_date(&m.plan_date);
            let Some(date) = date.filter(|_| foods.contains(&m.food_id) && valid_time(&m.plan_time) && positive(m.servings) && valid_url(&m.link_url)) else {
                sr.skipped += 1;
                rep.note(format!("Skipped the meal on {}: its food is missing or its values are invalid", m.plan_date));
                continue;
            };
            let r = store::upsert_meal(
                &mut *tx,
                &MealIn {
                    id: m.id,
                    hh,
                    date,
                    time: &m.plan_time,
                    food: m.food_id,
                    servings: m.servings,
                    series: m.series_id.filter(|s| series.contains(s)),
                    title: &m.title,
                    notes: &m.notes,
                    link: &m.link_url,
                    by: actor,
                    deleted_at: m.deleted_at,
                },
            )
            .await?;
            if !sr.tally(r) {
                rep.note(format!("Skipped the meal on {}: its id belongs to another household", m.plan_date));
                continue;
            }
            meals.insert(m.id);
            let extras: Vec<&XExtra> = m.additional_recipes.iter().filter(|e| foods.contains(&e.food_id)).collect();
            let ids: Vec<Uuid> = extras.iter().map(|e| e.food_id).collect();
            let servings: Vec<Option<f64>> = extras.iter().map(|e| e.servings_override.filter(|v| positive(*v))).collect();
            store::replace_extras(&mut tx, m.id, &ids, &servings, actor).await?;
        }
        rep.sections.push(sr);
    }

    if sections.contains(&"grocery") {
        let mut sr = SectionReport::new("grocery");
        let lines: HashSet<Uuid> = fstore::components(&mut *tx, hh).await?.into_iter().map(|c| c.id).collect();
        for l in &doc.grocery_lists {
            let name = l.name.trim();
            if name.is_empty() {
                sr.skipped += 1;
                rep.note(format!("Skipped a list with no name ({})", l.id));
                continue;
            }
            if !sr.tally(store::upsert_list(&mut *tx, l.id, hh, name, actor, l.deleted_at).await?) {
                rep.note(format!("Skipped list {name}: its id belongs to another household"));
                continue;
            }
            for it in &l.items {
                if it.name.trim().is_empty() || !(it.amount.is_finite() && it.amount >= 0.0) || it.cost.is_some_and(|c| !(c.is_finite() && c >= 0.0)) {
                    rep.note(format!("Skipped an item with no name or invalid values on {name}"));
                    continue;
                }
                let row = ItemRow {
                    id: it.id,
                    list_id: l.id,
                    ingredient_id: it.ingredient_id.filter(|f| foods.contains(f)),
                    name: it.name.trim().to_string(),
                    amount: it.amount,
                    unit: it.unit.clone(),
                    variant_text: it.variant_text.clone(),
                    note: it.note.clone(),
                    sort_order: it.sort_order,
                    cost: it.cost,
                    cost_recorded_at: it.cost_recorded_at,
                    checked: it.checked,
                    source_type: if it.source_type == "generated" { "generated" } else { "adhoc" }.into(),
                    deleted_at: it.deleted_at,
                };
                if store::upsert_item(&mut *tx, &row, actor).await?.is_none() {
                    rep.note(format!("Skipped item {}: its id belongs to another list", row.name));
                    continue;
                }
                store::delete_sources(&mut *tx, it.id).await?;
                for s in &it.sources {
                    let src = SourceRow {
                        grocery_item_id: it.id,
                        scheduled_meal_id: s.scheduled_meal_id.filter(|m| meals.contains(m)),
                        recipe_id: s.recipe_id.filter(|f| foods.contains(f)),
                        recipe_ingredient_line_id: s.recipe_ingredient_line_id.filter(|c| lines.contains(c)),
                        quantity_contributed: s.quantity_contributed,
                        unit_contributed: s.unit_contributed.clone(),
                        variant_text: s.variant_text.clone(),
                        line_recipe_name: s.line_recipe_name.clone(),
                    };
                    store::insert_source(&mut *tx, &src).await?;
                }
            }
        }
        rep.sections.push(sr);
    }

    if sections.contains(&"prep") {
        let mut sr = SectionReport::new("prep");
        for p in &doc.prep_sessions {
            let name = p.name.trim();
            let Some(date) = parse_date(&p.session_date).filter(|_| !name.is_empty()) else {
                sr.skipped += 1;
                rep.note(format!("Skipped a prep session with no name or date ({})", p.id));
                continue;
            };
            if !sr.tally(store::upsert_session(&mut *tx, p.id, hh, name, date).await?) {
                rep.note(format!("Skipped prep session {name}: its id belongs to another household"));
                continue;
            }
            for f in p.foods.iter().filter(|f| foods.contains(&f.food_id) && positive(f.servings)) {
                let row = PrepFoodRow { session_id: p.id, food_id: f.food_id, servings: f.servings, sort_order: f.sort_order };
                store::upsert_prep_food(&mut *tx, &row).await?;
            }
        }
        rep.sections.push(sr);
    }

    tx.commit().await?;
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_known_sections_in_order() {
        assert_eq!(pick(["prep", "foods", "nope"]), vec!["foods", "prep"]);
        assert_eq!(pick(["grocery,plan"]), vec!["plan", "grocery"]);
    }

    #[test]
    fn rejects_other_schema_versions() {
        assert!(matches!(parse(b"nope"), Err(Error::Invalid(m)) if m.contains("valid JSON")));
        assert!(matches!(parse(b"{}"), Err(Error::Invalid(m)) if m.contains("no schema_version")));
        assert!(matches!(parse(br#"{"schema_version": 2}"#), Err(Error::Invalid(m)) if m.contains("version 2")));
        let doc = parse(br#"{"schema_version": 1, "household": "H", "foods": [{"id": "00000000-0000-0000-0000-000000000009", "name": "Salt", "servings": 1}]}"#).unwrap();
        assert_eq!(doc.foods[0].name, "Salt");
    }

    #[test]
    fn writes_go_compatible_keys() {
        let doc = Export { schema_version: 1, household: "H".into(), foods: vec![XFood { name: "Salt".into(), servings: 1.0, ..Default::default() }], ..Default::default() };
        let v = serde_json::to_value(&doc).unwrap();
        assert_eq!(v["schema_version"], 1);
        assert!(v.get("meals").is_none());
        let f = &v["foods"][0];
        assert!(f.get("description").is_none() && f.get("prep_time_min").is_none() && f.get("aliases").is_none());
        assert_eq!(f["servings"], 1.0);
    }

    #[test]
    fn cleans_lists() {
        let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(clean_list(&v(&[" Quick  Meal", "quick meal", "", "Vegan"]), true), v(&["quick meal", "vegan"]));
        assert_eq!(clean_list(&v(&["Spring Onion", "spring onion"]), false), v(&["Spring Onion"]));
    }
}
