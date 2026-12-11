//! HTTP layer: routing, middleware (sessions, CSRF, roles) and thin handlers.

mod account;
mod ctx;
mod data;
mod foods;
mod form;
mod grocery;
mod mcp;
mod middleware;
mod plan;
mod prep;
mod styleguide;

use std::sync::Arc;

use axum::Router;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use sqlx::PgPool;

pub use ctx::Ctx;
pub use form::FormData;

use crate::config::Config;
use crate::core::Metrics;
use crate::core::auth::Throttle;

pub struct App {
    pub cfg: Config,
    pub db: PgPool,
    pub metrics: Metrics,
    pub throttle: Throttle,
}

pub type AppState = Arc<App>;

impl App {
    pub fn new(cfg: Config, db: PgPool) -> AppState {
        let throttle = Throttle::new(cfg.login_throttle_threshold, cfg.login_throttle_window, cfg.login_throttle_block);
        Arc::new(App { cfg, db, metrics: Metrics::default(), throttle })
    }
}

pub fn router(state: AppState) -> Router {
    let base = state.cfg.base_path.clone();

    // Routes every household member may use.
    let member = Router::new()
        .merge(plan::member_routes())
        .merge(foods::member_routes())
        .merge(grocery::member_routes())
        .merge(prep::member_routes())
        .merge(data::member_routes())
        .merge(account::member_routes())
        .merge(styleguide::member_routes());
    // Routes that change household data: owners only.
    let owner = Router::new()
        .merge(plan::owner_routes())
        .merge(foods::owner_routes())
        .merge(grocery::owner_routes())
        .merge(prep::owner_routes())
        .merge(data::owner_routes())
        .merge(account::owner_routes())
        .route_layer(axum::middleware::from_fn(middleware::require_owner));
    let household = member
        .merge(owner)
        .route_layer(axum::middleware::from_fn(middleware::require_household));
    let authed = account::authed_routes()
        .merge(household)
        .route_layer(axum::middleware::from_fn(middleware::require_auth));
    let app = account::public_routes()
        .merge(authed)
        .layer(axum::middleware::from_fn_with_state(state.clone(), middleware::session))
        .layer(axum::middleware::from_fn_with_state(state.clone(), middleware::csrf));

    // Token-authenticated, so outside the session and CSRF layers.
    let mcp = Router::new()
        .route_service("/mcp", mcp::service(state.clone()))
        .route_layer(axum::middleware::from_fn_with_state(state.clone(), mcp::require_token));

    let root = Router::new()
        .route("/static/{*path}", get(crate::assets::serve))
        .route("/healthz", get(|| async { "ok" }))
        .route("/metrics", get(metrics))
        .route("/manifest.webmanifest", get(crate::assets::manifest))
        .route("/sw.js", get(crate::assets::service_worker))
        .merge(mcp)
        .merge(app)
        .fallback(not_found)
        .layer(DefaultBodyLimit::max(40 * 1024 * 1024))
        .layer(axum::middleware::from_fn(middleware::secure_headers))
        .layer(axum::middleware::from_fn_with_state(state.clone(), middleware::request_log))
        .with_state(state);

    if base.is_empty() {
        root
    } else {
        // `nest` matches "/base" but not "/base/"; send both that and the host
        // root to the landing page.
        let to = format!("{base}/today");
        let to2 = to.clone();
        Router::new()
            .nest(&base, root)
            .route(&format!("{base}/"), get(move || async move { Redirect::to(&to) }))
            .route("/", get(move || async move { Redirect::to(&to2) }))
    }
}

async fn metrics(State(app): State<AppState>) -> Response {
    let mut out = String::new();
    for (k, v) in app.metrics.snapshot() {
        out.push_str(&format!("{k} {v}\n"));
    }
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], out).into_response()
}

async fn not_found(State(app): State<AppState>) -> Response {
    crate::views::layout::standalone_error(&app.cfg.base_path, StatusCode::NOT_FOUND, "We couldn't find that page.")
}

/// What handlers return.
pub type HResult = Result<Response, WebError>;

/// A handler failure, rendered as an error page.
#[derive(Debug)]
pub struct WebError(pub crate::core::Error);

impl<E: Into<crate::core::Error>> From<E> for WebError {
    fn from(e: E) -> Self {
        WebError(e.into())
    }
}

impl IntoResponse for WebError {
    fn into_response(self) -> Response {
        use crate::core::Error;
        let (status, msg) = match &self.0 {
            Error::NotFound => (StatusCode::NOT_FOUND, "We couldn't find that page.".to_string()),
            Error::Forbidden => (StatusCode::FORBIDDEN, "Only the household owner can do that.".to_string()),
            Error::Invalid(m) => (StatusCode::UNPROCESSABLE_ENTITY, m.clone()),
            Error::Conflict => (StatusCode::CONFLICT, "Someone else changed this while you were editing. Reload and try again.".to_string()),
            Error::Internal(e) => {
                tracing::error!(error = ?e, "request failed");
                (StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on our side. Try again in a moment.".to_string())
            }
        };
        // The page is rendered by `ctx::render_error` from the response extension,
        // where the request's Ctx is available.
        let mut res = status.into_response();
        res.extensions_mut().insert(ctx::ErrorMessage(msg));
        res
    }
}
