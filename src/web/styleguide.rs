//! The style guide page, for checking the design system against the real stylesheet.

use axum::Router;
use axum::response::Response;
use axum::routing::get;

use super::{AppState, Ctx};
use crate::views::styleguide as v;

pub fn member_routes() -> Router<AppState> {
    Router::new().route("/styleguide", get(page))
}

async fn page(ctx: Ctx) -> Response {
    ctx.render("Style guide", v::page(&ctx))
}
