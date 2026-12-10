//! Request id + logging, security headers, CSRF, sessions, flash and guards.

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use axum::body::{Body, to_bytes};
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::Sha256;
use subtle::ConstantTimeEq;

use super::AppState;
use super::ctx::{Ctx, ErrorMessage, Flash};
use super::form::FormData;
use crate::core::auth;

/// Urlencoded forms are buffered before auth for the CSRF check; keep them
/// small. File uploads are multipart and limited by the router instead.
const BODY_LIMIT: usize = 1024 * 1024;

/// Reads one cookie from the request headers.
pub fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}

/// A Set-Cookie value: HttpOnly, SameSite=Lax, Secure in production,
/// scoped to the base path. `max_age` 0 deletes the cookie.
pub fn set_cookie(app: &AppState, name: &str, value: &str, max_age: i64) -> HeaderValue {
    let path = if app.cfg.base_path.is_empty() { "/" } else { &app.cfg.base_path };
    let secure = if app.cfg.production() { "; Secure" } else { "" };
    HeaderValue::from_str(&format!("{name}={value}; Path={path}; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}"))
        .expect("cookie header")
}

/// The direct peer, unless it is a trusted proxy: then the right-most
/// forwarded address that is not itself trusted.
pub fn client_ip(app: &AppState, req: &Request) -> String {
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip());
    let Some(peer) = peer else { return "unknown".into() };
    let trusted = |ip: &IpAddr| app.cfg.trusted_proxies.iter().any(|n| n.contains(ip));
    if !trusted(&peer) {
        return peer.to_string();
    }
    let fwd = req.headers().get("x-forwarded-for").and_then(|v| v.to_str().ok()).unwrap_or("");
    fwd.rsplit(',')
        .filter_map(|p| p.trim().parse::<IpAddr>().ok())
        .find(|ip| !trusted(ip))
        .unwrap_or(peer)
        .to_string()
}

#[derive(Clone)]
pub struct ClientIp(pub String);

pub async fn request_log(State(app): State<AppState>, mut req: Request, next: Next) -> Response {
    let start = Instant::now();
    let mut buf = [0u8; 8];
    rand::thread_rng().fill_bytes(&mut buf);
    let rid = hex::encode(buf);
    let ip = client_ip(&app, &req);
    req.extensions_mut().insert(ClientIp(ip.clone()));
    let (method, mut path) = (req.method().clone(), req.uri().path().to_string());
    // Invite codes are secrets; keep them out of the logs.
    if let Some(i) = path.find("/join/") {
        path.truncate(i + "/join/".len());
        path.push('…');
    }
    let mut res = next.run(req).await;
    res.headers_mut().insert("x-request-id", HeaderValue::from_str(&rid).unwrap());
    if !path.contains("/static/") && !path.ends_with("/healthz") {
        tracing::info!(request_id = %rid, method = %method, path = %path, status = res.status().as_u16(),
            duration_ms = start.elapsed().as_millis() as u64, ip = %ip, "request");
    }
    res
}

pub async fn secure_headers(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    h.insert("referrer-policy", HeaderValue::from_static("same-origin"));
    h.insert(
        "content-security-policy",
        HeaderValue::from_static(
            "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'",
        ),
    );
    res
}

fn sign_csrf(app: &AppState, nonce: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(app.cfg.session_secret.as_bytes()).expect("hmac key");
    mac.update(format!("csrf:{nonce}").as_bytes());
    format!("{nonce}.{}", hex::encode(mac.finalize().into_bytes()))
}

fn valid_csrf(app: &AppState, token: &str) -> bool {
    token.split_once('.').is_some_and(|(nonce, _)| !nonce.is_empty() && bool::from(sign_csrf(app, nonce).as_bytes().ct_eq(token.as_bytes())))
}

#[derive(Clone)]
pub struct CsrfToken(pub String);

