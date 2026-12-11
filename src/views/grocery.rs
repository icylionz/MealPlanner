//! Grocery pages: list index, live list, item detail and generation.

use maud::{Markup, html};
use serde::Deserialize;

use super::{back, button_form, empty, error_banner, icons, money, page_header, page_header_with, post_form, qty, short_date, label, Palette};
use crate::core::grocery::{ItemView, ListView, needs_review};
use crate::store::grocery::{Item, ListSummary, Meal};
use crate::units;
use crate::web::Ctx;

/// The generation form's values, kept as typed so errors re-render them.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct GenerateForm {
    pub mode: String,
    pub from: String,
    pub to: String,
    pub meal: String,
    pub food: String,
    pub servings: String,
    pub list: String,
}

fn progress(done: usize, total: usize) -> Markup {
    let pct = (done * 100).checked_div(total).unwrap_or(0);
    html! {
        div class="progress" role="progressbar" aria-valuemin="0" aria-valuemax=(total) aria-valuenow=(done)
            aria-label="Items checked" {
            span style=(format!("width: {pct}%")) {}
        }
    }
}

fn checked_text(done: usize, total: usize) -> String {
    match total {
        0 => "No items yet".into(),
        1 => format!("{done} of 1 item checked"),
        _ => format!("{done} of {total} items checked"),
    }
}

/// "250 g, softened".
fn amount_text(i: &Item) -> String {
    let q = if i.amount > 0.0 { qty(i.amount, &i.unit) } else { String::new() };
    match (q.is_empty(), i.variant_text.is_empty()) {
        (_, true) => q,
        (true, false) => i.variant_text.clone(),
        (false, false) => format!("{q}, {}", i.variant_text),
    }
}

pub fn index(ctx: &Ctx, lists: &[ListSummary], error: Option<&str>) -> Markup {
    let owner = ctx.owner();
    html! {
        (page_header("Grocery", Some("Live lists everyone in the household can shop from."), html! {
            @if owner {
                a class="btn btn-primary" href=(ctx.path("/grocery/generate")) { (icons::plus()) "Add ingredients" }
            }
        }))
        (error_banner(error))
        div class="grid-aside" {
            div {
                @if lists.is_empty() {
                    @if owner {
                        (empty("No grocery lists yet", "Add ingredients from your plan or a recipe, or start a blank list.",
                            html! { a class="btn btn-primary" href=(ctx.path("/grocery/generate")) { "Add ingredients" } }))
                    } @else {
                        (empty("No grocery lists yet", "When the owner makes a list, it shows up here for you to shop from.",
                            html! { a class="btn" href=(ctx.path("/today")) { "Back to today" } }))
                    }
                } @else {
                    ul class="list" {
                        @for l in lists {
                            li {
                                a class="list-item" href=(ctx.path(&format!("/grocery/{}?group=tag", l.id))) {
                                    div class="grow" {
                                        span class="title" { (l.name) }
                                        span class="meta" { (checked_text(l.checked as usize, l.total as usize)) }
                                        (progress(l.checked as usize, l.total as usize))
                                    }
                                    span class="end" { (icons::chevron_right()) }
                                }
                            }
                        }
                    }
                }
            }
            @if owner {
                aside class="card stack" {
                    h2 { "New list" }
                    (post_form(ctx, "/grocery", "stack", html! {
                        div class="field" {
                            label for="list-name" { "Name" }
                            input id="list-name" type="text" name="name" placeholder="Weekly shop" required;
                        }
                        button class="btn" type="submit" { "Create list" }
                    }))
                }
            }
        }
    }
}

