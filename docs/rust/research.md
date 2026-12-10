# Research: Rust stack for the MealPlanner rebuild

Date: 2026-12-10. Goal: pick the Rust stack with the best support, community and
performance for an SSR-first, multipage PostgreSQL web app (see `docs/doc.md`).

## Decision

| Concern | Choice | Why |
| --- | --- | --- |
| HTTP | **axum 0.8** on tokio | Maintained by the tokio team; the most-used Rust web framework; tower middleware ecosystem; top-tier throughput. Actix-web is as fast but has a smaller middleware ecosystem and its own runtime; Leptos/Dioxus are SPA/WASM-first, which fights the no-JS requirement. |
| Middleware | **tower-http** | Compression, static files, request ids, body limits, trace layer. |
| Database | **sqlx 0.9** (Postgres, runtime queries) | Async, pure Rust, built-in migrator, the de-facto choice with axum. Runtime `query_as` keeps builds free of a live DB; integration tests cover every query. Diesel is sync-first; SeaORM adds an ORM layer the app does not need. |
| HTML | **maud** | Compile-time, auto-escaping HTML macros composed as plain functions (the closest Rust analogue to templ). Askama is equally viable; maud wins on composability of partials. |
| Passwords | **argon2** (Argon2id) | OWASP's first recommendation. |
| Dates | **chrono** + **chrono-tz** | sqlx `chrono` feature; IANA zones for `APP_TIMEZONE`. |
| Logs | **tracing** + JSON subscriber | Structured logs with request ids (PRD 5.6). |
| Recipe import | **reqwest** (rustls) + **scraper** | JSON-LD `Recipe` extraction from public pages. |
| CoFID seeder | **calamine** | Pure-Rust xlsx reader. |
| JS | Vendored **htmx 2** with `hx-boost` only | Progressive enhancement; every flow works without JS. |
| CSS | One hand-written stylesheet with custom-property tokens | Node-free build, no Tailwind CLI download. |

## Kept from the Go build

- Schema: `0001_init` + `0002_member_colour` carried over verbatim so JSON
  exports stay compatible between the Go and Rust builds.
- Request contract: full-page SSR, PRG with 303, signed double-submit CSRF,
  DB-backed sessions (cookie holds a random token, DB stores its SHA-256),
  `BASE_PATH` mounting, trusted-proxy client IP, in-memory login throttle.

## Dropped

- Household design system and the Household gateway theme (`HOUSEHOLD_THEME_URL`):
  the user asked for a fresh design, and the theme endpoint only fed design-system
  tokens.
- Password hashes: Go used bcrypt, Rust uses Argon2id. Not an issue because the
  Rust build deploys to its own database.
