//! Per-request context handed to every handler: the caller, CSRF token,
//! flash message and helpers for base-path-aware links and rendering.

use std::sync::{Arc, Mutex};

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::NaiveDate;
use maud::Markup;
use uuid::Uuid;

use super::AppState;
use crate::core::auth::Identity;
use crate::views;

#[derive(Clone, Debug, PartialEq)]
pub struct Flash {
    /// "ok" or "error".
    pub tone: String,
    pub text: String,
}

/// Carried on an error response so the session layer can render the page.
#[derive(Clone, Debug)]
pub struct ErrorMessage(pub String);

#[derive(Clone)]
pub struct Ctx {
    pub app: AppState,
    pub identity: Option<Arc<Identity>>,
    pub csrf: String,
    /// Request path with the base path stripped, for navigation state.
    pub route: String,
    pub flash: Option<Flash>,
    pub(super) flash_out: Arc<Mutex<Option<Flash>>>,
}

impl<S: Send + Sync> FromRequestParts<S> for Ctx {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<Ctx>()
            .cloned()
            .ok_or_else(|| (StatusCode::INTERNAL_SERVER_ERROR, "missing request context").into_response())
    }
}

impl Ctx {
    /// The signed-in caller. Only call on routes behind `require_auth`.
    pub fn id(&self) -> &Identity {
        self.identity.as_deref().expect("route requires auth")
    }

    /// The active household. Only call on routes behind `require_household`.
    pub fn hh(&self) -> Uuid {
        self.id().household.as_ref().expect("route requires a household").id
    }

    /// The acting account, for authorship columns.
    pub fn actor(&self) -> Uuid {
        self.id().account.id
    }

    pub fn owner(&self) -> bool {
        self.identity.as_ref().is_some_and(|i| i.owner())
    }

    pub fn today(&self) -> NaiveDate {
        crate::core::today(self.app.cfg.timezone)
    }

    /// An app-local URL under the base path.
    pub fn path(&self, p: &str) -> String {
        format!("{}{}", self.app.cfg.base_path, p)
    }

    /// Post/Redirect/Get: 303 to an app-local path.
    pub fn redirect(&self, p: &str) -> Response {
        (StatusCode::SEE_OTHER, [(header::LOCATION, self.path(p))]).into_response()
    }

    /// Queues a one-shot message for the next page.
    pub fn flash(&self, tone: &str, text: impl Into<String>) {
        *self.flash_out.lock().unwrap() = Some(Flash { tone: tone.into(), text: text.into() });
    }

    pub fn render(&self, title: &str, body: Markup) -> Response {
        self.render_status(StatusCode::OK, title, body)
    }

    pub fn render_status(&self, status: StatusCode, title: &str, body: Markup) -> Response {
        (status, views::layout::page(self, title, body)).into_response()
    }

    pub fn error_page(&self, status: StatusCode, msg: &str) -> Response {
        self.render_status(status, "Something's not right", views::layout::error(self, status, msg))
    }
}
