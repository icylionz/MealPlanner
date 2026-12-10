# Spec: MealPlanner in Rust

Feature scope = `docs/doc.md` (FR1–FR19) as shipped by the Go build on `clean-slate`.
The Go source stays on that branch as the behavioural reference
(`git show clean-slate:internal/core/<file>.go`). UI is a fresh design.

## Architecture

Single crate, binaries `server` and `seed-foods`.

```
src/
  main.rs            server entrypoint: config, pool, migrate, serve
  bin/seed_foods.rs  CoFID seeder for the Starter Template
  config.rs          env + .env loading
  units.rs           unit normalisation/conversion/formatting (pure)
  core/              business logic; owns transactions; only caller of store
    mod.rs           AppError, Invalid, Metrics, dates
    auth.rs households.rs catalog.rs foods.rs recipe_import.rs
    planner.rs grocery.rs prep.rs transfer.rs
  store/             SQL (sqlx runtime queries), one module per area
  web/               axum router, extractors, middleware, thin handlers
  views/             maud pages + layout
assets/              css, htmx, icons, manifest (embedded with include_bytes!)
migrations/          sqlx migrations (0001, 0002 carried over)
tests/               HTTP-level integration tests against Postgres
```

Request contract: GET renders full HTML; POST validates CSRF then PRG 303.
Validation failure re-renders the form with 422 and the submitted values.
Optimistic-lock conflicts render a conflict page (409) showing saved vs attempted.
Owner-only routes are guarded by middleware (403 for members).
All SQL filters by the active household.

## Tickets

| # | Ticket | Acceptance |
| --- | --- | --- |
| T1 | Scaffold: config, pool, migrations, static assets, layout, health/metrics, request log, security headers, BASE_PATH | `GET /healthz` = ok under base path; migrations run on boot |
| T2 | Auth: signup/login/logout, Argon2id, DB sessions, CSRF, throttle | FR1 AC1–4; NFR 5.2 |
| T3 | Households: welcome create/join, invite link/code, switch, rename, invites (expiry, max uses, revoke), remove member, transfer ownership, Starter Template clone | FR2, FR3 AC4–5 |
| T4 | Settings: profile + password | FR18 |
| T5 | Units + catalog: expansion, nesting/batches, aggregation, cycle check, depth warning, cost estimate | FR8, FR10, FR19 AC3–6 (unit tests) |
| T6 | Foods: list/search/tag/kind filter, detail (lines, scaling, cost, used-in), editor (components, steps, aliases, tags, density), soft delete, optimistic lock + conflict screen | FR7, FR8, FR9, FR10 AC3–5, FR16 |
| T7 | Recipe URL import + review + re-import | FR14 |
| T8 | Today + Plan (day list, week grid) + meal create/edit/delete, multi-recipe, overrides, notes, link, recurrence with scope, conflicts | FR4, FR5, FR6, FR16 |
| T9 | Grocery: lists CRUD, items, ad-hoc add, toggle (members), generate (range/meal/food) merge into list, sources detail, convert, cost | FR11, FR12, FR19 AC1–2 |
| T10 | Prep sessions + print view | FR17 |
| T11 | JSON export/import (sections, merge rules, schema_version) | FR15 |
| T12 | CoFID seeder binary | PRD 7 |
| T13 | PWA manifest + service worker, responsive layout, empty states | PRD 3.1, 5.4 |
| T14 | Security audit, Dockerfile, Dokploy env `rust` at `/mealplanner-rs` | NFR 5.2, deployed + smoke-tested |
