mod common;

use axum::http::StatusCode;
use chrono::{Datelike, NaiveDate, TimeDelta};
use common::{Client, Res};
use sqlx::PgPool;
use uuid::Uuid;

fn today() -> NaiveDate {
    mealplanner::core::today(chrono_tz::UTC)
}

fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

async fn owner(db: PgPool) -> Client {
    let mut c = Client::new(db);
    c.owner("owner@example.com").await;
    c
}

/// Creates a meal and returns its id from the redirect.
async fn create(c: &mut Client, form: &[(&str, &str)]) -> Uuid {
    let r = c.post("/meals", form).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "body: {}", r.body);
    r.location.unwrap().trim_start_matches("/meals/").parse().unwrap()
}

async fn simple(c: &mut Client, date: NaiveDate, time: &str, food: &str) -> Uuid {
    create(c, &[("date", &iso(date)), ("time", time), ("servings", "4"), ("food", food)]).await
}

async fn version(c: &Client, id: Uuid) -> i32 {
    sqlx::query_scalar("SELECT version FROM meal_plan WHERE id = $1").bind(id).fetch_one(&c.db).await.unwrap()
}

async fn live_series(c: &Client, id: Uuid) -> Vec<(NaiveDate, String, f64)> {
    sqlx::query_as(
        "SELECT plan_date, title, servings FROM meal_plan
         WHERE series_id = (SELECT series_id FROM meal_plan WHERE id = $1) AND deleted_at IS NULL ORDER BY plan_date",
    )
    .bind(id)
    .fetch_all(&c.db)
    .await
    .unwrap()
}

