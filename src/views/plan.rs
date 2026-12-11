//! Today, the plan (day list and week grid), meal detail and the meal editor.

use chrono::{NaiveDate, TimeDelta, Weekday};
use maud::{Markup, html};
use uuid::Uuid;

use super::{
    amount, back, clock, empty, error_banner, icons, long_date, money, page_header, post_form, short_date, slot,
};
use crate::core::catalog::{Catalog, Estimate};
use crate::core::planner::{Meal, Series};
use crate::core::prep::SessionSummary;
use crate::store::grocery::ListSummary;
use crate::web::Ctx;

fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn new_meal(ctx: &Ctx, d: NaiveDate) -> String {
    ctx.path(&format!("/meals/new?date={}", iso(d)))
}

fn serves(n: f64) -> String {
    format!("Serves {}", amount(n))
}

/// The line under a meal's name: recipes when it has a title, then servings.
fn meta(m: &Meal, cat: &Catalog) -> String {
    let mut parts = vec![];
    if !m.title.is_empty() {
        parts.push(
            m.recipes()
                .iter()
                .map(|r| cat.name(r.food_id))
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    parts.push(serves(m.servings));
    if m.series_id.is_some() {
        parts.push("Repeats".into());
    }
    parts.join(" · ")
}

/// Estimated cost of every recipe in a meal at its servings (FR19).
fn meal_cost(m: &Meal, cat: &Catalog) -> Estimate {
    m.recipes().iter().fold(Estimate::default(), |a, r| {
        let e = cat.estimate_servings(r.food_id, r.servings);
        Estimate {
            total: a.total + e.total,
            priced: a.priced + e.priced,
            leaves: a.leaves + e.leaves,
        }
    })
}

/// "About $12.40", with a note when some ingredients have no price. Empty when unknown.
fn cost_line(m: &Meal, cat: &Catalog) -> Option<String> {
    let e = meal_cost(m, cat);
    e.known().then(|| {
        let mut s = format!("About {}", money(e.total));
        if e.partial() {
            s.push_str(&format!(
                " · {} of {} ingredients priced",
                e.priced, e.leaves
            ));
        }
        s
    })
}

fn meal_row(ctx: &Ctx, m: &Meal, cat: &Catalog, past: bool) -> Markup {
    let class = if past { "meal past" } else { "meal" };
    html! {
        li {
            a class=(class) href=(ctx.path(&format!("/meals/{}", m.id))) {
                span class=(format!("tag meal-time {}", if past { "r0" } else { slot(&m.time) })) { (clock(&m.time)) }
                span {
                    span class="meal-title" { (m.name(cat)) }
                    span class="meal-sub" { (meta(m, cat)) }
                }
            }
        }
    }
}

/// Where a meal on Today sits relative to now.
#[derive(Clone, Copy, PartialEq)]
pub enum When {
    Past,
    Next,
    Later,
}

pub fn today(
    ctx: &Ctx,
    day: NaiveDate,
    meals: &[(Meal, When)],
    cat: &Catalog,
    coming: &[(NaiveDate, usize)],
    lists: &[ListSummary],
    preps: &[SessionSummary],
) -> Markup {
    let next = meals.iter().find(|(_, w)| *w == When::Next).map(|(m, _)| m);
    let all_past = !meals.is_empty() && next.is_none();
    html! {
        (page_header("Today", Some(&long_date(day, day)), html! {
            @if ctx.owner() {
                a class=(if meals.is_empty() { "btn" } else { "btn btn-primary" }) href=(new_meal(ctx, day)) { (icons::plus()) "Add meal" }
            }
        }))
        div class="grid-aside" {
        div {
        @if meals.is_empty() {
            @if ctx.owner() {
                (empty("Nothing planned today", "Pick a time, then choose what you're making.", html! {
                    a class="btn btn-primary" href=(new_meal(ctx, day)) { "Plan a meal" }
                }))
            } @else {
                (empty("Nothing planned today", "The household owner adds meals to the plan. Check back later.", html! {}))
            }
        } @else {
            @if let Some(m) = next {
                a class="hero" href=(ctx.path(&format!("/meals/{}", m.id))) {
                    h2 { (m.name(cat)) }
                    p class="hero-when" { span class=(format!("tag {}", slot(&m.time))) { (clock(&m.time)) } " Up next · " (meta(m, cat)) }
                    @if let Some(c) = cost_line(m, cat) { p class="hero-cost" { (c) } }
                }
            }
            @if all_past {
                p class="muted today-done" { "That's everything for today." }
            }
            ul class="list" aria-label="Today's meals" {
                @for (m, w) in meals { (meal_row(ctx, m, cat, *w == When::Past)) }
            }
        }
        section class="section" {
            h2 { "Coming up" }
            div class="coming" {
                @for (d, n) in coming {
                    a class=(if *n == 0 { "coming-day free" } else { "coming-day" }) href=(ctx.path(&format!("/plan?view=day&date={}", iso(*d)))) aria-label=(long_date(*d, day)) {
                        span class="coming-dow" { (d.format("%a")) }
                        b class="num" { (d.format("%-d")) }
                        span class="coming-n" { @match n { 0 => "Nothing planned", 1 => "1 meal", n => { (n) " meals" } } }
                    }
                }
            }
        }
        }
        aside class="stack-lg" aria-label="Lists and prep" {
            section {
                h2 { "Grocery lists" }
                @if lists.is_empty() {
                    p class="plan-empty muted small" { "No open lists. " a href=(ctx.path("/grocery")) { "Open grocery" } }
                } @else {
                    div class="figs" {
                        @for l in lists {
                            @let pct = if l.total > 0 { l.checked * 100 / l.total } else { 0 };
                            a class="fig" href=(ctx.path(&format!("/grocery/{}?group=tag", l.id))) {
                                span class="fig-name" { (l.name) }
                                span class="fig-num num" { (l.total - l.checked) span class="fig-unit" { " left" } }
                                span class="meta num" { (l.checked) " of " (l.total) " checked" }
                                span class="progress" role="presentation" { span style=(format!("width:{pct}%")) {} }
                            }
                        }
                    }
                }
            }
            section {
                h2 { "Prep sessions" }
                @if preps.is_empty() {
                    p class="plan-empty muted small" { "Nothing to prep. " a href=(ctx.path("/prep")) { "Open prep" } }
                } @else {
                    div class="figs" {
                        @for p in preps {
                            a class="fig" href=(ctx.path(&format!("/prep/{}", p.id))) {
                                span class="fig-name" { (p.name) }
                                span class="fig-num num" { (p.food_count) span class="fig-unit" { @if p.food_count == 1 { " food" } @else { " foods" } } }
                                span class="meta" { (long_date(p.session_date, day)) }
                            }
                        }
                    }
                }
            }
        }
        }
    }
}

pub struct PlanPage<'a> {
    pub week: bool,
    /// Today's next meal, set one size up.
    pub next: Option<Uuid>,
    pub selected: NaiveDate,
    pub start: NaiveDate,
    pub today: NaiveDate,
    pub meals: &'a [Meal],
    pub cat: &'a Catalog,
}

/// Meal slots by time of day: colour, name and the time a new meal starts at.
const SLOTS: [(&str, &str, &str); 3] = [("r1", "Breakfast", "07:30"), ("r2", "Lunch", "12:30"), ("r3", "Dinner", "18:30")];

fn new_meal_at(ctx: &Ctx, d: NaiveDate, time: &str) -> String {
    ctx.path(&format!("/meals/new?date={}&time={time}", iso(d)))
}

/// Seven day buttons with a coloured mark per planned meal.
fn week_strip(ctx: &Ctx, days: &[(NaiveDate, Vec<&Meal>)], today: NaiveDate, selected: Option<NaiveDate>, view: &str) -> Markup {
    html! {
        nav class="strip" aria-label="Days" {
            @for (d, meals) in days {
                @let mut class = String::from("strip-day");
                @if *d == today { @let _ = class.push_str(" is-today"); }
                @if selected == Some(*d) { @let _ = class.push_str(" on"); }
                a class=(class) href=(ctx.path(&format!("/plan?view={view}&date={}", iso(*d))))
                    aria-current=[(selected == Some(*d)).then_some("date")] aria-label=(format!("{}, {}", long_date(*d, today), match meals.len() { 0 => "nothing planned".to_string(), 1 => "1 meal".to_string(), n => format!("{n} meals") })) {
                    span class="strip-dow" { (d.format("%a")) }
                    b class="num" { (d.format("%-d")) }
                    span class="strip-dots" { @for m in meals.iter().take(4) { i class=(format!("dot {}", slot(&m.time))) {} } }
                }
            }
        }
    }
}

/// One day laid out by meal slot, each slot with its meals or a way to add one.
fn day_slots(ctx: &Ctx, d: NaiveDate, today: NaiveDate, meals: &[&Meal], cat: &Catalog, next: Option<Uuid>) -> Markup {
    html! {
        div class="slots" {
            @for (colour, name, at) in SLOTS {
                @let here: Vec<&&Meal> = meals.iter().filter(|m| slot(&m.time) == colour).collect();
                section class="slot" {
                    h3 class="slot-name" { span class=(format!("dot {colour}")) {} (name) }
                    @for m in &here {
                        @let pos = |id: Option<Uuid>| meals.iter().position(|x| Some(x.id) == id);
                        @let past = d < today || (d == today && next.is_none_or(|_| pos(next) > pos(Some(m.id))));
                        a class=(if next == Some(m.id) { "slot-meal is-next" } else if past { "slot-meal past" } else { "slot-meal" }) href=(ctx.path(&format!("/meals/{}", m.id))) {
                            span class=(format!("tag {colour}")) { (clock(&m.time)) }
                            span class="slot-title" { (m.name(cat)) }
                            span class="slot-sub" { @if next == Some(m.id) { "Up next · " } (meta(m, cat)) }
                        }
                    }
                    @if here.is_empty() {
                        @if ctx.owner() {
                            a class="slot-add" href=(new_meal_at(ctx, d, at)) { (icons::plus()) "Add " (name.to_lowercase()) span class="sr-only" { " on " (long_date(d, today)) } }
                        } @else {
                            p class="slot-none" { "Nothing planned" }
                        }
                    }
                }
            }
        }
    }
}

pub fn plan(ctx: &Ctx, p: &PlanPage) -> Markup {
    let view = if p.week { "week" } else { "day" };
    let link = |view: &str, d: NaiveDate| ctx.path(&format!("/plan?view={view}&date={}", iso(d)));
    let days: Vec<(NaiveDate, Vec<&Meal>)> = p
        .start
        .iter_days()
        .take(7)
        .map(|d| (d, p.meals.iter().filter(|m| m.date == d).collect()))
        .collect();
    let end = p.start + TimeDelta::days(6);
    let chosen: Vec<&Meal> = days.iter().find(|(d, _)| *d == p.selected).map(|(_, m)| m.clone()).unwrap_or_default();
    html! {
        (page_header("Plan", Some(&format!("{} to {}", short_date(p.start), short_date(end))), html! {
            @if ctx.owner() {
                a class="btn btn-primary" href=(new_meal(ctx, p.selected)) { (icons::plus()) "Add meal" }
            }
        }))
        div class="date-nav" {
            nav class="seg" aria-label="Layout" {
                a href=(link("day", p.selected)) aria-current=[(!p.week).then_some("page")] { "Day list" }
                a href=(link("week", p.selected)) aria-current=[p.week.then_some("page")] { "Week grid" }
            }
            div class="arrows" {
                a class="btn btn-sm" href=(link(view, p.selected - TimeDelta::days(7))) aria-label="Previous week" { (icons::chevron_left()) }
                a class="btn btn-sm btn-ghost" href=(link(view, p.today)) { "Today" }
                a class="btn btn-sm" href=(link(view, p.selected + TimeDelta::days(7))) aria-label="Next week" { (icons::chevron_right()) }
            }
            form method="get" action=(ctx.path("/plan")) class="plan-jump-form" {
                input type="hidden" name="view" value=(view);
                input type="date" name="date" value=(iso(p.selected)) aria-label="Go to date" class="plan-jump";
                button class="btn btn-sm" type="submit" { "Go" }
            }
        }
        @if p.week {
            h2 class="sr-only" { "Week of " (long_date(p.start, p.today)) }
            div class="week" {
                div class="week-labels" aria-hidden="true" {
                    span {}
                    @for (colour, name, _) in SLOTS { span class=(format!("week-label {colour}")) { (name) } }
                }
                @for (d, meals) in &days {
                    section class=(if *d == p.today { "week-day is-today" } else { "week-day" }) aria-label=(long_date(*d, p.today)) {
                        h3 { span { (d.format("%a")) @if *d == p.today { span class="week-today" { " · Today" } } } span class="num" { (d.format("%-d %b")) } }
                        @for (colour, name, at) in SLOTS {
                            div class="week-slot" {
                                span class="week-slot-name" { span class=(format!("dot {colour}")) {} (name) }
                                @for m in meals.iter().filter(|m| slot(&m.time) == colour) {
                                    a class=(if p.next == Some(m.id) { "week-meal is-next" } else { "week-meal" }) href=(ctx.path(&format!("/meals/{}", m.id))) title=(m.name(p.cat)) {
                                        span class="num week-time" { (clock(&m.time)) }
                                        b { (m.name(p.cat)) }
                                    }
                                }
                                @if ctx.owner() {
                                    a class="week-add" href=(new_meal_at(ctx, *d, at)) { (icons::plus()) span class="sr-only" { "Add " (name.to_lowercase()) " on " (long_date(*d, p.today)) } }
                                }
                            }
                        }
                        @if !ctx.owner() && meals.is_empty() { span class="week-none" { "Nothing planned" } }
                    }
                }
            }
        } @else {
            (week_strip(ctx, &days, p.today, Some(p.selected), "day"))
            section class=(if p.selected == p.today { "day-focus is-today" } else { "day-focus" }) id=(format!("d{}", iso(p.selected))) {
                div class="between" {
                    h2 { (long_date(p.selected, p.today)) }
                    span class="muted small num" { @match chosen.len() { 0 => "Nothing planned", 1 => "1 meal", n => { (n) " meals" } } }
                }
                (day_slots(ctx, p.selected, p.today, &chosen, p.cat, p.next))
            }
            section class="rest" {
                h2 { "Rest of the week" }
                ul class="list" {
                    @for (d, meals) in days.iter().filter(|(d, _)| *d != p.selected) {
                        li class=(if *d == p.today { "rest-day is-today" } else { "rest-day" }) id=(format!("d{}", iso(*d))) {
                            a class="rest-link" href=(link("day", *d)) {
                                span class="rest-date" { (long_date(*d, p.today)) }
                                span class="rest-meals" {
                                    @if meals.is_empty() { span class="muted" { "Nothing planned." } }
                                    @for m in meals { span class=(format!("tag {}", slot(&m.time))) { (clock(&m.time)) } " " (m.name(p.cat)) " " }
                                }
                            }
                            @if ctx.owner() {
                                a class="rest-add" href=(new_meal(ctx, *d)) aria-label=(format!("Add a meal on {}", long_date(*d, p.today))) { (icons::plus()) }
                            }
                        }
                    }
                }
            }
        }
    }
}

const WEEKDAYS: [Weekday; 7] = [
    Weekday::Mon,
    Weekday::Tue,
    Weekday::Wed,
    Weekday::Thu,
    Weekday::Fri,
    Weekday::Sat,
    Weekday::Sun,
];

fn repeats(s: &Series) -> String {
    let until = s.until.format("%-d %B %Y");
    if s.daily {
        format!("Every day until {until}")
    } else {
        let days: Vec<String> = s.weekdays.iter().map(|d| format!("{d}")).collect();
        format!("Every {} until {until}", days.join(", "))
    }
}

pub fn meal(ctx: &Ctx, m: &Meal, cat: &Catalog, series: Option<&Series>) -> Markup {
    let today = ctx.today();
    html! {
        (back(ctx, &format!("/plan?view=day&date={}", iso(m.date)), "Back to plan"))
        (page_header(&m.name(cat), Some(&format!("{}, {}", long_date(m.date, today), clock(&m.time))), html! {
            @if ctx.owner() {
                a class="btn" href=(ctx.path(&format!("/grocery/generate?meal={}", m.id))) { (icons::grocery()) "Add to grocery list" }
                a class="btn btn-primary" href=(ctx.path(&format!("/meals/{}/edit", m.id))) { "Edit" }
            }
        }))
        div class="grid-aside" {
            div class="stack-lg" {
                section {
                    h2 { "What's cooking" }
                    ul class="list" {
                        @for r in m.recipes() {
                            @let note = if r.overridden { " · set for this recipe" } else { "" };
                            li {
                                @match cat.get(r.food_id).filter(|f| !f.deleted) {
                                    Some(f) => {
                                        a class="list-item" href=(ctx.path(&format!("/foods/{}", f.id))) {
                                            span class="grow" {
                                                span class="title" { (f.name) }
                                                span class="meta" { (serves(r.servings)) (note) }
                                            }
                                            (icons::chevron_right())
                                        }
                                    }
                                    None => {
                                        div class="list-item" {
                                            span class="grow" {
                                                span class="title" { (cat.name(r.food_id)) }
                                                span class="meta" { (serves(r.servings)) (note) " · no longer in Foods" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                @if !m.notes.is_empty() {
                    section class="card" {
                        h2 { "Notes" }
                        p class="prewrap" { (m.notes) }
                    }
                }
            }
            aside class="stack-lg" {
                section class="card" {
                    dl class="facts" {
                        dt { "When" } dd { (long_date(m.date, today)) ", " (clock(&m.time)) }
                        dt { "Servings" } dd class="num" { (amount(m.servings)) }
                        @if let Some(c) = cost_line(m, cat) {
                            dt { "Cost" } dd class="num" { (c) }
                        }
                        @if m.series_id.is_some() {
                            dt { "Repeats" }
                            dd { (series.map(repeats).unwrap_or_else(|| "Part of a repeating meal".into())) }
                        }
                        @if crate::core::planner::valid_link(&m.link) && !m.link.is_empty() {
                            dt { "Link" }
                            dd class="plan-link" {
                                a href=(m.link) target="_blank" rel="noopener noreferrer nofollow" { (m.link) }
                            }
                        }
                    }
                }
                @if ctx.owner() {
                    section class="card stack" {
                        h2 { "Remove" }
                        (post_form(ctx, &format!("/meals/{}/delete", m.id), "stack", html! {
                            @if m.series_id.is_some() {
                                (scope_choice("Remove which meals?", "this"))
                            } @else {
                                p class="muted small" { "This takes the meal off the plan. Lists already made from it keep their items." }
                            }
                            div { button class="btn btn-danger" type="submit" { "Remove from plan" } }
                        }))
                    }
                }
            }
        }
    }
}

fn scope_choice(legend: &str, current: &str) -> Markup {
    html! {
        fieldset {
            legend { (legend) }
            @for (v, label) in [("this", "This occurrence"), ("future", "This and future"), ("all", "All occurrences")] {
                label class="check" { input type="radio" name="scope" value=(v) checked[current == v || (v == "this" && current.is_empty())]; span { (label) } }
            }
        }
    }
}

/// Step one of adding a meal: date and time come before recipes.
pub fn meal_when(ctx: &Ctx, date: &str, time: &str) -> Markup {
    html! {
        (page_header("Add a meal", Some("Start with when it is."), html! {}))
        form method="get" action=(ctx.path("/meals/new")) class="card stack plan-narrow" {
            div class="form-row" {
                div class="field" {
                    label for="date" { "Date" }
                    input id="date" type="date" name="date" value=(date) required;
                }
                div class="field" {
                    label for="time" { "Time" }
                    input id="time" type="time" name="time" value=(time) required;
                }
            }
            div class="form-actions" {
                button class="btn btn-primary" type="submit" { "Choose recipes" }
                a class="btn btn-ghost" href=(ctx.path("/plan")) { "Cancel" }
            }
        }
    }
}

/// The meal editor's values, as typed.
#[derive(Clone, Debug, Default)]
pub struct MealForm {
    pub id: Option<Uuid>,
    pub version: i32,
    pub date: String,
    pub time: String,
    pub food: String,
    pub servings: String,
    pub title: String,
    pub notes: String,
    pub link: String,
    /// (food name, servings override) rows.
    pub extras: Vec<(String, String)>,
    pub repeat: String,
    pub until: String,
    /// Days from Monday (0..=6).
    pub weekdays: Vec<u32>,
    /// Editing an occurrence of a series.
    pub recurring: bool,
    pub scope: String,
}

fn saved(f: &MealForm) -> Markup {
    let extras: Vec<&str> = f
        .extras
        .iter()
        .map(|(n, _)| n.as_str())
        .filter(|n| !n.is_empty())
        .collect();
    html! {
        section class="card stack" {
            h2 { "Saved version" }
            dl class="facts" {
                dt { "When" } dd { (f.date) ", " (clock(&f.time)) }
                dt { "Making" } dd { (f.food) }
                @if !extras.is_empty() { dt { "Also" } dd { (extras.join(", ")) } }
                dt { "Servings" } dd { (f.servings) }
                @if !f.title.is_empty() { dt { "Title" } dd { (f.title) } }
                @if !f.notes.is_empty() { dt { "Notes" } dd class="prewrap" { (f.notes) } }
                @if !f.link.is_empty() { dt { "Link" } dd class="plan-link" { (f.link) } }
            }
        }
    }
}

pub fn meal_editor(
    ctx: &Ctx,
    f: &MealForm,
    cat: &Catalog,
    error: Option<&str>,
    conflict: Option<&MealForm>,
) -> Markup {
    let (title, action, back) = match f.id {
        Some(id) => ("Edit meal", format!("/meals/{id}"), format!("/meals/{id}")),
        None => ("Add a meal", "/meals".to_string(), "/plan".to_string()),
    };
    html! {
        (page_header(title, None, html! {}))
        (error_banner(error))
        @if let Some(c) = conflict {
            div class="banner banner-warn" role="alert" {
                "Someone saved this meal while you were editing. Your changes are still in the form. Compare them with the saved version, then save again to apply them."
            }
            (saved(c))
        }
        (post_form(ctx, &action, "stack-lg plan-editor", html! {
            // Enter in a text field saves rather than pressing "More rows".
            button type="submit" class="sr-only" tabindex="-1" aria-hidden="true" { "Save" }
            @if f.id.is_some() { input type="hidden" name="version" value=(f.version); }
            fieldset class="stack" {
                legend { "When" }
                div class="form-row" {
                    div class="field" {
                        label for="date" { "Date" }
                        input id="date" type="date" name="date" value=(f.date) required;
                    }
                    div class="field" {
                        label for="time" { "Time" }
                        input id="time" type="time" name="time" value=(f.time) required;
                    }
                    div class="field" {
                        label for="servings" { "Servings" }
                        input id="servings" type="text" inputmode="decimal" name="servings" value=(f.servings) required;
                    }
                }
                @if f.recurring { p class="hint" { "Changing the date only applies to this occurrence." } }
            }
            fieldset class="stack" {
                legend { "What you're making" }
                div class="field" {
                    label for="food" { "Main recipe" }
                    input id="food" type="text" name="food" list="food-names" value=(f.food) autocomplete="off" required;
                }
                div class="stack" {
                    span class="label" { "Other recipes" }
                    span class="hint" { "Sides and extras. They use the meal's servings unless you set their own." }
                    div class="editor-rows" {
                        @for (i, (name, servings)) in f.extras.iter().enumerate() {
                            div class="editor-row plan-extra" {
                                input type="text" name="extra_food" list="food-names" value=(name) autocomplete="off" aria-label=(format!("Other recipe {}", i + 1));
                                input type="text" inputmode="decimal" name="extra_servings" value=(servings) placeholder="Servings" aria-label=(format!("Servings for other recipe {}", i + 1));
                            }
                        }
                    }
                    div { button class="btn btn-sm" type="submit" name="op" value="more" formnovalidate { (icons::plus()) "More rows" } }
                }
                datalist id="food-names" {
                    @for food in cat.active() { option value=(food.name) {} }
                }
            }
            fieldset class="stack" {
                legend { "Details" }
                div class="field" {
                    label for="title" { "Title" }
                    input id="title" type="text" name="title" value=(f.title) placeholder="Optional, like Sunday roast";
                }
                div class="field" {
                    label for="notes" { "Notes" }
                    textarea id="notes" name="notes" { (f.notes) }
                }
                div class="field" {
                    label for="link" { "Link" }
                    input id="link" type="url" name="link" value=(f.link) placeholder="https://";
                    span class="hint" { "Shown as a plain link. Nothing is fetched from it." }
                }
            }
            @if f.id.is_none() {
                fieldset class="stack" {
                    legend { "Repeat" }
                    div class="seg" role="radiogroup" aria-label="Repeat" {
                        @for (v, label) in [("", "Once"), ("daily", "Every day"), ("weekly", "Every week")] {
                            label { input type="radio" name="repeat" value=(v) checked[f.repeat == v]; span { (label) } }
                        }
                    }
                    div class="cluster" role="group" aria-label="Weekly on" {
                        @for d in WEEKDAYS {
                            @let n = d.num_days_from_monday();
                            label class="check" { input type="checkbox" name="weekday" value=(n) checked[f.weekdays.contains(&n)]; span { (format!("{d}")) } }
                        }
                    }
                    span class="hint" { "For weekly repeats. With none ticked it repeats on the first meal's day." }
                    div class="field plan-narrow" {
                        label for="until" { "Until" }
                        input id="until" type="date" name="until" value=(f.until);
                        span class="hint" { "Up to a year. Four weeks if left blank." }
                    }
                }
            }
            @if f.recurring { (scope_choice("Apply changes to", &f.scope)) }
            div class="form-actions" {
                button class="btn btn-primary" type="submit" { "Save meal" }
                a class="btn btn-ghost" href=(ctx.path(&back)) { "Cancel" }
            }
        }))
    }
}