fn item_row(ctx: &Ctx, i: &Item, by_tag: bool) -> Markup {
    let label = if i.checked { format!("Uncheck {}", i.name) } else { format!("Check off {}", i.name) };
    let amount = if i.amount > 0.0 { qty(i.amount, &i.unit) } else { String::new() };
    let owner = ctx.owner();
    html! {
        li id=(format!("item-{}", i.id)) class=(if i.checked { "gi done" } else { "gi" }) {
            (post_form(ctx, &format!("/grocery/items/{}/toggle", i.id), "gi-toggle", html! {
                @if !i.checked { input type="hidden" name="checked" value="1"; }
                @if by_tag { input type="hidden" name="group" value="tag"; }
                button type="submit" aria-label=(label) title=(label) aria-pressed=(if i.checked { "true" } else { "false" }) { (icons::check()) }
            }))
            div class="gi-name" {
                span class="name" { (i.name) }
                @if needs_review(i) { " " span class="chip chip-warm" { "Check amount" } }
                @if !i.variant_text.is_empty() || (i.cost.is_some() && !owner) {
                    span class="meta" {
                        (i.variant_text)
                        @if !owner { @if let Some(c) = i.cost { @if !i.variant_text.is_empty() { " · " } span class="num" { (money(c)) } } }
                    }
                }
                @if !i.note.is_empty() && !needs_review(i) { span class="meta faint" { (i.note) } }
            }
            @if !amount.is_empty() { span class="gi-qty num" { (amount) } }
            @if owner {
                (post_form(ctx, &format!("/grocery/items/{}/cost", i.id), "gi-price", html! {
                    input type="hidden" name="list" value=(i.list_id);
                    @if by_tag { input type="hidden" name="group" value="tag"; }
                    input type="text" inputmode="decimal" name="cost" placeholder="Price"
                        value=[i.cost.map(|c| format!("{c:.2}"))] aria-label=(format!("Price paid for {}", i.name));
                    button class="sr-only" type="submit" { "Save price" }
                }))
            }
            a class="gi-more" href=(ctx.path(&format!("/grocery/items/{}", i.id))) aria-label=(format!("Details for {}", i.name)) title="Details" {
                (icons::chevron_right()) span class="sr-only" { "Details" }
            }
        }
    }
}

/// The in-page anchor for an aisle, like "aisle-tins-and-dry".
fn aisle_id(tag: &str) -> String {
    let slug: String = tag.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    if slug.is_empty() { "aisle-no-tag".into() } else { format!("aisle-{slug}") }
}

/// Open items under their ingredient's tag, tags A to Z, untagged last.
fn by_tag(v: &ListView) -> Vec<(&str, Vec<&Item>)> {
    let mut groups: Vec<(&str, Vec<&Item>)> = Vec::new();
    for i in &v.open {
        let tag = i.ingredient_id.and_then(|f| v.tags.get(&f)).map_or("", String::as_str);
        match groups.iter_mut().find(|(t, _)| *t == tag) {
            Some((_, items)) => items.push(i),
            None => groups.push((tag, vec![i])),
        }
    }
    groups.sort_by_key(|(t, _)| (t.is_empty(), t.to_lowercase()));
    groups
}