fn pos(r: &Res, s: &str) -> usize {
    r.body.find(s).unwrap_or_else(|| panic!("{s:?} missing"))
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn create_meal_with_extras_and_override(db: PgPool) {
    let mut c = owner(db).await;
    let day = today() + TimeDelta::days(1);
    // date and time come first
    let r = c.get(&format!("/meals/new?date={}", iso(day))).await;
    r.assert_ok();
    r.assert_contains("Choose recipes");
    r.assert_not_contains("name=\"food\"");
    let r = c.get(&format!("/meals/new?date={}&time=12:30", iso(day))).await;
    r.assert_contains("value=\"12:30\"");
    r.assert_contains("name=\"food\"");
    r.assert_contains("<option value=\"Spaghetti\">");

    // "More rows" re-renders with extra blank rows and keeps values
    let r = c.post("/meals", &[("date", &iso(day)), ("time", "12:30"), ("food", "Spaghetti"), ("extra_food", "Carrot"), ("extra_servings", ""), ("op", "more")]).await;
    r.assert_ok();
    assert_eq!(r.body.matches("name=\"extra_food\"").count(), 5);
    r.assert_contains("value=\"Carrot\"");

    let id = create(
        &mut c,
        &[
            ("date", &iso(day)),
            ("time", "12:30"),
            ("servings", "4"),
            ("food", "spaghetti"),
            ("extra_food", "Carrot"),
            ("extra_servings", ""),
            ("extra_food", "White rice"),
            ("extra_servings", "2"),
            ("extra_food", ""),
            ("extra_servings", ""),
            ("title", "Pasta night"),
            ("notes", "Use the big pot"),
            ("link", "https://example.com/pasta"),
        ],
    )
    .await;
    let rows: Vec<(String, Option<f64>)> = sqlx::query_as(
        "SELECT f.name, r.servings_override FROM scheduled_meal_recipes r JOIN foods f ON f.id = r.food_id WHERE r.meal_id = $1 ORDER BY r.sort_order",
    )
    .bind(id)
    .fetch_all(&c.db)
    .await
    .unwrap();
    assert_eq!(rows, vec![("Carrot".into(), None), ("White rice".into(), Some(2.0))]);

    let r = c.get(&format!("/meals/{id}")).await;
    r.assert_ok();
    r.assert_contains("Pasta night");
    r.assert_contains("Use the big pot");
    r.assert_contains(&format!("/foods/{}", c.food_id("Spaghetti").await));
    r.assert_contains("Serves 2 · set for this recipe");
    r.assert_contains("Serves 4");
    r.assert_contains(r#"href="https://example.com/pasta" target="_blank" rel="noopener noreferrer nofollow""#);
    r.assert_contains(&format!("/grocery/generate?meal={id}"));
    r.assert_contains(&format!("/meals/{id}/edit"));

    // shows on the plan under its day
    let r = c.get(&format!("/plan?date={}", iso(day))).await;
    r.assert_contains("Pasta night");

    // validation
    let r = c.post("/meals", &[("date", &iso(day)), ("time", "12:30"), ("servings", "4"), ("food", "Unicorn stew")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("no food called Unicorn stew");
    r.assert_contains("value=\"Unicorn stew\"");
    let r = c.post("/meals", &[("date", &iso(day)), ("time", "1230"), ("servings", "4"), ("food", "Spaghetti")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = c.post("/meals", &[("date", &iso(day)), ("time", "12:30"), ("servings", "0"), ("food", "Spaghetti")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn link_must_be_web(db: PgPool) {
    let mut c = owner(db).await;
    let r = c
        .post("/meals", &[("date", &iso(today())), ("time", "12:00"), ("servings", "2"), ("food", "Spaghetti"), ("link", "javascript:alert(1)")])
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("must start with http");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM meal_plan").fetch_one(&c.db).await.unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn today_orders_meals_and_highlights_next(db: PgPool) {
    let mut c = owner(db).await;
    let r = c.get("/today").await;
    r.assert_ok();
    r.assert_contains("Nothing planned today");
    r.assert_contains("Plan a meal");

    simple(&mut c, today(), "23:59", "Spaghetti").await;
    simple(&mut c, today(), "00:00", "White rice").await;
    simple(&mut c, today() + TimeDelta::days(1), "08:00", "Carrot").await;
    let r = c.get("/today").await;
    r.assert_ok();
    // the hero is the next one; the list is chronological with the past dimmed
    let hero = pos(&r, "class=\"hero\"");
    assert!(pos(&r, "Up next") > hero);
    let list = pos(&r, "Today's meals");
    let rice = list + r.body[list..].find("White rice").unwrap();
    let spag = list + r.body[list..].find("Spaghetti").unwrap();
    assert!(rice < spag);
    r.assert_contains("class=\"meal past\"");
    assert!(r.body[hero..list].contains("Spaghetti"));
    // tomorrow's meal is only counted
    r.assert_contains("1 meal");
    r.assert_not_contains(">Carrot<");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn plan_day_and_week_views(db: PgPool) {
    let mut c = owner(db).await;
    // a fixed Wednesday; the week runs Monday 2 to Sunday 8 March
    let wed = NaiveDate::from_ymd_opt(2026, 3, 4).unwrap();
    simple(&mut c, wed, "18:00", "Spaghetti").await;
    simple(&mut c, wed + TimeDelta::days(7), "18:00", "White rice").await;

    let r = c.get("/plan?view=day&date=2026-03-04").await;
    r.assert_ok();
    r.assert_contains("Spaghetti");
    r.assert_not_contains("White rice");
    r.assert_contains("Monday 2 March");
    r.assert_contains("Sunday 8 March");
    r.assert_contains("/meals/new?date=2026-03-02");
    r.assert_contains("Nothing planned.");
    // prev / next keep the view
    r.assert_contains("/plan?view=day&amp;date=2026-02-25");
    r.assert_contains("/plan?view=day&amp;date=2026-03-11");

    let r = c.get("/plan?view=week&date=2026-03-11").await;
    r.assert_ok();
    r.assert_contains("class=\"week\"");
    r.assert_contains("White rice");
    r.assert_not_contains("Spaghetti");
    r.assert_contains("/meals/new?date=2026-03-15");

    // default is this week
    let r = c.get("/plan").await;
    r.assert_ok();
    let monday = today() - TimeDelta::days(today().weekday().num_days_from_monday() as i64);
    r.assert_contains(&format!("/meals/new?date={}", iso(monday)));
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn recurring_weekly_creates_linked_occurrences(db: PgPool) {
    let mut c = owner(db).await;
    // Monday 2 March to Sunday 29 March, Mondays and Thursdays: 8 meals
    let id = create(
        &mut c,
        &[
            ("date", "2026-03-02"),
            ("time", "18:00"),
            ("servings", "4"),
            ("food", "Spaghetti"),
            ("extra_food", "Carrot"),
            ("extra_servings", "1"),
            ("repeat", "weekly"),
            ("weekday", "0"),
            ("weekday", "3"),
            ("until", "2026-03-29"),
        ],
    )
    .await;
    let rows = live_series(&c, id).await;
    assert_eq!(rows.len(), 8);
    assert_eq!(rows[1].0, NaiveDate::from_ymd_opt(2026, 3, 5).unwrap());
    let extras: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM scheduled_meal_recipes r JOIN meal_plan m ON m.id = r.meal_id WHERE m.series_id IS NOT NULL",
    )
    .fetch_one(&c.db)
    .await
    .unwrap();
    assert_eq!(extras, 8);
    let byweekday: String = sqlx::query_scalar("SELECT byweekday FROM meal_series").fetch_one(&c.db).await.unwrap();
    assert_eq!(byweekday, "MO,TH");
    let r = c.get(&format!("/meals/{id}")).await;
    r.assert_contains("Every Mon, Thu until 29 March 2026");
    r.assert_contains("value=\"future\"");

    // daily, capped at a year
    let r = c
        .post("/meals", &[("date", "2026-03-02"), ("time", "08:00"), ("servings", "1"), ("food", "Rolled oats"), ("repeat", "daily"), ("until", "2027-06-01")])
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("up to a year");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn edit_scopes(db: PgPool) {
    let mut c = owner(db).await;
    let daily = |until: &'static str| {
        vec![("date", "2026-03-02"), ("time", "18:00"), ("servings", "4"), ("food", "Spaghetti"), ("repeat", "daily"), ("until", until)]
    };
    let first = create(&mut c, &daily("2026-03-06")).await;
    let ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM meal_plan WHERE series_id IS NOT NULL ORDER BY plan_date").fetch_all(&c.db).await.unwrap();
    assert_eq!(ids.len(), 5);
    assert_eq!(ids[0], first);
    let r = c.get(&format!("/meals/{}/edit", ids[2])).await;
    r.assert_ok();
    r.assert_contains("Apply changes to");

    let edit = |date: &'static str, title: &'static str, scope: &'static str, v: String| {
        vec![
            ("date", date.to_string()),
            ("time", "19:00".to_string()),
            ("servings", "3".to_string()),
            ("food", "Spaghetti".to_string()),
            ("title", title.to_string()),
            ("scope", scope.to_string()),
            ("version", v),
        ]
    };
    let post = async |c: &mut Client, id: Uuid, form: Vec<(&str, String)>| {
        let pairs: Vec<(&str, &str)> = form.iter().map(|(k, v)| (*k, v.as_str())).collect();
        c.post(&format!("/meals/{id}"), &pairs).await
    };

    // this occurrence
    let v = version(&c, ids[2]).await.to_string();
    post(&mut c, ids[2], edit("2026-03-04", "Only Wed", "this", v)).await.assert_redirect(&format!("/meals/{}", ids[2]));
    let titles: Vec<String> = live_series(&c, first).await.into_iter().map(|r| r.1).collect();
    assert_eq!(titles, vec!["", "", "Only Wed", "", ""]);

    // this and future, from Thursday: dates stay put
    let v = version(&c, ids[3]).await.to_string();
    post(&mut c, ids[3], edit("2026-04-01", "Later", "future", v)).await.assert_redirect(&format!("/meals/{}", ids[3]));
    let rows = live_series(&c, first).await;
    assert_eq!(rows.iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), vec!["", "", "Only Wed", "Later", "Later"]);
    assert_eq!(rows[3].0, NaiveDate::from_ymd_opt(2026, 3, 5).unwrap());
    assert_eq!(rows[4].2, 3.0);
    assert_eq!(rows[0].2, 4.0);

    // all occurrences
    let v = version(&c, ids[1]).await.to_string();
    post(&mut c, ids[1], edit("2026-03-03", "Everything", "all", v)).await.assert_redirect(&format!("/meals/{}", ids[1]));
    assert!(live_series(&c, first).await.iter().all(|r| r.1 == "Everything" && r.2 == 3.0));
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn delete_scopes(db: PgPool) {
    let mut c = owner(db).await;
    let form = [("date", "2026-03-02"), ("time", "18:00"), ("servings", "4"), ("food", "Spaghetti"), ("repeat", "daily"), ("until", "2026-03-06")];
    let first = create(&mut c, &form).await;
    let ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM meal_plan ORDER BY plan_date").fetch_all(&c.db).await.unwrap();

    c.post(&format!("/meals/{}/delete", ids[1]), &[("scope", "this")]).await.assert_redirect("/plan?view=day&date=2026-03-03");
    assert_eq!(live_series(&c, first).await.len(), 4);
    assert_eq!(c.get(&format!("/meals/{}", ids[1])).await.status, StatusCode::NOT_FOUND);

    c.post(&format!("/meals/{}/delete", ids[3]), &[("scope", "future")]).await;
    let left: Vec<NaiveDate> = live_series(&c, first).await.into_iter().map(|r| r.0).collect();
    assert_eq!(left, vec![NaiveDate::from_ymd_opt(2026, 3, 2).unwrap(), NaiveDate::from_ymd_opt(2026, 3, 4).unwrap()]);

    c.post(&format!("/meals/{first}/delete"), &[("scope", "all")]).await;
    assert!(live_series(&c, first).await.is_empty());
    // soft deleted: rows remain
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM meal_plan").fetch_one(&c.db).await.unwrap();
    assert_eq!(n, 5);

    // a single meal
    let id = simple(&mut c, today(), "12:00", "Spaghetti").await;
    c.post(&format!("/meals/{id}/delete"), &[]).await;
    c.get("/today").await.assert_contains("Nothing planned today");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn stale_edit_conflicts(db: PgPool) {
    let mut c = owner(db).await;
    let id = simple(&mut c, today(), "12:00", "Spaghetti").await;
    let edit = |title: &'static str, v: &'static str| {
        [("date", iso(today())), ("time", "12:00".into()), ("servings", "4".into()), ("food", "Spaghetti".into()), ("title", title.into()), ("version", v.into())]
    };
    let send = async |c: &mut Client, f: [(&'static str, String); 6]| {
        let pairs: Vec<(&str, &str)> = f.iter().map(|(k, v)| (*k, v.as_str())).collect();
        c.post(&format!("/meals/{id}"), &pairs).await
    };
    send(&mut c, edit("First", "1")).await.assert_redirect(&format!("/meals/{id}"));
    assert_eq!(version(&c, id).await, 2);

    let r = send(&mut c, edit("Second", "1")).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    r.assert_contains("Saved version");
    r.assert_contains("First");
    r.assert_contains("value=\"Second\"");
    r.assert_contains("name=\"version\" value=\"2\"");
    let title: String = sqlx::query_scalar("SELECT title FROM meal_plan WHERE id = $1").bind(id).fetch_one(&c.db).await.unwrap();
    assert_eq!(title, "First");

    // re-applying with the new version saves
    send(&mut c, edit("Second", "2")).await.assert_redirect(&format!("/meals/{id}"));
    assert_eq!(version(&c, id).await, 3);
    let updated_by: Option<Uuid> = sqlx::query_scalar("SELECT updated_by FROM meal_plan WHERE id = $1").bind(id).fetch_one(&c.db).await.unwrap();
    assert!(updated_by.is_some());
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn members_read_only(db: PgPool) {
    let mut o = owner(db).await;
    let mut m = o.member("member@example.com").await;
    let r = m.get("/today").await;
    r.assert_ok();
    r.assert_contains("The household owner adds meals");
    r.assert_not_contains("Plan a meal");

    let id = simple(&mut o, today(), "12:00", "Spaghetti").await;
    let r = m.get(&format!("/meals/{id}")).await;
    r.assert_ok();
    r.assert_not_contains("/edit");
    r.assert_not_contains("Remove from plan");
    r.assert_not_contains("/grocery/generate");
    let r = m.get("/plan").await;
    r.assert_ok();
    r.assert_not_contains("/meals/new");
    let r = m.get("/plan?view=week").await;
    r.assert_not_contains("/meals/new");

    let day = iso(today());
    let form = [("date", day.as_str()), ("time", "12:00"), ("servings", "4"), ("food", "Spaghetti"), ("version", "1")];
    assert_eq!(m.post("/meals", &form).await.status, StatusCode::FORBIDDEN);
    assert_eq!(m.post(&format!("/meals/{id}"), &form).await.status, StatusCode::FORBIDDEN);
    assert_eq!(m.post(&format!("/meals/{id}/delete"), &[]).await.status, StatusCode::FORBIDDEN);
    assert_eq!(m.get("/meals/new").await.status, StatusCode::FORBIDDEN);
    assert_eq!(m.get(&format!("/meals/{id}/edit")).await.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn other_households_meals_are_hidden(db: PgPool) {
    let mut a = owner(db).await;
    let id = simple(&mut a, today(), "12:00", "Spaghetti").await;
    let mut b = a.other();
    b.owner("b@example.com").await;
    assert_eq!(b.get(&format!("/meals/{id}")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(b.post(&format!("/meals/{id}/delete"), &[]).await.status, StatusCode::NOT_FOUND);
    b.get("/today").await.assert_not_contains("Spaghetti");
}
