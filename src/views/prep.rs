//! Prep sessions: list, session detail and the printable view.

use maud::{Markup, html};

use super::{amount, back, button_form, empty, error_banner, icons, long_date, page_header, post_form, qty};
use crate::core::catalog::{Agg, Line};
use crate::core::prep::{SessionSummary, View};
use crate::web::Ctx;

fn variant(v: &str) -> String {
    if v.is_empty() { String::new() } else { format!(", {v}") }
}

fn servings(n: f64) -> String {
    format!("{} {}", amount(n), if n == 1.0 { "serving" } else { "servings" })
}

fn create_form(ctx: &Ctx, name: &str, date: &str) -> Markup {
    let date = if date.is_empty() { ctx.today().to_string() } else { date.to_string() };
    post_form(ctx, "/prep", "stack", html! {
        div class="form-row" {
            div class="field" {
                label for="prep-name" { "Name" }
                input id="prep-name" type="text" name="name" value=(name) placeholder="Sunday batch cook" required;
            }
            div class="field" {
                label for="prep-date" { "Date" }
                input id="prep-date" type="date" name="date" value=(date) required;
            }
        }
        div { button class="btn btn-primary" type="submit" { "Create session" } }
    })
}

pub fn index(ctx: &Ctx, sessions: &[SessionSummary], name: &str, date: &str, error: Option<&str>) -> Markup {
    let today = ctx.today();
    html! {
        (page_header("Prep", Some("Cook ahead, together."), html! {}))
        (error_banner(error))
        @if sessions.is_empty() {
            @if ctx.owner() {
                (empty("Plan a prep session", "Group the recipes you'll cook ahead, and get one list of everything to chop, weigh and cook.",
                    create_form(ctx, name, date)))
            } @else {
                (empty("No prep sessions yet", "When the owner plans a prep session, it shows up here.",
                    html! { a class="btn" href=(ctx.path("/foods")) { "Browse foods" } }))
            }
        } @else {
            div class="grid-aside" {
                ul class="list" {
                    @for s in sessions {
                        li {
                            a class="list-item" href=(ctx.path(&format!("/prep/{}", s.id))) {
                                div class="grow" {
                                    span class="title" { (s.name) }
                                    span class="meta" {
                                        (long_date(s.session_date, today)) " · " (s.food_count)
                                        @if s.food_count == 1 { " food" } @else { " foods" }
                                    }
                                }
                                @if s.session_date < today { span class="chip" { "Past" } }
                                (icons::chevron_right())
                            }
                        }
                    }
                }
                @if ctx.owner() {
                    section class="card stack" {
                        h2 { "New session" }
                        (create_form(ctx, name, date))
                    }
                }
            }
        }
    }
}

fn totals(aggs: &[Agg]) -> Markup {
    html! {
        ul class="ingredients" {
            @for a in aggs {
                li {
                    span class="q num" { (qty(a.amount, &a.unit)) }
                    div {
                        (a.name) (variant(&a.variant))
                        @if !a.review.is_empty() { div class="prep-review" { (a.review) } }
                    }
                }
            }
        }
    }
}

fn lines(lines: &[Line]) -> Markup {
    html! {
        ul class="ingredients" {
            @for l in lines {
                li {
                    span class="q num" { (qty(l.amount, &l.unit)) }
                    span {
                        (l.name) (variant(&l.variant))
                        @if l.is_recipe { " " span class="chip" { "Recipe" } }
                    }
                }
            }
        }
    }
}

