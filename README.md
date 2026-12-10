# Meals

A mobile-first meal planner for shared households: plan meals, keep one food
catalog of recipes and ingredients, build live grocery lists from the plan,
organise prep sessions, and move data in and out as JSON. Server-rendered PWA
written in Rust.

- Product requirements: [`docs/doc.md`](docs/doc.md)
- Implementation spec and tickets: [`docs/rust/spec.md`](docs/rust/spec.md)
- Stack decision: [`docs/rust/research.md`](docs/rust/research.md)

## Stack

Rust · axum · sqlx (PostgreSQL) · maud · argon2 · HTMX (`hx-boost` only; every
flow works without JavaScript). One hand-written stylesheet, no Node.

## Layout

| Path | What |
| --- | --- |
| `src/main.rs` | The web server. Runs migrations on boot. |
| `src/bin/seed_foods.rs` | Optional: adds CoFID 2021 raw ingredients to the Starter Template. |
| `src/web` | Routing, middleware (sessions, CSRF, roles), thin handlers. |
| `src/core` | Business logic and transactions. The only caller of `store`. |
| `src/store` | SQL. |
| `src/views` | maud pages and the layout. |
| `src/units.rs` | Unit conversion, including volume to weight by density. |
| `assets/` | CSS, JS, icons; embedded in the binary. |
| `migrations/` | sqlx migrations (with down migrations). |
| `tests/` | HTTP-level integration tests against PostgreSQL. |

## Run it

```sh
cp .env.example .env       # set DATABASE_URL and SESSION_SECRET
cargo run                  # or ./scripts/cargo run on the Nix dev host
```

Or the whole stack in containers: `podman compose up -d --build` (app on `:8080`).

Tests need a PostgreSQL the test user can create databases in:

```sh
DATABASE_URL=postgres://user:pass@localhost:5432/postgres cargo test
```

Seed the Starter Template once, before households are created:

```sh
./seed-foods              # or: -file cofid.xlsx, -dry-run
```

## AI assistants (MCP)

`{BASE_PATH}/mcp` is a Model Context Protocol endpoint (streamable HTTP, stateless) with a
tool for every action in the app. Create a token under Settings → AI assistants, then e.g.:

```sh
claude mcp add --transport http meals https://host/mealplanner-rs/mcp \
  --header "Authorization: Bearer mp_…"
```

Tools act in the token's active household (`whoami`, `switch_household`) with the account's
role: members read and tick grocery items, owners change everything. Tokens can be revoked
on the same page. Sign-up, sign-in and password changes are web-only.

## Configuration

| Variable | Purpose |
| --- | --- |
| `PORT` | Listen port (default 8080). |
| `BASE_PATH` | Mount path such as `/meals`; empty for root. |
| `DATABASE_URL` | PostgreSQL connection string. Required. |
| `SESSION_COOKIE_NAME` | Session cookie name; CSRF and flash cookies derive from it. |
| `SESSION_SECRET` | Signs CSRF tokens. Required in production. |
| `APP_ENV` | `production` turns on Secure cookies. |
| `APP_TIMEZONE` | IANA zone deciding what "today" and "up next" mean (default UTC). |
| `LOGIN_THROTTLE_THRESHOLD`, `LOGIN_THROTTLE_WINDOW`, `LOGIN_THROTTLE_BLOCK_DURATION` | Failed-login throttle per IP and per email. |
| `TRUSTED_PROXY_CIDRS` | Proxies allowed to supply `X-Forwarded-For`. |
| `RUST_LOG` | Log filter (default `info`). |

## Operations

- `GET /healthz` answers `ok`.
- `GET /metrics` exposes counters: login attempts, import failures, grocery
  generation duration, edit conflicts and invite acceptances.
- Logs are JSON lines with a request id per request.
- Migrations: `0001_init` is the schema in `docs/doc.md` section 6;
  `0002_member_colour` stores each member's colour index. Both reversible.
