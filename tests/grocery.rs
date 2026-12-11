mod common;

use axum::http::StatusCode;
use common::{Client, Res};
use sqlx::PgPool;
use uuid::Uuid;

async fn food(c: &Client, name: &str, servings: f64, unit: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO foods (household_id, name, servings, default_unit) VALUES ($1, $2, $3, $4) RETURNING id")
        .bind(c.hh().await)
        .bind(name)
        .bind(servings)
        .bind(unit)
        .fetch_one(&c.db)
        .await
        .unwrap()
}

async fn component(c: &Client, parent: Uuid, child: Uuid, amount: f64, unit: &str) {
    sqlx::query("INSERT INTO food_components (parent_food_id, child_food_id, amount, unit) VALUES ($1, $2, $3, $4)")
        .bind(parent)
        .bind(child)
        .bind(amount)
        .bind(unit)
        .execute(&c.db)
        .await
        .unwrap();
}

async fn meal(c: &Client, date: &str, food: Uuid, servings: f64, title: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO meal_plan (household_id, plan_date, plan_time, food_id, servings, title)
         VALUES ($1, $2::date, '18:00', $3, $4, $5) RETURNING id",
    )
    .bind(c.hh().await)
    .bind(date)
    .bind(food)
    .bind(servings)
    .bind(title)
    .fetch_one(&c.db)
    .await
    .unwrap()
}

async fn extra(c: &Client, meal: Uuid, food: Uuid, servings: Option<f64>) {
    sqlx::query("INSERT INTO scheduled_meal_recipes (meal_id, food_id, servings_override) VALUES ($1, $2, $3)")
        .bind(meal)
        .bind(food)
        .bind(servings)
        .execute(&c.db)
        .await
        .unwrap();
}

/// The list id a redirect to `/grocery/{id}` points at.
fn list_of(r: &Res) -> Uuid {
    assert_eq!(r.status, StatusCode::SEE_OTHER, "body: {}", r.body);
    let loc = r.location.as_deref().unwrap();
    loc.trim_start_matches("/grocery/").split('#').next().unwrap().parse().unwrap()
}

#[derive(Debug, sqlx::FromRow)]
struct Line {
    id: Uuid,
    name: String,
    amount: f64,
    unit: String,
    note: String,
    checked: bool,
    ingredient_id: Option<Uuid>,
    sources: i64,
}

async fn lines(c: &Client, list: Uuid) -> Vec<Line> {
    sqlx::query_as(
        "SELECT i.id, i.name, i.amount, i.unit, i.note, i.checked, i.ingredient_id,
                (SELECT count(*) FROM grocery_item_sources s WHERE s.grocery_item_id = i.id) AS sources
         FROM grocery_items i WHERE i.list_id = $1 AND i.deleted_at IS NULL ORDER BY i.sort_order, i.id",
    )
    .bind(list)
    .fetch_all(&c.db)
    .await
    .unwrap()
}

