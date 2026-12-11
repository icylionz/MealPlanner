//! Grocery lists: members browse and tick off; owners edit and generate.

use axum::Router;
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::routing::{get, post};
use uuid::Uuid;

use super::{AppState, Ctx, FormData, HResult};
use crate::core::grocery::{self as svc, ItemEdit, Target};
use crate::core::{Error, catalog::Catalog, parse_date};
use crate::views::Palette;
use crate::views::grocery::{self as v, GenerateForm};

pub fn member_routes() -> Router<AppState> {
    Router::new()
        .route("/grocery", get(index))
        .route("/grocery/{id}", get(show))
        .route("/grocery/items/{id}", get(item))
        .route("/grocery/items/{id}/toggle", post(toggle))
}

pub fn owner_routes() -> Router<AppState> {
    Router::new()
        .route("/grocery", post(create))
        .route("/grocery/generate", get(generate_page).post(generate))
        .route("/grocery/{id}", post(rename))
        .route("/grocery/{id}/delete", post(delete))
        .route("/grocery/{id}/items", post(add_item))
        .route("/grocery/items/{id}", post(update_item))
        .route("/grocery/items/{id}/cost", post(set_cost))
        .route("/grocery/items/{id}/convert", post(convert))
        .route("/grocery/items/{id}/delete", post(delete_item))
}

const AMOUNT_ERR: &str = "The amount needs to be a number, like 2 or 1.5";
const COST_ERR: &str = "The cost needs to be a number, like 4.50";

/// True when `field` was filled in but isn't a number.
fn bad_number(f: &FormData, field: &str) -> bool {
    !f.trimmed(field).is_empty() && f.amount(field).is_none()
}

async fn render_index(ctx: &Ctx, status: StatusCode, error: Option<&str>) -> HResult {
    let lists = svc::lists(&ctx.app.db, ctx.hh()).await?;
    Ok(ctx.render_status(status, "Grocery", v::index(ctx, &lists, error)))
}

async fn index(ctx: Ctx) -> HResult {
    render_index(&ctx, StatusCode::OK, None).await
}

async fn create(ctx: Ctx, f: FormData) -> HResult {
    match svc::create_list(&ctx.app.db, ctx.hh(), ctx.actor(), f.get("name")).await {
        Err(Error::Invalid(m)) => render_index(&ctx, StatusCode::UNPROCESSABLE_ENTITY, Some(&m)).await,
        Err(e) => Err(e.into()),
        Ok(id) => Ok(ctx.redirect(&format!("/grocery/{id}"))),
    }
}

#[derive(serde::Deserialize)]
struct ListQuery {
    #[serde(default)]
    group: String,
}

/// The list's page, grouped by tag when the form or query asked for it.
fn list_path(list: Uuid, by_tag: bool) -> String {
    if by_tag { format!("/grocery/{list}?group=tag") } else { format!("/grocery/{list}") }
}

async fn render_list(ctx: &Ctx, status: StatusCode, id: Uuid, error: Option<&str>) -> HResult {
    render_list_as(ctx, status, id, false, error).await
}

async fn render_list_as(ctx: &Ctx, status: StatusCode, id: Uuid, by_tag: bool, error: Option<&str>) -> HResult {
    let view = svc::list(&ctx.app.db, ctx.hh(), id).await?;
    let name = view.list.name.clone();
    // Aisle bands only show when grouped, so only then load the tag colours.
    let palette = if by_tag { Palette::new(Catalog::load(&ctx.app.db, ctx.hh()).await?.tags()) } else { Palette::default() };
    Ok(ctx.render_status(status, &name, v::list(ctx, &view, by_tag, &palette, error)))
}

async fn show(ctx: Ctx, Path(id): Path<Uuid>, Query(q): Query<ListQuery>) -> HResult {
    render_list_as(&ctx, StatusCode::OK, id, q.group == "tag", None).await
}

