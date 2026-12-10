mod common;

use axum::http::StatusCode;
use common::Client;
use sqlx::PgPool;

/// A recipe form: name plus (amount, unit, food, notes) rows.
fn recipe<'a>(name: &'a str, version: &'a str, lines: &[(&'a str, &'a str, &'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut f = vec![("name", name), ("servings", "4"), ("version", version)];
    for (amount, unit, food, variant) in lines {
        f.extend([("line_amount", *amount), ("line_unit", *unit), ("line_name", *food), ("line_variant", *variant)]);
    }
    f
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn create_view_scale_and_edit(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    c.get("/foods/new").await.assert_ok();
    let mut form = recipe("Weeknight dal", "0", &[
        ("1 1/2", "cups", "Red lentils", "rinsed"),
        ("2", "", "onion", "chopped"),
        ("", "", "", ""),
    ]);
    form.extend([
        ("description", "Cosy and quick."),
        ("prep", "10"),
        ("cook", "60"),
        ("tags", "Dinner, vegetarian, dinner"),
        ("aliases", "Lentil curry\nDhal"),
        ("steps", "Rinse the lentils.\n\nSimmer until soft."),
    ]);
    let r = c.post("/foods", &form).await;
    let id = c.food_id("Weeknight dal").await;
    r.assert_redirect(&format!("/foods/{id}"));

    // unknown component names became ingredients; variants stay on the line
    let lentils = c.food_id("Red lentils").await;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM foods WHERE lower(name) = 'chopped onion'").fetch_one(&c.db).await.unwrap();
    assert_eq!(n, 0);
    let variant: String = sqlx::query_scalar("SELECT variant_text FROM food_components WHERE child_food_id = $1")
        .bind(lentils)
        .fetch_one(&c.db)
        .await
        .unwrap();
    assert_eq!(variant, "rinsed");
    let (by, steps): (Option<uuid::Uuid>, i64) = sqlx::query_as(
        "SELECT created_by, (SELECT count(*) FROM food_steps WHERE food_id = f.id) FROM foods f WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&c.db)
    .await
    .unwrap();
    assert!(by.is_some());
    assert_eq!(steps, 2);

    let page = c.get(&format!("/foods/{id}")).await;
    page.assert_ok();
    page.assert_contains("Food saved.");
    page.assert_contains("1.5 cup");
    page.assert_contains("Red lentils");
    page.assert_contains("rinsed");
    page.assert_contains("Simmer until soft.");
    page.assert_contains("Also called Lentil curry, Dhal");
    page.assert_contains("1 hr");
    page.assert_not_contains("1 hr 0");
    page.assert_contains("vegetarian");
    page.assert_contains(&format!("/grocery/generate?food={id}"));
    page.assert_contains("Edit");
    // scaling doubles the lines
    let page = c.get(&format!("/foods/{id}?servings=8")).await;
    page.assert_contains("3 cup");
    page.assert_contains("4</span>");
    // "used in" on the ingredient
    c.get(&format!("/foods/{lentils}")).await.assert_contains("Weeknight dal");

    // edit: version bumps, values round-trip
    let edit = c.get(&format!("/foods/{id}/edit")).await;
    edit.assert_ok();
    edit.assert_contains("value=\"Red lentils\"");
    edit.assert_contains("name=\"version\" value=\"1\"");
    let mut form = recipe("Weeknight dal", "1", &[("2", "cup", "Red lentils", "")]);
    form.push(("density", "0.8"));
    c.post(&format!("/foods/{id}"), &form).await.assert_redirect(&format!("/foods/{id}"));
    let (version, source): (i32, String) = sqlx::query_as("SELECT version, density_source FROM foods WHERE id = $1")
        .bind(id)
        .fetch_one(&c.db)
        .await
        .unwrap();
    assert_eq!((version, source.as_str()), (2, "custom"));
    let page = c.get(&format!("/foods/{id}")).await;
    page.assert_contains("Custom");
    page.assert_not_contains("Simmer");
    // clearing the density sets the source back to none
    c.post(&format!("/foods/{id}"), &recipe("Weeknight dal", "2", &[("2", "cup", "Red lentils", "")])).await;
    let source: String = sqlx::query_scalar("SELECT density_source FROM foods WHERE id = $1").bind(id).fetch_one(&c.db).await.unwrap();
    assert_eq!(source, "none");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn list_search_alias_tag_and_kind(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    c.post("/foods", &[("name", "Spring onion"), ("aliases", "Scallion"), ("tags", "veg"), ("version", "0")]).await;
    let mut form = recipe("Fried rice", "0", &[("1", "", "Spring onion", "sliced")]);
    form.push(("tags", "dinner"));
    c.post("/foods", &form).await;

    let r = c.get("/foods").await;
    r.assert_ok();
    r.assert_contains("Fried rice");
    r.assert_contains("All-purpose flour");
    r.assert_contains("Page 1 of");
    let r = c.get("/foods?q=scall").await;
    r.assert_contains("Spring onion");
    r.assert_not_contains("Fried rice");
    let r = c.get("/foods?tag=dinner").await;
    r.assert_contains("Fried rice");
    r.assert_not_contains("Spring onion</span>");
    let r = c.get("/foods?kind=recipe").await;
    r.assert_contains("Fried rice");
    r.assert_not_contains("All-purpose flour");
    let r = c.get("/foods?kind=ingredient&q=fried").await;
    r.assert_contains("Nothing matches");
    // duplicate names are refused and the form keeps its values
    let r = c.post("/foods", &[("name", "spring  ONION"), ("description", "again"), ("version", "0")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("already have a food called Spring onion");
    r.assert_contains("again");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn editor_rows_validation_and_cycles(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    // "more rows" re-renders with the values kept
    let mut form = recipe("Pancakes", "0", &[("200", "g", "All-purpose flour", "")]);
    form.push(("op", "more"));
    let r = c.post("/foods", &form).await;
    r.assert_ok();
    r.assert_contains("value=\"All-purpose flour\"");
    assert_eq!(r.body.matches("name=\"line_name\"").count(), 6);
    // bad amounts and times re-render with 422
    let r = c.post("/foods", &recipe("Pancakes", "0", &[("lots", "g", "All-purpose flour", "")])).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("Check the amount for All-purpose flour");
    r.assert_contains("value=\"lots\"");
    let r = c.post("/foods", &[("name", "X"), ("prep", "-3"), ("version", "0")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(c.post("/foods", &[("name", "  "), ("version", "0")]).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    // batter <- pancakes <- stack; adding stack to batter would loop
    c.post("/foods", &recipe("Batter", "0", &[("200", "g", "All-purpose flour", "")])).await;
    c.post("/foods", &recipe("Pancakes", "0", &[("1", "batch", "Batter", "")])).await;
    c.post("/foods", &recipe("Pancake stack", "0", &[("4", "serving", "Pancakes", "")])).await;
    let batter = c.food_id("Batter").await;
    let r = c.post(&format!("/foods/{batter}"), &recipe("Batter", "1", &[("1", "", "Pancake stack", "")])).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("would make a loop");
    let r = c.post(&format!("/foods/{batter}"), &recipe("Batter", "1", &[("1", "", "batter", "")])).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("can't contain itself");

    // a fourth level saves with a warning
    let r = c.post("/foods", &recipe("Brunch", "0", &[("1", "batch", "Pancake stack", "")])).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    c.get(r.location.as_deref().unwrap()).await.assert_contains("more than three levels deep");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn stale_version_shows_conflict_and_reapplies(db: PgPool) {
    let mut a = Client::new(db);
    a.owner("o@example.com").await;
    a.post("/foods", &[("name", "Granola"), ("description", "Original"), ("version", "0")]).await;
    let id = a.food_id("Granola").await;
    a.post(&format!("/foods/{id}"), &[("name", "Granola"), ("description", "Their edit"), ("version", "1")])
        .await
        .assert_redirect(&format!("/foods/{id}"));
    // a second save from the stale version 1
    let r = a.post(&format!("/foods/{id}"), &[("name", "Granola"), ("description", "My edit"), ("version", "1")]).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    r.assert_contains("Someone saved this food while you were editing");
    r.assert_contains("Their edit");
    r.assert_contains("My edit");
    r.assert_contains("name=\"version\" value=\"2\"");
    // re-applying from the conflict form saves
    a.post(&format!("/foods/{id}"), &[("name", "Granola"), ("description", "My edit"), ("version", "2")])
        .await
        .assert_redirect(&format!("/foods/{id}"));
    a.get(&format!("/foods/{id}")).await.assert_contains("My edit");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn soft_delete_keeps_detail_readable(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    c.post("/foods", &recipe("Toast", "0", &[("2", "slice", "Bread", "")])).await;
    let bread = c.food_id("Bread").await;
    let toast = c.food_id("Toast").await;
    c.post(&format!("/foods/{bread}/delete"), &[]).await.assert_redirect("/foods");
    c.get("/foods").await.assert_not_contains(">Bread<");
    let page = c.get(&format!("/foods/{bread}")).await;
    page.assert_ok();
    page.assert_contains("was removed from Foods");
    page.assert_not_contains("/edit\"");
    // the recipe that used it still reads it
    c.get(&format!("/foods/{toast}")).await.assert_contains("no longer in Foods");
    assert_eq!(c.get(&format!("/foods/{bread}/edit")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(c.post(&format!("/foods/{bread}/delete"), &[]).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn members_read_only(db: PgPool) {
    let mut o = Client::new(db);
    o.owner("o@example.com").await;
    o.post("/foods", &[("name", "Hummus"), ("source_url", "https://example.com/hummus"), ("version", "0")]).await;
    let id = o.food_id("Hummus").await;
    let mut m = o.member("m@example.com").await;
    let page = m.get(&format!("/foods/{id}")).await;
    page.assert_ok();
    page.assert_contains("https://example.com/hummus");
    page.assert_not_contains("/edit\"");
    page.assert_not_contains("/delete\"");
    page.assert_not_contains("/reimport\"");
    page.assert_not_contains("Add to grocery list");
    m.get("/foods").await.assert_not_contains("Add food");
    for path in ["/foods/new", "/foods/import", &format!("/foods/{id}/edit")] {
        assert_eq!(m.get(path).await.status, StatusCode::FORBIDDEN, "{path}");
    }
    for path in ["/foods".to_string(), format!("/foods/{id}"), format!("/foods/{id}/delete"), format!("/foods/{id}/reimport"), "/foods/import".into()] {
        assert_eq!(m.post(&path, &[("name", "Nope"), ("version", "1")]).await.status, StatusCode::FORBIDDEN, "{path}");
    }
    // the owner sees the controls
    let page = o.get(&format!("/foods/{id}")).await;
    page.assert_contains("/edit\"");
    page.assert_contains("/reimport\"");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn import_review_saves_source(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    c.get("/foods/import").await.assert_ok();
    // refused before any network access
    for url in ["ftp://example.com/x", "http://127.0.0.1/recipe", "http://localhost/recipe", "http://[::1]/", "not a link"] {
        let r = c.post("/foods/import", &[("url", url)]).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{url}");
    }
    // saving a reviewed import stamps the source
    let r = c
        .post("/foods", &[("name", "Imported soup"), ("source_url", "https://example.com/soup"), ("imported", "1"), ("version", "0")])
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    let id = c.food_id("Imported soup").await;
    let at: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT source_last_imported_at FROM foods WHERE id = $1").bind(id).fetch_one(&c.db).await.unwrap();
    assert!(at.is_some());
    let page = c.get(&format!("/foods/{id}")).await;
    page.assert_contains("Imported ");
    page.assert_contains("Re-import");
    // a later plain edit keeps the import date
    c.post(&format!("/foods/{id}"), &[("name", "Imported soup"), ("source_url", "https://example.com/soup"), ("version", "1")]).await;
    let kept: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT source_last_imported_at FROM foods WHERE id = $1").bind(id).fetch_one(&c.db).await.unwrap();
    assert_eq!(kept, at);
    let r = c.post("/foods", &[("name", "Bad link"), ("source_url", "javascript:alert(1)"), ("version", "0")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn cost_estimate_shows_partial_coverage(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    c.post("/foods", &recipe("Omelette", "0", &[("3", "each", "Eggs", ""), ("10", "g", "Butter", "")])).await;
    let id = c.food_id("Omelette").await;
    let page = c.get(&format!("/foods/{id}")).await;
    page.assert_contains("No prices yet");
    let eggs = c.food_id("Eggs").await;
    let hh = c.hh().await;
    let list: uuid::Uuid = sqlx::query_scalar("INSERT INTO grocery_lists (household_id, name) VALUES ($1, 'Shop') RETURNING id")
        .bind(hh)
        .fetch_one(&c.db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO grocery_items (list_id, ingredient_id, name, amount, unit, cost, cost_recorded_at)
         VALUES ($1, $2, 'Eggs', 12, 'each', 6, now())",
    )
    .bind(list)
    .bind(eggs)
    .execute(&c.db)
    .await
    .unwrap();
    let page = c.get(&format!("/foods/{id}")).await;
    page.assert_contains("$1.50");
    page.assert_contains("1 of 2 ingredients priced");
}
