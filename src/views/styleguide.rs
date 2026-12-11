//! The style guide: every shared component in each of its states, rendered
//! with the real stylesheet. Not linked from the navigation.

use maud::{Markup, html};

use super::{empty, icons, page_header, slot, Palette};
use crate::web::Ctx;

fn swatch(name: &str, var: &str, ink: &str) -> Markup {
    html! {
        div class="sg-swatch" style=(format!("background: var({var}); color: var({ink})")) {
            b { (name) } span class="small" { (var) }
        }
    }
}

fn block(title: &str, body: Markup) -> Markup {
    html! {
        section class="sg-block" id=(title.to_lowercase().replace(' ', "-")) {
            h2 { (title) }
            (body)
        }
    }
}

pub fn page(ctx: &Ctx) -> Markup {
    let palette = Palette::new(["Produce", "Dairy"], ["Breakfast", "Lunch", "Dinner"]);
    html! {
        (page_header("Style guide", Some("Every shared component, in each state."), html! {
            a class="btn btn-primary" href="#buttons" { (icons::plus()) "Primary action" }
        }))
        div class="sg" {
            (block("Colour", html! {
                div class="sg-swatches" {
                    (swatch("Shell", "--shell", "--shell-ink"))
                    (swatch("Brand", "--brand", "--brand-ink"))
                    (swatch("Flash", "--flash", "--flash-ink"))
                    (swatch("Shelf", "--shelf", "--ink"))
                    (swatch("Carton", "--carton", "--ink"))
                    (swatch("Carton 2", "--carton-2", "--ink"))
                    (swatch("Ink", "--ink", "--carton"))
                    (swatch("Ink 2", "--ink-2", "--carton"))
                    (swatch("Ok", "--ok-wash", "--ok"))
                    (swatch("Danger", "--danger-wash", "--danger"))
                    (swatch("Warn", "--warn-wash", "--warn"))
                }
                h3 { "Ranges" }
                div class="cluster" {
                    @for (r, name) in [("r1", "Yellow"), ("r2", "Green"), ("r3", "Tomato"), ("r4", "Sky"), ("r5", "Plum"), ("r6", "Orange"), ("r0", "No tag")] {
                        span class=(format!("tag {r}")) { (name) }
                    }
                }
                p class="hint" { "Each household tag keeps one colour on every page, like " span class=(format!("tag {}", palette.get("Dairy"))) { "Dairy" } ". Meal-time tags match their times: "
                    span class=(format!("tag {}", slot("07:30"))) { "7:30 am" } " "
                    span class=(format!("tag {}", slot("12:30"))) { "12:30 pm" } " "
                    span class=(format!("tag {}", slot("18:30"))) { "6:30 pm" } }
            }))
            (block("Type", html! {
                div class="stack" {
                    h1 { "Display, the page title" }
                    h2 { "Heading, a section" }
                    h3 { "Subheading, a card" }
                    p { "Body text sits at 16 pixels with a line height of one and a half, wide enough to read in a shop aisle." }
                    p class="small muted" { "Small, secondary text for meta lines." }
                    p class="hint" { "Hint text under a field." }
                    p { span class="sg-qty num" { "400 g" } " quantities read like pack weights." }
                    p { a href="#type" { "A text link" } " and " button class="link" type="button" { "a link button" } "." }
                }
            }))
            (block("Buttons", html! {
                div class="stack" {
                    div class="cluster" {
                        button class="btn btn-primary" type="button" { "Save meal" }
                        button class="btn btn-flash" type="button" { (icons::plus()) "Add ingredients" }
                        button class="btn" type="button" { "Cancel" }
                        button class="btn btn-ghost" type="button" { "Today" }
                        button class="btn btn-danger" type="button" { "Delete list" }
                    }
                    div class="cluster" {
                        button class="btn btn-primary btn-sm" type="button" { "Small" }
                        button class="btn btn-sm" type="button" aria-label="Previous week" { (icons::chevron_left()) }
                        button class="btn btn-sm btn-danger" type="button" { "Remove" }
                        button class="btn btn-primary" type="button" disabled { "Disabled" }
                        button class="btn" type="button" disabled { "Disabled" }
                    }
                    button class="btn btn-primary btn-block" type="button" { "Block button" }
                }
            }))
            (block("Fields", html! {
                div class="grid-2" {
                    div class="field" { label for="sg-a" { "Empty" } input id="sg-a" type="text" placeholder="Weekly shop"; }
                    div class="field" { label for="sg-b" { "Filled" } input id="sg-b" type="text" value="Chicken curry"; }
                    div class="field" {
                        label for="sg-c" { "Invalid" }
                        input id="sg-c" type="text" value="abc" aria-invalid="true" aria-describedby="sg-c-h";
                        span class="hint" id="sg-c-h" { "Servings must be a number." }
                    }
                    div class="field" { label for="sg-d" { "Disabled" } input id="sg-d" type="text" value="Locked" disabled; }
                    div class="field" { label for="sg-e" { "Select" } select id="sg-e" { option { "A new list" } option { "Generated list" } } }
                    div class="field" { label for="sg-f" { "Date" } input id="sg-f" type="date" value="2026-12-11"; }
                    div class="field" { label for="sg-g" { "Time" } input id="sg-g" type="time" value="18:30"; }
                    div class="field" { label for="sg-h" { "Read only" } input id="sg-h" type="text" readonly value="mp_live_token"; }
                    div class="field" { label for="sg-i" { "Notes" } textarea id="sg-i" { "Make extra for lunches." } }
                    div class="field" { label for="sg-j" { "File" } input id="sg-j" type="file"; }
                }
                div class="form-row" style="margin-top: 16px" {
                    label class="check" { input type="checkbox"; span { "Unchecked" } }
                    label class="check" { input type="checkbox" checked; span { "Checked" } }
                    label class="check" { input type="checkbox" disabled; span { "Disabled" } }
                    label class="check" { input type="radio" name="sg-r" checked; span { "Radio on" } }
                    label class="check" { input type="radio" name="sg-r"; span { "Radio off" } }
                }
                div class="search-row" style="margin-top: 16px" {
                    input type="search" placeholder="Search foods" aria-label="Search foods";
                    button class="btn" type="button" { "Search" }
                }
            }))
            (block("Segmented", html! {
                div class="stack" {
                    nav class="seg" aria-label="Layout example" {
                        a href="#segmented" aria-current="page" { "Day list" }
                        a href="#segmented" { "Week grid" }
                    }
                    div class="seg" role="radiogroup" aria-label="Repeat example" {
                        label { input type="radio" name="sg-rep" checked; span { "Once" } }
                        label { input type="radio" name="sg-rep"; span { "Every day" } }
                        label { input type="radio" name="sg-rep"; span { "Every week" } }
                    }
                }
            }))
            (block("Lists and cards", html! {
                div class="grid-2" {
                    ul class="list" {
                        li { a class="list-item" href="#lists" { span class="grow" { span class="title" { "Generated list" } span class="meta" { "2 of 16 items checked" } } (icons::chevron_right()) } }
                        li { a class="list-item" href="#lists" { span class="grow title" { "Tomorrow, 12 December" } span class="end" { "1 meal" } } }
                        li { div class="list-item" { span class="grow" { span class="title" { "A very long food name that has to wrap onto a second line without breaking the row" } span class="meta" { "Serves 4 · no longer in Foods" } } } }
                    }
                    section class="card stack" {
                        h2 { "Card" }
                        dl class="facts" {
                            dt { "When" } dd { "Today, 6:30 pm" }
                            dt { "Servings" } dd class="num" { "4" }
                            dt { "Cost" } dd class="num" { "About $12.40" }
                        }
                    }
                }
                div class="stack" style="margin-top: 16px" {
                    div class="progress" role="progressbar" aria-label="None" aria-valuemin="0" aria-valuemax="10" aria-valuenow="0" { span style="width: 0%" {} }
                    div class="progress" role="progressbar" aria-label="Some" aria-valuemin="0" aria-valuemax="10" aria-valuenow="4" { span style="width: 40%" {} }
                    div class="progress" role="progressbar" aria-label="All" aria-valuemin="0" aria-valuemax="10" aria-valuenow="10" { span style="width: 100%" {} }
                }
            }))
            (block("Aisle bands", html! {
                div class="stack" {
                    @for (tag, items) in [("Produce", ["Onion", "Garlic cloves"]), ("Dairy", ["Milk", "Feta"]), ("", ["Dish soap", "Foil"])] {
                        section {
                            div class=(format!("band {}", palette.get(tag))) {
                                h3 { @if tag.is_empty() { "No tag" } @else { (tag) } }
                                span class="count" { (items.len()) " left" }
                            }
                            ul class="list" { @for i in items { li class="list-item" { span class="grow title" { (i) } } } }
                        }
                    }
                }
            }))
            (block("App pieces", html! {
                div class="grid-2" {
                    div class="stack" {
                        h3 { "Grocery rows" }
                        ul class="list" {
                            @for (name, meta, q, done) in [("Onion", "diced", "4", false), ("Coconut milk", "", "800 ml", false), ("Basmati rice", "", "300 g", true)] {
                                li class=(if done { "gi done" } else { "gi" }) {
                                    div class="gi-toggle" { button type="button" aria-label=(format!("Check off {name}")) aria-pressed=(if done { "true" } else { "false" }) { (icons::check()) } }
                                    div class="gi-name" { span class="name" { (name) } @if !meta.is_empty() { span class="meta" { (meta) } } }
                                    span class="gi-qty num" { (q) }
                                    div class="gi-price" { input type="text" placeholder="Price" aria-label=(format!("Price paid for {name}")) value=[done.then_some("2.10")]; }
                                    a class="gi-more" href="#app-pieces" aria-label=(format!("Details for {name}")) { (icons::chevron_right()) }
                                }
                            }
                        }
                        h3 { "Meal rows" }
                        ul class="list" {
                            @for (t, name, sub, past) in [("07:30", "Overnight oats", "Serves 2", true), ("12:30", "Greek salad", "Serves 2", false), ("18:30", "Chicken curry, Rice", "Serves 4 · Repeats", false)] {
                                li { a class=(if past { "meal past" } else { "meal" }) href="#app-pieces" {
                                    span class=(format!("tag meal-time {}", if past { "r0" } else { slot(t) })) { (super::clock(t)) }
                                    span { span class="meal-title" { (name) } span class="meal-sub" { (sub) } }
                                } }
                            }
                        }
                    }
                    div class="stack" {
                        h3 { "Next meal" }
                        a class="hero" href="#app-pieces" {
                            p class="hero-when" { "Up next " span class=(format!("tag {}", slot("12:30"))) { "12:30 pm" } }
                            h2 { "Greek salad" }
                            p { "Serves 2" }
                        }
                        h3 { "Week days" }
                        div class="grid-2" {
                            section class="week-day" { h3 { span { "Thu" } span class="num" { "10 Dec" } } a class="week-add" href="#app-pieces" { (icons::plus()) "Add" } }
                            section class="week-day is-today" {
                                h3 { span { "Fri" } span class="num" { "11 Dec" } }
                                a class="week-meal" href="#app-pieces" { span class=(format!("tag {}", slot("18:30"))) { "6:30 pm" } b { "Chicken curry" } }
                                a class="week-add" href="#app-pieces" { (icons::plus()) "Add" }
                            }
                        }
                    }
                }
            }))
            (block("Feedback", html! {
                div class="banner banner-ok" role="status" { "Meal saved." }
                div class="banner banner-error" role="alert" { "Servings must be more than zero." }
                div class="banner banner-warn" role="note" { "Someone saved this meal while you were editing." }
                div class="cluster" {
                    span class="chip" { "dinner" }
                    span class="chip on" { "Selected" }
                    span class="chip chip-warm" { "Check amount" }
                    span class="chip chip-ok" { "Imported" }
                    @for m in 1..=8 { span class=(format!("avatar m{m}")) aria-hidden="true" { "AR" } }
                }
                div style="margin-top: 16px" {
                    (empty("No grocery lists yet", "Add ingredients from your plan or a recipe, or start a blank list.",
                        html! { a class="btn btn-primary" href=(ctx.path("/styleguide")) { "Add ingredients" } }))
                }
            }))
            (block("Table", html! {
                div class="table-wrap" {
                    table {
                        thead { tr { th { "Ingredient" } th class="num" { "Amount" } th { "Unit" } } }
                        tbody {
                            tr { td { "Chicken thighs" } td class="num" { "1200" } td { "g" } }
                            tr { td { "Coconut milk" } td class="num" { "800" } td { "ml" } }
                            tr { td { "Curry powder" } td class="num" { "1" } td { "tbsp" } }
                        }
                    }
                }
            }))
        }
    }
}
