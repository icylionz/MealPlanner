//! Data page: export and import a household as JSON.

use maud::{Markup, html};

use super::page_header;
use crate::core::transfer::{Report, SECTIONS, section_name};
use crate::web::Ctx;

fn section_checks() -> Markup {
    html! {
        fieldset class="stack" {
            legend { "Sections" }
            @for s in SECTIONS {
                label class="check" { input type="checkbox" name="section" value=(s) checked; span { (section_name(s)) } }
            }
        }
    }
}

fn report(rep: &Report) -> Markup {
    html! {
        div class="banner banner-ok" role="status" { "Import finished." }
        section class="card stack data-report" {
            h2 { "What was imported" }
            ul class="list" {
                @for s in &rep.sections {
                    li class="list-item" {
                        span class="grow title" { (section_name(s.section)) }
                        span class="meta num" {
                            (s.added) " added · " (s.updated) " updated"
                            @if s.skipped > 0 { " · " (s.skipped) " skipped" }
                        }
                    }
                }
            }
            @if !rep.notes.is_empty() {
                div {
                    h3 { "Skipped or changed" }
                    ul class="data-notes muted small" {
                        @for n in &rep.notes { li { (n) } }
                        @if rep.more > 0 { li { "And " (rep.more) " more." } }
                    }
                }
            }
        }
    }
}

pub fn page(ctx: &Ctx, rep: Option<&Report>, error: Option<&str>) -> Markup {
    let import_action = format!("{}?_csrf={}", ctx.path("/data/import"), url::form_urlencoded::byte_serialize(ctx.csrf.as_bytes()).collect::<String>());
    html! {
        (page_header("Data", Some("Back up or bring back your household."), html! {}))
        @if let Some(m) = error {
            div class="banner banner-error" role="alert" { "Nothing was imported. " (m) }
        }
        @if let Some(r) = rep { (report(r)) }
        @if !ctx.owner() {
            section class="card stack" {
                h2 { "Export and import" }
                p class="muted" { "Only the household owner can export or import data. Ask them for a copy if you need one." }
            }
        } @else {
            div class="grid-2" {
                section class="card stack" {
                    h2 { "Export" }
                    p class="muted small" { "One JSON file with everything you choose, to keep as a backup or bring back later." }
                    form method="get" action=(ctx.path("/data/export")) class="stack" hx-boost="false" {
                        (section_checks())
                        div { button class="btn btn-primary" type="submit" { "Download export" } }
                    }
                }
                section class="card stack" {
                    h2 { "Import" }
                    p class="muted small" {
                        "Merges an export into this household. Anything with the same id is replaced by the file, anything new is added and nothing else is removed. "
                        "Items whose id belongs to another household are skipped."
                    }
                    form method="post" action=(import_action) enctype="multipart/form-data" class="stack" hx-boost="false" {
                        div class="field" {
                            label for="file" { "Export file" }
                            input id="file" type="file" name="file" accept="application/json,.json" required;
                            span class="hint" { "Up to 20 MB." }
                        }
                        (section_checks())
                        div { button class="btn" type="submit" { "Import file" } }
                    }
                }
            }
        }
    }
}
