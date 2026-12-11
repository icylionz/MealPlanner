//! Sign in/up, welcome, household and settings pages.

use maud::{Markup, html};

use super::{avatar, error_banner, page_header, post_form};
use crate::store::api_tokens::ApiToken;
use crate::store::households::{Invite, MemberRow};
use crate::web::Ctx;

fn auth_card(title: &str, lead: &str, body: Markup) -> Markup {
    html! {
        div class="auth" {
            div class="brand auth-brand" {
                span class="brand-mark" { (super::icons::foods()) }
                span { "Meals" }
            }
            div class="card stack" {
                div {
                    h1 { (title) }
                    p class="muted" { (lead) }
                }
                (body)
            }
        }
    }
}

pub fn login(ctx: &Ctx, email: &str, invite: &str, error: Option<&str>) -> Markup {
    let signup = if invite.is_empty() { ctx.path("/signup") } else { ctx.path(&format!("/signup?invite={invite}")) };
    auth_card(
        "Sign in",
        "Plan meals, share lists and cook together.",
        html! {
            (error_banner(error))
            (post_form(ctx, "/login", "stack", html! {
                input type="hidden" name="invite" value=(invite);
                div class="field" {
                    label for="email" { "Email" }
                    input id="email" type="email" name="email" value=(email) autocomplete="email" required autofocus;
                }
                div class="field" {
                    label for="password" { "Password" }
                    input id="password" type="password" name="password" autocomplete="current-password" required;
                }
                button class="btn btn-primary btn-block" type="submit" { "Sign in" }
            }))
            p class="muted small" { "New here? " a href=(signup) { "Create an account" } }
        },
    )
}

pub fn signup(ctx: &Ctx, name: &str, email: &str, invite: &str, error: Option<&str>) -> Markup {
    let login = if invite.is_empty() { ctx.path("/login") } else { ctx.path(&format!("/login?invite={invite}")) };
    auth_card(
        "Create your account",
        if invite.is_empty() { "Then start a household or join one." } else { "Then you'll join the household that invited you." },
        html! {
            (error_banner(error))
            (post_form(ctx, "/signup", "stack", html! {
                input type="hidden" name="invite" value=(invite);
                div class="field" {
                    label for="name" { "Your name" }
                    input id="name" type="text" name="name" value=(name) autocomplete="name" required autofocus;
                }
                div class="field" {
                    label for="email" { "Email" }
                    input id="email" type="email" name="email" value=(email) autocomplete="email" required;
                }
                div class="field" {
                    label for="password" { "Password" }
                    input id="password" type="password" name="password" autocomplete="new-password" minlength="8" required;
                    span class="hint" { "At least eight characters." }
                }
                button class="btn btn-primary btn-block" type="submit" { "Create account" }
            }))
            p class="muted small" { "Already have an account? " a href=(login) { "Sign in" } }
        },
    )
}

pub fn welcome(ctx: &Ctx, invite: &str, create_error: Option<&str>, join_error: Option<&str>) -> Markup {
    let name = &ctx.id().account.name;
    html! {
        div class="auth stack-lg" {
            div {
                h1 { "Welcome, " (name) }
                p class="muted" { "Meals keeps a household's plans, recipes and grocery lists in one place." }
            }
            @if !invite.is_empty() || join_error.is_some() {
                (join_card(ctx, invite, join_error, true))
                (create_card(ctx, create_error, false))
            } @else {
                (create_card(ctx, create_error, true))
                (join_card(ctx, invite, join_error, false))
            }
        }
    }
}

fn create_card(ctx: &Ctx, error: Option<&str>, primary: bool) -> Markup {
    html! {
        section class="card stack" {
            h2 { "Start a household" }
            p class="muted small" { "You'll be its owner. It comes with a starter set of common ingredients." }
            (error_banner(error))
            (post_form(ctx, "/welcome/create", "stack", html! {
                div class="field" {
                    label for="hh-name" { "Household name" }
                    input id="hh-name" type="text" name="name" placeholder="The Smiths" required;
                }
                button class=(if primary { "btn btn-primary" } else { "btn" }) type="submit" { "Create household" }
            }))
        }
    }
}

fn join_card(ctx: &Ctx, invite: &str, error: Option<&str>, primary: bool) -> Markup {
    html! {
        section class="card stack" {
            h2 { "Join with an invite" }
            p class="muted small" { "Paste the invite link or type the code someone shared with you." }
            (error_banner(error))
            (post_form(ctx, "/welcome/join", "stack", html! {
                div class="field" {
                    label for="code" { "Invite code" }
                    input id="code" type="text" name="code" value=(invite) autocomplete="off" autocapitalize="characters" required;
                }
                button class=(if primary { "btn btn-primary" } else { "btn" }) type="submit" { "Join household" }
            }))
        }
    }
}

