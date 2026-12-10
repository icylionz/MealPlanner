mod common;

use axum::http::StatusCode;
use common::Client;
use sqlx::PgPool;
use uuid::Uuid;

async fn session_id(c: &Client, name: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM prep_sessions WHERE name = $1").bind(name).fetch_one(&c.db).await.unwrap()
}

/// Pancakes (2 servings) = 200 g flour + 2 eggs, with two steps.
async fn pancakes(c: &Client) -> Uuid {
    let hh = c.hh().await;
    let id: Uuid = sqlx::query_scalar("INSERT INTO foods (household_id, name, servings) VALUES ($1, 'Pancakes', 2) RETURNING id")
        .bind(hh)
        .fetch_one(&c.db)
        .await
        .unwrap();
    for (i, (child, amount, unit)) in [("All-purpose flour", 200.0, "g"), ("Eggs", 2.0, "each")].into_iter().enumerate() {
        sqlx::query("INSERT INTO food_components (parent_food_id, child_food_id, amount, unit, sort_order) VALUES ($1, $2, $3, $4, $5)")
            .bind(id)
            .bind(c.food_id(child).await)
            .bind(amount)
            .bind(unit)
            .bind(i as i32)
            .execute(&c.db)
            .await
            .unwrap();
    }
    for (n, step) in [(1, "Whisk everything together"), (2, "Fry in a hot pan")] {
        sqlx::query("INSERT INTO food_steps (food_id, step_number, instruction) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(n)
            .bind(step)
            .execute(&c.db)
            .await
            .unwrap();
    }
    id
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn create_rename_redate_delete(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    let r = c.get("/prep").await;
    r.assert_ok();
    r.assert_contains("Plan a prep session");

    let r = c.post("/prep", &[("name", "Sunday cook"), ("date", "2030-01-05")]).await;
    let id = session_id(&c, "Sunday cook").await;
    r.assert_redirect(&format!("/prep/{id}"));
    let r = c.get("/prep").await;
    r.assert_contains("Sunday cook");
    r.assert_contains("Saturday 5 January 2030");

    c.post(&format!("/prep/{id}"), &[("name", "Big cook"), ("date", "2030-01-06")]).await.assert_redirect(&format!("/prep/{id}"));
    let r = c.get("/prep").await;
    r.assert_contains("Big cook");
    r.assert_contains("Sunday 6 January 2030");
    r.assert_not_contains("Sunday cook");

    // validation
    let r = c.post("/prep", &[("name", " "), ("date", "2030-01-05")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("Give the session a name");
    let r = c.post(&format!("/prep/{id}"), &[("name", "X"), ("date", "nope")]).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    r.assert_contains("Choose a date");

    c.post(&format!("/prep/{id}/delete"), &[]).await.assert_redirect("/prep");
    c.get("/prep").await.assert_not_contains("Big cook");
    assert_eq!(c.get(&format!("/prep/{id}")).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn foods_breakdown_and_totals(db: PgPool) {
    let mut c = Client::new(db);
    c.owner("o@example.com").await;
    let pid = pancakes(&c).await;
    c.post("/prep", &[("name", "Brunch"), ("date", "2030-01-05")]).await;
    let id = session_id(&c, "Brunch").await;
    let foods = format!("/prep/{id}/foods");

    // the datalist offers the catalog
    c.get(&format!("/prep/{id}")).await.assert_contains(r#"<option value="All-purpose flour">"#);

    c.post(&foods, &[("food", "pancakes"), ("servings", "4")]).await.assert_redirect(&format!("/prep/{id}"));
    c.post(&foods, &[("food", "All-purpose flour"), ("servings", "100")]).await.assert_redirect(&format!("/prep/{id}"));
    let r = c.get(&format!("/prep/{id}")).await;
    r.assert_ok();
    // per-food lines scaled to 4 servings, and steps
    r.assert_contains("400 g");
    r.assert_contains("Whisk everything together");
    r.assert_contains("Fry in a hot pan");
    // totals: 400 g + 100 g flour, 4 eggs
    r.assert_contains("500 g");
    r.assert_contains("Everything you need");

    // update servings of an existing food
    let pid_s = pid.to_string();
    c.post(&foods, &[("food_id", &pid_s), ("servings", "2")]).await.assert_redirect(&format!("/prep/{id}"));
    let r = c.get(&format!("/prep/{id}")).await;
    r.assert_contains("300 g");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM prep_session_meals WHERE session_id = $1").bind(id).fetch_one(&c.db).await.unwrap();
    assert_eq!(n, 2);

    // invalid servings and unknown foods
    for form in [[("food", "Pancakes"), ("servings", "0")], [("food", "Pancakes"), ("servings", "lots")], [("food", "Unicorn steak"), ("servings", "2")]] {
        let r = c.post(&foods, &form).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{form:?}");
    }
    c.post(&foods, &[("food", "Unicorn steak"), ("servings", "2")]).await.assert_contains("no food called Unicorn steak");

    // remove
    c.post(&format!("{foods}/{pid}/delete"), &[]).await.assert_redirect(&format!("/prep/{id}"));
    let r = c.get(&format!("/prep/{id}")).await;
    r.assert_not_contains("Whisk everything together");
    r.assert_contains("100 g");
    c.get("/prep").await.assert_contains("1 food");
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn members_read_and_print_only(db: PgPool) {
    let mut o = Client::new(db);
    o.owner("o@example.com").await;
    pancakes(&o).await;
    o.post("/prep", &[("name", "Brunch"), ("date", "2030-01-05")]).await;
    let id = session_id(&o, "Brunch").await;
    o.post(&format!("/prep/{id}/foods"), &[("food", "Pancakes"), ("servings", "2")]).await;
    let pid = o.food_id("Pancakes").await;

    let mut m = o.member("m@example.com").await;
    m.get("/prep").await.assert_contains("Brunch");
    let r = m.get(&format!("/prep/{id}")).await;
    r.assert_ok();
    r.assert_contains("Whisk everything together");
    r.assert_contains("2 servings");
    r.assert_not_contains("Add a food");
    r.assert_not_contains("Session settings");
    r.assert_not_contains("/delete");

    let r = m.get(&format!("/prep/{id}/print")).await;
    r.assert_ok();
    r.assert_contains("data-print");
    r.assert_contains("Fry in a hot pan");
    r.assert_contains("200 g");

    for (path, form) in [
        ("/prep".to_string(), vec![("name", "Mine"), ("date", "2030-01-01")]),
        (format!("/prep/{id}"), vec![("name", "Mine"), ("date", "2030-01-01")]),
        (format!("/prep/{id}/delete"), vec![]),
        (format!("/prep/{id}/foods"), vec![("food", "Eggs"), ("servings", "1")]),
        (format!("/prep/{id}/foods/{pid}/delete"), vec![]),
    ] {
        assert_eq!(m.post(&path, &form).await.status, StatusCode::FORBIDDEN, "{path}");
    }
}

#[sqlx::test(migrator = "mealplanner::MIGRATOR")]
async fn sessions_are_scoped_to_household(db: PgPool) {
    let mut a = Client::new(db);
    a.owner("a@example.com").await;
    a.post("/prep", &[("name", "Mine"), ("date", "2030-01-05")]).await;
    let id = session_id(&a, "Mine").await;
    let flour_a = a.food_id("All-purpose flour").await.to_string();

    let mut b = a.other();
    b.owner("b@example.com").await;
    assert_eq!(b.get(&format!("/prep/{id}")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(b.get(&format!("/prep/{id}/print")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(b.post(&format!("/prep/{id}"), &[("name", "X"), ("date", "2030-01-01")]).await.status, StatusCode::NOT_FOUND);
    assert_eq!(b.post(&format!("/prep/{id}/delete"), &[]).await.status, StatusCode::NOT_FOUND);
    b.get("/prep").await.assert_not_contains("Mine");

    // another household's food id can't be added to b's session
    b.post("/prep", &[("name", "Theirs"), ("date", "2030-01-05")]).await;
    let bid = session_id(&b, "Theirs").await;
    let r = b.post(&format!("/prep/{bid}/foods"), &[("food_id", &flour_a), ("servings", "1")]).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}
