//! Data page: JSON export and import (FR15). Export and import are owner-only.

use axum::Router;
use axum::extract::{Multipart, RawQuery};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};

use super::{AppState, Ctx, FormData, HResult};
use crate::core::transfer::{self, Report};
use crate::core::{Error, invalid};
use crate::views::data as v;

/// Largest export file accepted for import.
const MAX_FILE: usize = 20 * 1024 * 1024;

pub fn member_routes() -> Router<AppState> {
    Router::new().route("/data", get(page))
}

pub fn owner_routes() -> Router<AppState> {
    Router::new().route("/data/export", get(export)).route("/data/import", post(import))
}

fn render(ctx: &Ctx, status: StatusCode, report: Option<&Report>, error: Option<&str>) -> Response {
    ctx.render_status(status, "Data", v::page(ctx, report, error))
}

async fn page(ctx: Ctx) -> Response {
    render(&ctx, StatusCode::OK, None, None)
}

async fn export(ctx: Ctx, RawQuery(q): RawQuery) -> HResult {
    let q = FormData::parse(q.unwrap_or_default().as_bytes()).unwrap_or_default();
    let mut chosen = transfer::pick(q.all("section").into_iter().chain(q.all("sections")));
    if chosen.is_empty() {
        chosen = transfer::SECTIONS.to_vec();
    }
    let name = &ctx.id().household.as_ref().expect("household").name;
    let doc = transfer::export(&ctx.app.db, ctx.hh(), name, &chosen).await?;
    let body = serde_json::to_vec_pretty(&doc).map_err(anyhow::Error::from)?;
    let file = format!("attachment; filename=\"meals-export-{}.json\"", ctx.today().format("%Y-%m-%d"));
    Ok(([(header::CONTENT_TYPE, "application/json".to_string()), (header::CONTENT_DISPOSITION, file)], body).into_response())
}

/// Reads the multipart upload: the file plus the chosen sections.
async fn read_upload(mut mp: Multipart) -> crate::core::Result<(Vec<u8>, Vec<String>)> {
    let bad = |_| Error::Invalid("We couldn't read that upload. Choose the file again and retry.".into());
    let (mut file, mut sections) = (None, vec![]);
    while let Some(mut field) = mp.next_field().await.map_err(bad)? {
        match field.name() {
            Some("file") => {
                let mut buf = Vec::new();
                while let Some(chunk) = field.chunk().await.map_err(bad)? {
                    if buf.len() + chunk.len() > MAX_FILE {
                        return invalid("That file is larger than 20 MB, which is too big to be a Meals export.");
                    }
                    buf.extend_from_slice(&chunk);
                }
                file = Some(buf);
            }
            Some("section") => sections.push(field.text().await.map_err(bad)?),
            _ => {}
        }
    }
    match file {
        Some(f) if !f.is_empty() => Ok((f, sections)),
        _ => invalid("Choose an export file first."),
    }
}

async fn import(ctx: Ctx, mp: Multipart) -> HResult {
    let result = match read_upload(mp).await {
        Ok((data, sections)) => {
            let chosen = transfer::pick(sections.iter().map(String::as_str));
            if chosen.is_empty() {
                invalid("Choose at least one section to import.")
            } else {
                transfer::import(&ctx.app.db, &ctx.app.metrics, ctx.hh(), ctx.actor(), &data, &chosen).await
            }
        }
        Err(e) => Err(e),
    };
    match result {
        Ok(rep) => Ok(render(&ctx, StatusCode::OK, Some(&rep), None)),
        Err(Error::Invalid(m)) => Ok(render(&ctx, StatusCode::UNPROCESSABLE_ENTITY, None, Some(&m))),
        Err(e) => Err(e.into()),
    }
}
