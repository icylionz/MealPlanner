use axum::Router;

use super::AppState;

pub fn member_routes() -> Router<AppState> {
    Router::new()
}

pub fn owner_routes() -> Router<AppState> {
    Router::new()
}