pub fn list(ctx: &Ctx, v: &ListView, grouped: bool, palette: &Palette, error: Option<&str>) -> Markup {
    let owner = ctx.owner();
    let (done, total) = (v.done.len(), v.open.len() + v.done.len());
    let cost: f64 = v.open.iter().chain(&v.done).filter_map(|i| i.cost).sum();
    let id = v.list.id;
    html! {
        (back(ctx, "/grocery", "Grocery"))
        (page_header_with(&v.list.name, Some(&checked_text(done, total)), progress(done, total), html! {
            @if owner {
                a class="btn btn-flash" href=(ctx.path(&format!("/grocery/generate?list={id}"))) { (icons::plus()) "Add ingredients" }
            }
        }))
        (error_banner(error))
        @let groups = if grouped { by_tag(v) } else { vec![] };
        div class=(if grouped && total > 0 { "walk" } else { "grid-aside" }) {
            @if grouped && total > 0 {
                nav class="aisle-tabs" aria-label="Aisles" {
                    @for (tag, items) in &groups {
                        a class=(format!("aisle-tab {}", palette.get(tag))) href=(format!("#{}", aisle_id(tag))) {
                            span { @if tag.is_empty() { "No tag" } @else { (label(tag)) } } span class="num" { (items.len()) }
                        }
                    }
                    @if !v.done.is_empty() {
                        a class="aisle-tab r0" href="#basket" { span { "In the basket" } span class="num" { (done) } }
                    }
                }
            }
            div class="stack-lg walk-main" {
                @if owner {
                    (post_form(ctx, &format!("/grocery/{id}/items"), "gi-add", html! {
                        input type="text" name="name" placeholder="Add an item" aria-label="Item name" required;
                        input type="text" name="amount" inputmode="decimal" placeholder="Amount" aria-label="Amount";
                        input type="text" name="unit" placeholder="Unit" aria-label="Unit";
                        button class="btn btn-primary" type="submit" { "Add" }
                    }))
                }
                @if total == 0 {
                    @if owner {
                        (empty("This list is empty", "Add ingredients from your plan or type an item above.",
                            html! { a class="btn" href=(ctx.path(&format!("/grocery/generate?list={id}"))) { "Add ingredients" } }))
                    } @else {
                        (empty("This list is empty", "Items the owner adds show up here.",
                            html! { a class="btn" href=(ctx.path("/grocery")) { "All lists" } }))
                    }
                }
                @if total > 0 {
                    nav class="seg" aria-label="Arrange items" {
                        a href=(ctx.path(&format!("/grocery/{id}"))) aria-current=[(!grouped).then_some("page")] { "List order" }
                        a href=(ctx.path(&format!("/grocery/{id}?group=tag"))) aria-current=[grouped.then_some("page")] { "Group by tag" }
                    }
                }
                @if !v.open.is_empty() {
                    @if grouped {
                        @for (n, (tag, items)) in groups.iter().enumerate() {
                            section class="aisle" id=(aisle_id(tag)) {
                                div class=(format!("aisle-head {}", palette.get(tag))) {
                                    h2 { @if tag.is_empty() { "No tag" } @else { (label(tag)) } }
                                    span class="count num" { (items.len()) " left" }
                                }
                                ul class="list walk-list" { @for i in items { (item_row(ctx, i, true)) } }
                                @match groups.get(n + 1) {
                                    Some((next, _)) => {
                                        a class="aisle-next" href=(format!("#{}", aisle_id(next))) {
                                            "Next: " @if next.is_empty() { "No tag" } @else { (label(next)) } (icons::chevron_right())
                                        }
                                    }
                                    None => {
                                        @if !v.done.is_empty() {
                                            a class="aisle-next" href="#basket" { "Next: In the basket" (icons::chevron_right()) }
                                        }
                                    }
                                }
                            }
                        }
                    } @else {
                        section {
                            h2 class="sr-only" { "To buy" }
                            ul class="list" { @for i in &v.open { (item_row(ctx, i, false)) } }
                        }
                    }
                }
                @if !v.done.is_empty() {
                    section class="aisle" id="basket" {
                        div class="aisle-head r0" {
                            h2 { "In the basket" }
                            span class="count num" { (done) }
                        }
                        ul class=(if grouped { "list walk-list" } else { "list" }) { @for i in &v.done { (item_row(ctx, i, grouped)) } }
                    }
                }
            }
            aside class="stack-lg grocery-aside" {
                @if total > 0 {
                    section class="card basket-card" {
                        h2 { "In the basket" }
                        p class="grocery-total num" { (done) span class="of" { " of " (total) } }
                        (progress(done, total))
                    }
                }
                @if cost > 0.0 {
                    section class="card" {
                        h2 { "Spent so far" }
                        p class="grocery-total num" { (money(cost)) }
                    }
                }
                @if owner {
                    section class="card stack" {
                        h2 { "Rename" }
                        (post_form(ctx, &format!("/grocery/{id}"), "search-row", html! {
                            input type="text" name="name" value=(v.list.name) aria-label="List name" required;
                            button class="btn" type="submit" { "Save" }
                        }))
                        div { (button_form(ctx, &format!("/grocery/{id}/delete"), "Delete list", "btn btn-danger btn-sm",
                            Some("Delete this list? Everyone in the household loses it."))) }
                    }
                }
            }
        }
    }
}

