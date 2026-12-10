//! Inline stroke icons (24px grid, currentColor).

use maud::{Markup, PreEscaped, html};

fn svg(paths: &str) -> Markup {
    html! {
        svg class="icon" viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor"
            stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" {
            (PreEscaped(paths))
        }
    }
}

pub fn today() -> Markup {
    svg(r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>"#)
}

pub fn plan() -> Markup {
    svg(r#"<rect x="3" y="4.5" width="18" height="16" rx="2.5"/><path d="M3 9.5h18M8 2.5v4M16 2.5v4"/>"#)
}

pub fn foods() -> Markup {
    svg(r#"<path d="M3 11h18a9 9 0 0 1-18 0Z"/><path d="M8 7c0-1.5 1-2 1-3.5M12 7c0-1.5 1-2 1-3.5M16 7c0-1.5 1-2 1-3.5"/>"#)
}

pub fn grocery() -> Markup {
    svg(r#"<path d="M3 4h2.5l2.2 11h10.6L20.5 7H6.6"/><circle cx="9" cy="19.5" r="1.4"/><circle cx="17" cy="19.5" r="1.4"/>"#)
}

pub fn prep() -> Markup {
    svg(r#"<path d="M4 20 15.5 8.5a2.5 2.5 0 0 0 0-3.5L14 3.5 4 13.5Z"/><path d="M13 11l7 7-2 2-7-7"/>"#)
}

pub fn data() -> Markup {
    svg(r#"<ellipse cx="12" cy="5.5" rx="8" ry="3"/><path d="M4 5.5v13c0 1.7 3.6 3 8 3s8-1.3 8-3v-13M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3"/>"#)
}

pub fn household() -> Markup {
    svg(r#"<path d="M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1Z"/>"#)
}

pub fn settings() -> Markup {
    svg(r#"<circle cx="12" cy="12" r="3"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"/>"#)
}

pub fn plus() -> Markup {
    svg(r#"<path d="M12 5v14M5 12h14"/>"#)
}

pub fn check() -> Markup {
    svg(r#"<path d="m5 12.5 4.5 4.5L19 7.5"/>"#)
}

pub fn link() -> Markup {
    svg(r#"<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>"#)
}

pub fn repeat() -> Markup {
    svg(r#"<path d="M17 2.5 20.5 6 17 9.5"/><path d="M3.5 11V9a3 3 0 0 1 3-3h14M7 21.5 3.5 18 7 14.5"/><path d="M20.5 13v2a3 3 0 0 1-3 3h-14"/>"#)
}

pub fn chevron_left() -> Markup {
    svg(r#"<path d="m14.5 6-6 6 6 6"/>"#)
}

pub fn chevron_right() -> Markup {
    svg(r#"<path d="m9.5 6 6 6-6 6"/>"#)
}

pub fn print() -> Markup {
    svg(r#"<path d="M7 9V3h10v6M7 17H4.5a1.5 1.5 0 0 1-1.5-1.5v-5A1.5 1.5 0 0 1 4.5 9h15a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1-1.5 1.5H17"/><rect x="7" y="14" width="10" height="7"/>"#)
}
