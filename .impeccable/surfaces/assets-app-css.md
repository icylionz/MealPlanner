---
version: 1
slug: "assets-app-css"
primary_target: "assets/app.css"
related_targets: ["src/views/layout.rs"]
---

# Meals app shell (whole-app redesign)

Scope: every page of the Meals web app (Today, Plan, meal forms, Foods, Grocery, Prep, Household, Settings, Data, auth). Mode: Operate. Audience and jobs: PRODUCT.md. Key screens: grocery list (phone, in the shop) and week plan (phone + desktop). Balanced density (48-56px rows). Anti-goals: SaaS/corporate, cutesy, slow/airy, the old cream-paper + serif + green look.

## Direction contract

- THESIS: Meals is a supermarket own-brand range for one household: every screen is a printed pack with a bold product name and flat range colour. It refuses the cream-notebook serif kitchen and the grey SaaS dashboard.
- OWN-WORLD: Cobalt shell (top band on phones, full rail on desktop) on white cartons and cool grey shelves; one wide heavy grotesk (Archivo, width axis) for everything, hierarchy by width and weight only; range colours (yellow, leaf green, tomato, sky, plum, orange) code aisles and meal slots, always as full flat blocks or tags, never stripes; ink-bordered square checkboxes; quantities set like pack weights in bold tabular figures; cobalt fills the one primary action, yellow the secondary "add from plan" action.
- STORY: Shopper sees how much is left, ticks items one-handed down colour-banded aisles; planner sees the week with today lifted and the next meal one size step larger, and adds a meal in one tap.
- FIRST VIEWPORT: Phone: cobalt band with household eyebrow-free name line, page title in wide 850 weight, one status line and progress, then the working list; bottom tab bar with cobalt active marker. Desktop: full-height cobalt rail with nav, white main with wide title left and the primary action right; week grid of seven grey columns, today white, outlined cobalt and lifted.
- FORM: Supermarket own-brand packaging system, grounded list position 4 of 7; seed:4d8bc200e2a959ea. Raises: one colour code used identically everywhere (from catalogue sleeve); fixed size ramp, next meal one step up (star atlas); today's column lifts, rest quiet (streaming wall); one family at every size (type specimen).
- FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"

Approved sketch: .impeccable/mocks/decision/assigned.html (code-led).
