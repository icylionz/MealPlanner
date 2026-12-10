//! Scheduled meals: agenda queries, create/edit/delete with multi-recipe
//! meals, per-recipe servings overrides and simple recurrence.

use std::collections::{HashMap, HashSet};

use chrono::{Datelike, NaiveDate, TimeDelta, Weekday};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::catalog::Catalog;
use super::{Error, Metrics, Result, invalid, valid_time};
use crate::store::planner::{self as store, Fields, MealRow};

/// The furthest a repeat may run past its first meal.
pub const MAX_REPEAT_DAYS: i64 = 366;
/// Used when a repeat is given no end date.
pub const DEFAULT_REPEAT_DAYS: i64 = 27;

#[derive(Clone, Debug)]
pub struct Meal {
    pub id: Uuid,
    pub date: NaiveDate,
    /// "HH:MM".
    pub time: String,
    pub food_id: Uuid,
    pub servings: f64,
    pub series_id: Option<Uuid>,
    pub title: String,
    pub notes: String,
    pub link: String,
    pub version: i32,
    pub created_by: Option<Uuid>,
    pub extras: Vec<Extra>,
}

/// An additional recipe on a meal. `servings` overrides the meal's servings.
#[derive(Clone, Debug, PartialEq)]
pub struct Extra {
    pub food_id: Uuid,
    pub servings: Option<f64>,
}

/// One recipe of a meal at the servings it is planned for.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub food_id: Uuid,
    pub servings: f64,
    /// True when the servings come from a per-recipe override.
    pub overridden: bool,
}

impl Meal {
    /// The meal's title, falling back to its recipe names.
    pub fn name(&self, cat: &Catalog) -> String {
        if !self.title.is_empty() {
            return self.title.clone();
        }
        let mut names = vec![cat.name(self.food_id)];
        names.extend(self.extras.iter().map(|e| cat.name(e.food_id)));
        names.join(", ")
    }

    /// The primary recipe at the meal's servings, then each additional recipe
    /// at its override or the meal's servings.
    pub fn recipes(&self) -> Vec<Planned> {
        std::iter::once(Planned { food_id: self.food_id, servings: self.servings, overridden: false })
            .chain(self.extras.iter().map(|e| Planned {
                food_id: e.food_id,
                servings: e.servings.unwrap_or(self.servings),
                overridden: e.servings.is_some(),
            }))
            .collect()
    }

    fn from_row(r: MealRow) -> Meal {
        Meal {
            id: r.id,
            date: r.plan_date,
            time: r.plan_time,
            food_id: r.food_id,
            servings: r.servings,
            series_id: r.series_id,
            title: r.title,
            notes: r.notes,
            link: r.link_url,
            version: r.version,
            created_by: r.created_by,
            extras: vec![],
        }
    }
}

async fn with_extras(db: &PgPool, rows: Vec<MealRow>) -> Result<Vec<Meal>> {
    let mut meals: Vec<Meal> = rows.into_iter().map(Meal::from_row).collect();
    if meals.is_empty() {
        return Ok(meals);
    }
    let ids: Vec<Uuid> = meals.iter().map(|m| m.id).collect();
    let pos: HashMap<Uuid, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    for e in store::extras(db, &ids).await? {
        meals[pos[&e.meal_id]].extras.push(Extra { food_id: e.food_id, servings: e.servings_override });
    }
    Ok(meals)
}

/// Meals between two dates, inclusive, in chronological order.
pub async fn range(db: &PgPool, hh: Uuid, from: NaiveDate, to: NaiveDate) -> Result<Vec<Meal>> {
    with_extras(db, store::range(db, hh, from, to).await?).await
}

/// One live meal with its additional recipes.
pub async fn get(db: &PgPool, hh: Uuid, id: Uuid) -> Result<Meal> {
    let row = store::get(db, hh, id).await?.ok_or(Error::NotFound)?;
    Ok(with_extras(db, vec![row]).await?.remove(0))
}

/// The Monday of the week holding `d`.
pub fn week_start(d: NaiveDate) -> NaiveDate {
    d - TimeDelta::days(d.weekday().num_days_from_monday() as i64)
}

