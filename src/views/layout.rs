//! The document shell: head, navigation (sidebar on desktop, tab bar on
//! phones), flash messages and error pages.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use maud::{DOCTYPE, Markup, html};

use super::{csrf, icons};
use crate::web::Ctx;

struct Nav {
    href: &'static str,
    label: &'static str,
    icon: fn() -> Markup,
    /// Shown in the phone tab bar (PRD 8.1: exactly five).
    tab: bool,
}

const NAV: &[Nav] = &[
    Nav { href: "/today", label: "Today", icon: icons::today, tab: true },
    Nav { href: "/plan", label: "Plan", icon: icons::plan, tab: true },
    Nav { href: "/foods", label: "Foods", icon: icons::foods, tab: true },
    Nav { href: "/grocery", label: "Grocery", icon: icons::grocery, tab: true },
    Nav { href: "/prep", label: "Prep", icon: icons::prep, tab: true },
    Nav { href: "/data", label: "Data", icon: icons::data, tab: false },
    Nav { href: "/household", label: "Household", icon: icons::household, tab: false },
    Nav { href: "/settings", label: "Settings", icon: icons::settings, tab: false },
];

fn active(route: &str, href: &str) -> bool {
    route == href || route.starts_with(&format!("{href}/")) || (href == "/plan" && route.starts_with("/meals"))
}

fn head(base: &str, title: &str) -> Markup {
    html! {
        head {
            meta charset="utf-8";
            meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover";
            meta name="theme-color" content="#1b3fd1" media="(prefers-color-scheme: light)";
            meta name="theme-color" content="#1c36a8" media="(prefers-color-scheme: dark)";
            meta name="htmx-config" content=r#"{"responseHandling":[{"code":"204","swap":false},{"code":"[23]..","swap":true},{"code":"[45]..","swap":true,"error":true}]}"#;
            title { (title) " · Meals" }
            link rel="preload" href=(format!("{base}/static/fonts/archivo-latin.woff2")) as="font" type="font/woff2" crossorigin;
            link rel="stylesheet" href=(format!("{base}/static/app.css?v={}", *crate::assets::VERSION));
            link rel="manifest" href=(format!("{base}/manifest.webmanifest"));
            link rel="icon" href=(format!("{base}/static/icon.svg")) type="image/svg+xml";
            link rel="apple-touch-icon" href=(format!("{base}/static/icon-192.png"));
            script src=(format!("{base}/static/htmx.min.js")) defer {}
            script src=(format!("{base}/static/app.js?v={}", *crate::assets::VERSION)) defer data-sw=(format!("{base}/sw.js")) {}
        }
    }
}

pub fn page(ctx: &Ctx, title: &str, body: Markup) -> Markup {
    let base = &ctx.app.cfg.base_path;
    let shell = ctx.identity.as_ref().and_then(|i| i.household.as_ref().map(|h| (i, h)));
    html! {
        (DOCTYPE)
        html lang="en" {
            (head(base, title))
            body hx-boost="true" class=(if shell.is_some() { "with-nav" } else { "bare" }) {
                a class="skip" href="#main" { "Skip to content" }
                @if let Some((id, hh)) = shell {
                    aside class="sidebar" aria-label="Household and navigation" {
                        a class="brand" href=(ctx.path("/today")) {
                            span class="brand-mark" { (icons::foods()) }
                            span { "Meals" }
                        }
                        p class="sidebar-hh" { (hh.name) }
                        nav aria-label="Main" {
                            ul {
                                @for n in NAV {
                                    li {
                                        a href=(ctx.path(n.href)) aria-current=[active(&ctx.route, n.href).then_some("page")] {
                                            ((n.icon)()) span { (n.label) }
                                        }
                                    }
                                }
                            }
                        }
                        div class="sidebar-foot" {
                            span { (id.account.name) }
                            form method="post" action=(ctx.path("/logout")) {
                                (csrf(ctx))
                                button class="link small" type="submit" { "Sign out" }
                            }
                        }
                    }
                    header class="topbar" {
                        a class="brand" href=(ctx.path("/today")) {
                            span class="brand-mark" { (icons::foods()) }
                            span { (hh.name) }
                        }
                        nav class="topbar-links" aria-label="More" {
                            a href=(ctx.path("/household")) aria-label="Household" aria-current=[active(&ctx.route, "/household").then_some("page")] { (icons::household()) }
                            a href=(ctx.path("/data")) aria-label="Data" aria-current=[active(&ctx.route, "/data").then_some("page")] { (icons::data()) }
                            a href=(ctx.path("/settings")) aria-label="Settings" aria-current=[active(&ctx.route, "/settings").then_some("page")] { (icons::settings()) }
                        }
                    }
                }
                main id="main" class="main" {
                    @if let Some(f) = &ctx.flash {
                        div class=(format!("banner banner-{}", match f.tone.as_str() { "error" => "error", "warn" => "warn", _ => "ok" })) role="status" { (f.text) }
                    }
                    (body)
                }
                @if shell.is_some() {
                    nav class="tabbar" aria-label="Main" {
                        @for n in NAV.iter().filter(|n| n.tab) {
                            a href=(ctx.path(n.href)) aria-current=[active(&ctx.route, n.href).then_some("page")] {
                                ((n.icon)()) span { (n.label) }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn error(ctx: &Ctx, status: StatusCode, msg: &str) -> Markup {
    html! {
        div class="empty error-page" {
            p class="code" { (status.as_u16()) }
            h1 { (msg) }
            p { a class="btn" href=(ctx.path("/")) { "Back to Meals" } }
        }
    }
}

/// An error page for requests that never reached the session layer.
pub fn standalone_error(base: &str, status: StatusCode, msg: &str) -> Response {
    let body = html! {
        (DOCTYPE)
        html lang="en" {
            (head(base, "Something's not right"))
            body class="bare" {
                main class="main" {
                    div class="empty error-page" {
                        p class="code" { (status.as_u16()) }
                        h1 { (msg) }
                        p { a class="btn" href=(format!("{base}/")) { "Back to Meals" } }
                    }
                }
            }
        }
    };
    (status, body).into_response()
}