/// Redirects to `to`, or re-renders the list with a validation error.
async fn list_result(ctx: &Ctx, id: Uuid, r: crate::core::Result<()>, to: &str) -> HResult {
    match r {
        Err(Error::Invalid(m)) => render_list(ctx, StatusCode::UNPROCESSABLE_ENTITY, id, Some(&m)).await,
        Err(e) => Err(e.into()),
        Ok(()) => Ok(ctx.redirect(to)),
    }
}

async fn rename(ctx: Ctx, Path(id): Path<Uuid>, f: FormData) -> HResult {
    let r = svc::rename_list(&ctx.app.db, ctx.hh(), ctx.actor(), id, f.get("name")).await;
    list_result(&ctx, id, r, &format!("/grocery/{id}")).await
}

async fn delete(ctx: Ctx, Path(id): Path<Uuid>) -> HResult {
    svc::delete_list(&ctx.app.db, ctx.hh(), ctx.actor(), id).await?;
    ctx.flash("ok", "List removed.");
    Ok(ctx.redirect("/grocery"))
}

async fn add_item(ctx: Ctx, Path(id): Path<Uuid>, f: FormData) -> HResult {
    if bad_number(&f, "amount") {
        return render_list(&ctx, StatusCode::UNPROCESSABLE_ENTITY, id, Some(AMOUNT_ERR)).await;
    }
    let r = svc::add_item(&ctx.app.db, ctx.hh(), ctx.actor(), id, f.get("name"), f.amount("amount"), f.get("unit")).await;
    list_result(&ctx, id, r, &format!("/grocery/{id}")).await
}

async fn toggle(ctx: Ctx, Path(id): Path<Uuid>, f: FormData) -> HResult {
    let list = svc::set_checked(&ctx.app.db, ctx.hh(), ctx.actor(), id, f.checked("checked")).await?;
    Ok(ctx.redirect(&format!("{}#item-{id}", list_path(list, f.get("group") == "tag"))))
}

/// The price box on a list row; an empty box clears the cost.
async fn set_cost(ctx: Ctx, Path(id): Path<Uuid>, f: FormData) -> HResult {
    let by_tag = f.get("group") == "tag";
    let list: Uuid = f.get("list").parse().map_err(|_| Error::NotFound)?;
    if bad_number(&f, "cost") {
        return render_list_as(&ctx, StatusCode::UNPROCESSABLE_ENTITY, list, by_tag, Some(COST_ERR)).await;
    }
    match svc::set_cost(&ctx.app.db, ctx.hh(), ctx.actor(), id, f.amount("cost")).await {
        Err(Error::Invalid(m)) => render_list_as(&ctx, StatusCode::UNPROCESSABLE_ENTITY, list, by_tag, Some(&m)).await,
        Err(e) => Err(e.into()),
        Ok(list) => Ok(ctx.redirect(&format!("{}#item-{id}", list_path(list, by_tag)))),
    }
}

async fn render_item(ctx: &Ctx, status: StatusCode, id: Uuid, error: Option<&str>) -> HResult {
    let view = svc::item(&ctx.app.db, ctx.hh(), id).await?;
    let name = view.item.name.clone();
    Ok(ctx.render_status(status, &name, v::item(ctx, &view, error)))
}

async fn item(ctx: Ctx, Path(id): Path<Uuid>) -> HResult {
    render_item(&ctx, StatusCode::OK, id, None).await
}

async fn item_result(ctx: &Ctx, id: Uuid, r: crate::core::Result<()>, done: &str) -> HResult {
    match r {
        Err(Error::Invalid(m)) => render_item(ctx, StatusCode::UNPROCESSABLE_ENTITY, id, Some(&m)).await,
        Err(e) => Err(e.into()),
        Ok(()) => {
            ctx.flash("ok", done);
            Ok(ctx.redirect(&format!("/grocery/items/{id}")))
        }
    }
}

