//! Today, the plan and scheduled meals.

use axum::Router;
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::routing::{get, post};
use chrono::{NaiveDate, TimeDelta, Weekday};
use serde::Deserialize;
use uuid::Uuid;

use super::{AppState, Ctx, FormData, HResult};
use crate::core::catalog::Catalog;
use crate::core::planner::{self, ExtraInput, Meal, MealInput, Repeat, Scope};
use crate::core::{Error, now_time, parse_date, valid_time};
use crate::core::{grocery, prep};
use crate::views::plan::{self as v, MealForm, When};

pub fn member_routes() -> Router<AppState> {
    Router::new()
        .route("/today", get(today))
        .route("/plan", get(plan))
        .route("/meals/{id}", get(meal))
}

pub fn owner_routes() -> Router<AppState> {
    Router::new()
        .route("/meals/new", get(meal_new))
        .route("/meals", post(meal_create))
        .route("/meals/{id}/edit", get(meal_edit))
        .route("/meals/{id}", post(meal_update))
        .route("/meals/{id}/delete", post(meal_delete))
}

/// Blank editor rows kept after the filled ones; "More rows" adds more.
const PAD: usize = 2;

async fn today(ctx: Ctx) -> HResult {
    let (db, hh, day) = (&ctx.app.db, ctx.hh(), ctx.today());
    let (meals, cat, lists, preps) = tokio::try_join!(
        planner::range(db, hh, day, day + TimeDelta::days(6)),
        Catalog::load(db, hh),
        grocery::lists(db, hh),
        prep::sessions(db, hh, day)
    )?;
    let lists: Vec<_> = lists
        .into_iter()
        .filter(|l| l.total == 0 || l.checked < l.total)
        .take(4)
        .collect();
    let preps: Vec<_> = preps
        .into_iter()
        .filter(|p| p.session_date >= day)
        .take(3)
        .collect();
    let now = now_time(ctx.app.cfg.timezone).format("%H:%M").to_string();
    let mut next = false;
    let mut todays = vec![];
    for m in meals.iter().filter(|m| m.date == day) {
        let w = if m.time < now {
            When::Past
        } else if !next {
            next = true;
            When::Next
        } else {
            When::Later
        };
        todays.push((m.clone(), w));
    }
    let coming: Vec<(NaiveDate, usize)> = day
        .iter_days()
        .skip(1)
        .take(6)
        .map(|d| (d, meals.iter().filter(|m| m.date == d).count()))
        .collect();
    Ok(ctx.render(
        "Today",
        v::today(&ctx, day, &todays, &cat, &coming, &lists, &preps),
    ))
}

#[derive(Deserialize, Default)]
struct PlanQuery {
    #[serde(default)]
    view: String,
    #[serde(default)]
    date: String,
}

async fn plan(ctx: Ctx, Query(q): Query<PlanQuery>) -> HResult {
    let (db, hh, today) = (&ctx.app.db, ctx.hh(), ctx.today());
    let selected = parse_date(&q.date).unwrap_or(today);
    let start = planner::week_start(selected);
    let (meals, cat) = tokio::try_join!(
        planner::range(db, hh, start, start + TimeDelta::days(6)),
        Catalog::load(db, hh)
    )?;
    let now = now_time(ctx.app.cfg.timezone).format("%H:%M").to_string();
    let next = meals.iter().find(|m| m.date == today && m.time >= now).map(|m| m.id);
    let page = v::PlanPage {
        week: q.view == "week",
        next,
        selected,
        start,
        today,
        meals: &meals,
        cat: &cat,
    };
    Ok(ctx.render("Plan", v::plan(&ctx, &page)))
}

async fn meal(ctx: Ctx, Path(id): Path<Uuid>) -> HResult {
    let (db, hh) = (&ctx.app.db, ctx.hh());
    let (m, cat) = tokio::try_join!(planner::get(db, hh, id), Catalog::load(db, hh))?;
    let series = match m.series_id {
        Some(s) => planner::series(db, hh, s).await?,
        None => None,
    };
    Ok(ctx.render(&m.name(&cat), v::meal(&ctx, &m, &cat, series.as_ref())))
}

