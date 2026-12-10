//! Prep sessions: list, detail, print view and owner editing.

use axum::Router;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::routing::{get, post};
use uuid::Uuid;

use super::{AppState, Ctx, FormData, HResult};
use crate::core::{Error, prep};
use crate::views::prep as v;

pub fn member_routes() -> Router<AppState> {
    Router::new()
        .route("/prep", get(index))
        .route("/prep/{id}", get(detail))
        .route("/prep/{id}/print", get(print))
}

pub fn owner_routes() -> Router<AppState> {
    Router::new()
        .route("/prep", post(create))
        .route("/prep/{id}", post(update))
        .route("/prep/{id}/delete", post(delete))
        .route("/prep/{id}/foods", post(set_food))
        .route("/prep/{id}/foods/{food}/delete", post(remove_food))
}

async fn render_index(ctx: &Ctx, status: StatusCode, f: &FormData, error: Option<&str>) -> HResult {
    let sessions = prep::sessions(&ctx.app.db, ctx.hh(), ctx.today()).await?;
    Ok(ctx.render_status(status, "Prep", v::index(ctx, &sessions, f.get("name"), f.get("date"), error)))
}

async fn index(ctx: Ctx) -> HResult {
    render_index(&ctx, StatusCode::OK, &FormData::default(), None).await
}

async fn render_detail(ctx: &Ctx, id: Uuid, status: StatusCode, error: Option<&str>) -> HResult {
    let view = prep::view(&ctx.app.db, ctx.hh(), id).await?;
    Ok(ctx.render_status(status, &view.session.name, v::detail(ctx, &view, error)))
}

async fn detail(ctx: Ctx, Path(id): Path<Uuid>) -> HResult {
    render_detail(&ctx, id, StatusCode::OK, None).await
}

async fn print(ctx: Ctx, Path(id): Path<Uuid>) -> HResult {
    let view = prep::view(&ctx.app.db, ctx.hh(), id).await?;
    Ok(ctx.render(&view.session.name, v::print(&ctx, &view)))
}

fn back(ctx: &Ctx, id: Uuid, done: &str) -> HResult {
    ctx.flash("ok", done);
    Ok(ctx.redirect(&format!("/prep/{id}")))
}

/// Redirects to the session, or re-renders it with a validation error.
async fn detail_result(ctx: &Ctx, id: Uuid, r: crate::core::Result<()>, done: &str) -> HResult {
    match r {
        Err(Error::Invalid(m)) => render_detail(ctx, id, StatusCode::UNPROCESSABLE_ENTITY, Some(&m)).await,
        Err(e) => Err(e.into()),
        Ok(()) => back(ctx, id, done),
    }
}

async fn create(ctx: Ctx, f: FormData) -> HResult {
    match prep::create(&ctx.app.db, ctx.hh(), f.get("name"), f.get("date")).await {
        Err(Error::Invalid(m)) => render_index(&ctx, StatusCode::UNPROCESSABLE_ENTITY, &f, Some(&m)).await,
        Err(e) => Err(e.into()),
        Ok(id) => back(&ctx, id, "Session created. Add the foods you're cooking."),
    }
}

async fn update(ctx: Ctx, Path(id): Path<Uuid>, f: FormData) -> HResult {
    let r = prep::update(&ctx.app.db, ctx.hh(), id, f.get("name"), f.get("date")).await;
    detail_result(&ctx, id, r, "Session saved.").await
}

async fn delete(ctx: Ctx, Path(id): Path<Uuid>) -> HResult {
    prep::delete(&ctx.app.db, ctx.hh(), id).await?;
    ctx.flash("ok", "Prep session removed.");
    Ok(ctx.redirect("/prep"))
}

async fn set_food(ctx: Ctx, Path(id): Path<Uuid>, f: FormData) -> HResult {
    let food_id = f.trimmed("food_id").parse().ok();
    let r = prep::set_food(&ctx.app.db, ctx.hh(), id, f.get("food"), food_id, f.amount("servings")).await;
    detail_result(&ctx, id, r, if food_id.is_some() { "Servings updated." } else { "Added to the session." }).await
}

async fn remove_food(ctx: Ctx, Path((id, food)): Path<(Uuid, Uuid)>) -> HResult {
    prep::remove_food(&ctx.app.db, ctx.hh(), id, food).await?;
    back(&ctx, id, "Taken out of the session.")
}
