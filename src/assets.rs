//! Static assets embedded in the binary, the web manifest and service worker.

use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::web::AppState;

/// Cache-busting token for asset URLs: a hash of every embedded file, so any
/// change to the stylesheet, script or fonts gives browsers and the service
/// worker a new URL and a new cache.
pub static VERSION: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    let h = FILES.iter().flat_map(|(name, _, body)| name.bytes().chain(body.iter().copied())).fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    });
    format!("{h:016x}")
});

const FILES: &[(&str, &str, &[u8])] = &[
    ("app.css", "text/css; charset=utf-8", include_bytes!("../assets/app.css")),
    ("app.js", "text/javascript; charset=utf-8", include_bytes!("../assets/app.js")),
    ("htmx.min.js", "text/javascript; charset=utf-8", include_bytes!("../assets/htmx.min.js")),
    ("icon.svg", "image/svg+xml", include_bytes!("../assets/icon.svg")),
    ("icon-192.png", "image/png", include_bytes!("../assets/icon-192.png")),
    ("icon-512.png", "image/png", include_bytes!("../assets/icon-512.png")),
    ("fonts/archivo-latin.woff2", "font/woff2", include_bytes!("../assets/fonts/archivo-latin.woff2")),
    ("fonts/archivo-latin-ext.woff2", "font/woff2", include_bytes!("../assets/fonts/archivo-latin-ext.woff2")),
];

pub async fn serve(Path(path): Path<String>) -> Response {
    match FILES.iter().find(|(name, _, _)| *name == path) {
        Some((_, mime, body)) => {
            ([(header::CONTENT_TYPE, *mime), (header::CACHE_CONTROL, "public, max-age=3600")], *body).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

pub async fn manifest(State(app): State<AppState>) -> Response {
    let base = &app.cfg.base_path;
    let body = serde_json::json!({
        "name": "Meals",
        "short_name": "Meals",
        "start_url": format!("{base}/today"),
        "scope": format!("{base}/"),
        "display": "standalone",
        "background_color": "#eef0f5",
        "theme_color": "#1b3fd1",
        "icons": [
            {"src": format!("{base}/static/icon-192.png"), "sizes": "192x192", "type": "image/png"},
            {"src": format!("{base}/static/icon-512.png"), "sizes": "512x512", "type": "image/png"},
            {"src": format!("{base}/static/icon.svg"), "sizes": "any", "type": "image/svg+xml"}
        ]
    });
    ([(header::CONTENT_TYPE, "application/manifest+json")], body.to_string()).into_response()
}

/// Caches static assets only; pages always come from the network.
pub async fn service_worker(State(app): State<AppState>) -> Response {
    let base = &app.cfg.base_path;
    let js = format!(
        r#"const CACHE = "meals-{version}";
const STATIC = "{base}/static/";
self.addEventListener("install", (e) => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(
  caches.keys().then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k)))).then(() => self.clients.claim())
));
self.addEventListener("fetch", (e) => {{
  const url = new URL(e.request.url);
  if (e.request.method !== "GET" || url.origin !== location.origin || !url.pathname.startsWith(STATIC)) return;
  e.respondWith(caches.open(CACHE).then((c) => c.match(e.request).then((hit) => hit || fetch(e.request).then((res) => {{
    if (res.ok) c.put(e.request, res.clone());
    return res;
  }}))));
}});
"#,
        version = *VERSION
    );
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")],
        js,
    )
        .into_response()
}
