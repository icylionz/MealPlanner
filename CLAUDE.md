# MealPlanner (Rust) — agent conventions

Product: `docs/doc.md` (PRD). Rust build spec + tickets: `docs/rust/spec.md`. Stack
rationale: `docs/rust/research.md`. Behavioural reference = the Go build on branch
`clean-slate` (`git show clean-slate:internal/core/planner.go`, `.../web/handlers_plan.go`,
`.../ui/plan.templ`, `db/queries/*.sql`). The UI is a fresh design — do not copy the Go UI.

## Toolchain
- No rustup on the host. Run cargo via `./scripts/cargo <args>` (Nix shell).
- Dev Postgres: podman container `mealplanner-dev-db` on :55432 (user/pass `mp`), DB `mp_rs`.
  `podman start mealplanner-dev-db` if it is stopped.
- Tests: `DATABASE_URL=postgres://mp:mp@localhost:55432/mp_rs ./scripts/cargo test`.
  `#[sqlx::test(migrator = "mealplanner::MIGRATOR")]` gives each test a fresh database.
- Run: `./scripts/cargo run` (reads `.env`).

## Layout and rules
- `src/store/<area>.rs`: SQL only. One statement per fn, generic over `impl PgExecutor<'_>`
  (or `&mut PgConnection` when it needs several). Runtime `sqlx::query_as` + `FromRow`; no
  compile-time macros (builds must not need a DB).
- `src/core/<area>.rs`: business logic, validation, transactions (`db.begin()`); the only
  caller of `store`. Return `core::Result`; user-facing validation = `Error::Invalid(msg)`;
  stale optimistic-lock version = `Error::Conflict`; missing/foreign row = `Error::NotFound`.
- `src/web/<area>.rs`: thin axum handlers. `member_routes()` = any household member,
  `owner_routes()` = owner-only (guard applied in `web::router`). Take `ctx: Ctx` and
  `f: FormData` (repeated fields via `f.all`). PRG: `Ok(ctx.redirect("/path"))` (303) +
  `ctx.flash("ok", "...")`. Validation errors re-render the form with 422 via
  `ctx.render_status`. Return `HResult`; `?` on `core::Error` renders an error page.
- `src/views/<area>.rs`: maud functions returning `Markup`; `ctx.render(title, body)` adds
  the layout. Every POST form uses `views::post_form` / `views::button_form` (CSRF). Links
  via `ctx.path("/x")` (BASE_PATH). Use existing CSS classes in `assets/app.css`; add new
  ones only in a section at the end of that file headed by `/* ---------- <Area> ---------- */`.
- `src/web/mcp.rs`: MCP tools (rmcp) over the same `core` calls. A new user-facing action
  needs a matching tool there; owner-only actions go through `owned()`. Tests: `tests/mcp.rs`.
- Every query filters by the active household (`ctx.hh()`); child rows are checked to belong
  to it. Soft-deleted rows stay readable in history but are excluded from new work.
- Every flow must work without JavaScript (HTMX `hx-boost` only enhances). No inline
  scripts or `on*=` attributes (CSP).
- Copy tone: sentence case, plain, no exclamation marks, no emoji.
- Tests: HTTP-level tests in `tests/<area>.rs` using `tests/common` (`Client::owner`,
  `Client::member`, `post`, `get`, `food_id`). Unit tests for pure logic inline.
- Schema = `migrations/` (0001 + 0002 copied from the Go build; keep JSON export compatible).
  New migrations must have `.down.sql`.
