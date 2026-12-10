# Agent Instructions

Read these before making product, architecture, or UI decisions:

1. `docs/doc.md` is the product requirements document.
2. `docs/rust/spec.md` is the implementation spec for this Rust build; `docs/rust/research.md` records the stack choice.
3. `CLAUDE.md` holds the coding conventions and toolchain notes.

## UI Rules

- The Rust build has its own design (`assets/app.css`, `src/views/`). Keep new screens consistent with it: reuse its tokens and classes, sentence-case copy, one primary action per screen.
- Every flow must work without JavaScript; HTMX `hx-boost` only enhances.

## Architecture Rules

- SSR-first and multipage-first: full HTML pages, Post/Redirect/Get, no JSON or fragment tiers.
- Keep handlers thin (`src/web`), business logic in services (`src/core`), SQL behind `src/store`.