/// How a recurring meal repeats.
#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub daily: bool,
    pub weekdays: Vec<Weekday>,
    pub start: NaiveDate,
    pub until: NaiveDate,
}

pub async fn series(db: &PgPool, hh: Uuid, id: Uuid) -> Result<Option<Series>> {
    Ok(store::get_series(db, hh, id).await?.map(|s| Series {
        daily: s.freq == "daily",
        weekdays: s.byweekday.split(',').filter_map(|c| WEEKDAYS.iter().find(|(_, k)| *k == c).map(|(d, _)| *d)).collect(),
        start: s.start_date,
        until: s.until_date,
    }))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Repeat {
    #[default]
    Never,
    Daily,
    /// On these weekdays; the first meal's weekday when empty.
    Weekly(Vec<Weekday>),
}

/// An attempted save from the meal editor. Foods are named, as typed.
#[derive(Clone, Debug, Default)]
pub struct MealInput {
    pub date: Option<NaiveDate>,
    pub time: String,
    pub food: String,
    pub servings: Option<f64>,
    pub title: String,
    pub notes: String,
    pub link: String,
    pub extras: Vec<ExtraInput>,
    /// Used on create only.
    pub repeat: Repeat,
    pub until: Option<NaiveDate>,
}

#[derive(Clone, Debug, Default)]
pub struct ExtraInput {
    pub food: String,
    pub servings: Option<f64>,
}

/// Which occurrences of a recurring meal an edit or delete touches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scope {
    #[default]
    This,
    Future,
    All,
}

impl Scope {
    pub fn parse(s: &str) -> Scope {
        match s {
            "future" => Scope::Future,
            "all" => Scope::All,
            _ => Scope::This,
        }
    }
}

/// True for an empty link or an absolute http(s) URL.
pub fn valid_link(s: &str) -> bool {
    s.is_empty() || url::Url::parse(s).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some())
}

struct Resolved {
    date: NaiveDate,
    servings: f64,
    food: Uuid,
    extras: Vec<Extra>,
}

fn resolve(cat: &Catalog, input: &MealInput) -> Result<Resolved> {
    let Some(date) = input.date else { return invalid("Choose a date") };
    if !valid_time(&input.time) {
        return invalid("Choose a time");
    }
    let servings = match input.servings {
        Some(s) if s > 0.0 => s,
        _ => return invalid("Servings must be more than zero"),
    };
    if !valid_link(input.link.trim()) {
        return invalid("The link must start with http:// or https://");
    }
    let find = |name: &str| {
        cat.find(name).map(|f| f.id).ok_or_else(|| Error::Invalid(format!("There's no food called {} yet. Add it in Foods first", name.trim())))
    };
    if input.food.trim().is_empty() {
        return invalid("Choose what you're making");
    }
    let food = find(&input.food)?;
    let mut seen = HashSet::from([food]);
    let mut extras = vec![];
    for e in input.extras.iter().filter(|e| !e.food.trim().is_empty()) {
        let id = find(&e.food)?;
        if seen.insert(id) {
            extras.push(Extra { food_id: id, servings: e.servings.filter(|s| *s > 0.0) });
        }
    }
    Ok(Resolved { date, servings, food, extras })
}

const WEEKDAYS: [(Weekday, &str); 7] = [
    (Weekday::Mon, "MO"),
    (Weekday::Tue, "TU"),
    (Weekday::Wed, "WE"),
    (Weekday::Thu, "TH"),
    (Weekday::Fri, "FR"),
    (Weekday::Sat, "SA"),
    (Weekday::Sun, "SU"),
];

