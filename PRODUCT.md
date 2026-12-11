# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

- **Primary:** one household (the owner plus partner/family as members). The owner plans the
  week, keeps the food library and runs grocery lists and prep; members read plans and tick
  grocery items.
- **Next:** friends' households on the same server. Possibly a public product later if it proves
  itself, so screens should make sense to someone who has not been shown around.

## Product Purpose

Meals plans what a household eats and turns that plan into shopping and prep. Schedule meals
(date, time, one or more foods, servings, notes, link, recurrence), keep a shared library of
recipes and ingredients, generate live grocery lists from a meal, a food or a date range, and
organise batch-prep sessions. Success: planning the week is quick, the grocery list is right,
and nobody has to ask "what's for dinner".

## Positioning

A household tool, not a recipe site: one shared catalogue where recipes and ingredients are the
same kind of thing, nested recipes scale correctly, volume/weight conversions use real densities,
and grocery lists stay live and editable with traceability back to the meals they came from.
Server-rendered, works without JavaScript, and exposes the same actions to AI assistants via MCP.

## Operating Context

- **Phone in the shop:** ticking the grocery list one-handed while walking aisles, glancing.
- **Phone in the kitchen:** checking Today and prep sheets mid-cooking.
- **Phone planning:** planning the week on the couch or commute.
- **Desktop planning:** weekly plan, food library edits and recipe URL imports at a laptop.
- Print view for prep sessions. Installable as a PWA.

## Capabilities and Constraints

- Pages: Today, Plan (calendar/list), meal create/edit/detail, Foods (list, detail, new/edit,
  URL import + re-import), Grocery (lists, list detail, item detail, generate), Prep (sessions,
  detail, print), Household (members, invites, switch/create/join), Settings (profile, password,
  AI assistant tokens), Data (JSON import/export), login, signup, welcome/onboarding.
- Roles: owner edits everything; member reads and ticks grocery items only.
- Server-rendered HTML (Rust, axum, maud). Every flow works without JavaScript; HTMX `hx-boost`
  only enhances. Strict CSP: no inline scripts, no `on*=` attributes.
- Single stylesheet `assets/app.css`; self-hosted assets only (served from `/static`).
- Self-hosted webfonts are allowed.
- Mounted under a base path (`/mealplanner`) in production.

## Brand Commitments

- Current name "Meals"; the name is not fixed.
- Look (confirmed 2026-12-11 after trying and rejecting a cream notebook look and a bold
  supermarket own-brand look): sit alongside native recipe apps like Mela and Paprika. Calm
  and homely, not commercial or loud; system font at normal weights; light and dark both;
  colour used sparingly (one accent, small coded marks for meal times and aisles).
- Voice: sentence case, plain, no exclamation marks, no emoji.
- Personality: warm and homely (food and family, not enterprise software) but fast and sharp
  (few taps, dense where it helps, no decoration that slows a task).

## Evidence on Hand

- Real household data in production; the dev database can be seeded with the Starter Template
  food catalogue. No testimonials, photography or brand assets exist; do not invent them.

## Product Principles

1. The phone is the main device; desktop is a roomier version of the same tool, not a different one.
2. Fewest taps for the frequent jobs: tick an item, see today, add a meal.
3. Warm, not cute: it should feel like a home kitchen, while staying a quick tool.
4. Never lose a flow to missing JavaScript.
5. Owner and member see the same app; members simply lack edit controls.

## Accessibility & Inclusion

WCAG 2.1 AA: contrast in light and dark, visible focus, 44px targets, labelled controls.
