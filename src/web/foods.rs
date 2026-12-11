//! Foods library, detail, editor, soft delete and recipe import.

use axum::Router;
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::routing::{get, post};
use serde::Deserialize;
use uuid::Uuid;

use super::{AppState, Ctx, FormData, HResult};
use crate::core::catalog::{Catalog, Filter};
use crate::core::foods::{self, FoodInput, LineInput};
use crate::core::{Error, recipe_import};
use crate::units;
use crate::views::Palette;
use crate::views::foods::{self as v, FoodForm, LineRow};

const PER_PAGE: usize = 40;
const PAD_ROWS: usize = 3;

pub fn member_routes() -> Router<AppState> {
    Router::new().route("/foods", get(list)).route("/foods/{id}", get(detail))
}

pub fn owner_routes() -> Router<AppState> {
    Router::new()
        .route("/foods", post(create))
        .route("/foods/new", get(new))
        .route("/foods/import", get(import_page).post(import))
        .route("/foods/{id}", post(update))
        .route("/foods/{id}/edit", get(edit))
        .route("/foods/{id}/delete", post(delete))
        .route("/foods/{id}/reimport", post(reimport))
}

#[derive(Deserialize, Default)]
struct ListQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    tag: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    page: String,
}

async fn list(ctx: Ctx, Query(q): Query<ListQuery>) -> HResult {
    let cat = Catalog::load(&ctx.app.db, ctx.hh()).await?;
    let kind = if matches!(q.kind.as_str(), "recipe" | "ingredient") { q.kind } else { String::new() };
    let filter = Filter { query: q.q.trim().to_string(), tag: q.tag, kind };
    let all = cat.search(&filter);
    let pages = all.len().div_ceil(PER_PAGE).max(1);
    let page = q.page.parse::<usize>().unwrap_or(1).clamp(1, pages);
    let shown = &all[((page - 1) * PER_PAGE).min(all.len())..(page * PER_PAGE).min(all.len())];
    let mut tags = cat.tags();
    tags.truncate(12);
    if !filter.tag.is_empty() && !tags.contains(&filter.tag) {
        tags.push(filter.tag.clone());
    }
    let palette = Palette::new(cat.tags());
    let d = v::ListPage { filter: &filter, palette: &palette, foods: shown, tags, total: all.len(), page, pages };
    Ok(ctx.render("Foods", v::list(&ctx, &d)))
}

#[derive(Deserialize, Default)]
struct DetailQuery {
    #[serde(default)]
    servings: String,
}

async fn detail(ctx: Ctx, Path(id): Path<Uuid>, Query(q): Query<DetailQuery>) -> HResult {
    let hh = ctx.hh();
    let cat = Catalog::load(&ctx.app.db, hh).await?;
    let f = cat.get(id).ok_or(Error::NotFound)?;
    let servings = units::parse_amount(&q.servings).filter(|s| s.is_finite() && *s > 0.0).unwrap_or(f.servings);
    let palette = Palette::new(cat.tags());
    let d = v::Detail {
        food: f,
        palette: &palette,
        servings,
        lines: cat.lines(id, servings),
        steps: foods::steps(&ctx.app.db, hh, id).await?,
        estimate: cat.estimate_servings(id, servings),
        cost: cat.cost_of(id),
        used_in: cat.used_in(id),
    };
    Ok(ctx.render(&f.name, v::detail(&ctx, &d)))
}

// ---------- editor ----------

/// Keeps filled rows and adds `extra` blank ones, so rows can be added and
/// removed without JavaScript.
fn pad(f: &mut FoodForm, extra: usize) {
    f.lines.retain(|l| !l.blank());
    f.lines.extend(std::iter::repeat_n(LineRow::default(), extra));
}

fn num(v: Option<f64>) -> String {
    v.map(units::format).unwrap_or_default()
}

fn to_form(input: &FoodInput) -> FoodForm {
    let mins = |m: i32| if m > 0 { m.to_string() } else { String::new() };
    FoodForm {
        name: input.name.clone(),
        description: input.description.clone(),
        servings: units::format(input.servings),
        prep: mins(input.prep_min),
        cook: mins(input.cook_min),
        yield_amount: num(input.yield_amount),
        unit: input.unit.clone(),
        // Density keeps full precision so an unchanged starter value stays "starter".
        density: input.density.map(|d| d.to_string()).unwrap_or_default(),
        aliases: input.aliases.join(", "),
        tags: input.tags.join(", "),
        steps: input.steps.join("\n"),
        source_url: input.source_url.clone(),
        imported: input.imported,
        lines: input
            .lines
            .iter()
            .map(|l| LineRow { amount: units::format(l.amount), unit: l.unit.clone(), name: l.name.clone(), variant: l.variant.clone() })
            .collect(),
        ..Default::default()
    }
}