/// The dates of a repeating meal, `start` and `until` inclusive.
pub fn occurrences(start: NaiveDate, until: NaiveDate, repeat: &Repeat) -> Result<Vec<NaiveDate>> {
    if until < start {
        return invalid("The repeat has to end on or after the first meal");
    }
    if (until - start).num_days() > MAX_REPEAT_DAYS {
        return invalid("A repeat can run for up to a year. Choose an earlier end date");
    }
    let days = start.iter_days().take_while(|d| *d <= until);
    let out: Vec<NaiveDate> = match repeat {
        Repeat::Never => vec![start],
        Repeat::Daily => days.collect(),
        Repeat::Weekly(w) if w.is_empty() => days.filter(|d| d.weekday() == start.weekday()).collect(),
        Repeat::Weekly(w) => days.filter(|d| w.contains(&d.weekday())).collect(),
    };
    if out.is_empty() {
        return invalid("None of the chosen days fall inside the repeat");
    }
    Ok(out)
}

fn fields<'a>(input: &'a MealInput, r: &Resolved, date: NaiveDate) -> Fields<'a> {
    Fields {
        date,
        time: &input.time,
        food: r.food,
        servings: r.servings,
        title: input.title.trim(),
        notes: input.notes.trim(),
        link: input.link.trim(),
    }
}

async fn write_extras(conn: &mut PgConnection, meal: Uuid, actor: Uuid, extras: &[Extra]) -> Result<()> {
    store::delete_extras(&mut *conn, meal).await?;
    for (i, e) in extras.iter().enumerate() {
        store::insert_extra(&mut *conn, meal, e.food_id, e.servings, i as i32, actor).await?;
    }
    Ok(())
}

/// Schedules a meal, or a linked series of meals when it repeats; returns the
/// id of the first.
pub async fn create(db: &PgPool, hh: Uuid, actor: Uuid, input: &MealInput) -> Result<Uuid> {
    let cat = Catalog::load(db, hh).await?;
    let r = resolve(&cat, input)?;
    let mut tx = db.begin().await?;
    let (dates, series) = if input.repeat == Repeat::Never {
        (vec![r.date], None)
    } else {
        let until = input.until.unwrap_or(r.date + TimeDelta::days(DEFAULT_REPEAT_DAYS));
        let dates = occurrences(r.date, until, &input.repeat)?;
        let (freq, codes) = match &input.repeat {
            Repeat::Weekly(w) => {
                let w = if w.is_empty() { vec![r.date.weekday()] } else { w.clone() };
                ("weekly", WEEKDAYS.iter().filter(|(d, _)| w.contains(d)).map(|(_, c)| *c).collect::<Vec<_>>().join(","))
            }
            _ => ("daily", String::new()),
        };
        let id = store::create_series(&mut *tx, hh, r.food, &input.time, r.servings, freq, &codes, dates[0], until).await?;
        (dates, Some(id))
    };
    let mut first = None;
    for d in dates {
        let id = store::create(&mut *tx, hh, &fields(input, &r, d), series, actor).await?;
        write_extras(&mut tx, id, actor, &r.extras).await?;
        first.get_or_insert(id);
    }
    tx.commit().await?;
    Ok(first.expect("at least one occurrence"))
}

/// Saves an edit made against `version`. For a recurring meal, `scope` picks
/// this occurrence, this and later ones, or the whole series; series-wide
/// edits keep each occurrence on its own date.
#[allow(clippy::too_many_arguments)]
pub async fn update(db: &PgPool, metrics: &Metrics, hh: Uuid, actor: Uuid, id: Uuid, version: i32, scope: Scope, input: &MealInput) -> Result<()> {
    let res = update_inner(db, hh, actor, id, version, scope, input).await;
    if matches!(res, Err(Error::Conflict)) {
        metrics.inc("edit_conflicts_total{entity=\"meal\"}");
    }
    res
}

