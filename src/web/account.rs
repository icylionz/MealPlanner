//! Sign in/up, onboarding, household administration and account settings.

use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use serde::Deserialize;
use uuid::Uuid;

use super::middleware::{ClientIp, cookie, set_cookie};
use super::{AppState, Ctx, FormData, HResult};
use crate::core::auth::{self, LoginError};
use crate::core::{Error, households};
use crate::views::account as v;

const SESSION_MAX_AGE: i64 = 30 * 24 * 3600;

pub fn public_routes() -> Router<AppState> {
    Router::new()
        .route("/login", get(login_page).post(login))
        .route("/signup", get(signup_page).post(signup))
        .route("/join/{code}", get(join_link))
}

pub fn authed_routes() -> Router<AppState> {
    Router::new()
        .route("/logout", post(logout))
        .route("/welcome", get(welcome_page))
        .route("/welcome/create", post(welcome_create))
        .route("/welcome/join", post(welcome_join))
}

pub fn member_routes() -> Router<AppState> {
    Router::new()
        .route("/", get(home))
        .route("/household", get(household_page))
        .route("/household/switch", post(household_switch))
        .route("/household/new", post(household_new))
        .route("/household/join", post(household_join))
        .route("/settings", get(settings_page))
        .route("/settings/profile", post(settings_profile))
        .route("/settings/password", post(settings_password))
        .route("/settings/tokens", post(token_create))
        .route("/settings/tokens/{id}/revoke", post(token_revoke))
}

pub fn owner_routes() -> Router<AppState> {
    Router::new()
        .route("/household/rename", post(household_rename))
        .route("/household/invites", post(invite_create))
        .route("/household/invites/{id}/revoke", post(invite_revoke))
        .route("/household/members/{id}/remove", post(member_remove))
        .route("/household/members/{id}/owner", post(member_make_owner))
}

#[derive(Deserialize, Default)]
struct InviteQuery {
    #[serde(default)]
    invite: String,
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn after_auth(ctx: &Ctx, invite: &str) -> Response {
    if invite.is_empty() { ctx.redirect("/today") } else { ctx.redirect(&format!("/welcome?invite={}", enc(invite))) }
}

fn with_session(ctx: &Ctx, raw: &str, mut res: Response) -> Response {
    let c = set_cookie(&ctx.app, &ctx.app.cfg.session_cookie_name, raw, SESSION_MAX_AGE);
    res.headers_mut().append(header::SET_COOKIE, c);
    res
}

async fn home(ctx: Ctx) -> Response {
    ctx.redirect("/today")
}

async fn login_page(ctx: Ctx, Query(q): Query<InviteQuery>) -> Response {
    if ctx.identity.is_some() {
        return after_auth(&ctx, &q.invite);
    }
    ctx.render("Sign in", v::login(&ctx, "", &q.invite, None))
}

async fn login(ctx: Ctx, Extension(ip): Extension<ClientIp>, f: FormData) -> HResult {
    let (email, invite) = (f.get("email"), f.get("invite"));
    let app = &ctx.app;
    match auth::login(&app.db, &app.throttle, &app.metrics, email, f.get("password"), &ip.0).await? {
        Err(LoginError::Throttled) => Ok(ctx.render_status(
            StatusCode::TOO_MANY_REQUESTS,
            "Sign in",
            v::login(&ctx, email, invite, Some("Too many tries. Wait a few minutes, then try again.")),
        )),
        Err(LoginError::Bad) => Ok(ctx.render_status(
            StatusCode::UNAUTHORIZED,
            "Sign in",
            v::login(&ctx, email, invite, Some("That email and password don't match. Check both and try again.")),
        )),
        Ok(acc) => {
            let raw = auth::start_session(&app.db, acc.id).await?;
            Ok(with_session(&ctx, &raw, after_auth(&ctx, invite)))
        }
    }
}

async fn signup_page(ctx: Ctx, Query(q): Query<InviteQuery>) -> Response {
    if ctx.identity.is_some() {
        return after_auth(&ctx, &q.invite);
    }
    ctx.render("Create account", v::signup(&ctx, "", "", &q.invite, None))
}

async fn signup(ctx: Ctx, f: FormData) -> HResult {
    let (name, email, invite) = (f.get("name"), f.get("email"), f.get("invite"));
    match auth::signup(&ctx.app.db, name, email, f.get("password")).await {
        Err(Error::Invalid(m)) => Ok(ctx.render_status(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Create account",
            v::signup(&ctx, name, email, invite, Some(&m)),
        )),
        Err(e) => Err(e.into()),
        Ok(acc) => {
            let raw = auth::start_session(&ctx.app.db, acc.id).await?;
            let to = if invite.is_empty() { "/welcome".to_string() } else { format!("/welcome?invite={}", enc(invite)) };
            Ok(with_session(&ctx, &raw, ctx.redirect(&to)))
        }
    }
}

async fn logout(ctx: Ctx, headers: HeaderMap) -> HResult {
    let name = &ctx.app.cfg.session_cookie_name;
    if let Some(raw) = cookie(&headers, name) {
        auth::logout(&ctx.app.db, raw).await?;
    }
    let mut res = ctx.redirect("/login");
    res.headers_mut().append(header::SET_COOKIE, set_cookie(&ctx.app, name, "", 0));
    Ok(res)
}

async fn join_link(ctx: Ctx, Path(code): Path<String>) -> Response {
    if ctx.identity.is_none() {
        return ctx.redirect(&format!("/signup?invite={}", enc(&code)));
    }
    ctx.redirect(&format!("/welcome?invite={}", enc(&code)))
}

async fn welcome_page(ctx: Ctx, Query(q): Query<InviteQuery>) -> Response {
    if ctx.id().household.is_some() && q.invite.is_empty() {
        return ctx.redirect("/today");
    }
    ctx.render("Welcome", v::welcome(&ctx, &q.invite, None, None))
}

async fn welcome_create(ctx: Ctx, f: FormData) -> HResult {
    let id = ctx.id();
    match households::create(&ctx.app.db, &id.account, f.get("name")).await {
        Err(Error::Invalid(m)) => {
            Ok(ctx.render_status(StatusCode::UNPROCESSABLE_ENTITY, "Welcome", v::welcome(&ctx, "", Some(&m), None)))
        }
        Err(e) => Err(e.into()),
        Ok(hh) => {
            auth::switch_household(&ctx.app.db, id, hh).await?;
            ctx.flash("ok", "Your household is ready. Start by planning a meal or adding a recipe.");
            Ok(ctx.redirect("/today"))
        }
    }
}

async fn welcome_join(ctx: Ctx, f: FormData) -> HResult {
    let id = ctx.id();
    match households::join(&ctx.app.db, &ctx.app.metrics, &id.account, f.get("code")).await {
        Err(Error::Invalid(m)) => Ok(ctx.render_status(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Welcome",
            v::welcome(&ctx, f.get("code"), None, Some(&m)),
        )),
        Err(e) => Err(e.into()),
        Ok(hh) => {
            auth::switch_household(&ctx.app.db, id, hh).await?;
            ctx.flash("ok", "You're in. Here's what your household has planned.");
            Ok(ctx.redirect("/today"))
        }
    }
}

/// "scheme://host" as the browser sees this app.
fn origin(ctx: &Ctx, headers: &HeaderMap) -> String {
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("localhost");
    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|h| h.to_str().ok())
        .unwrap_or(if ctx.app.cfg.production() { "https" } else { "http" });
    format!("{scheme}://{host}")
}