pub fn household(ctx: &Ctx, members: &[MemberRow], invites: &[Invite], join_base: &str, error: Option<&str>) -> Markup {
    let id = ctx.id();
    let current = id.household.as_ref().expect("household");
    let owner = ctx.owner();
    html! {
        (page_header(&current.name, Some(if owner { "You own this household." } else { "You're a member of this household." }), html! {}))
        (error_banner(error))
        div class="grid-aside" {
            div class="stack-lg" {
                section {
                    h2 { "People" }
                    ul class="people" {
                        @for m in members {
                            li class="person" {
                                (avatar(&m.initials, &m.color))
                                div class="grow" {
                                    span class="title" { (m.name) @if m.account_id == id.account.id { span class="faint" { " (you)" } } }
                                    span class="meta" { (m.email) }
                                }
                                @if m.role == "owner" { span class="chip chip-ok" { "Owner" } }
                                @if owner && m.role != "owner" {
                                    div class="cluster" {
                                        (super::button_form(ctx, &format!("/household/members/{}/owner", m.id), "Make owner", "btn btn-sm",
                                            Some("Make this person the owner? You'll become a member.")))
                                        (super::button_form(ctx, &format!("/household/members/{}/remove", m.id), "Remove", "btn btn-sm btn-danger",
                                            Some("Remove this person from the household?")))
                                    }
                                }
                            }
                        }
                    }
                }
                @if owner {
                    section class="card stack" {
                        h2 { "Invite someone" }
                        p class="muted small" { "Members can see everything and tick off grocery items. Only the owner can change plans and recipes." }
                        (post_form(ctx, "/household/invites", "form-row", html! {
                            div class="field" {
                                label for="days" { "Expires after (days)" }
                                input id="days" type="number" name="days" value="7" min="1" max="90";
                            }
                            div class="field" {
                                label for="max_uses" { "Uses" }
                                input id="max_uses" type="number" name="max_uses" value="1" min="0" max="1000";
                                span class="hint" { "0 means unlimited." }
                            }
                            div class="field" { span class="label" { " " } button class="btn btn-primary" type="submit" { "Create invite" } }
                        }))
                        @if !invites.is_empty() {
                            ul class="list" {
                                @for inv in invites {
                                    li class="list-item" {
                                        div class="grow" {
                                            span class="title num" { (inv.code) }
                                            span class="meta" {
                                                input type="text" readonly value=(format!("{join_base}{}", inv.code)) aria-label="Invite link";
                                            }
                                            span class="meta" {
                                                "Expires " (inv.expires_at.format("%-d %b %Y")) " · "
                                                @match inv.max_uses {
                                                    Some(m) => { (inv.use_count) " of " (m) " uses" }
                                                    None => { (inv.use_count) " uses" }
                                                }
                                            }
                                        }
                                        (super::button_form(ctx, &format!("/household/invites/{}/revoke", inv.id), "Revoke", "btn btn-sm btn-danger", None))
                                    }
                                }
                            }
                        }
                    }
                    section class="card stack" {
                        h2 { "Rename" }
                        (post_form(ctx, "/household/rename", "search-row", html! {
                            input type="text" name="name" value=(current.name) aria-label="Household name" required;
                            button class="btn" type="submit" { "Save" }
                        }))
                    }
                }
            }
            aside class="stack-lg" {
                @if id.households.len() > 1 {
                    section class="card stack" {
                        h2 { "Switch household" }
                        (post_form(ctx, "/household/switch", "stack", html! {
                            select name="household" aria-label="Household" {
                                @for h in &id.households {
                                    option value=(h.id) selected[h.id == current.id] { (h.name) " (" (h.role) ")" }
                                }
                            }
                            button class="btn" type="submit" { "Switch" }
                        }))
                    }
                }
                section class="card stack" {
                    h2 { "Join another household" }
                    (post_form(ctx, "/household/join", "stack", html! {
                        input type="text" name="code" placeholder="Invite code or link" aria-label="Invite code" required;
                        button class="btn" type="submit" { "Join" }
                    }))
                }
                section class="card stack" {
                    h2 { "Start a new household" }
                    (post_form(ctx, "/household/new", "stack", html! {
                        input type="text" name="name" placeholder="Household name" aria-label="Household name" required;
                        button class="btn" type="submit" { "Create" }
                    }))
                }
            }
        }
    }
}