async fn update_inner(db: &PgPool, hh: Uuid, actor: Uuid, id: Uuid, version: i32, scope: Scope, input: &MealInput) -> Result<()> {
    let cat = Catalog::load(db, hh).await?;
    let mut tx = db.begin().await?;
    let cur = store::get(&mut *tx, hh, id).await?.ok_or(Error::NotFound)?;
    if cur.version != version {
        return Err(Error::Conflict);
    }
    let r = resolve(&cat, input)?;
    match (cur.series_id, scope) {
        (Some(series), Scope::Future | Scope::All) => {
            let from = (scope == Scope::Future).then_some(cur.plan_date);
            for occ in store::series_meals(&mut *tx, hh, series, from).await? {
                store::update_occurrence(&mut *tx, hh, occ, &fields(input, &r, r.date), actor).await?;
                write_extras(&mut tx, occ, actor, &r.extras).await?;
            }
            store::touch_series(&mut *tx, hh, series, r.food, &input.time, r.servings).await?;
        }
        _ => {
            if store::update(&mut *tx, hh, id, version, &fields(input, &r, r.date), actor).await? == 0 {
                return Err(Error::Conflict);
            }
            write_extras(&mut tx, id, actor, &r.extras).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Soft-deletes a meal, or part of its series by scope. Returns its date.
pub async fn delete(db: &PgPool, hh: Uuid, actor: Uuid, id: Uuid, scope: Scope) -> Result<NaiveDate> {
    let mut tx = db.begin().await?;
    let cur = store::get(&mut *tx, hh, id).await?.ok_or(Error::NotFound)?;
    match (cur.series_id, scope) {
        (Some(series), Scope::Future | Scope::All) => {
            let from = (scope == Scope::Future).then_some(cur.plan_date);
            store::soft_delete_series(&mut *tx, hh, series, from, actor).await?;
        }
        _ => {
            store::soft_delete(&mut *tx, hh, id, actor).await?;
        }
    }
    tx.commit().await?;
    Ok(cur.plan_date)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn daily_runs_inclusive() {
        let out = occurrences(d("2026-03-02"), d("2026-03-05"), &Repeat::Daily).unwrap();
        assert_eq!(out, vec![d("2026-03-02"), d("2026-03-03"), d("2026-03-04"), d("2026-03-05")]);
    }

    #[test]
    fn weekly_picks_weekdays() {
        // 2026-03-02 is a Monday.
        let out = occurrences(d("2026-03-02"), d("2026-03-15"), &Repeat::Weekly(vec![Weekday::Mon, Weekday::Thu])).unwrap();
        assert_eq!(out, vec![d("2026-03-02"), d("2026-03-05"), d("2026-03-09"), d("2026-03-12")]);
        // No weekdays: the first meal's weekday.
        let out = occurrences(d("2026-03-04"), d("2026-03-25"), &Repeat::Weekly(vec![])).unwrap();
        assert_eq!(out, vec![d("2026-03-04"), d("2026-03-11"), d("2026-03-18"), d("2026-03-25")]);
    }

    #[test]
    fn repeats_are_bounded() {
        assert!(occurrences(d("2026-03-02"), d("2026-03-01"), &Repeat::Daily).is_err());
        assert!(occurrences(d("2026-01-01"), d("2027-01-02"), &Repeat::Daily).is_ok());
        assert!(occurrences(d("2026-01-01"), d("2027-01-03"), &Repeat::Daily).is_err());
        // Tuesday only, inside a Mon–Mon range that skips it.
        assert!(occurrences(d("2026-03-03"), d("2026-03-03"), &Repeat::Weekly(vec![Weekday::Mon])).is_err());
    }

    #[test]
    fn links_must_be_web() {
        assert!(valid_link(""));
        assert!(valid_link("https://example.com/r?x=1"));
        assert!(valid_link("http://example.com"));
        assert!(!valid_link("javascript:alert(1)"));
        assert!(!valid_link("ftp://example.com"));
        assert!(!valid_link("example.com"));
    }

    #[test]
    fn extras_inherit_servings() {
        let (a, b, c) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let m = Meal {
            id: Uuid::nil(),
            date: d("2026-03-02"),
            time: "18:00".into(),
            food_id: a,
            servings: 4.0,
            series_id: None,
            title: String::new(),
            notes: String::new(),
            link: String::new(),
            version: 1,
            created_by: None,
            extras: vec![Extra { food_id: b, servings: None }, Extra { food_id: c, servings: Some(2.0) }],
        };
        let r = m.recipes();
        assert_eq!(r.iter().map(|p| (p.servings, p.overridden)).collect::<Vec<_>>(), vec![(4.0, false), (4.0, false), (2.0, true)]);
    }
}