/// Reads the editor into its echo and the service input (or a message).
fn read_form(f: &FormData) -> (FoodForm, Result<FoodInput, String>) {
    let (names, amounts, units_, variants) = (f.all("line_name"), f.all("line_amount"), f.all("line_unit"), f.all("line_variant"));
    let at = |v: &[&str], i: usize| v.get(i).map_or(String::new(), |s| s.to_string());
    let form = FoodForm {
        id: None,
        version: f.int("version").unwrap_or(0) as i32,
        name: f.get("name").into(),
        description: f.get("description").into(),
        servings: f.get("servings").into(),
        prep: f.get("prep").into(),
        cook: f.get("cook").into(),
        yield_amount: f.get("yield").into(),
        unit: f.get("unit").into(),
        density: f.get("density").into(),
        aliases: f.get("aliases").into(),
        tags: f.get("tags").into(),
        steps: f.get("steps").into(),
        source_url: f.get("source_url").into(),
        imported: f.has("imported"),
        lines: (0..names.len())
            .map(|i| LineRow { name: at(&names, i), amount: at(&amounts, i), unit: at(&units_, i), variant: at(&variants, i) })
            .collect(),
    };
    let input = (|| {
        let opt_num = |s: &str, what: &str| -> Result<Option<f64>, String> {
            if s.trim().is_empty() {
                return Ok(None);
            }
            units::parse_amount(s).filter(|v| v.is_finite() && *v > 0.0).map(Some).ok_or_else(|| format!("{what} needs a number above zero."))
        };
        let mins = |s: &str, what: &str| -> Result<i32, String> {
            if s.trim().is_empty() {
                return Ok(0);
            }
            s.trim().parse::<i32>().ok().filter(|m| *m >= 0).ok_or_else(|| format!("{what} needs whole minutes."))
        };
        let mut lines = vec![];
        for l in form.lines.iter().filter(|l| !l.name.trim().is_empty()) {
            let amount = if l.amount.trim().is_empty() { Some(1.0) } else { units::parse_amount(&l.amount) };
            let amount = amount.filter(|a| a.is_finite() && *a > 0.0).ok_or_else(|| format!("Check the amount for {}.", l.name.trim()))?;
            lines.push(LineInput { amount, unit: l.unit.clone(), name: l.name.clone(), variant: l.variant.clone() });
        }
        Ok(FoodInput {
            name: form.name.clone(),
            description: form.description.clone(),
            tags: foods::split_list(&form.tags),
            aliases: foods::split_list(&form.aliases),
            servings: opt_num(&form.servings, "Servings")?.unwrap_or(1.0),
            prep_min: mins(&form.prep, "Prep")?,
            cook_min: mins(&form.cook, "Cook")?,
            yield_amount: opt_num(&form.yield_amount, "Makes")?,
            unit: form.unit.clone(),
            density: opt_num(&form.density, "Density")?,
            source_url: form.source_url.clone(),
            imported: form.imported,
            lines,
            steps: form.steps.lines().map(str::to_string).collect(),
        })
    })();
    (form, input)
}

async fn render_editor(ctx: &Ctx, status: StatusCode, f: &FoodForm, error: Option<&str>, conflict: Option<&FoodForm>) -> HResult {
    let cat = Catalog::load(&ctx.app.db, ctx.hh()).await?;
    let title = if f.id.is_some() { "Edit food" } else { "Add a food" };
    Ok(ctx.render_status(status, title, v::editor(ctx, f, &v::picker_names(&cat), error, conflict)))
}

/// The saved food as an editor form, with its id and version.
async fn saved_form(ctx: &Ctx, id: Uuid) -> Result<(FoodForm, FoodInput), Error> {
    let hh = ctx.hh();
    let cat = Catalog::load(&ctx.app.db, hh).await?;
    let food = cat.get(id).filter(|f| !f.deleted).ok_or(Error::NotFound)?;
    let input = FoodInput::from_food(food, &cat, foods::steps(&ctx.app.db, hh, id).await?);
    let mut form = to_form(&input);
    form.id = Some(id);
    form.version = food.version;
    Ok((form, input))
}

async fn new(ctx: Ctx) -> HResult {
    let mut f = FoodForm { servings: "1".into(), ..Default::default() };
    pad(&mut f, PAD_ROWS);
    render_editor(&ctx, StatusCode::OK, &f, None, None).await
}

