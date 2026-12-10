mod common;

use axum::http::StatusCode;
use common::Client;
use sqlx::PgPool;

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn signup_onboarding_and_login(db: PgPool) {
    let mut c = Client::new(db);
    c.get("/today").await.assert_redirect("/login");
    c.signup("Ada Cook", "ada@example.com").await.assert_redirect("/welcome");
    c.get("/today").await.assert_redirect("/welcome");
    c.post("/welcome/create", &[("name", "Lovelace")]).await.assert_redirect("/today");
    let r = c.get("/today").await;
    r.assert_ok();
    r.assert_contains("Lovelace");
    // starter template cloned
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM foods WHERE household_id = $1").bind(c.hh().await).fetch_one(&c.db).await.unwrap();
    assert!(n >= 40);

    c.post("/logout", &[]).await.assert_redirect("/login");
    c.get("/today").await.assert_redirect("/login");
    let bad = c.post("/login", &[("email", "ada@example.com"), ("password", "nope-nope")]).await;
    assert_eq!(bad.status, StatusCode::UNAUTHORIZED);
    bad.assert_contains("don't match");
    c.post("/login", &[("email", "ADA@example.com"), ("password", "password123")]).await.assert_redirect("/today");
    c.get("/today").await.assert_ok();
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn signup_validates(db: PgPool) {
    let mut c = Client::new(db);
    c.signup("Ada", "ada@example.com").await;
    let mut d = c.other();
    let r = d.signup("Ada 2", "Ada@Example.com").await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("already has an account");
    let r = d.post("/signup", &[("name", "X"), ("email", "x@example.com"), ("password", "short")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn login_is_throttled(db: PgPool) {
    let mut c = Client::new(db);
    c.signup("Ada", "ada@example.com").await;
    c.post("/logout", &[]).await;
    for _ in 0..5 {
        c.post("/login", &[("email", "ada@example.com"), ("password", "wrong-password")]).await;
    }
    let r = c.post("/login", &[("email", "ada@example.com"), ("password", "password123")]).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn csrf_is_required(db: PgPool) {
    let mut c = Client::new(db);
    c.get("/login").await;
    let req = axum::http::Request::post("/login")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(axum::body::Body::from("email=a%40b.com&password=x"))
        .unwrap();
    assert_eq!(c.send(req).await.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn invites_roles_and_ownership(db: PgPool) {
    let mut o = Client::new(db);
    o.owner("owner@example.com").await;
    let mut m = o.member("member@example.com").await;
    m.get("/today").await.assert_ok();
    // members cannot administer
    assert_eq!(m.post("/household/rename", &[("name", "Mine")]).await.status, StatusCode::FORBIDDEN);
    let page = m.get("/household").await;
    page.assert_not_contains("Invite someone");

    // invalid / revoked invites
    let mut x = o.other();
    x.signup("Xena", "x@example.com").await;
    let r = x.post("/welcome/join", &[("code", "NOPE")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("isn't valid");
    let code = o.invite_code().await;
    let id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM invites WHERE code = $1").bind(&code).fetch_one(&o.db).await.unwrap();
    o.post(&format!("/household/invites/{id}/revoke"), &[]).await.assert_redirect("/household");
    assert_eq!(x.post("/welcome/join", &[("code", &code)]).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    // an invite link works for a signed-out visitor
    let code = o.invite_code().await;
    let mut y = o.other();
    y.get(&format!("/join/{code}")).await.assert_redirect(&format!("/signup?invite={code}"));
    y.post("/signup", &[("name", "Yan"), ("email", "y@example.com"), ("password", "password123"), ("invite", &code)])
        .await
        .assert_redirect(&format!("/welcome?invite={code}"));
    y.post("/welcome/join", &[("code", &format!("http://host/join/{code}"))]).await.assert_redirect("/today");

    // transfer ownership
    let member_row: uuid::Uuid = sqlx::query_scalar(
        "SELECT m.id FROM household_members m JOIN accounts a ON a.id = m.account_id WHERE a.email = 'member@example.com'",
    )
    .fetch_one(&o.db)
    .await
    .unwrap();
    o.post(&format!("/household/members/{member_row}/owner"), &[]).await.assert_redirect("/household");
    assert_eq!(o.post("/household/rename", &[("name", "Mine")]).await.status, StatusCode::FORBIDDEN);
    m.post("/household/rename", &[("name", "Mine")]).await.assert_redirect("/household");

    // remove a member: loses access at once
    let y_row: uuid::Uuid = sqlx::query_scalar(
        "SELECT m.id FROM household_members m JOIN accounts a ON a.id = m.account_id WHERE a.email = 'y@example.com'",
    )
    .fetch_one(&o.db)
    .await
    .unwrap();
    m.post(&format!("/household/members/{y_row}/remove"), &[]).await.assert_redirect("/household");
    y.get("/today").await.assert_redirect("/welcome");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn settings_profile_and_password(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("a@example.com").await;
    let mut other = c.other();
    other.signup("B", "b@example.com").await;
    let r = c.post("/settings/profile", &[("name", "Ada"), ("email", "b@example.com")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("value=\"Ada\"");
    c.post("/settings/profile", &[("name", "Ada Byron"), ("email", "ada@example.com")]).await.assert_redirect("/settings");
    let r = c.post("/settings/password", &[("current", "wrong"), ("new", "newpassword")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    c.post("/settings/password", &[("current", "password123"), ("new", "newpassword")]).await.assert_redirect("/settings");
    c.post("/logout", &[]).await;
    c.post("/login", &[("email", "ada@example.com"), ("password", "newpassword")]).await.assert_redirect("/today");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn base_path_and_health(db: PgPool) {
    let mut cfg = mealplanner::config::Config::test("");
    cfg.base_path = "/meals".into();
    let mut c = Client::with_config(db, cfg);
    assert_eq!(c.get("/meals/healthz").await.body, "ok");
    c.get("/meals/today").await.assert_redirect("/meals/login");
    let r = c.get("/meals/").await;
    assert!(r.status.is_redirection(), "{}", r.status);
    assert_eq!(r.location.as_deref(), Some("/meals/today"));
    c.get("/meals").await.assert_redirect("/meals/login");
    c.get("/meals/static/app.css").await.assert_ok();
    let r = c.get("/meals/login").await;
    r.assert_contains("action=\"/meals/login\"");
}
