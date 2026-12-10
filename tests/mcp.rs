mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use common::{Client, Res};
use serde_json::{Value, json};
use sqlx::PgPool;

/// Creates an API token on the settings page and returns its raw value.
async fn token(c: &mut Client, name: &str) -> String {
    let res = c.post("/settings/tokens", &[("name", name)]).await;
    res.assert_ok();
    res.assert_contains("won't be shown again");
    let start = res.body.find("mp_").expect("token in page");
    res.body[start..start + 67].to_string()
}

async fn rpc(c: &mut Client, token: &str, method: &str, params: Value) -> Res {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let req = Request::post("/mcp")
        .header(header::HOST, "meals.test")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-06-18")
        .body(Body::from(body.to_string()))
        .unwrap();
    c.send(req).await
}

/// Calls a tool; returns its parsed JSON output, or Err with the tool's error text.
async fn call(c: &mut Client, token: &str, tool: &str, args: Value) -> Result<Value, String> {
    let res = rpc(c, token, "tools/call", json!({ "name": tool, "arguments": args })).await;
    res.assert_ok();
    let v: Value = serde_json::from_str(&res.body).unwrap_or_else(|e| panic!("{e}: {}", res.body));
    let r = &v["result"];
    let text = r["content"][0]["text"].as_str().unwrap_or_else(|| panic!("no content: {v}")).to_string();
    if r["isError"] == json!(true) { Err(text) } else { Ok(serde_json::from_str(&text).unwrap()) }
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn requires_a_valid_token(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    let res = rpc(&mut c, "", "tools/list", json!({})).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let res = rpc(&mut c, "mp_0000", "tools/list", json!({})).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);

    let t = token(&mut c, "Laptop").await;
    rpc(&mut c, &t, "tools/list", json!({})).await.assert_ok();

    // Listed without the secret; revoking cuts access.
    let page = c.get("/settings").await;
    page.assert_contains("Laptop");
    page.assert_not_contains(&t);
    let id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM api_tokens").fetch_one(&c.db).await.unwrap();
    c.post(&format!("/settings/tokens/{id}/revoke"), &[]).await.assert_redirect("/settings");
    assert_eq!(rpc(&mut c, &t, "tools/list", json!({})).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn tokens_are_per_account(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    let mut m = c.member("m@example.com").await;
    token(&mut c, "Owner token").await;
    let id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM api_tokens").fetch_one(&c.db).await.unwrap();
    assert_eq!(m.post(&format!("/settings/tokens/{id}/revoke"), &[]).await.status, StatusCode::NOT_FOUND);
    m.get("/settings").await.assert_not_contains("Owner token");
    c.post("/settings/tokens", &[("name", " ")]).await.assert_contains("Give the token a name");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn lists_every_tool(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    let t = token(&mut c, "t").await;
    let res = rpc(&mut c, &t, "tools/list", json!({})).await;
    let v: Value = serde_json::from_str(&res.body).unwrap();
    let names: Vec<&str> = v["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    for want in ["whoami", "create_meal", "save_food", "generate_grocery_list", "set_prep_food", "export_data", "create_invite"] {
        assert!(names.contains(&want), "{want} missing from {names:?}");
    }
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn owner_plans_and_shops(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    let t = token(&mut c, "t").await;

    let me = call(&mut c, &t, "whoami", json!({})).await.unwrap();
    assert_eq!(me["active_household"]["role"], "owner");

    let food = call(&mut c, &t, "save_food", json!({
        "name": "Pancakes", "servings": 4,
        "ingredients": [{ "amount": 200, "unit": "g", "name": "Flour" }, { "amount": 2, "name": "Egg" }],
        "steps": ["Mix", "Fry"],
    }))
    .await
    .unwrap();
    let detail = call(&mut c, &t, "get_food", json!({ "name": "pancakes", "servings": 8 })).await.unwrap();
    assert_eq!(detail["id"], food["id"]);
    assert_eq!(detail["ingredients"][0]["amount"], 400.0);
    assert_eq!(detail["steps"], json!(["Mix", "Fry"]));

    // A partial edit keeps everything else.
    call(&mut c, &t, "save_food", json!({ "id": food["id"], "description": "Sunday" })).await.unwrap();
    let detail = call(&mut c, &t, "get_food", json!({ "id": food["id"] })).await.unwrap();
    assert_eq!(detail["description"], "Sunday");
    assert_eq!(detail["ingredients"].as_array().unwrap().len(), 2);
    // A stale version is refused.
    let err = call(&mut c, &t, "save_food", json!({ "id": food["id"], "version": 1, "name": "X" })).await.unwrap_err();
    assert!(err.contains("changed"), "{err}");

    let today = me["today"].as_str().unwrap().to_string();
    let meal = call(&mut c, &t, "create_meal", json!({ "date": today, "time": "08:00", "food": "Pancakes", "servings": 2 })).await.unwrap();
    let err = call(&mut c, &t, "create_meal", json!({ "date": today, "time": "08:00", "food": "Waffles", "servings": 2 })).await.unwrap_err();
    assert!(err.contains("no food called Waffles"), "{err}");
    call(&mut c, &t, "update_meal", json!({ "id": meal["id"], "servings": 4 })).await.unwrap();
    let meals = call(&mut c, &t, "list_meals", json!({})).await.unwrap();
    assert_eq!(meals["meals"][0]["servings"], 4.0);
    assert_eq!(meals["meals"][0]["name"], "Pancakes");

    let made = call(&mut c, &t, "generate_grocery_list", json!({ "meal_id": meal["id"] })).await.unwrap();
    assert_eq!(made["items_added_or_topped_up"], 2);
    let list = call(&mut c, &t, "get_grocery_list", json!({ "id": made["list_id"] })).await.unwrap();
    let flour = list["open"].as_array().unwrap().iter().find(|i| i["name"] == "Flour").unwrap().clone();
    assert_eq!(flour["amount"], 200.0);
    call(&mut c, &t, "check_grocery_item", json!({ "id": flour["id"], "checked": true })).await.unwrap();
    call(&mut c, &t, "update_grocery_item", json!({ "id": flour["id"], "cost": 1.5 })).await.unwrap();
    let list = call(&mut c, &t, "get_grocery_list", json!({ "id": made["list_id"] })).await.unwrap();
    assert_eq!(list["done"][0]["cost"], 1.5);

    let s = call(&mut c, &t, "create_prep_session", json!({ "name": "Sunday", "date": today })).await.unwrap();
    call(&mut c, &t, "set_prep_food", json!({ "session_id": s["id"], "food": "Pancakes", "servings": 8 })).await.unwrap();
    let view = call(&mut c, &t, "get_prep_session", json!({ "id": s["id"] })).await.unwrap();
    assert_eq!(view["foods"][0]["name"], "Pancakes");

    call(&mut c, &t, "delete_meal", json!({ "id": meal["id"] })).await.unwrap();
    assert_eq!(call(&mut c, &t, "list_meals", json!({})).await.unwrap()["meals"], json!([]));

    // The web app sees what the assistant did.
    c.get("/foods").await.assert_contains("Pancakes");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn members_read_and_tick_but_cannot_change(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    let ot = token(&mut c, "o").await;
    call(&mut c, &ot, "save_food", json!({ "name": "Toast" })).await.unwrap();
    let list = call(&mut c, &ot, "create_grocery_list", json!({ "name": "Week" })).await.unwrap();
    call(&mut c, &ot, "add_grocery_item", json!({ "list_id": list["id"], "name": "Bread" })).await.unwrap();

    let mut m = c.member("m@example.com").await;
    let mt = token(&mut m, "m").await;
    let foods = call(&mut m, &mt, "search_foods", json!({ "query": "toa" })).await.unwrap();
    assert_eq!(foods["foods"][0]["name"], "Toast");
    let items = call(&mut m, &mt, "get_grocery_list", json!({ "id": list["id"] })).await.unwrap();
    call(&mut m, &mt, "check_grocery_item", json!({ "id": items["open"][0]["id"], "checked": true })).await.unwrap();

    for (tool, args) in [
        ("save_food", json!({ "name": "Jam" })),
        ("create_meal", json!({ "date": "2026-03-02", "time": "08:00", "food": "Toast", "servings": 1 })),
        ("create_grocery_list", json!({ "name": "Mine" })),
        ("export_data", json!({})),
        ("create_invite", json!({})),
    ] {
        let err = call(&mut m, &mt, tool, args).await.unwrap_err();
        assert!(err.contains("Only the household owner"), "{tool}: {err}");
    }
    let me = call(&mut m, &mt, "get_household", json!({})).await.unwrap();
    assert_eq!(me["members"].as_array().unwrap().len(), 2);
    assert_eq!(me["invites"], json!([]));
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn households_switch_per_token(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    let t = token(&mut c, "t").await;
    let first = call(&mut c, &t, "whoami", json!({})).await.unwrap()["active_household"]["id"].clone();
    let second = call(&mut c, &t, "create_household", json!({ "name": "Cabin" })).await.unwrap();
    let me = call(&mut c, &t, "whoami", json!({})).await.unwrap();
    assert_eq!(me["active_household"]["id"], second["household_id"]);
    assert_eq!(me["households"].as_array().unwrap().len(), 2);
    // The browser session keeps its own household.
    c.get("/household").await.assert_contains("Test House");
    call(&mut c, &t, "switch_household", json!({ "id": first })).await.unwrap();
    assert_eq!(call(&mut c, &t, "whoami", json!({})).await.unwrap()["active_household"]["id"], first);
    let err = call(&mut c, &t, "switch_household", json!({ "id": uuid::Uuid::new_v4() })).await.unwrap_err();
    assert!(err.contains("Not found"), "{err}");
}
