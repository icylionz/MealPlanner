---
name: Meals
description: A household meal planner dressed as a supermarket own-brand range.
colors:
  shelf: "#eef0f5"
  shelf-deep: "#dce0ea"
  carton: "#ffffff"
  carton-2: "#e6e9f1"
  ink: "#121521"
  ink-2: "#464b5e"
  ink-3: "#5f6478"
  line: "#dde0e9"
  line-2: "#c3c7d4"
  field: "#7d8296"
  shell: "#1b3fd1"
  shell-ink: "#ffffff"
  shell-ink-2: "#cdd6ff"
  brand: "#1b3fd1"
  brand-hover: "#1533ad"
  brand-wash: "#e5eaff"
  brand-text: "#1b3fd1"
  flash: "#ffc928"
  flash-hover: "#f2b90c"
  range-yellow: "#ffc928"
  range-leaf: "#0d8247"
  range-tomato: "#d63a22"
  range-sky: "#49b2f2"
  range-plum: "#7b47c8"
  range-orange: "#ff8c1a"
  ok: "#0f7a44"
  ok-wash: "#dff3e7"
  danger: "#b42318"
  danger-wash: "#fde8e5"
  warn: "#6b4e00"
  warn-wash: "#fff1c2"
  member-1: "#1b3fd1"
  member-2: "#d63a22"
  member-3: "#0d8247"
  member-4: "#7b47c8"
  member-5: "#b35c00"
  member-6: "#0a7c8c"
  member-7: "#b8336a"
  member-8: "#5b6b00"
typography:
  display:
    fontFamily: "Archivo, ui-sans-serif, system-ui, sans-serif"
    fontSize: "2rem"
    fontWeight: 850
    lineHeight: 1.02
    letterSpacing: "-0.015em"
    fontVariation: "'wdth' 118"
  figure:
    fontFamily: "Archivo, ui-sans-serif, system-ui, sans-serif"
    fontSize: "2.25rem"
    fontWeight: 900
    lineHeight: 1
    fontFeature: "'tnum'"
    fontVariation: "'wdth' 118"
  headline:
    fontFamily: "Archivo, ui-sans-serif, system-ui, sans-serif"
    fontSize: "1.2rem"
    fontWeight: 800
    lineHeight: 1.15
    fontVariation: "'wdth' 108"
  title:
    fontFamily: "Archivo, ui-sans-serif, system-ui, sans-serif"
    fontSize: "1.05rem"
    fontWeight: 750
    lineHeight: 1.15
  body:
    fontFamily: "Archivo, ui-sans-serif, system-ui, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.5
  label:
    fontFamily: "Archivo, ui-sans-serif, system-ui, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 700
    lineHeight: 1.5
  tag:
    fontFamily: "Archivo, ui-sans-serif, system-ui, sans-serif"
    fontSize: "0.78rem"
    fontWeight: 800
    fontFeature: "'tnum'"
    fontVariation: "'wdth' 108"
rounded:
  xs: "4px"
  sm: "6px"
  md: "8px"
  lg: "12px"
  pill: "999px"
spacing:
  s1: "4px"
  s2: "8px"
  s3: "12px"
  s4: "16px"
  s5: "20px"
  s6: "24px"
  s7: "32px"
  s8: "40px"
  tap: "44px"
  gutter: "16px"