fn join_base(ctx: &Ctx, headers: &HeaderMap) -> String {
    format!("{}{}", origin(ctx, headers), ctx.path("/join/"))
}

async fn render_household(ctx: &Ctx, headers: &HeaderMap, status: StatusCode, error: Option<&str>) -> HResult {
    let hh = ctx.hh();
    let members = households::members(&ctx.app.db, hh).await?;
    let invites = if ctx.owner() { households::invites(&ctx.app.db, hh).await? } else { vec![] };
    let body = v::household(ctx, &members, &invites, &join_base(ctx, headers), error);
    Ok(ctx.render_status(status, "Household", body))
}

async fn household_page(ctx: Ctx, headers: HeaderMap) -> HResult {
    render_household(&ctx, &headers, StatusCode::OK, None).await
}

/// Redirects back to the household page, or re-renders it with a validation error.
async fn household_result(ctx: &Ctx, headers: &HeaderMap, r: crate::core::Result<()>, done: &str) -> HResult {
    match r {
        Err(Error::Invalid(m)) => render_household(ctx, headers, StatusCode::UNPROCESSABLE_ENTITY, Some(&m)).await,
        Err(e) => Err(e.into()),
        Ok(()) => {
            if !done.is_empty() {
                ctx.flash("ok", done);
            }
            Ok(ctx.redirect("/household"))
        }
    }
}

fn form_uuid(f: &FormData, name: &str) -> Result<Uuid, Error> {
    f.trimmed(name).parse().map_err(|_| Error::NotFound)
}

async fn household_switch(ctx: Ctx, f: FormData) -> HResult {
    auth::switch_household(&ctx.app.db, ctx.id(), form_uuid(&f, "household")?).await?;
    Ok(ctx.redirect("/today"))
}

async fn household_new(ctx: Ctx, headers: HeaderMap, f: FormData) -> HResult {
    let id = ctx.id();
    let r = households::create(&ctx.app.db, &id.account, f.get("name")).await;
    match r {
        Ok(hh) => {
            auth::switch_household(&ctx.app.db, id, hh).await?;
            ctx.flash("ok", "Your new household is ready, and it's the one open now.");
            Ok(ctx.redirect("/today"))
        }
        Err(e) => household_result(&ctx, &headers, Err(e), "").await,
    }
}

async fn household_join(ctx: Ctx, headers: HeaderMap, f: FormData) -> HResult {
    let id = ctx.id();
    match households::join(&ctx.app.db, &ctx.app.metrics, &id.account, f.get("code")).await {
        Ok(hh) => {
            auth::switch_household(&ctx.app.db, id, hh).await?;
            ctx.flash("ok", "You joined the household, and it's the one open now.");
            Ok(ctx.redirect("/today"))
        }
        Err(e) => household_result(&ctx, &headers, Err(e), "").await,
    }
}

