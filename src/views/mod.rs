//! Server-rendered HTML (maud). Pages are plain functions returning `Markup`;
//! handlers wrap them with `Ctx::render`, which adds the layout.

pub mod account;
pub mod data;
pub mod foods;
pub mod grocery;
pub mod icons;
pub mod layout;
pub mod plan;
pub mod prep;
pub mod styleguide;

use chrono::{Datelike, NaiveDate};
use maud::{Markup, html};

use crate::web::Ctx;

/// The hidden CSRF field every POST form carries.
pub fn csrf(ctx: &Ctx) -> Markup {
    html! { input type="hidden" name="_csrf" value=(ctx.csrf); }
}

/// A POST form with CSRF. `class` may be empty.
pub fn post_form(ctx: &Ctx, action: &str, class: &str, body: Markup) -> Markup {
    html! {
        form method="post" action=(ctx.path(action)) class=[(!class.is_empty()).then_some(class)] {
            (csrf(ctx))
            (body)
        }
    }
}

/// A one-button POST form, e.g. delete. `confirm` adds a no-JS-safe
/// `hx-confirm` prompt when HTMX is present.
pub fn button_form(ctx: &Ctx, action: &str, label: &str, class: &str, confirm: Option<&str>) -> Markup {
    html! {
        form method="post" action=(ctx.path(action)) class="inline" hx-confirm=[confirm] {
            (csrf(ctx))
            button type="submit" class=(class) { (label) }
        }
    }
}

/// Page title row with optional actions on the right.
pub fn page_header(title: &str, subtitle: Option<&str>, actions: Markup) -> Markup {
    page_header_with(title, subtitle, html! {}, actions)
}

/// A page title row with extra content (like a progress bar) under the subtitle.
pub fn page_header_with(title: &str, subtitle: Option<&str>, below: Markup, actions: Markup) -> Markup {
    html! {
        header class="page-head" {
            div class="page-title" {
                h1 { (title) }
                @if let Some(s) = subtitle { p class="muted" { (s) } }
                (below)
            }
            div class="page-actions" { (actions) }
        }
    }
}

/// A small "‹ Label" link back to the parent page.
pub fn back(ctx: &Ctx, href: &str, label: &str) -> Markup {
    html! { p class="back" { a href=(ctx.path(href)) { (icons::chevron_left()) (label) } } }
}

/// The household's tag colours. Each tag gets one range colour ("r1".."r6")
/// that it keeps on every page: breakfast, lunch and dinner wear their meal
/// slot's colour, other tags take the free colours in name order, and tags
/// beyond the six colours stay neutral ("r0").
#[derive(Default)]
pub struct Palette(std::collections::HashMap<String, &'static str>);

impl Palette {
    pub fn new<S: AsRef<str>>(tags: impl IntoIterator<Item = S>) -> Self {
        let mut names: Vec<String> =
            tags.into_iter().map(|t| t.as_ref().trim().to_lowercase()).filter(|t| !t.is_empty()).collect();
        names.sort();
        names.dedup();
        let mut map = std::collections::HashMap::new();
        for (name, r) in [("breakfast", "r1"), ("lunch", "r2"), ("dinner", "r3")] {
            if names.iter().any(|n| n == name) {
                map.insert(name.to_string(), r);
            }
        }
        let taken: Vec<&str> = map.values().copied().collect();
        let mut free = ["r4", "r5", "r6", "r1", "r2", "r3"].into_iter().filter(|r| !taken.contains(r));
        for n in names {
            if !map.contains_key(&n) {
                map.insert(n, free.next().unwrap_or("r0"));
            }
        }
        Palette(map)
    }

    pub fn get(&self, tag: &str) -> &'static str {
        self.0.get(&tag.trim().to_lowercase()).copied().unwrap_or("r0")
    }
}

/// The range colour for a meal time: mornings yellow, middays green, evenings tomato.
pub fn slot(time: &str) -> &'static str {
    match time.get(..2).and_then(|h| h.parse::<u32>().ok()) {
        Some(h) if (4..11).contains(&h) => "r1",
        Some(h) if (11..16).contains(&h) => "r2",
        _ => "r3",
    }
}

/// An empty state always offers a next action (PRD 5.4).
pub fn empty(title: &str, text: &str, action: Markup) -> Markup {
    html! {
        div class="empty" {
            h2 { (title) }
            p class="muted" { (text) }
            (action)
        }
    }
}

/// A form error banner.
pub fn error_banner(msg: Option<&str>) -> Markup {
    html! {
        @if let Some(m) = msg {
            div class="banner banner-error" role="alert" { (m) }
        }
    }
}

pub fn amount(v: f64) -> String {
    crate::units::format(v)
}

/// "2 tbsp", "3", "250 g".
pub fn qty(v: f64, unit: &str) -> String {
    if unit.is_empty() { amount(v) } else { format!("{} {}", amount(v), unit) }
}

pub fn money(v: f64) -> String {
    format!("${v:.2}")
}

/// "Mon 3 Mar".
pub fn short_date(d: NaiveDate) -> String {
    d.format("%a %-d %b").to_string()
}

/// "Monday 3 March", with Today/Tomorrow/Yesterday when relative to `today`.
pub fn long_date(d: NaiveDate, today: NaiveDate) -> String {
    match (d - today).num_days() {
        0 => format!("Today, {}", d.format("%-d %B")),
        1 => format!("Tomorrow, {}", d.format("%-d %B")),
        -1 => format!("Yesterday, {}", d.format("%-d %B")),
        _ if d.year() == today.year() => d.format("%A %-d %B").to_string(),
        _ => d.format("%A %-d %B %Y").to_string(),
    }
}

/// "18:30" → "6:30 pm".
pub fn clock(t: &str) -> String {
    match chrono::NaiveTime::parse_from_str(t, "%H:%M") {
        Ok(t) => t.format("%-I:%M %P").to_string(),
        Err(_) => t.to_string(),
    }
}

/// A member avatar chip coloured by their member index ('1'..'8').
pub fn avatar(initials: &str, colour: &str) -> Markup {
    let c = colour.parse::<u8>().ok().filter(|c| (1..=8).contains(c)).unwrap_or(1);
    html! { span class=(format!("avatar m{c}")) aria-hidden="true" { (initials) } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_read_naturally() {
        let today = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap();
        assert_eq!(long_date(today, today), "Today, 2 March");
        assert_eq!(long_date(today.succ_opt().unwrap(), today), "Tomorrow, 3 March");
        assert_eq!(long_date(NaiveDate::from_ymd_opt(2026, 3, 9).unwrap(), today), "Monday 9 March");
        assert_eq!(clock("18:05"), "6:05 pm");
        assert_eq!(qty(1.5, "cup"), "1.5 cup");
    }

    #[test]
    fn colours_are_stable() {
        let p = Palette::new(["Dairy", "dinner", "produce", "Breakfast"]);
        assert_eq!(p.get(" dairy "), "r4");
        assert_eq!(p.get("Produce"), "r5");
        assert_eq!(p.get("breakfast"), slot("07:30"));
        assert_eq!(p.get("dinner"), slot("18:30"));
        assert_eq!(p.get(""), "r0");
        assert_eq!(p.get("unknown"), "r0");
        assert_eq!(slot("07:30"), "r1");
        assert_eq!(slot("12:30"), "r2");
        assert_eq!(slot("18:30"), "r3");
        assert_eq!(slot("01:00"), "r3");
        assert_eq!(Palette::new(["a", "b", "c", "d", "e", "f", "g"]).get("g"), "r0");
    }
}