components:
  button-primary:
    backgroundColor: "{colors.brand}"
    textColor: "{colors.shell-ink}"
    rounded: "{rounded.md}"
    padding: "0 18px"
    height: "{spacing.tap}"
  button-primary-hover:
    backgroundColor: "{colors.brand-hover}"
  button-flash:
    backgroundColor: "{colors.flash}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "0 18px"
    height: "{spacing.tap}"
  button-flash-hover:
    backgroundColor: "{colors.flash-hover}"
  button-secondary:
    backgroundColor: "{colors.carton}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "0 18px"
    height: "{spacing.tap}"
  button-secondary-hover:
    backgroundColor: "{colors.carton-2}"
  button-ghost:
    textColor: "{colors.brand-text}"
    rounded: "{rounded.md}"
    padding: "0 18px"
    height: "{spacing.tap}"
  button-ghost-hover:
    backgroundColor: "{colors.brand-wash}"
  button-danger:
    backgroundColor: "{colors.carton}"
    textColor: "{colors.danger}"
    rounded: "{rounded.md}"
    padding: "0 18px"
    height: "{spacing.tap}"
  input:
    backgroundColor: "{colors.carton}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "8px 12px"
    height: "{spacing.tap}"
  tag:
    typography: "{typography.tag}"
    rounded: "{rounded.xs}"
    padding: "2px 8px"
    height: "26px"
  band:
    typography: "{typography.title}"
    padding: "8px 16px"
  chip:
    backgroundColor: "{colors.carton-2}"
    textColor: "{colors.ink-2}"
    rounded: "{rounded.xs}"
    padding: "2px 10px"
    height: "26px"
  chip-on:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.carton}"
  segment:
    backgroundColor: "{colors.carton-2}"
    textColor: "{colors.ink-2}"
    rounded: "{rounded.pill}"
    padding: "0 14px"
    height: "36px"
  segment-current:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.carton}"
  card:
    backgroundColor: "{colors.carton}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "16px"
  list-item:
    backgroundColor: "{colors.carton}"
    padding: "10px 16px"
    height: "56px"
  list-item-hover:
    backgroundColor: "{colors.carton-2}"
  checkbox:
    backgroundColor: "{colors.carton}"
    rounded: "5px"
    size: "24px"
  checkbox-checked:
    backgroundColor: "{colors.ink}"
  nav-rail:
    backgroundColor: "{colors.shell}"
    textColor: "{colors.shell-ink}"
    width: "248px"
  nav-rail-current:
    backgroundColor: "{colors.carton}"
    textColor: "{colors.brand-text}"
    rounded: "{rounded.md}"
    height: "{spacing.tap}"
  tabbar:
    backgroundColor: "{colors.carton}"
    textColor: "{colors.ink-3}"
    height: "60px"
  tabbar-current:
    textColor: "{colors.brand-text}"
  week-day:
    backgroundColor: "{colors.shelf-deep}"
    rounded: "{rounded.lg}"
    padding: "10px"
  week-day-today:
    backgroundColor: "{colors.carton}"
---

# Design System: Meals

## Overview

**Creative North Star: "The Own-Brand Range"**

Meals is a supermarket own-brand range for one household. Every screen is a printed pack: a bold product name set wide and heavy, a flat range colour that tells you which aisle or which meal you are in, and quantities printed like pack weights. The shell is cobalt, the working surfaces are white cartons, and the floor between them is a cool grey shelf. Nothing is decorated; colour and type weight do all the signalling, the way a well-run own-label range does on a shelf edge.

The system is built for a phone held in one hand in a shop aisle, and for a laptop on a Sunday planning the week. Density is balanced (48 to 56px rows), hierarchy comes from width and weight in one typeface rather than from extra families or ornaments, and the one thing that is lifted on any screen is the thing you need now: today's column, the next meal.

It refuses two looks outright: the cream-notebook serif kitchen (paper textures, serif headings, forest green) that this build replaced, and the grey SaaS dashboard (neutral cards, thin type, blue-grey everything, metric tiles).

**Key Characteristics:**
- Cobalt shell: a top band on phones that carries the page title, a full-height rail on desktop.
- White cartons on cool grey shelves; tonal layering, near-flat shadows.
- One wide heavy grotesk (Archivo variable, width 62 to 125%) for every role.
- Six flat range colours that code grocery aisles and meal times, as solid tags and bands only.
- Ink-bordered square checkboxes, quantities in bold tabular figures.
- Cobalt for the one primary action; yellow flash for the in-band "add from plan" action.

## Colors

A cool, high-contrast packaging palette: one saturated cobalt for the shell and action, white and blue-grey neutrals, and six flat print colours that only ever mean "aisle" or "meal time".

