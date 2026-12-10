mod common;

use axum::http::{StatusCode, header};
use common::Client;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Gives the owner's household a recipe, a meal, a grocery list and a prep session.
async fn seed(c: &Client) -> Uuid {
    let (db, hh) = (&c.db, c.hh().await);
    let salt = c.food_id("Salt").await;
    let soup: Uuid = sqlx::query_scalar("INSERT INTO foods (household_id, name, servings) VALUES ($1, 'Salty soup', 4) RETURNING id")
        .bind(hh)
        .fetch_one(db)
        .await
        .unwrap();
    for sql in [
        "INSERT INTO food_components (parent_food_id, child_food_id, amount, unit) VALUES ($1, $2, 5, 'g')",
        "INSERT INTO food_steps (food_id, step_number, instruction) VALUES ($1, 1, 'Boil.'), ($1, 2, 'Salt.')",
        "INSERT INTO food_tags (food_id, tag) VALUES ($1, 'soup')",
        "INSERT INTO food_aliases (food_id, alias) VALUES ($1, 'Brine')",
    ] {
        let q = sqlx::query(sql).bind(soup);
        if sql.contains("$2") { q.bind(salt) } else { q }.execute(db).await.unwrap();
    }
    let meal: Uuid = sqlx::query_scalar(
        "INSERT INTO meal_plan (household_id, plan_date, plan_time, food_id, servings, title) VALUES ($1, '2026-03-02', '18:30', $2, 2, 'Soup night') RETURNING id",
    )
    .bind(hh)
    .bind(soup)
    .fetch_one(db)
    .await
    .unwrap();
    let list: Uuid = sqlx::query_scalar("INSERT INTO grocery_lists (household_id, name) VALUES ($1, 'Weekly shop') RETURNING id")
        .bind(hh)
        .fetch_one(db)
        .await
        .unwrap();
    let item: Uuid = sqlx::query_scalar(
        "INSERT INTO grocery_items (list_id, ingredient_id, name, amount, unit, cost, source_type) VALUES ($1, $2, 'Salt', 10, 'g', 1.5, 'generated') RETURNING id",
    )
    .bind(list)
    .bind(salt)
    .fetch_one(db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO grocery_item_sources (grocery_item_id, scheduled_meal_id, recipe_id, quantity_contributed, unit_contributed) VALUES ($1, $2, $3, 10, 'g')")
        .bind(item)
        .bind(meal)
        .bind(soup)
        .execute(db)
        .await
        .unwrap();
    let session: Uuid = sqlx::query_scalar("INSERT INTO prep_sessions (household_id, name, session_date) VALUES ($1, 'Sunday prep', '2026-03-01') RETURNING id")
        .bind(hh)
        .fetch_one(db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO prep_session_meals (session_id, food_id, servings) VALUES ($1, $2, 8)").bind(session).bind(soup).execute(db).await.unwrap();
    soup
}

async fn export(c: &mut Client, query: &str) -> Value {
    let r = c.get(&format!("/data/export{query}")).await;
    r.assert_ok();
    assert_eq!(r.headers[header::CONTENT_TYPE], "application/json");
    assert!(r.headers[header::CONTENT_DISPOSITION].to_str().unwrap().starts_with("attachment; filename=\"meals-export-"));
    serde_json::from_str(&r.body).unwrap()
}

async fn import(c: &mut Client, doc: &Value, sections: &[&str]) -> common::Res {
    let extra: Vec<(&str, &str)> = sections.iter().map(|s| ("section", *s)).collect();
    c.post_file("/data/import", "file", "export.json", doc.to_string().as_bytes(), &extra).await
}

async fn count(db: &PgPool, sql: &str, hh: Uuid) -> i64 {
    sqlx::query_scalar(sql).bind(hh).fetch_one(db).await.unwrap()
}

async fn household_of(db: &PgPool, email: &str) -> Uuid {
    sqlx::query_scalar("SELECT m.household_id FROM household_members m JOIN accounts a ON a.id = m.account_id WHERE a.email = $1")
        .bind(email)
        .fetch_one(db)
        .await
        .unwrap()
}

const ALL: [&str; 4] = ["foods", "plan", "grocery", "prep"];
const MEALS: &str = "SELECT count(*) FROM meal_plan WHERE household_id = $1";
const FOODS: &str = "SELECT count(*) FROM foods WHERE household_id = $1";

fn without_stamp(mut v: Value) -> Value {
    v.as_object_mut().unwrap().remove("exported_at");
    v
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn export_has_every_section(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("a@example.com").await;
    let soup = seed(&c).await;
    let doc = export(&mut c, "").await;
    assert_eq!(doc["schema_version"], 1);
    assert_eq!(doc["household"], "Test House");
    let food = doc["foods"].as_array().unwrap().iter().find(|f| f["id"] == soup.to_string()).unwrap();
    assert_eq!(food["name"], "Salty soup");
    assert_eq!(food["steps"], json!(["Boil.", "Salt."]));
    assert_eq!(food["tags"], json!(["soup"]));
    assert_eq!(food["aliases"], json!(["Brine"]));
    assert_eq!(food["components"][0]["amount"], 5.0);
    assert_eq!(doc["meals"][0]["title"], "Soup night");
    assert_eq!(doc["meals"][0]["plan_date"], "2026-03-02");
    let item = &doc["grocery_lists"][0]["items"][0];
    assert_eq!(item["source_type"], "generated");
    assert_eq!(item["sources"][0]["recipe_id"], soup.to_string());
    assert_eq!(doc["prep_sessions"][0]["foods"][0]["servings"], 8.0);

    let only = export(&mut c, "?section=plan&section=prep").await;
    assert_eq!(only["schema_version"], 1);
    assert!(only.get("foods").is_none() && only.get("grocery_lists").is_none());
    assert!(only.get("meals").is_some() && only.get("prep_sessions").is_some());
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn members_cannot_export_or_import(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("a@example.com").await;
    let mut m = c.member("m@example.com").await;
    let r = m.get("/data").await;
    r.assert_ok();
    r.assert_contains("Only the household owner can export or import");
    r.assert_not_contains("Download export");
    assert_eq!(m.get("/data/export").await.status, StatusCode::FORBIDDEN);
    let r = import(&mut m, &json!({"schema_version": 1}), &ALL).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = c.get("/data").await;
    r.assert_contains("Download export");
    r.assert_contains("/data/import?_csrf=");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn reimport_is_idempotent(db: PgPool) {
    let mut c = Client::new(db.clone());
    c.owner("a@example.com").await;
    seed(&c).await;
    let hh = c.hh().await;
    let before = export(&mut c, "").await;
    let foods = count(&db, FOODS, hh).await;
    for _ in 0..2 {
        let r = import(&mut c, &before, &ALL).await;
        r.assert_ok();
        r.assert_contains("Import finished.");
        r.assert_contains("0 added");
        r.assert_not_contains("Skipped or changed");
    }
    assert_eq!(count(&db, FOODS, hh).await, foods);
    let after = export(&mut c, "").await;
    assert_eq!(without_stamp(before), without_stamp(after));
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn ids_owned_elsewhere_are_skipped(db: PgPool) {
    let mut a = Client::new(db.clone());
    a.owner("a@example.com").await;
    let soup = seed(&a).await;
    let mut doc = export(&mut a, "").await;

    // Keep the notes short: just the soup, plus a new food whose line points
    // at a food neither in the file nor in B.
    let fresh = Uuid::new_v4();
    let foods = doc["foods"].as_array_mut().unwrap();
    foods.retain(|f| f["id"] == soup.to_string());
    foods.push(json!({
        "id": fresh, "name": "Mystery stew", "servings": 2,
        "components": [{"id": Uuid::new_v4(), "food_id": Uuid::new_v4(), "amount": 1}]
    }));

    let mut b = a.other();
    b.owner("b@example.com").await;
    let hb = household_of(&db, "b@example.com").await;
    let foods = count(&db, FOODS, hb).await;
    let r = import(&mut b, &doc, &ALL).await;
    r.assert_ok();
    r.assert_contains("1 added");
    r.assert_contains("Skipped food Salty soup: its id belongs to another household");
    r.assert_contains("Skipped an ingredient line of Mystery stew");
    r.assert_contains("Skipped list Weekly shop");
    assert_eq!(count(&db, FOODS, hb).await, foods + 1);
    assert_eq!(count(&db, MEALS, hb).await, 0);
    let owner: Uuid = sqlx::query_scalar("SELECT household_id FROM foods WHERE id = $1").bind(fresh).fetch_one(&db).await.unwrap();
    assert_eq!(owner, hb);
    let lines: i64 = sqlx::query_scalar("SELECT count(*) FROM food_components WHERE parent_food_id = $1").bind(fresh).fetch_one(&db).await.unwrap();
    assert_eq!(lines, 0);
    // A's data is untouched.
    let name: String = sqlx::query_scalar("SELECT name FROM foods WHERE id = $1").bind(soup).fetch_one(&db).await.unwrap();
    assert_eq!(name, "Salty soup");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn ids_are_kept_and_sections_are_selective(db: PgPool) {
    let mut a = Client::new(db.clone());
    a.owner("a@example.com").await;
    let soup = seed(&a).await;
    let doc = export(&mut a, "").await;
    let ha = a.hh().await;
    // A leaves: its ids are free again.
    for table in ["grocery_lists", "prep_sessions", "meal_plan", "meal_series"] {
        sqlx::query(&format!("DELETE FROM {table} WHERE household_id = $1")).bind(ha).execute(&db).await.unwrap();
    }
    for sql in ["DELETE FROM food_components c USING foods f WHERE f.id = c.parent_food_id AND f.household_id = $1", "DELETE FROM households WHERE id = $1"] {
        sqlx::query(sql).bind(ha).execute(&db).await.unwrap();
    }

    let mut b = a.other();
    b.owner("b@example.com").await;
    let hb = household_of(&db, "b@example.com").await;
    let r = import(&mut b, &doc, &["foods"]).await;
    r.assert_ok();
    r.assert_not_contains("title\">Planned meals");
    assert_eq!(count(&db, MEALS, hb).await, 0);
    let owner: Uuid = sqlx::query_scalar("SELECT household_id FROM foods WHERE id = $1").bind(soup).fetch_one(&db).await.unwrap();
    assert_eq!(owner, hb);

    let r = import(&mut b, &doc, &["plan", "grocery", "prep"]).await;
    r.assert_ok();
    r.assert_contains("title\">Planned meals");
    assert_eq!(count(&db, MEALS, hb).await, 1);
    let mut again = export(&mut b, "").await;
    let mut want = doc.clone();
    for v in [&mut again, &mut want] {
        let o = v.as_object_mut().unwrap();
        o.remove("exported_at");
        o.remove("household");
        o.remove("foods");
    }
    assert_eq!(again, want);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn bad_files_are_rejected(db: PgPool) {
    let mut c = Client::new(db.clone());
    c.owner("a@example.com").await;
    let r = import(&mut c, &json!({"schema_version": 2, "foods": []}), &ALL).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("Nothing was imported.");
    r.assert_contains("schema version 2");
    let r = c.post_file("/data/import", "file", "x.json", b"not json", &[("section", "foods")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("valid JSON");
    let r = import(&mut c, &json!({"schema_version": 1}), &[]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("Choose at least one section");
    c.get("/metrics").await.assert_contains("import_failures_total{kind=\"json\"} 2");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn cycles_roll_back_the_whole_import(db: PgPool) {
    let mut c = Client::new(db.clone());
    c.owner("a@example.com").await;
    let soup = seed(&c).await;
    let salt = c.food_id("Salt").await;
    let hh = c.hh().await;
    let mut doc = export(&mut c, "?section=foods").await;
    let foods = doc["foods"].as_array_mut().unwrap();
    let s = foods.iter_mut().find(|f| f["id"] == salt.to_string()).unwrap();
    s["components"] = json!([{"id": Uuid::new_v4(), "food_id": soup, "amount": 1}]);
    s["name"] = json!("Renamed salt");
    let r = import(&mut c, &doc, &["foods"]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("contain itself");
    let n: i64 = count(&db, "SELECT count(*) FROM foods WHERE household_id = $1 AND name = 'Renamed salt'", hh).await;
    assert_eq!(n, 0);
}