/// A unit price without float noise, e.g. "$0.0042 per g".
fn unit_price(cost: f64, amount: f64, unit: &str) -> Option<String> {
    if amount <= 0.0 {
        return None;
    }
    let per = cost / amount;
    let s = if per >= 1.0 { format!("{per:.2}") } else { format!("{per:.4}").trim_end_matches('0').to_string() };
    let unit = if unit.is_empty() { "each" } else { unit };
    Some(format!("${s} per {unit}"))
}

pub fn item(ctx: &Ctx, v: &ItemView, error: Option<&str>) -> Markup {
    let i = &v.item;
    let owner = ctx.owner();
    let amount = amount_text(i);
    html! {
        (back(ctx, &format!("/grocery/{}", i.list_id), &i.list_name))
        (page_header(&i.name, (!amount.is_empty()).then_some(amount.as_str()), html! {
            (post_form(ctx, &format!("/grocery/items/{}/toggle", i.id), "inline", html! {
                @if !i.checked { input type="hidden" name="checked" value="1"; }
                button class="btn" type="submit" { (icons::check()) (if i.checked { "Uncheck" } else { "Check off" }) }
            }))
        }))
        (error_banner(error))
        @if needs_review(i) { div class="banner banner-warn" role="note" { (i.note) } }
        div class="grid-aside" {
            div class="stack-lg" {
                section {
                    h2 { "Why this is here" }
                    @if v.sources.is_empty() {
                        p class="muted" { "Added by hand." }
                    } @else {
                        ul class="list" {
                            @for s in &v.sources {
                                li class="list-item" {
                                    div class="grow" {
                                        span class="title" {
                                            @if s.meal.is_empty() { (s.recipe) } @else { (s.meal) }
                                        }
                                        span class="meta" {
                                            @if let Some(d) = s.meal_date { (short_date(d)) " · " }
                                            @if !s.meal.is_empty() && !s.recipe.is_empty() { "from " (s.recipe) }
                                            @else if s.meal.is_empty() { "Recipe or food" }
                                        }
                                    }
                                    span class="end num" {
                                        (qty(s.amount, &s.unit))
                                        @if !s.variant.is_empty() { span class="faint" { ", " (s.variant) } }
                                    }
                                }
                            }
                        }
                    }
                }
                section class="card" {
                    dl class="facts" {
                        dt { "Status" } dd { (if i.checked { "In the basket" } else { "To buy" }) }
                        @if !i.note.is_empty() && !needs_review(i) { dt { "Note" } dd { (i.note) } }
                        dt { "Cost" }
                        dd class="num" {
                            @match i.cost {
                                Some(c) => {
                                    (money(c))
                                    @if let Some(p) = unit_price(c, i.amount, &i.unit) { span class="faint" { " · " (p) } }
                                    @if let Some(at) = i.cost_recorded_at { span class="faint" { " · recorded " (at.format("%-d %b %Y")) } }
                                }
                                None => span class="faint" { "Not recorded" },
                            }
                        }
                    }
                }
            }
            @if owner {
                aside class="stack-lg" {
                    section class="card stack" {
                        h2 { "Edit item" }
                        p class="muted small" { "Changes apply to this list only. Recipes and meals stay as they are." }
                        (post_form(ctx, &format!("/grocery/items/{}", i.id), "stack", html! {
                            div class="field" {
                                label for="name" { "Name" }
                                input id="name" type="text" name="name" value=(i.name) required;
                            }
                            div class="form-row" {
                                div class="field" {
                                    label for="amount" { "Amount" }
                                    input id="amount" type="text" inputmode="decimal" name="amount" value=(units::format(i.amount));
                                }
                                div class="field" {
                                    label for="unit" { "Unit" }
                                    input id="unit" type="text" name="unit" value=(i.unit);
                                }
                            }
                            div class="field" {
                                label for="variant" { "Variant" }
                                input id="variant" type="text" name="variant" value=(i.variant_text) placeholder="e.g. finely chopped";
                            }
                            div class="field" {
                                label for="note" { "Note" }
                                input id="note" type="text" name="note" value=(i.note);
                            }
                            div class="field" {
                                label for="cost" { "Cost paid" }
                                input id="cost" type="text" inputmode="decimal" name="cost"
                                    value=[i.cost.map(|c| format!("{c:.2}"))] placeholder="0.00";
                                span class="hint" { "The total you paid for this amount. It sets the food's cost estimate." }
                            }
                            button class="btn btn-primary" type="submit" { "Save item" }
                        }))
                    }
                    @if !v.targets.is_empty() {
                        section class="card stack" {
                            h2 { "Convert" }
                            (post_form(ctx, &format!("/grocery/items/{}/convert", i.id), "search-row", html! {
                                select name="unit" aria-label="Convert to unit" {
                                    @for t in &v.targets { option value=(t) { (t) } }
                                }
                                button class="btn" type="submit" { "Convert" }
                            }))
                        }
                    }
                    (button_form(ctx, &format!("/grocery/items/{}/delete", i.id), "Remove from list", "btn btn-danger btn-sm",
                        Some("Remove this item from the list?")))
                }
            }
        }
    }
}