#[derive(Deserialize, Default)]
struct NewQuery {
    #[serde(default)]
    date: String,
    #[serde(default)]
    time: String,
}

/// Asks for date and time first, then shows the recipe editor.
async fn meal_new(ctx: Ctx, Query(q): Query<NewQuery>) -> HResult {
    let date = parse_date(&q.date)
        .unwrap_or(ctx.today())
        .format("%Y-%m-%d")
        .to_string();
    if !valid_time(&q.time) {
        let time = if q.time.is_empty() { "18:00" } else { &q.time };
        return Ok(ctx.render("Add a meal", v::meal_when(&ctx, &date, time)));
    }
    let f = MealForm {
        date,
        time: q.time,
        servings: "4".into(),
        extras: pad(vec![], PAD),
        ..Default::default()
    };
    editor(&ctx, StatusCode::OK, &f, None, None).await
}

async fn meal_create(ctx: Ctx, f: FormData) -> HResult {
    let (mut form, input) = read_form(&f);
    if f.get("op") == "more" {
        form.extras = pad(form.extras, PAD + 2);
        return editor(&ctx, StatusCode::OK, &form, None, None).await;
    }
    match planner::create(&ctx.app.db, ctx.hh(), ctx.actor(), &input).await {
        Ok(id) => {
            ctx.flash(
                "ok",
                if input.repeat == Repeat::Never {
                    "Meal added to the plan."
                } else {
                    "Repeating meal added to the plan."
                },
            );
            Ok(ctx.redirect(&format!("/meals/{id}")))
        }
        Err(Error::Invalid(m)) => {
            form.extras = pad(form.extras, PAD);
            editor(
                &ctx,
                StatusCode::UNPROCESSABLE_ENTITY,
                &form,
                Some(&m),
                None,
            )
            .await
        }
        Err(e) => Err(e.into()),
    }
}

async fn meal_edit(ctx: Ctx, Path(id): Path<Uuid>) -> HResult {
    let (db, hh) = (&ctx.app.db, ctx.hh());
    let (m, cat) = tokio::try_join!(planner::get(db, hh, id), Catalog::load(db, hh))?;
    let f = to_form(&m, &cat);
    Ok(ctx.render("Edit meal", v::meal_editor(&ctx, &f, &cat, None, None)))
}

async fn meal_update(ctx: Ctx, Path(id): Path<Uuid>, f: FormData) -> HResult {
    let (db, hh) = (&ctx.app.db, ctx.hh());
    let cur = planner::get(db, hh, id).await?;
    let (mut form, input) = read_form(&f);
    form.id = Some(id);
    form.recurring = cur.series_id.is_some();
    form.extras = pad(
        form.extras,
        if f.get("op") == "more" { PAD + 2 } else { PAD },
    );
    if f.get("op") == "more" {
        return editor(&ctx, StatusCode::OK, &form, None, None).await;
    }
    let scope = Scope::parse(f.get("scope"));
    match planner::update(
        db,
        &ctx.app.metrics,
        hh,
        ctx.actor(),
        id,
        form.version,
        scope,
        &input,
    )
    .await
    {
        Ok(()) => {
            ctx.flash("ok", "Meal saved.");
            Ok(ctx.redirect(&format!("/meals/{id}")))
        }
        // Show the saved version beside the attempt; saving again applies it
        // on top of the newer record.
        Err(Error::Conflict) => {
            let cat = Catalog::load(db, hh).await?;
            let saved = to_form(&cur, &cat);
            form.version = cur.version;
            Ok(ctx.render_status(
                StatusCode::CONFLICT,
                "Edit meal",
                v::meal_editor(&ctx, &form, &cat, None, Some(&saved)),
            ))
        }
        Err(Error::Invalid(m)) => {
            editor(
                &ctx,
                StatusCode::UNPROCESSABLE_ENTITY,
                &form,
                Some(&m),
                None,
            )
            .await
        }
        Err(e) => Err(e.into()),
    }
}

