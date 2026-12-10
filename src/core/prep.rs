//! Prep sessions (FR17): dated groups of foods to cook ahead, with the
//! combined ingredient list and each food's scaled lines and steps.

use std::collections::HashMap;

use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use super::catalog::{Agg, Catalog, Food, Line};
use super::{Error, Result, invalid, parse_date};
use crate::store::prep as store;

pub use store::{Session, SessionSummary};

/// One food in a session with its scaled breakdown.
pub struct PrepFood {
    pub food: Food,
    pub servings: f64,
    pub lines: Vec<Line>,
    pub steps: Vec<String>,
}

/// A session with everything needed to cook from it.
pub struct View {
    pub session: Session,
    pub foods: Vec<PrepFood>,
    /// Leaf ingredients across the whole session.
    pub totals: Vec<Agg>,
    pub catalog: Catalog,
}

pub async fn sessions(db: &PgPool, hh: Uuid, today: NaiveDate) -> Result<Vec<SessionSummary>> {
    Ok(store::list(db, hh, today).await?)
}

fn validate(name: &str, date: &str) -> Result<(String, NaiveDate)> {
    let name = name.trim();
    if name.is_empty() {
        return invalid("Give the session a name.");
    }
    let Some(date) = parse_date(date) else { return invalid("Choose a date for the session.") };
    Ok((name.to_string(), date))
}

pub async fn create(db: &PgPool, hh: Uuid, name: &str, date: &str) -> Result<Uuid> {
    let (name, date) = validate(name, date)?;
    Ok(store::create(db, hh, &name, date).await?)
}

pub async fn update(db: &PgPool, hh: Uuid, id: Uuid, name: &str, date: &str) -> Result<()> {
    let (name, date) = validate(name, date)?;
    match store::update(db, hh, id, &name, date).await? {
        0 => Err(Error::NotFound),
        _ => Ok(()),
    }
}

pub async fn delete(db: &PgPool, hh: Uuid, id: Uuid) -> Result<()> {
    match store::delete(db, hh, id).await? {
        0 => Err(Error::NotFound),
        _ => Ok(()),
    }
}

pub async fn view(db: &PgPool, hh: Uuid, id: Uuid) -> Result<View> {
    let session = store::get(db, hh, id).await?;
    let (catalog, rows, steps) = tokio::try_join!(
        Catalog::load(db, hh),
        async { store::foods(db, id).await.map_err(Error::from) },
        async { store::steps(db, id).await.map_err(Error::from) },
    )?;
    let mut steps_of: HashMap<Uuid, Vec<String>> = HashMap::new();
    for s in steps {
        steps_of.entry(s.food_id).or_default().push(s.instruction);
    }
    let mut foods = vec![];
    let mut leaves = vec![];
    for r in rows {
        let Some(food) = catalog.get(r.food_id) else { continue };
        leaves.extend(catalog.expand(food.id, r.servings));
        foods.push(PrepFood {
            food: food.clone(),
            servings: r.servings,
            lines: catalog.lines(food.id, r.servings),
            steps: steps_of.remove(&food.id).unwrap_or_default(),
        });
    }
    let totals = catalog.aggregate(leaves);
    Ok(View { session, foods, totals, catalog })
}

/// Adds a food to the session by name, or changes the servings of one
/// already in it (`food_id`).
pub async fn set_food(db: &PgPool, hh: Uuid, session: Uuid, name: &str, food_id: Option<Uuid>, servings: Option<f64>) -> Result<()> {
    store::get(db, hh, session).await?;
    let servings = servings.filter(|s| *s > 0.0 && s.is_finite());
    let Some(servings) = servings else { return invalid("Servings must be a number above zero.") };
    let catalog = Catalog::load(db, hh).await?;
    let food = match food_id {
        Some(id) => catalog.get(id).ok_or(Error::NotFound)?,
        None => {
            let name = name.trim();
            if name.is_empty() {
                return invalid("Choose a food to prep.");
            }
            match catalog.find(name) {
                Some(f) => f,
                None => return invalid(format!("There's no food called {name} yet. Add it in Foods first.")),
            }
        }
    };
    Ok(store::upsert_food(db, session, food.id, servings).await?)
}

pub async fn remove_food(db: &PgPool, hh: Uuid, session: Uuid, food: Uuid) -> Result<()> {
    store::get(db, hh, session).await?;
    match store::remove_food(db, session, food).await? {
        0 => Err(Error::NotFound),
        _ => Ok(()),
    }
}