fn meal_label(m: &Meal) -> String {
    let name = if m.title.is_empty() { &m.food_name } else { &m.title };
    format!("{} {} · {} ({} servings)", short_date(m.plan_date), super::clock(&m.plan_time), name, units::format(m.servings))
}

pub fn generate(
    ctx: &Ctx,
    f: &GenerateForm,
    meals: &[Meal],
    foods: &[&str],
    lists: &[ListSummary],
    error: Option<&str>,
) -> Markup {
    let mode = |m: &str| f.mode == m;
    html! {
        (back(ctx, "/grocery", "Grocery"))
        (page_header("Add ingredients", Some("Turn meals or a recipe into a shopping list."), html! {}))
        (error_banner(error))
        (post_form(ctx, "/grocery/generate", "stack-lg grocery-generate", html! {
            fieldset class="stack" {
                legend { "From" }
                label class="check" {
                    input type="radio" name="mode" value="range" checked[mode("range")];
                    span { "Every meal in a date range" }
                }
                div class="form-row grocery-mode" {
                    div class="field" {
                        label for="from" { "Start" }
                        input id="from" type="date" name="from" value=(f.from);
                    }
                    div class="field" {
                        label for="to" { "End" }
                        input id="to" type="date" name="to" value=(f.to);
                    }
                }
                label class="check" {
                    input type="radio" name="mode" value="meal" checked[mode("meal")];
                    span { "One planned meal" }
                }
                div class="field grocery-mode" {
                    @if meals.is_empty() {
                        p class="hint" { "No upcoming meals are planned." }
                    } @else {
                        select name="meal" aria-label="Planned meal" {
                            @for m in meals {
                                option value=(m.id) selected[f.meal == m.id.to_string()] { (meal_label(m)) }
                            }
                        }
                    }
                }
                label class="check" {
                    input type="radio" name="mode" value="food" checked[mode("food")];
                    span { "A food or recipe" }
                }
                div class="form-row grocery-mode" {
                    div class="field" {
                        label for="food" { "Food" }
                        input id="food" type="text" name="food" value=(f.food) list="food-names" autocomplete="off";
                        datalist id="food-names" { @for n in foods { option value=(n) {} } }
                    }
                    div class="field" {
                        label for="servings" { "Servings" }
                        input id="servings" type="text" inputmode="decimal" name="servings" value=(f.servings);
                    }
                }
            }
            div class="field" {
                label for="list" { "Add to" }
                select id="list" name="list" {
                    option value="" { "A new list" }
                    @for l in lists {
                        option value=(l.id) selected[f.list == l.id.to_string()] { (l.name) }
                    }
                }
                span class="hint" { "Matching items already on the list are topped up instead of repeated." }
            }
            div class="form-actions" {
                button class="btn btn-primary" type="submit" { "Add ingredients" }
                a class="btn btn-ghost" href=(ctx.path("/grocery")) { "Cancel" }
            }
        }))
    }
}