pub fn detail(ctx: &Ctx, v: &View, error: Option<&str>) -> Markup {
    let s = &v.session;
    let base = format!("/prep/{}", s.id);
    let owner = ctx.owner();
    html! {
        (back(ctx, "/prep", "All prep sessions"))
        (page_header(&s.name, Some(&long_date(s.session_date, ctx.today())), html! {
            a class="btn" href=(ctx.path(&format!("{base}/print"))) { (icons::print()) "Print view" }
        }))
        (error_banner(error))
        div class=(if v.foods.is_empty() { "grid-aside" } else { "walk" }) {
            @if !v.foods.is_empty() {
                nav class="aisle-tabs" aria-label="Foods in this session" {
                    @for pf in &v.foods {
                        a class="aisle-tab r0" href=(format!("#food-{}", pf.food.id)) { span { (pf.food.name) } span class="num" { (amount(pf.servings)) } }
                    }
                    a class="aisle-tab r1" href="#totals" { span { "Everything you need" } }
                }
            }
            div class="stack-lg walk-main" {
                @if v.foods.is_empty() {
                    (empty("Nothing to prep yet", if owner { "Add the recipes you're cooking in this session." }
                        else { "The owner hasn't added any foods to this session yet." }, html! {}))
                }
                @for (n, pf) in v.foods.iter().enumerate() {
                    section class="aisle prep-food" id=(format!("food-{}", pf.food.id)) {
                        div class="aisle-head plain" {
                            h2 { (pf.food.name) }
                            @if owner {
                                (button_form(ctx, &format!("{base}/foods/{}/delete", pf.food.id), "Remove", "btn btn-sm btn-ghost",
                                    Some("Take this food out of the session?")))
                            }
                        }
                        div class="card stack" {
                            @if owner {
                                (post_form(ctx, &format!("{base}/foods"), "cluster prep-servings", html! {
                                    input type="hidden" name="food_id" value=(pf.food.id);
                                    label class="sr-only" for=(format!("servings-{}", pf.food.id)) { "Servings" }
                                    input id=(format!("servings-{}", pf.food.id)) type="text" inputmode="decimal" name="servings"
                                        value=(amount(pf.servings)) size="5";
                                    span class="muted small" { "servings" }
                                    button class="btn btn-sm" type="submit" { "Update" }
                                }))
                            } @else {
                                p class="muted small" { (servings(pf.servings)) }
                            }
                            @if pf.lines.is_empty() {
                                p class="muted small" { "A single ingredient, nothing to break down." }
                            } @else {
                                (lines(&pf.lines))
                            }
                            @if !pf.steps.is_empty() {
                                ol class="steps" { @for st in &pf.steps { li { (st) } } }
                            }
                        }
                        @match v.foods.get(n + 1) {
                            Some(next) => { a class="aisle-next" href=(format!("#food-{}", next.food.id)) { "Next: " (next.food.name) (icons::chevron_right()) } }
                            None => { a class="aisle-next" href="#totals" { "Next: Everything you need" (icons::chevron_right()) } }
                        }
                    }
                }
            }
            aside class="stack-lg prep-aside" {
                section class="card stack" id="totals" {
                    h2 { "Everything you need" }
                    @if v.totals.is_empty() {
                        p class="muted small" { "Ingredients add up here once the session has foods." }
                    } @else {
                        (totals(&v.totals))
                    }
                }
                @if owner {
                    section class="card stack" {
                        h2 { "Add a food" }
                        datalist id="prep-foods" { @for f in v.catalog.active() { option value=(f.name) {} } }
                        (post_form(ctx, &format!("{base}/foods"), "stack", html! {
                            div class="form-row" {
                                div class="field" {
                                    label for="prep-food" { "Recipe or food" }
                                    input id="prep-food" type="text" name="food" list="prep-foods" autocomplete="off"
                                        placeholder="Start typing to search" required;
                                }
                                div class="field" {
                                    label for="prep-servings" { "Servings" }
                                    input id="prep-servings" type="text" inputmode="decimal" name="servings" value="4" required;
                                }
                            }
                            div { button class="btn btn-primary" type="submit" { "Add to session" } }
                        }))
                    }
                    section class="card stack" {
                        h2 { "Session settings" }
                        (post_form(ctx, &base, "stack", html! {
                            div class="field" {
                                label for="prep-name" { "Name" }
                                input id="prep-name" type="text" name="name" value=(s.name) required;
                            }
                            div class="field" {
                                label for="prep-date" { "Date" }
                                input id="prep-date" type="date" name="date" value=(s.session_date) required;
                            }
                            div { button class="btn" type="submit" { "Save changes" } }
                        }))
                        (button_form(ctx, &format!("{base}/delete"), "Delete session", "btn btn-danger",
                            Some("Delete this prep session? This can't be undone.")))
                    }
                }
            }
        }
    }
}

pub fn print(ctx: &Ctx, v: &View) -> Markup {
    let s = &v.session;
    let hh = ctx.id().household.as_ref().map(|h| h.name.as_str()).unwrap_or_default();
    html! {
        div class="prep-print" {
            (page_header(&s.name, Some(&format!("{} · {hh}", long_date(s.session_date, ctx.today()))), html! {
                button class="btn btn-primary" type="button" data-print { (icons::print()) "Print" }
                a class="btn btn-ghost" href=(ctx.path(&format!("/prep/{}", s.id))) { "Back to session" }
            }))
            section class="section" {
                h2 { "Everything you need" }
                @if v.totals.is_empty() {
                    p class="muted" { "No foods in this session yet." }
                } @else {
                    (totals(&v.totals))
                }
            }
            @for pf in &v.foods {
                section class="section prep-food" {
                    h2 { (pf.food.name) }
                    p class="muted small" { (servings(pf.servings)) }
                    @if !pf.lines.is_empty() { (lines(&pf.lines)) }
                    @if !pf.steps.is_empty() {
                        ol class="steps" { @for st in &pf.steps { li { (st) } } }
                    }
                }
            }
        }
    }
}