/// Signed double-submit cookie: every non-GET request must echo the cookie's
/// value in its `_csrf` form field (or, for multipart uploads, the query
/// string). Signing stops a planted cookie from being accepted.
pub async fn csrf(State(app): State<AppState>, req: Request, next: Next) -> Response {
    let name = format!("{}_csrf", app.cfg.session_cookie_name);
    let existing = cookie(req.headers(), &name).filter(|t| valid_csrf(&app, t)).map(str::to_string);
    let (mut parts, body) = req.into_parts();
    let body = if matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS) {
        body
    } else {
        let multipart = parts
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("multipart/form-data"));
        let (sent, body) = if multipart {
            let q = parts.uri.query().unwrap_or("");
            (FormData::parse(q.as_bytes()).unwrap_or_default().get("_csrf").to_string(), body)
        } else {
            let Ok(bytes) = to_bytes(body, BODY_LIMIT).await else {
                return (StatusCode::PAYLOAD_TOO_LARGE, "Request too large").into_response();
            };
            (FormData::parse(&bytes).unwrap_or_default().get("_csrf").to_string(), Body::from(bytes))
        };
        let ok = existing.as_deref().is_some_and(|t| bool::from(t.as_bytes().ct_eq(sent.as_bytes())));
        if !ok {
            let msg = "Your session went stale. Go back, reload the page and try again.";
            return crate::views::layout::standalone_error(&app.cfg.base_path, StatusCode::FORBIDDEN, msg);
        }
        body
    };
    let (token, fresh) = match existing {
        Some(t) => (t, false),
        None => {
            let mut buf = [0u8; 16];
            rand::thread_rng().fill_bytes(&mut buf);
            (sign_csrf(&app, &hex::encode(buf)), true)
        }
    };
    parts.extensions.insert(CsrfToken(token.clone()));
    let mut res = next.run(Request::from_parts(parts, body)).await;
    if fresh {
        res.headers_mut().append(header::SET_COOKIE, set_cookie(&app, &name, &token, 365 * 24 * 3600));
    }
    res
}

fn decode_flash(v: &str) -> Option<Flash> {
    let raw = String::from_utf8(B64.decode(v).ok()?).ok()?;
    let (tone, text) = raw.split_once('|')?;
    Some(Flash { tone: tone.into(), text: text.into() })
}

/// Resolves the caller, builds the request `Ctx`, carries flash messages
/// across redirects and renders error pages.
pub async fn session(State(app): State<AppState>, mut req: Request, next: Next) -> Response {
    let name = app.cfg.session_cookie_name.clone();
    let flash_name = format!("{name}_flash");
    let raw = cookie(req.headers(), &name).unwrap_or("").to_string();
    let mut clear_session = false;
    let identity = if raw.is_empty() {
        None
    } else {
        match auth::resolve(&app.db, &raw).await {
            Ok(Some(id)) => Some(Arc::new(id)),
            Ok(None) => {
                clear_session = true;
                None
            }
            Err(e) => {
                tracing::error!(error = ?e, "session lookup failed");
                return (StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong").into_response();
            }
        }
    };
    let flash = cookie(req.headers(), &flash_name).and_then(decode_flash);
    let route = req.uri().path().strip_prefix(app.cfg.base_path.as_str()).unwrap_or("/").to_string();
    let csrf = req.extensions().get::<CsrfToken>().map(|t| t.0.clone()).unwrap_or_default();
    let ctx = Ctx {
        app: app.clone(),
        identity,
        csrf,
        route,
        flash: flash.clone(),
        flash_out: Arc::new(Mutex::new(None)),
    };
    req.extensions_mut().insert(ctx.clone());
    let mut res = next.run(req).await;
    if let Some(ErrorMessage(msg)) = res.extensions().get::<ErrorMessage>().cloned() {
        res = ctx.error_page(res.status(), &msg);
    }
    let redirect = res.status().is_redirection();
    let h = res.headers_mut();
    if clear_session {
        h.append(header::SET_COOKIE, set_cookie(&app, &name, "", 0));
    }
    // A redirect carries the queued flash; a rendered page consumes the old one.
    if let Some(f) = ctx.flash_out.lock().unwrap().take() {
        let v = B64.encode(format!("{}|{}", f.tone, f.text));
        h.append(header::SET_COOKIE, set_cookie(&app, &flash_name, &v, 60));
    } else if flash.is_some() && !redirect {
        h.append(header::SET_COOKIE, set_cookie(&app, &flash_name, "", 0));
    }
    res
}

pub async fn require_auth(ctx: Ctx, req: Request, next: Next) -> Response {
    if ctx.identity.is_none() {
        return ctx.redirect("/login");
    }
    next.run(req).await
}

pub async fn require_household(ctx: Ctx, req: Request, next: Next) -> Response {
    if ctx.id().household.is_none() {
        return ctx.redirect("/welcome");
    }
    next.run(req).await
}

/// Guards every route that changes household data.
pub async fn require_owner(ctx: Ctx, req: Request, next: Next) -> Response {
    if !ctx.owner() {
        let mut res = StatusCode::FORBIDDEN.into_response();
        res.extensions_mut().insert(ErrorMessage("Only the household owner can do that.".into()));
        return res;
    }
    next.run(req).await
}