/// The API token panel on the settings page. `created` holds a new token's
/// raw value, shown this once.
pub struct Tokens<'a> {
    pub list: &'a [ApiToken],
    pub created: Option<&'a str>,
    pub error: Option<&'a str>,
    pub mcp_url: &'a str,
}

pub fn settings(ctx: &Ctx, name: &str, email: &str, profile_error: Option<&str>, password_error: Option<&str>, tokens: &Tokens) -> Markup {
    html! {
        (page_header("Settings", Some("Your account, on every household you belong to."), html! {}))
        div class="walk walk-2" {
            nav class="aisle-tabs" aria-label="Settings sections" {
                a class="aisle-tab r0" href="#profile" { span { "Profile" } }
                a class="aisle-tab r0" href="#password" { span { "Password" } }
                a class="aisle-tab r0" href="#tokens" { span { "AI assistants" } }
                a class="aisle-tab r0" href="#sign-out" { span { "Sign out" } }
            }
            div class="stack-lg walk-main settings-main" {
                section class="card stack aisle" id="profile" {
                    h2 { "Profile" }
                    (error_banner(profile_error))
                    (post_form(ctx, "/settings/profile", "stack", html! {
                        div class="form-row" {
                            div class="field" {
                                label for="name" { "Display name" }
                                input id="name" type="text" name="name" value=(name) autocomplete="name" required;
                            }
                            div class="field" {
                                label for="email" { "Sign-in email" }
                                input id="email" type="email" name="email" value=(email) autocomplete="email" required;
                            }
                        }
                        div class="form-actions" { button class="btn btn-primary" type="submit" { "Save profile" } }
                    }))
                }
                section class="card stack aisle" id="password" {
                    h2 { "Password" }
                    (error_banner(password_error))
                    (post_form(ctx, "/settings/password", "stack", html! {
                        div class="form-row" {
                            div class="field" {
                                label for="current" { "Current password" }
                                input id="current" type="password" name="current" autocomplete="current-password" required;
                            }
                            div class="field" {
                                label for="new" { "New password" }
                                input id="new" type="password" name="new" autocomplete="new-password" minlength="8" required;
                                span class="hint" { "At least eight characters. Other devices will be signed out." }
                            }
                        }
                        div class="form-actions" { button class="btn" type="submit" { "Change password" } }
                    }))
                }
                (api_tokens(ctx, tokens))
                section class="card stack aisle" id="sign-out" {
                    (post_form(ctx, "/logout", "", html! { button class="btn" type="submit" { "Sign out" } }))
                }
            }
        }
    }
}

fn api_tokens(ctx: &Ctx, t: &Tokens) -> Markup {
    let fmt = |d: chrono::DateTime<chrono::Utc>| d.with_timezone(&ctx.app.cfg.timezone).format("%-d %b %Y").to_string();
    html! {
        section class="card stack aisle" id="tokens" {
            h2 { "AI assistants" }
            p class="muted small" {
                "Connect an AI assistant that supports MCP, such as Claude, at "
                code class="num" { (t.mcp_url) }
                ". It can do anything you can do here, in the household it is working in. Treat a token like a password."
            }
            (error_banner(t.error))
            @if let Some(raw) = t.created {
                div class="banner banner-warn stack" role="status" {
                    strong { "Copy this token now. It won't be shown again." }
                    input type="text" readonly value=(raw) aria-label="New token" class="token-value";
                    span class="small" {
                        "For Claude Code: "
                        code class="token-cmd" { "claude mcp add --transport http meals " (t.mcp_url) " --header \"Authorization: Bearer " (raw) "\"" }
                    }
                }
            }
            (post_form(ctx, "/settings/tokens", "form-row", html! {
                div class="field grow" {
                    label for="token-name" { "Token name" }
                    input id="token-name" type="text" name="name" maxlength="100" placeholder="Claude on my laptop" required;
                }
                div class="field" { span class="label" { " " } button class="btn btn-primary" type="submit" { "Create token" } }
            }))
            @if !t.list.is_empty() {
                ul class="list" {
                    @for tok in t.list {
                        li class="list-item" {
                            div class="grow" {
                                span class="title" { (tok.name) }
                                span class="meta" {
                                    "Created " (fmt(tok.created_at)) ". "
                                    @match tok.last_used_at { Some(d) => { "Last used " (fmt(d)) "." } None => { "Not used yet." } }
                                }
                            }
                            (super::button_form(ctx, &format!("/settings/tokens/{}/revoke", tok.id), "Revoke", "btn btn-sm btn-danger",
                                Some("Revoke this token? Assistants using it will lose access.")))
                        }
                    }
                }
            }
        }
    }
}