async fn household_rename(ctx: Ctx, headers: HeaderMap, f: FormData) -> HResult {
    let r = households::rename(&ctx.app.db, ctx.hh(), f.get("name")).await;
    household_result(&ctx, &headers, r, "Household renamed.").await
}

async fn invite_create(ctx: Ctx, headers: HeaderMap, f: FormData) -> HResult {
    let days = f.int("days").unwrap_or(7);
    let uses = f.int("max_uses").unwrap_or(0).clamp(0, 1000) as i32;
    let r = households::create_invite(&ctx.app.db, ctx.hh(), ctx.actor(), days, uses).await;
    household_result(&ctx, &headers, r, "Invite created. Share the link or the code.").await
}

async fn invite_revoke(ctx: Ctx, headers: HeaderMap, Path(id): Path<Uuid>) -> HResult {
    let r = households::revoke_invite(&ctx.app.db, ctx.hh(), id).await;
    household_result(&ctx, &headers, r, "Invite revoked.").await
}

async fn member_remove(ctx: Ctx, headers: HeaderMap, Path(id): Path<Uuid>) -> HResult {
    let r = households::remove_member(&ctx.app.db, ctx.hh(), id).await;
    household_result(&ctx, &headers, r, "Member removed.").await
}

async fn member_make_owner(ctx: Ctx, headers: HeaderMap, Path(member): Path<Uuid>) -> HResult {
    let members = households::members(&ctx.app.db, ctx.hh()).await?;
    let target = members.iter().find(|m| m.id == member).ok_or(Error::NotFound)?;
    let r = households::transfer_ownership(&ctx.app.db, ctx.hh(), ctx.actor(), target.account_id).await;
    household_result(&ctx, &headers, r, &format!("{} is now the owner.", target.name)).await
}

/// The settings page. `form` echoes a rejected profile edit; `token` is a
/// just-created token or a token error.
async fn render_settings(
    ctx: &Ctx,
    headers: &HeaderMap,
    status: StatusCode,
    form: Option<(&str, &str)>,
    errors: (Option<&str>, Option<&str>),
    token: Result<Option<&str>, &str>,
) -> HResult {
    let a = &ctx.id().account;
    let (name, email) = form.unwrap_or((&a.name, &a.email));
    let list = auth::api_tokens(&ctx.app.db, a.id).await?;
    let mcp_url = format!("{}{}", origin(ctx, headers), ctx.path("/mcp"));
    let tokens = v::Tokens { list: &list, created: token.ok().flatten(), error: token.err(), mcp_url: &mcp_url };
    Ok(ctx.render_status(status, "Settings", v::settings(ctx, name, email, errors.0, errors.1, &tokens)))
}

async fn settings_page(ctx: Ctx, headers: HeaderMap) -> HResult {
    render_settings(&ctx, &headers, StatusCode::OK, None, (None, None), Ok(None)).await
}

/// Renders the page directly instead of redirecting: the raw token must not
/// travel in the flash cookie.
async fn token_create(ctx: Ctx, headers: HeaderMap, f: FormData) -> HResult {
    match auth::create_api_token(&ctx.app.db, ctx.actor(), f.get("name")).await {
        Ok(raw) => render_settings(&ctx, &headers, StatusCode::OK, None, (None, None), Ok(Some(&raw))).await,
        Err(Error::Invalid(m)) => render_settings(&ctx, &headers, StatusCode::UNPROCESSABLE_ENTITY, None, (None, None), Err(&m)).await,
        Err(e) => Err(e.into()),
    }
}

async fn token_revoke(ctx: Ctx, Path(id): Path<Uuid>) -> HResult {
    auth::revoke_api_token(&ctx.app.db, ctx.actor(), id).await?;
    ctx.flash("ok", "Token revoked.");
    Ok(ctx.redirect("/settings"))
}

async fn settings_profile(ctx: Ctx, headers: HeaderMap, f: FormData) -> HResult {
    match auth::update_profile(&ctx.app.db, ctx.actor(), f.get("name"), f.get("email")).await {
        Err(Error::Invalid(m)) => {
            let form = Some((f.get("name"), f.get("email")));
            render_settings(&ctx, &headers, StatusCode::UNPROCESSABLE_ENTITY, form, (Some(&m), None), Ok(None)).await
        }
        Err(e) => Err(e.into()),
        Ok(()) => {
            ctx.flash("ok", "Profile saved.");
            Ok(ctx.redirect("/settings"))
        }
    }
}

async fn settings_password(ctx: Ctx, headers: HeaderMap, f: FormData) -> HResult {
    match auth::change_password(&ctx.app.db, ctx.id(), f.get("current"), f.get("new")).await {
        Err(Error::Invalid(m)) => render_settings(&ctx, &headers, StatusCode::UNPROCESSABLE_ENTITY, None, (None, Some(&m)), Ok(None)).await,
        Err(e) => Err(e.into()),
        Ok(()) => {
            ctx.flash("ok", "Password changed. Other devices have been signed out.");
            Ok(ctx.redirect("/settings"))
        }
    }
}