fn line<'a>(ls: &'a [Line], name: &str) -> &'a Line {
    ls.iter().find(|l| l.name == name).unwrap_or_else(|| panic!("no line {name} in {ls:?}"))
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn lists_items_and_member_permissions(db: PgPool) {
    let mut o = Client::new(db);
    o.owner("owner@example.com").await;
    let r = o.get("/grocery").await;
    r.assert_ok();
    r.assert_contains("No grocery lists yet");

    assert_eq!(o.post("/grocery", &[("name", "  ")]).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let list = list_of(&o.post("/grocery", &[("name", "Weekly shop")]).await);
    o.post(&format!("/grocery/{list}/items"), &[("name", " eggs "), ("amount", "6")]).await.assert_redirect(&format!("/grocery/{list}"));
    o.post(&format!("/grocery/{list}/items"), &[("name", "Paper towels")]).await;
    let r = o.post(&format!("/grocery/{list}/items"), &[("name", "Bread"), ("amount", "lots")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("needs to be a number");
    let ls = lines(&o, list).await;
    assert_eq!(ls.len(), 2);
    let eggs = line(&ls, "Eggs");
    assert_eq!(eggs.ingredient_id, Some(o.food_id("Eggs").await));
    assert_eq!((eggs.amount, eggs.unit.as_str()), (6.0, "each"));
    assert_eq!(line(&ls, "Paper towels").ingredient_id, None);
    let r = o.get("/grocery").await;
    r.assert_contains("Weekly shop");
    r.assert_contains("0 of 2 items checked");

    // members see lists and may tick items off, nothing else
    let mut m = o.member("member@example.com").await;
    let r = m.get(&format!("/grocery/{list}")).await;
    r.assert_ok();
    r.assert_contains("Paper towels");
    r.assert_not_contains("Add an item");
    let eggs = eggs.id;
    let r = m.post(&format!("/grocery/items/{eggs}/toggle"), &[("checked", "1")]).await;
    assert_eq!(list_of(&r), list);
    assert!(line(&lines(&o, list).await, "Eggs").checked);
    m.get("/grocery").await.assert_contains("1 of 2 items checked");
    m.post(&format!("/grocery/items/{eggs}/toggle"), &[]).await;
    assert!(!line(&lines(&o, list).await, "Eggs").checked);
    m.get(&format!("/grocery/items/{eggs}")).await.assert_not_contains("Edit item");
    for (path, form) in [
        ("/grocery".to_string(), vec![("name", "Mine")]),
        (format!("/grocery/{list}"), vec![("name", "Mine")]),
        (format!("/grocery/{list}/delete"), vec![]),
        (format!("/grocery/{list}/items"), vec![("name", "Cake")]),
        (format!("/grocery/items/{eggs}"), vec![("name", "Eggs"), ("cost", "1")]),
        (format!("/grocery/items/{eggs}/delete"), vec![]),
        ("/grocery/generate".to_string(), vec![("mode", "food"), ("food", "Eggs"), ("servings", "2")]),
    ] {
        assert_eq!(m.post(&path, &form).await.status, StatusCode::FORBIDDEN, "{path}");
    }
    assert_eq!(m.get("/grocery/generate").await.status, StatusCode::FORBIDDEN);

    // owner renames and deletes
    o.post(&format!("/grocery/{list}"), &[("name", "Saturday")]).await.assert_redirect(&format!("/grocery/{list}"));
    o.get(&format!("/grocery/{list}")).await.assert_contains("Saturday");
    o.post(&format!("/grocery/{list}/delete"), &[]).await.assert_redirect("/grocery");
    o.get("/grocery").await.assert_not_contains("Saturday");
    assert_eq!(o.get(&format!("/grocery/{list}")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(m.post(&format!("/grocery/items/{eggs}/toggle"), &[]).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn generates_from_nested_recipe(db: PgPool) {
    let mut o = Client::new(db);
    o.owner("owner@example.com").await;
    let (flour, milk, eggs) = (o.food_id("All-purpose flour").await, o.food_id("Whole milk").await, o.food_id("Eggs").await);
    let batter = food(&o, "Batter", 2.0, "").await;
    component(&o, batter, flour, 200.0, "g").await;
    component(&o, batter, milk, 300.0, "ml").await;
    component(&o, batter, eggs, 2.0, "each").await;
    let pancakes = food(&o, "Pancakes", 4.0, "").await;
    component(&o, pancakes, batter, 1.0, "batch").await;
    component(&o, pancakes, eggs, 1.0, "each").await;
    component(&o, pancakes, eggs, 1.0, "cup").await; // can't merge with "each"

    let r = o.get(&format!("/grocery/generate?food={pancakes}")).await;
    r.assert_ok();
    r.assert_contains("value=\"Pancakes\"");
    let r = o.post("/grocery/generate", &[("mode", "food"), ("food", "Nope"), ("servings", "2")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = o.post("/grocery/generate", &[("mode", "food"), ("food", "pancakes"), ("servings", "8"), ("list", "")]).await;
    let list = list_of(&r);
    let name: String = sqlx::query_scalar("SELECT name FROM grocery_lists WHERE id = $1").bind(list).fetch_one(&o.db).await.unwrap();
    assert_eq!(name, "Generated list");
    let ls = lines(&o, list).await;
    assert_eq!(ls.len(), 4, "{ls:?}");
    assert!(close(line(&ls, "All-purpose flour").amount, 400.0));
    assert!(close(line(&ls, "Whole milk").amount, 600.0));
    let egg_lines: Vec<&Line> = ls.iter().filter(|l| l.name == "Eggs").collect();
    let each = egg_lines.iter().find(|l| l.unit == "each").unwrap();
    assert!(close(each.amount, 6.0));
    assert_eq!(each.sources, 2);
    assert!(egg_lines.iter().all(|l| l.note.starts_with("Check the amounts")));
    let r = o.get(&format!("/grocery/{list}")).await;
    r.assert_contains("Check amount");
    // sources name the recipes the lines came from
    let r = o.get(&format!("/grocery/items/{}", each.id)).await;
    r.assert_ok();
    r.assert_contains("Why this is here");
    r.assert_contains("Batter");
    r.assert_contains("Pancakes");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn generates_from_meal_with_extras(db: PgPool) {
    let mut o = Client::new(db);
    o.owner("owner@example.com").await;
    let (flour, milk, eggs) = (o.food_id("All-purpose flour").await, o.food_id("Whole milk").await, o.food_id("Eggs").await);
    let id = meal(&o, "2026-03-02", eggs, 2.0, "Brunch").await;
    extra(&o, id, milk, Some(250.0)).await;
    extra(&o, id, flour, None).await;

    let r = o.get(&format!("/grocery/generate?meal={id}")).await;
    r.assert_ok();
    r.assert_contains(&format!("value=\"{id}\" selected"));
    let list = list_of(&o.post("/grocery/generate", &[("mode", "meal"), ("meal", &id.to_string())]).await);
    let ls = lines(&o, list).await;
    assert!(close(line(&ls, "Eggs").amount, 2.0));
    assert!(close(line(&ls, "Whole milk").amount, 250.0));
    assert!(close(line(&ls, "All-purpose flour").amount, 2.0));
    let linked: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM grocery_item_sources s JOIN grocery_items i ON i.id = s.grocery_item_id
         WHERE i.list_id = $1 AND s.scheduled_meal_id = $2",
    )
    .bind(list)
    .bind(id)
    .fetch_one(&o.db)
    .await
    .unwrap();
    assert_eq!(linked, 3);

    // provenance stays readable after the meal and food are deleted
    sqlx::query("UPDATE meal_plan SET deleted_at = now() WHERE id = $1").bind(id).execute(&o.db).await.unwrap();
    sqlx::query("UPDATE foods SET deleted_at = now() WHERE id = $1").bind(milk).execute(&o.db).await.unwrap();
    let r = o.get(&format!("/grocery/items/{}", line(&ls, "Whole milk").id)).await;
    r.assert_contains("Brunch");
    r.assert_contains("Mon 2 Mar");
    r.assert_contains("Whole milk");
    let r = o.post("/grocery/generate", &[("mode", "meal"), ("meal", &id.to_string())]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn generates_from_date_range(db: PgPool) {
    let mut o = Client::new(db);
    o.owner("owner@example.com").await;
    let eggs = o.food_id("Eggs").await;
    meal(&o, "2026-03-02", eggs, 2.0, "").await;
    meal(&o, "2026-03-04", eggs, 3.0, "").await;
    meal(&o, "2026-03-09", eggs, 10.0, "").await;
    let gone = meal(&o, "2026-03-03", eggs, 100.0, "").await;
    sqlx::query("UPDATE meal_plan SET deleted_at = now() WHERE id = $1").bind(gone).execute(&o.db).await.unwrap();

    let r = o.post("/grocery/generate", &[("mode", "range"), ("from", "2026-03-04"), ("to", "2026-03-02")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("value=\"2026-03-04\"");
    let r = o.post("/grocery/generate", &[("mode", "range"), ("from", "2026-04-01"), ("to", "2026-04-07")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("no meals planned");
    let list = list_of(&o.post("/grocery/generate", &[("mode", "range"), ("from", "2026-03-01"), ("to", "2026-03-07")]).await);
    let ls = lines(&o, list).await;
    assert_eq!(ls.len(), 1);
    assert!(close(ls[0].amount, 5.0));
    assert_eq!(ls[0].sources, 2);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn merges_into_existing_list_and_converts(db: PgPool) {
    let mut o = Client::new(db);
    o.owner("owner@example.com").await;
    let milk = o.food_id("Whole milk").await;
    let latte = food(&o, "Latte", 1.0, "").await;
    component(&o, latte, milk, 0.5, "l").await;
    let list = list_of(&o.post("/grocery", &[("name", "Shop")]).await);
    let ls = list.to_string();
    o.post("/grocery/generate", &[("mode", "food"), ("food", "Whole milk"), ("servings", "500"), ("list", &ls)]).await;
    let r = o.post("/grocery/generate", &[("mode", "food"), ("food", &latte.to_string()), ("servings", "2"), ("list", &ls)]).await;
    assert_eq!(list_of(&r), list);
    let items = lines(&o, list).await;
    assert_eq!(items.len(), 1);
    assert!(close(items[0].amount, 1500.0));
    assert_eq!(items[0].unit, "ml");
    assert_eq!(items[0].sources, 2);
    let item = items[0].id;

    // a checked line isn't topped up
    o.post(&format!("/grocery/items/{item}/toggle"), &[("checked", "1")]).await;
    o.post("/grocery/generate", &[("mode", "food"), ("food", "Latte"), ("servings", "1"), ("list", &ls)]).await;
    assert_eq!(lines(&o, list).await.len(), 2);

    // convert changes only the list line
    let page = o.get(&format!("/grocery/items/{item}")).await;
    page.assert_contains("<option value=\"l\">");
    page.assert_contains("<option value=\"g\">"); // milk has a density
    o.post(&format!("/grocery/items/{item}/convert"), &[("unit", "l")]).await.assert_redirect(&format!("/grocery/items/{item}"));
    let l = lines(&o, list).await.into_iter().find(|l| l.id == item).unwrap();
    assert!(close(l.amount, 1.5));
    assert_eq!(l.unit, "l");
    let r = o.post(&format!("/grocery/items/{item}/convert"), &[("unit", "each")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let comp: f64 = sqlx::query_scalar("SELECT amount FROM food_components WHERE parent_food_id = $1").bind(latte).fetch_one(&o.db).await.unwrap();
    assert!(close(comp, 0.5));
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn edits_items_records_cost_and_deletes(db: PgPool) {
    let mut o = Client::new(db);
    o.owner("owner@example.com").await;
    let list = list_of(&o.post("/grocery", &[("name", "Shop")]).await);
    o.post(&format!("/grocery/{list}/items"), &[("name", "Butter"), ("amount", "250"), ("unit", "grams")]).await;
    let item = lines(&o, list).await[0].id;
    let path = format!("/grocery/items/{item}");
    o.get(&path).await.assert_contains("Added by hand");

    let r = o.post(&path, &[("name", "Butter"), ("amount", "250"), ("unit", "g"), ("cost", "abc")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = o.post(&path, &[("name", ""), ("amount", "250")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let form = [("name", "Salted butter"), ("amount", "250"), ("unit", "g"), ("variant", "cold"), ("note", "Any brand"), ("cost", "3.50")];
    o.post(&path, &form).await.assert_redirect(&path);
    let r = o.get(&path).await;
    r.assert_contains("$3.50");
    r.assert_contains("$0.014 per g");
    r.assert_contains("Any brand");
    let db = o.db.clone();
    let at = || async {
        sqlx::query_as::<_, (Option<f64>, Option<chrono::DateTime<chrono::Utc>>, String)>(
            "SELECT cost, cost_recorded_at, variant_text FROM grocery_items WHERE id = $1",
        )
        .bind(item)
        .fetch_one(&db)
        .await
        .unwrap()
    };
    let (cost, first, variant) = at().await;
    assert_eq!((cost, variant.as_str()), (Some(3.5), "cold"));
    assert!(first.is_some());
    o.post(&path, &form).await;
    assert_eq!(at().await.1, first, "unchanged cost keeps its date");
    o.post(&path, &[("name", "Salted butter"), ("amount", "250"), ("unit", "g"), ("cost", "4")]).await;
    assert!(at().await.1 > first);
    // the cost feeds the food's estimate source
    let butter = o.food_id("Butter").await;
    let priced: Option<f64> = sqlx::query_scalar("SELECT cost FROM grocery_items WHERE ingredient_id = $1").bind(butter).fetch_one(&o.db).await.unwrap();
    assert_eq!(priced, Some(4.0));

    o.post(&format!("{path}/delete"), &[]).await.assert_redirect(&format!("/grocery/{list}"));
    assert!(lines(&o, list).await.is_empty());
    assert_eq!(o.get(&path).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn prices_on_the_list_and_groups_by_tag(db: PgPool) {
    let mut o = Client::new(db);
    o.owner("owner@example.com").await;
    let list = list_of(&o.post("/grocery", &[("name", "Shop")]).await);
    o.post(&format!("/grocery/{list}/items"), &[("name", "Eggs"), ("amount", "12")]).await;
    o.post(&format!("/grocery/{list}/items"), &[("name", "Paper towels")]).await;
    let eggs = line(&lines(&o, list).await, "Eggs").id;
    let ls = list.to_string();
    let path = format!("/grocery/items/{eggs}/cost");
    let db = o.db.clone();
    let cost = || async {
        sqlx::query_scalar::<_, Option<f64>>("SELECT cost FROM grocery_items WHERE id = $1").bind(eggs).fetch_one(&db).await.unwrap()
    };

    // the price box saves straight from the list and keeps the grouping
    o.get(&format!("/grocery/{list}")).await.assert_contains("Price paid for Eggs");
    let r = o.post(&path, &[("list", &ls), ("cost", "6.75"), ("group", "tag")]).await;
    r.assert_redirect(&format!("/grocery/{list}?group=tag#item-{eggs}"));
    assert_eq!(cost().await, Some(6.75));
    o.get(&format!("/grocery/{list}")).await.assert_contains("$6.75");
    let r = o.post(&path, &[("list", &ls), ("cost", "cheap")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("needs to be a number");
    assert_eq!(o.post(&path, &[("list", &ls), ("cost", "-1")]).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    o.post(&path, &[("list", &ls), ("cost", "")]).await;
    assert_eq!(cost().await, None);

    // ingredients group under their tag; untagged lines come last
    sqlx::query("INSERT INTO food_tags (food_id, tag) VALUES ($1, 'Dairy')").bind(o.food_id("Eggs").await).execute(&o.db).await.unwrap();
    let r = o.get(&format!("/grocery/{list}?group=tag")).await;
    let (dairy, none) = (r.body.find("<h2>Dairy</h2>").unwrap(), r.body.find("<h2>No tag</h2>").unwrap());
    assert!(dairy < r.body.find("Eggs").unwrap() && none > dairy && r.body[none..].contains("Paper towels"));
    o.get(&format!("/grocery/{list}")).await.assert_not_contains("<h2>Dairy</h2>");

    // members see grouping but can't set prices
    let mut m = o.member("member@example.com").await;
    let r = m.get(&format!("/grocery/{list}?group=tag")).await;
    r.assert_contains("<h2>Dairy</h2>");
    r.assert_not_contains("Price paid for");
    assert_eq!(m.post(&path, &[("list", &ls), ("cost", "1")]).await.status, StatusCode::FORBIDDEN);
}