async fn update_item(ctx: Ctx, Path(id): Path<Uuid>, f: FormData) -> HResult {
    if bad_number(&f, "amount") {
        return render_item(&ctx, StatusCode::UNPROCESSABLE_ENTITY, id, Some(AMOUNT_ERR)).await;
    }
    if bad_number(&f, "cost") {
        return render_item(&ctx, StatusCode::UNPROCESSABLE_ENTITY, id, Some(COST_ERR)).await;
    }
    let edit = ItemEdit {
        name: f.get("name"),
        amount: f.amount("amount").unwrap_or(0.0),
        unit: f.get("unit"),
        variant: f.get("variant"),
        note: f.get("note"),
        cost: f.amount("cost"),
    };
    let r = svc::update_item(&ctx.app.db, ctx.hh(), ctx.actor(), id, &edit).await;
    item_result(&ctx, id, r, "Item saved.").await
}

async fn convert(ctx: Ctx, Path(id): Path<Uuid>, f: FormData) -> HResult {
    let r = svc::convert_item(&ctx.app.db, ctx.hh(), ctx.actor(), id, f.get("unit")).await;
    item_result(&ctx, id, r, "Amount converted. Only this list changed.").await
}

async fn delete_item(ctx: Ctx, Path(id): Path<Uuid>) -> HResult {
    let list = svc::delete_item(&ctx.app.db, ctx.hh(), ctx.actor(), id).await?;
    ctx.flash("ok", "Item removed from the list.");
    Ok(ctx.redirect(&format!("/grocery/{list}")))
}

async fn render_generate(ctx: &Ctx, status: StatusCode, mut form: GenerateForm, error: Option<&str>) -> HResult {
    let (db, hh) = (&ctx.app.db, ctx.hh());
    let cat = Catalog::load(db, hh).await?;
    // A food passed by id (from a food's page) shows by name.
    if let Some(f) = form.food.parse::<Uuid>().ok().and_then(|id| cat.get(id)) {
        form.food = f.name.clone();
    }
    let meals = svc::meal_choices(db, hh, ctx.today(), form.meal.parse().ok()).await?;
    let lists = svc::lists(db, hh).await?;
    let foods: Vec<&str> = cat.active().map(|f| f.name.as_str()).collect();
    Ok(ctx.render_status(status, "Add ingredients", v::generate(ctx, &form, &meals, &foods, &lists, error)))
}

async fn generate_page(ctx: Ctx, Query(mut form): Query<GenerateForm>) -> HResult {
    if form.mode.is_empty() {
        form.mode = if !form.meal.is_empty() {
            "meal"
        } else if !form.food.is_empty() {
            "food"
        } else {
            "range"
        }
        .into();
    }
    if form.from.is_empty() {
        form.from = ctx.today().to_string();
    }
    if form.to.is_empty() {
        form.to = (ctx.today() + chrono::Days::new(6)).to_string();
    }
    if form.servings.is_empty() {
        form.servings = "4".into();
    }
    render_generate(&ctx, StatusCode::OK, form, None).await
}

async fn generate(ctx: Ctx, f: FormData) -> HResult {
    let form = GenerateForm {
        mode: f.get("mode").into(),
        from: f.get("from").into(),
        to: f.get("to").into(),
        meal: f.get("meal").into(),
        food: f.get("food").into(),
        servings: f.get("servings").into(),
        list: f.get("list").into(),
    };
    let what = match form.mode.as_str() {
        "range" => Target::Range { from: parse_date(&form.from), to: parse_date(&form.to) },
        "meal" => Target::Meal(form.meal.parse().ok()),
        "food" => Target::Food { food: form.food.clone(), servings: f.amount("servings") },
        _ => return render_generate(&ctx, StatusCode::UNPROCESSABLE_ENTITY, form, Some("Choose what to add")).await,
    };
    let list = form.list.parse().ok();
    match svc::generate(&ctx.app.db, &ctx.app.metrics, ctx.hh(), ctx.actor(), what, list).await {
        Err(Error::Invalid(m)) => render_generate(&ctx, StatusCode::UNPROCESSABLE_ENTITY, form, Some(&m)).await,
        Err(e) => Err(e.into()),
        Ok((id, n)) => {
            ctx.flash("ok", if n == 1 { "Added 1 item to the list.".to_string() } else { format!("Added {n} items to the list.") });
            Ok(ctx.redirect(&format!("/grocery/{id}")))
        }
    }
}