### Primary
- **Cobalt Shell** (#1b3fd1; dark #1c36a8): the top bar, the phone title band, the desktop rail, the signed-out header band. Text on it is white (`shell-ink`) with periwinkle (#cdd6ff, `shell-ink-2`) for secondary lines.
- **Cobalt Action** (`brand` #1b3fd1, hover #1533ad; dark #7b93ff on #0b1030 ink): primary button fill, focus ring, progress fill, the outline on today's column and the next meal. `brand-text` (#1b3fd1; dark #a5b4ff) is the text-safe variant for links and current nav items; `brand-wash` (#e5eaff; dark #1f2a5c) is the tint behind the next meal row and ghost-button hovers.

### Secondary
- **Flash Yellow** (#ffc928, hover #f2b90c, ink #121521): the "Add ingredients" action on a grocery list, every primary button inside the phone title band, the progress fill on that band, text selection, and the skip link. It is the same value as the yellow range colour; the role decides which it is.

### Tertiary: the range colours
Six flat print colours, each with a fixed text colour, applied by the `.r1` to `.r6` classes (`.r0` is the neutral "no tag" fallback). They are identical in light and dark mode.
- **Range Yellow** (#ffc928, ink text): breakfast (04:00 to 10:59).
- **Range Leaf** (#0d8247, white text): lunch (11:00 to 15:59).
- **Range Tomato** (#d63a22, white text): dinner and supper (16:00 onward).
- **Range Sky** (#49b2f2, ink text), **Range Plum** (#7b47c8, white text), **Range Orange** (#ff8c1a, ink text): other food tags and grocery aisles. `Palette` (src/views/mod.rs) builds one map per household: breakfast, lunch and dinner keep their slot colours; aisles (tags on ingredients) take colours next, in name order, sky, plum and orange first and then yellow, green and tomato (an aisle may share a colour with a meal-time tag, never with another aisle); recipe-only tags take what is left; anything past six stays neutral (`r0`). A tag has one colour on every page.

### Neutral
- **Shelf** (#eef0f5; dark #0d1020): the page floor.
- **Shelf Deep** (#dce0ea; dark #22273d): week-grid day columns and empty-day rows, the grey shelf that today is lifted out of.
- **Carton** (#ffffff; dark #171b2e): cards, lists, inputs, the phone tab bar.
- **Carton 2** (#e6e9f1; dark #22273d): hover fills, inactive chips and segments, table heads, editor rows, nested fieldsets.
- **Ink** (#121521; dark #eef0f8), **Ink 2** (#464b5e; dark #b8bdd2), **Ink 3** (#5f6478; dark #9aa0b8): text in three steps; Ink also fills checked checkboxes, current chips and segments, and step numbers.
- **Line** (#dde0e9; dark #2a3049) for hairlines between rows, **Line 2** (#c3c7d4; dark #3b4262) for dashed empty states, **Field** (#7d8296; dark #6f7694) for input borders.
- State pairs: **ok** (#0f7a44 on #dff3e7), **danger** (#b42318 on #fde8e5), **warn** (#6b4e00 on #fff1c2), each with a dark-mode pair.
- **Member colours** m1 to m8 (#1b3fd1, #d63a22, #0d8247, #7b47c8, #b35c00, #0a7c8c, #b8336a, #5b6b00, lightened in dark mode): avatar fills only.

### Named Rules
**The Range Code Rule.** A range colour means an aisle or a meal time and nothing else. It appears only as a solid `.tag`, a solid `.band` heading a group, or a `.dot` inside a filter chip, and a given tag or time wears the same colour on every screen.

**The Two Fills Rule.** Cobalt fills the one primary action in a region; yellow flash fills the in-band or "add from plan" action. Inside the phone title band every primary button turns yellow, because cobalt on cobalt disappears.

**The People Are Not Aisles Rule.** Member colours m1 to m8 belong to people's avatars. They never code food, and range colours never mark a person.

## Typography

**Display, Body and Label Font:** Archivo (self-hosted variable woff2, weight 100 to 900, width 62 to 125%), falling back to `ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`. One family at every size; hierarchy is carried by the width axis (`--wide` 118%, `--semi` 108%) and heavy weights (650 to 900), like a product name on a pack. Monospace (`ui-monospace`) appears only for API tokens and code.

### Hierarchy
- **Display** (850, 2rem rising to 2.5rem at 900px and up, line-height 1.02, -0.015em, width 118%): h1 page titles. Empty-state titles use 1.4rem at the same weight and width; the hero meal name uses 1.6rem.
- **Figure** (900, 2.25rem, line-height 1, width 118%, tabular): money totals such as grocery total and food cost; the error code uses 3.5rem.
- **Headline** (800, 1.2rem, line-height 1.15, width 108%): h2 section headings and fieldset legends (legends at 1.05rem).
- **Title** (750, 1.05rem): h3, meal titles, list titles (700), grocery item names (650). Band headings are 1rem at 850, width 118%, first letter capitalised.
- **Body** (400, 1rem, line-height 1.5): all running text; inputs stay at 1rem so touch browsers do not zoom.
- **Label** (700, 0.875rem): field labels, `dl.facts` terms, meta lines (400 to 600), back links.
- **Tag** (800, 0.78rem, width 108%, tabular): range tags, chips (750), table heads, tab-bar labels.

### Named Rules
**The Pack Weight Rule.** Quantities are printed like pack weights: 800 weight, width 108%, tabular figures, right-aligned in grocery rows and set in a fixed 84px column in ingredient lists.

**The One Family Rule.** Every role is Archivo. Hierarchy moves along width and weight, never by adding a second display or serif face.

## Layout

Mobile-first, one content column with a 16px gutter, capped at 1120px (460px for signed-out pages). Spacing runs on a 4px base (`s1` 4px to `s8` 40px); stacks use 12px or 24px gaps, sections sit 32px apart.

- **Phones (under 900px):** a sticky 56px cobalt top bar with the brand and three icon links (Household, Data, Settings), then the back link and page head painted in the same cobalt as one band, then the working area on the grey shelf. A fixed white five-tab bar (Today, Plan, Foods, Grocery, Prep) sits at the bottom with safe-area padding; main content reserves 104px for it.
- **Desktop (900px and up):** a 248px sticky full-height cobalt rail (brand, household name, five primary links, a rule, three secondary links, user and sign-out at the foot), and a white-on-shelf main column padded 36px 44px. The page head puts the wide title left and actions right. The week becomes seven equal columns, each at least 420px tall.
- **Two-column pages (720px and up):** `.grid-aside` is a fluid column plus a 320px side panel (grocery basket, food facts); `.grid-2` splits forms in half.
- **Breakpoints in use:** 420px (grocery row tightening), 480px, 560px (form rows, add-item grid), 720px (two columns), 900px (rail and week grid).
- **Rows:** 56px minimum for list items, meal rows and grocery rows; empty days collapse to a 48px row.
- **Print:** prep sheets drop the shell, the tab bar, actions and banners, and print black on white.

## Elevation & Depth

Mostly flat and tonal: grey shelf, white carton, grey shelf-deep. Depth is reserved for the one thing that is "now".

**Shadow Vocabulary**
- **Raise** (`0 1px 2px rgb(18 21 33 / 0.06)`; none in dark): a barely-there contact shadow on cards, lists, fieldsets and tables, so cartons sit on the shelf.
- **Lift** (`0 12px 24px -10px rgb(27 63 209 / 0.45)`; in dark mode a 1px cobalt ring instead): today's week column, today's day list, the hero next-meal card, and the signed-out card. On desktop today's column also rises 6px.

**The Lifted Today Rule.** Only today and the next meal are lifted. Every other day is a quiet grey shelf; never lift a second item on the same screen.

## Shapes

Gently squared corners like a printed carton: 4px for tags and chips, 6px for small icon buttons and step numbers, 8px for buttons, inputs, nav items and editor rows, 12px for cards, lists, bands, week columns and empty states. Segmented controls are the one full pill (999px). Avatars are circles.

Borders are structural: 1px hairlines (`line`) on cartons and between rows, 1.5px ink borders on secondary buttons, 1.5px `field` borders on inputs, 2px ink on checkboxes, 2px cobalt outlines on today and the next meal, 2px dashed `line-2` on empty states. A band and the list it heads share one shape: band rounded on top, list rounded on the bottom.

## Components

### Buttons
Squared, heavy, ink-bordered; they read like the pull-tab on a pack.
- **Shape:** 44px tall (36px small, 40px small on coarse pointers), 8px radius, 0 18px padding, 750 weight at width 108%, 0.95rem.
- **Secondary (default):** white carton fill, 1.5px ink border, ink text; hover Carton 2.
- **Primary:** cobalt fill and border, white text; hover #1533ad.
- **Flash:** yellow fill and border, ink text; hover #f2b90c.
- **Ghost:** no border or fill, `brand-text`; hover `brand-wash`. **Danger:** danger text and border; hover `danger-wash`.
- **States:** pressed moves down 1px; disabled 45% opacity; while an HTMX request is in flight the submit button drops to 60% opacity. Hover fills are cancelled on `hover: none` devices.
- **In the phone title band:** secondary buttons go transparent with white border and text; primary and flash both become yellow.

### Tags, bands and chips
- **Tag:** a solid range-coloured block, 26px tall, 4px radius, 2px 8px padding, tag typography, no border. Meal times wear their slot colour.
- **Band:** the aisle header of a grouped grocery list: a solid range-colour block across the full list width, 12px top corners, heading at 1rem 850 width 118% left, item count at the right, and the list attached beneath it. The neutral "No tag" and "In the basket" groups use `.r0`.
- **Chip:** small neutral label on Carton 2, 4px radius; current (`.on`) is ink with carton text. Filter chips may carry a 10px range `.dot`. Status chips use the warn and ok washes.
- **Segmented control:** pills on Carton 2, the current one inked; works as links or radios.

### Cards and lists
- **Card:** white carton, 1px hairline, 12px radius, 16px padding, Raise shadow.
- **List:** a single carton with rows split by hairlines; rows are 56px with a bold title, Ink 2 meta line and a right-aligned end value. Linked rows fill Carton 2 on hover and `brand-wash` on press.

### Inputs
- 44px, 1.5px `field` border, 8px radius, 8px 12px padding, 1rem text. Hover darkens the border to Ink 2; focus turns it cobalt with a 3px 28% cobalt halo; invalid turns it danger; disabled and read-only sit on Carton 2. Selects carry a drawn chevron. An empty grocery price field is dashed until filled.
- **Checkbox:** 24px square, 2px ink border, 5px radius; checked fills ink with a white tick. Radios are the same ring, checked by a 7px border.

### Navigation
- **Rail (desktop):** cobalt, 44px links with 12px icon gap at 750 width 108%; hover a 12% white wash; current item is a white carton pill with cobalt text.
- **Top bar (phones):** cobalt, 44px icon links; current icon sits on a white tile.
- **Tab bar (phones):** white, five equal 60px tabs with a 22px icon over a tag-size label in Ink 3; current tab turns cobalt with a 4px cobalt marker across the top of the tab.

### Signature components
- **Grocery row:** a five-column grid (44px tick target, name, quantity, price, more) at 56px. The tick is a 28px ink-bordered square that fills ink when done; done names strike through at 2px in Ink 3.
- **Meal row:** a 76px time column holding the slot tag, then title and sub line. The next meal sits on `brand-wash` with its title one step up (1.2rem, 850, width 118%).
- **Hero next meal:** white card with a 2px cobalt border, 12px radius and Lift; meal name at 1.6rem 850 width 118%.
- **Week grid:** seven shelf-deep columns with 8px-radius white meal cards; today is white, outlined 2px cobalt, lifted and raised 6px on desktop. The next meal card gets a 2px cobalt border and a heavier name. Days with no meals collapse to a single row on phones.
- **Empty state:** centred on a carton with a 2px dashed `line-2` border, a wide 850 title, one plain line and always one next action.
- **Banners:** flash messages as 1.5px bordered washes (ok, error, warn), 8px radius, 650 weight.

## Do's and Don'ts

### Do:
- **Do** use range colours only as solid `.tag`, `.band` or `.dot`, assigned through `Palette` (tags) and `slot()` (meal times) so one tag keeps one colour everywhere.
- **Do** keep breakfast yellow (#ffc928), lunch leaf (#0d8247) and dinner tomato (#d63a22).
- **Do** give each screen region one cobalt primary button; use yellow flash for the in-band or "add from plan" action.
- **Do** let the phone title band turn primary buttons yellow and secondary buttons white-outlined.
- **Do** set quantities and money in bold tabular figures (800 to 900 weight, width 108 to 118%).
- **Do** build hierarchy from Archivo's width axis and weight alone.
- **Do** keep every tap target at least 44px (`--tap`) and every input at 1rem or larger on touch.
- **Do** give every colour token a dark-mode pair in the `prefers-color-scheme: dark` block.
- **Do** lift only today and the next meal; leave other days on the grey shelf.
- **Do** make every flow work without JavaScript; HTMX `hx-boost` only enhances.
- **Do** write copy in sentence case, plain, with no exclamation marks or emoji.
- **Do** add new CSS at the end of `assets/app.css` under a `/* ---------- <Area> ---------- */` heading, using existing tokens.

### Don't:
- **Don't** use range colours for buttons, links, borders, backgrounds of whole cards, people or decoration.
- **Don't** use member colours m1 to m8 for anything but people.
- **Don't** draw side-stripe bars or coloured left borders on cards, rows or bands; range colour is always a full flat block.
- **Don't** put eyebrow or kicker labels above headings; the title stands alone and context goes in the line below.
- **Don't** add a second typeface, a serif, or the cream-paper and forest-green look this build replaced.
- **Don't** add SaaS dashboard furniture: metric tiles, soft colour gradients, glassy panels, thin grey type.
- **Don't** put two cobalt primaries in one region, or a cobalt button on the cobalt band.
- **Don't** use heavy or coloured shadows beyond Raise and Lift.
- **Don't** use inline scripts or `on*=` attributes (CSP).
