//! HTTP-level test client: drives the real router against a fresh database,
//! keeping cookies and echoing the CSRF token like a browser form would.
#![allow(dead_code)]

use std::collections::HashMap;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use mealplanner::config::Config;
use mealplanner::web;
use sqlx::PgPool;
use tower::ServiceExt;

pub struct Client {
    pub router: Router,
    pub db: PgPool,
    cookies: HashMap<String, String>,
}

pub struct Res {
    pub status: StatusCode,
    pub location: Option<String>,
    pub body: String,
    pub headers: axum::http::HeaderMap,
}

impl Res {
    #[track_caller]
    pub fn assert_redirect(&self, to: &str) {
        assert_eq!(self.status, StatusCode::SEE_OTHER, "body: {}", self.body);
        assert_eq!(self.location.as_deref(), Some(to));
    }

    #[track_caller]
    pub fn assert_ok(&self) {
        assert_eq!(self.status, StatusCode::OK, "body: {}", self.body);
    }

    #[track_caller]
    pub fn assert_contains(&self, s: &str) {
        assert!(self.body.contains(s), "expected {s:?} in body:\n{}", self.body);
    }

    #[track_caller]
    pub fn assert_not_contains(&self, s: &str) {
        assert!(!self.body.contains(s), "did not expect {s:?} in body");
    }
}

impl Client {
    pub fn new(db: PgPool) -> Client {
        Client::with_config(db, Config::test(""))
    }

    pub fn with_config(db: PgPool, cfg: Config) -> Client {
        Client { router: web::router(web::App::new(cfg, db.clone())), db, cookies: HashMap::new() }
    }

    /// Another browser against the same app and database.
    pub fn other(&self) -> Client {
        Client { router: self.router.clone(), db: self.db.clone(), cookies: HashMap::new() }
    }

    fn cookie_header(&self) -> String {
        self.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
    }

    pub fn csrf(&self) -> String {
        self.cookies.iter().find(|(k, _)| k.ends_with("_csrf")).map(|(_, v)| v.clone()).unwrap_or_default()
    }

    pub async fn send(&mut self, req: Request<Body>) -> Res {
        let res = self.router.clone().oneshot(req).await.unwrap();
        for v in res.headers().get_all(header::SET_COOKIE) {
            let v = v.to_str().unwrap();
            let pair = v.split(';').next().unwrap();
            let (k, val) = pair.split_once('=').unwrap();
            if v.contains("Max-Age=0") {
                self.cookies.remove(k);
            } else {
                self.cookies.insert(k.to_string(), val.to_string());
            }
        }
        let status = res.status();
        let headers = res.headers().clone();
        let location = headers.get(header::LOCATION).map(|l| l.to_str().unwrap().to_string());
        let body = String::from_utf8_lossy(&res.into_body().collect().await.unwrap().to_bytes()).to_string();
        Res { status, location, body, headers }
    }

    pub async fn get(&mut self, path: &str) -> Res {
        let req = Request::get(path).header(header::COOKIE, self.cookie_header()).body(Body::empty()).unwrap();
        self.send(req).await
    }

    /// POSTs a urlencoded form, adding `_csrf` (fetching a page first if needed).
    pub async fn post(&mut self, path: &str, form: &[(&str, &str)]) -> Res {
        if self.csrf().is_empty() {
            self.get("/healthz").await;
            self.get("/login").await;
        }
        let mut pairs: Vec<(&str, &str)> = form.to_vec();
        let token = self.csrf();
        pairs.push(("_csrf", &token));
        let body = serde_urlencoded::to_string(&pairs).unwrap();
        let req = Request::post(path)
            .header(header::COOKIE, self.cookie_header())
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .unwrap();
        self.send(req).await
    }

    /// POSTs a multipart body with one file field; CSRF goes in the query.
    pub async fn post_file(&mut self, path: &str, field: &str, filename: &str, content: &[u8], extra: &[(&str, &str)]) -> Res {
        if self.csrf().is_empty() {
            self.get("/login").await;
        }
        let boundary = "XBOUNDARYX";
        let mut body = Vec::new();
        for (k, v) in extra {
            body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes());
        }
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{filename}\"\r\nContent-Type: application/json\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(content);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let sep = if path.contains('?') { '&' } else { '?' };
        let req = Request::post(format!("{path}{sep}_csrf={}", self.csrf()))
            .header(header::COOKIE, self.cookie_header())
            .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
            .body(Body::from(body))
            .unwrap();
        self.send(req).await
    }

    pub async fn signup(&mut self, name: &str, email: &str) -> Res {
        self.post("/signup", &[("name", name), ("email", email), ("password", "password123")]).await
    }

    /// Signs up and creates a household; the client is then its owner.
    pub async fn owner(&mut self, email: &str) {
        self.signup("Olive Owner", email).await.assert_redirect("/welcome");
        self.post("/welcome/create", &[("name", "Test House")]).await.assert_redirect("/today");
    }

    /// Creates an invite as the owner and returns its code.
    pub async fn invite_code(&mut self) -> String {
        self.post("/household/invites", &[("days", "7"), ("max_uses", "0")]).await.assert_redirect("/household");
        sqlx::query_scalar("SELECT code FROM invites ORDER BY created_at DESC LIMIT 1").fetch_one(&self.db).await.unwrap()
    }

    /// A second client that joined this owner's household as a member.
    pub async fn member(&mut self, email: &str) -> Client {
        let code = self.invite_code().await;
        let mut m = self.other();
        m.signup("Max Member", email).await;
        m.post("/welcome/join", &[("code", &code)]).await.assert_redirect("/today");
        m
    }

    pub async fn hh(&self) -> uuid::Uuid {
        sqlx::query_scalar("SELECT id FROM households WHERE NOT is_template ORDER BY created_at LIMIT 1")
            .fetch_one(&self.db)
            .await
            .unwrap()
    }

    /// The id of a food by name in the first household.
    pub async fn food_id(&self, name: &str) -> uuid::Uuid {
        sqlx::query_scalar("SELECT id FROM foods WHERE name = $1 AND household_id = $2 AND deleted_at IS NULL")
            .bind(name)
            .bind(self.hh().await)
            .fetch_one(&self.db)
            .await
            .unwrap()
    }
}