async fn meal_delete(ctx: Ctx, Path(id): Path<Uuid>, f: FormData) -> HResult {
    let date = planner::delete(
        &ctx.app.db,
        ctx.hh(),
        ctx.actor(),
        id,
        Scope::parse(f.get("scope")),
    )
    .await?;
    ctx.flash("ok", "Removed from the plan.");
    Ok(ctx.redirect(&format!("/plan?view=day&date={}", date.format("%Y-%m-%d"))))
}

async fn editor(
    ctx: &Ctx,
    status: StatusCode,
    f: &MealForm,
    error: Option<&str>,
    conflict: Option<&MealForm>,
) -> HResult {
    let cat = Catalog::load(&ctx.app.db, ctx.hh()).await?;
    let title = if f.id.is_some() {
        "Edit meal"
    } else {
        "Add a meal"
    };
    Ok(ctx.render_status(status, title, v::meal_editor(ctx, f, &cat, error, conflict)))
}

/// Drops blank rows, then adds `blanks` empty ones.
fn pad(rows: Vec<(String, String)>, blanks: usize) -> Vec<(String, String)> {
    rows.into_iter()
        .filter(|(n, _)| !n.trim().is_empty())
        .chain(std::iter::repeat_n(Default::default(), blanks))
        .collect()
}

const WEEKDAYS: [Weekday; 7] = [
    Weekday::Mon,
    Weekday::Tue,
    Weekday::Wed,
    Weekday::Thu,
    Weekday::Fri,
    Weekday::Sat,
    Weekday::Sun,
];

/// Reads the editor's fields into both the echo-back form and the service input.
fn read_form(f: &FormData) -> (MealForm, MealInput) {
    let servings = f.all("extra_servings");
    let extras: Vec<(String, String)> = f
        .all("extra_food")
        .into_iter()
        .enumerate()
        .map(|(i, n)| (n.to_string(), servings.get(i).unwrap_or(&"").to_string()))
        .collect();
    let weekdays: Vec<u32> = f
        .all("weekday")
        .iter()
        .filter_map(|v| v.parse().ok())
        .filter(|n| *n < 7)
        .collect();
    let form = MealForm {
        version: f.int("version").unwrap_or(0) as i32,
        date: f.trimmed("date").into(),
        time: f.trimmed("time").into(),
        food: f.get("food").into(),
        servings: f.get("servings").into(),
        title: f.get("title").into(),
        notes: f.get("notes").into(),
        link: f.get("link").into(),
        repeat: f.get("repeat").into(),
        until: f.get("until").into(),
        scope: f.get("scope").into(),
        weekdays: weekdays.clone(),
        extras,
        ..Default::default()
    };
    let input = MealInput {
        date: parse_date(&form.date),
        time: form.time.clone(),
        food: form.food.clone(),
        servings: f.amount("servings"),
        title: form.title.clone(),
        notes: form.notes.clone(),
        link: form.link.clone(),
        extras: form
            .extras
            .iter()
            .map(|(n, s)| ExtraInput {
                food: n.clone(),
                servings: crate::units::parse_amount(s),
            })
            .collect(),
        repeat: match form.repeat.as_str() {
            "daily" => Repeat::Daily,
            "weekly" => Repeat::Weekly(weekdays.iter().map(|n| WEEKDAYS[*n as usize]).collect()),
            _ => Repeat::Never,
        },
        until: parse_date(&form.until),
    };
    (form, input)
}

fn to_form(m: &Meal, cat: &Catalog) -> MealForm {
    let extras = m
        .extras
        .iter()
        .map(|e| {
            (
                cat.name(e.food_id),
                e.servings.map(crate::units::format).unwrap_or_default(),
            )
        })
        .collect();
    MealForm {
        id: Some(m.id),
        version: m.version,
        date: m.date.format("%Y-%m-%d").to_string(),
        time: m.time.clone(),
        food: cat.name(m.food_id),
        servings: crate::units::format(m.servings),
        title: m.title.clone(),
        notes: m.notes.clone(),
        link: m.link.clone(),
        extras: pad(extras, PAD),
        recurring: m.series_id.is_some(),
        ..Default::default()
    }
}