async fn edit(ctx: Ctx, Path(id): Path<Uuid>) -> HResult {
    let (mut f, _) = saved_form(&ctx, id).await?;
    pad(&mut f, PAD_ROWS);
    render_editor(&ctx, StatusCode::OK, &f, None, None).await
}

async fn create(ctx: Ctx, f: FormData) -> HResult {
    save(ctx, None, f).await
}

async fn update(ctx: Ctx, Path(id): Path<Uuid>, f: FormData) -> HResult {
    save(ctx, Some(id), f).await
}

async fn save(ctx: Ctx, id: Option<Uuid>, data: FormData) -> HResult {
    let (mut form, input) = read_form(&data);
    form.id = id;
    if data.get("op") == "more" {
        pad(&mut form, PAD_ROWS + 2);
        return render_editor(&ctx, StatusCode::OK, &form, None, None).await;
    }
    let input = match input {
        Ok(i) => i,
        Err(m) => {
            pad(&mut form, PAD_ROWS);
            return render_editor(&ctx, StatusCode::UNPROCESSABLE_ENTITY, &form, Some(&m), None).await;
        }
    };
    let app = &ctx.app;
    match foods::save(&app.db, &app.metrics, ctx.hh(), ctx.actor(), id.map(|id| (id, form.version)), input).await {
        Ok(saved) => {
            match saved.warning {
                Some(w) => ctx.flash("warn", w),
                None => ctx.flash("ok", "Food saved."),
            }
            Ok(ctx.redirect(&format!("/foods/{}", saved.id)))
        }
        Err(Error::Conflict) => {
            let id = id.ok_or(Error::Conflict)?;
            let (saved, _) = saved_form(&ctx, id).await?;
            form.version = saved.version;
            pad(&mut form, PAD_ROWS);
            render_editor(&ctx, StatusCode::CONFLICT, &form, None, Some(&saved)).await
        }
        Err(Error::Invalid(m)) => {
            pad(&mut form, PAD_ROWS);
            render_editor(&ctx, StatusCode::UNPROCESSABLE_ENTITY, &form, Some(&m), None).await
        }
        Err(e) => Err(e.into()),
    }
}

async fn delete(ctx: Ctx, Path(id): Path<Uuid>) -> HResult {
    foods::delete(&ctx.app.db, ctx.hh(), ctx.actor(), id).await?;
    ctx.flash("ok", "Removed from Foods. Meals and lists that used it still show it.");
    Ok(ctx.redirect("/foods"))
}

// ---------- import from a link ----------

async fn import_page(ctx: Ctx) -> HResult {
    Ok(ctx.render("Import a recipe", v::import(&ctx, "", None)))
}

async fn import(ctx: Ctx, f: FormData) -> HResult {
    let url = f.trimmed("url");
    match recipe_import::fetch(&ctx.app.metrics, url).await {
        Ok(input) => {
            let mut form = to_form(&input);
            pad(&mut form, PAD_ROWS);
            render_editor(&ctx, StatusCode::OK, &form, None, None).await
        }
        Err(Error::Invalid(m)) => {
            Ok(ctx.render_status(StatusCode::UNPROCESSABLE_ENTITY, "Import a recipe", v::import(&ctx, url, Some(&m))))
        }
        Err(e) => Err(e.into()),
    }
}

/// Fetches the source again and opens the editor on the existing food with
/// the fresh values, so the owner reviews before anything changes.
async fn reimport(ctx: Ctx, Path(id): Path<Uuid>) -> HResult {
    let (saved, current) = saved_form(&ctx, id).await?;
    let mut fresh = match recipe_import::fetch(&ctx.app.metrics, &current.source_url).await {
        Ok(i) => i,
        Err(Error::Invalid(m)) => {
            ctx.flash("error", m);
            return Ok(ctx.redirect(&format!("/foods/{id}")));
        }
        Err(e) => return Err(e.into()),
    };
    // Things a web page doesn't know stay as they are.
    fresh.aliases = current.aliases;
    fresh.yield_amount = current.yield_amount;
    fresh.unit = current.unit;
    fresh.density = current.density;
    if fresh.tags.is_empty() {
        fresh.tags = current.tags;
    }
    let mut form = to_form(&fresh);
    form.id = Some(id);
    form.version = saved.version;
    pad(&mut form, PAD_ROWS);
    render_editor(&ctx, StatusCode::OK, &form, None, None).await
}
