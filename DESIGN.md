---
name: Meals
description: A household meal planner that sits beside native recipe apps like Mela and Paprika.
colors:
  ground: "#f2f2f7"
  surface: "#ffffff"
  fill: "#eeeef3"
  fill-2: "#e5e5ea"
  ink: "#1c1c1e"
  ink-2: "#5c5c62"
  ink-3: "#6c6c70"
  line: "#e5e5ea"
  line-2: "#d1d1d6"
  field: "#c7c7cc"
  chrome: "rgb(249 249 251 / 0.92)"
  tomato: "#c93c28"
  tomato-hover: "#b0331f"
  tomato-ink: "#ffffff"
  tomato-wash: "#fbe9e6"
  tomato-text: "#b3341f"
  dot-morning: "#e0a100"
  dot-midday: "#34a37a"
  dot-evening: "#e5604d"
  dot-blue: "#4a90d9"
  dot-purple: "#9b6bd6"
  dot-orange: "#ef8a3c"
  ok: "#1f7a4d"
  ok-wash: "#e3f4ea"
  danger: "#c4281c"
  danger-wash: "#fdeceb"
  warn: "#7a5400"
  warn-wash: "#fff4d6"
  focus: "#0a66d8"
  member-1: "#c93c28"
  member-2: "#2f6fb7"
  member-3: "#1f7a4d"
  member-4: "#7b4cc2"
  member-5: "#b35c00"
  member-6: "#0a7c8c"
  member-7: "#b8336a"
  member-8: "#5b6b00"
typography:
  display:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "2.125rem"
    fontWeight: 700
    lineHeight: 1.1
    letterSpacing: "-0.02em"
  figure:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "2.25rem"
    fontWeight: 700
    lineHeight: 1
    fontFeature: "'tnum'"
  hero:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "1.6rem"
    fontWeight: 700
    lineHeight: 1.15
  section:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "1.375rem"
    fontWeight: 700
    lineHeight: 1.15
  headline:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "1.25rem"
    fontWeight: 700
    lineHeight: 1.15
  title:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "1.0625rem"
    fontWeight: 600
    lineHeight: 1.15
  item:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "1.05rem"
    fontWeight: 600
    lineHeight: 1.5
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.5
  small:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: 1.5
  label:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 600
    lineHeight: 1.5
  tab:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"SF Pro Text\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "0.6875rem"
    fontWeight: 500
    lineHeight: 1.2
rounded:
  xs: "6px"
  sm: "8px"
  md: "10px"
  lg: "14px"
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
components:
  button-primary:
    backgroundColor: "{colors.tomato}"
    textColor: "{colors.tomato-ink}"
    rounded: "{rounded.md}"
    padding: "0 18px"
    height: "44px"
  button-primary-hover:
    backgroundColor: "{colors.tomato-hover}"
  button-secondary:
    backgroundColor: "{colors.tomato-wash}"
    textColor: "{colors.tomato-text}"
    rounded: "{rounded.md}"
    padding: "0 18px"
    height: "44px"
  button-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.tomato-text}"
    rounded: "{rounded.md}"
    padding: "0 18px"
    height: "44px"
  button-danger:
    backgroundColor: "{colors.danger-wash}"
    textColor: "{colors.danger}"
    rounded: "{rounded.md}"
    padding: "0 18px"
    height: "44px"
  input:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "8px 12px"
    height: "44px"
  list:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.lg}"
  list-item:
    textColor: "{colors.ink}"
    padding: "10px 16px"
    height: "56px"
  card:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.lg}"
    padding: "16px"
  tag:
    backgroundColor: "{colors.fill}"
    textColor: "{colors.ink}"
    typography: "{typography.label}"
    rounded: "{rounded.pill}"
    padding: "2px 9px 2px 7px"
    height: "24px"
  chip:
    backgroundColor: "{colors.fill}"
    textColor: "{colors.ink-2}"
    typography: "{typography.label}"
    rounded: "{rounded.pill}"
    padding: "2px 10px"
    height: "26px"
  segmented:
    backgroundColor: "{colors.fill-2}"
    textColor: "{colors.ink}"
    rounded: "9px"
    padding: "2px"
  segmented-current:
    backgroundColor: "{colors.surface}"
    rounded: "7px"
  aisle-tab:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
    padding: "0 14px"
    height: "40px"
  aisle-tab-current:
    backgroundColor: "{colors.tomato}"
    textColor: "{colors.tomato-ink}"
  tabbar:
    backgroundColor: "{colors.chrome}"
    textColor: "{colors.ink-3}"
    typography: "{typography.tab}"
    height: "56px"
  tabbar-current:
    textColor: "{colors.tomato-text}"
  checkbox:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.pill}"
    size: "24px"
  checkbox-checked:
    backgroundColor: "{colors.tomato}"
  slot-meal:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "14px 16px"
  hero:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    typography: "{typography.hero}"
    rounded: "{rounded.lg}"
    padding: "16px 20px 20px"
---

# Design System: Meals

## Overview

**Creative North Star: "The Kitchen Counter App"**

Meals should feel like an app that came with the phone and lives on the kitchen counter: grouped white lists on a soft grey ground, the platform's own font, large bold titles, and one warm tomato accent that marks what you can press and where you are. The bar is Mela and Paprika. Nothing is dressed up; the food names, the quantities and the times carry the page, and the chrome stays out of the way so a glance in the shop or mid-cooking lands on the right line.

Colour is rationed. Besides the accent, the only colour on a page is a set of small round dots that code meal times (morning, midday, evening) and aisles, always next to a written label, so a dot speeds up scanning but never carries meaning alone. Depth is mostly tonal: white surfaces on grey, with one soft lift reserved for the next meal and today. Light and dark are both first-class; dark mode follows the native pattern of a black ground with charcoal surfaces.

The look replaced two rejected directions: a cream paper notebook, and a loud supermarket own-brand range with a cobalt shell, wide display type and bright packaging colour. Neither returns: no paper textures, no webfonts in heavy or wide cuts, no coloured page bands, no flat-colour blocks used as decoration.

**Key Characteristics:**
- System font stack only, normal weights (400 to 700), large bold page titles.
- Grouped white lists and cards (14px corners) on a #f2f2f7 ground; black and charcoal in dark mode.
- One accent, tomato, for primary actions, selection, links and the current tab.
- Secondary buttons are tinted (accent wash with accent text), never outlined.
- Round checkboxes and round grocery ticks, filled with the accent when done.
- Colour beyond the accent appears only as 8px dots for meal times and aisles, and as member avatars.
- Phone-first: translucent top bar plus a five-tab bar; desktop swaps in a 240px sidebar.

## Colors

A neutral native-app palette (Apple-style greys) with one warm tomato accent and a six-colour dot range used at dot size only.

### Primary
- **Tomato** (#c93c28; dark #ff6a55): primary buttons, checked boxes and ticks, the selected day in the strip, the current aisle tab, the current sidebar row, progress fill, text selection. Hover deepens to #b0331f (dark #ff8371). Ink on tomato is white (dark: #1c1c1e).
- **Tomato Text** (#b3341f; dark #ff8a78): links, secondary and ghost button labels, the current tab-bar label, "today" date labels, add links. The text-safe version of the accent.
- **Tomato Wash** (#fbe9e6; dark #3a1d19): the tinted background of secondary buttons, file-picker buttons, the recipe kind badge, and hover on ghost and add controls.

### Secondary
- **The dot range** (r1 to r6): Morning yellow (#e0a100; dark #ffc233), Midday green (#34a37a; dark #4cc98f), Evening tomato (#e5604d; dark #ff7a66), Blue (#4a90d9; dark #64a8f0), Purple (#9b6bd6; dark #b48cf0), Orange (#ef8a3c; dark #ffa25c). Applied through the `.r1`..`.r6` classes, which set `--rc`; `.r0` falls back to the neutral line colour. `slot()` maps a meal time to r1 (04:00 to 10:59), r2 (11:00 to 15:59) or r3 (otherwise). `Palette` gives breakfast, lunch and dinner tags their slot colour, then hands aisles r4, r5, r6, r1, r2, r3 in name order so no two aisles share a colour; anything past six stays r0.

### Neutral
- **Ground** (#f2f2f7; dark #000000): the page background behind every grouped list.
- **Surface** (#ffffff; dark #1c1c1e): lists, cards, fieldsets, inputs, tiles, the hero.
- **Fill** (#eeeef3; dark #2c2c2e) and **Fill 2** (#e5e5ea; dark #232325): chips, tags, hover rows, segmented-control track, empty slots, nested fieldsets, the desktop sidebar, free days.
- **Ink** (#1c1c1e; dark #f5f5f7), **Ink 2** (#5c5c62; dark #aeaeb2), **Ink 3** (#6c6c70; dark #98989f): text, secondary text, faint text and inactive tab icons.
- **Line** (#e5e5ea; dark #38383a) and **Line 2** (#d1d1d6; dark #48484a): row separators, input borders, dashed empty-state borders.
- **Field** (#c7c7cc; dark #545458): the ring of unchecked checkboxes and ticks.
- **Chrome** (rgb(249 249 251 / 0.92); dark rgb(22 22 24 / 0.92)): the translucent top bar and tab bar, blurred.

### State
- **OK** (#1f7a4d on #e3f4ea; dark #5fd394 on #12301f), **Danger** (#c4281c on #fdeceb; dark #ff8a7e on #3a1714), **Warn** (#7a5400 on #fff4d6; dark #ffd66b on #3a2e0a): banners, danger buttons, warm and ok chips, prep review notes.
- **Focus** (#0a66d8; dark #5ea8ff): the 3px focus outline, deliberately blue so it never reads as the accent.

### People
- **Members m1 to m8** (#c93c28, #2f6fb7, #1f7a4d, #7b4cc2, #b35c00, #0a7c8c, #b8336a, #5b6b00; dark #ff6a55, #64a8f0, #4cc98f, #b48cf0, #f0a04b, #4cc3d3, #f07aa8, #b7c94c): avatar fills, indexed by the member's colour number.

### Named Rules
**The One Accent Rule.** Tomato is the only colour that means "press here" or "you are here". A second action colour never appears; destructive actions use the danger pair, not a second accent.

**The Dot Rule.** Range colours r1 to r6 appear only as small round marks (7 to 10px: `.tag::before`, `.dot`, aisle tabs, aisle heads, week labels) beside a written label. Never as a fill, a text colour, a border or a background.

**The People Rule.** Member colours m1 to m8 belong to avatars only; they never code food, times or aisles.

**The Dark Pair Rule.** Every colour token has a value in the `prefers-color-scheme: dark` block. A token without its dark pair is unfinished.

## Typography

**Font:** the platform's own sans (`-apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif`), with `ui-monospace, SFMono-Regular, Menlo, monospace` for tokens and code. No webfonts are loaded. Using the system face is the native-app material itself: it makes the app read as something that belongs on the device. `font-synthesis: none` and antialiasing are set on the body.

### Hierarchy
- **Display** (700, 2.125rem, rising to 2.25rem from 900px; line-height 1.1; -0.02em): the page title (`h1`) on the grey ground, large-title style.
- **Figure** (700, 2.25rem, line-height 1, tabular): headline numbers such as the grocery total and recipe cost. Smaller figures (fact tiles, coming-day dates, Today figure cards) use 1.6 to 2rem at the same weight.
- **Hero** (700, 1.6rem): the next meal's name on Today; the next slot meal on Plan uses 1.5rem.
- **Section** (700, 1.375rem): aisle heads and other walked section titles; day titles on Plan use 1.5rem.
- **Headline** (700, 1.25rem): `h2` section headings; slot meal titles.
- **Title** (600, 1.0625rem): `h3`, card titles, fieldset legends.
- **Item** (600, 1.05rem): list row titles, meal titles, grocery item names (1.15rem in the aisle walk).
- **Body** (400, 1rem, line-height 1.5): running text; recipe method steps at 1.05rem / 1.55 with a 70ch measure.
- **Small** (0.875rem): meta lines, hints, form labels (600), back links.
- **Label** (600, 0.8125rem): tags, chips, table heads, tile keys.
- **Tab** (500, 0.6875rem): tab-bar labels under 24px icons.

**The Normal Weights Rule.** Weights stay between 400 and 700. Hierarchy comes from size and the ink ramp, not from extra-heavy or wide cuts.

**The Tabular Figures Rule.** Quantities, prices, dates and counts use `font-variant-numeric: tabular-nums` (`.num`, tags, price inputs, step counters) so columns line up.

## Layout

Mobile-first with a 16px gutter (`--gutter`). On phones the page sits under a sticky translucent top bar (52px) with a fixed five-tab bar (Today, Plan, Foods, Grocery, Prep; 56px tabs) and 104px of bottom padding so content clears it; Household, Data and Settings live as icon buttons in the top bar. The back link and page head are ordered first on phones. From 900px the shell becomes a two-column grid: a 240px sidebar on Fill 2 and a main column capped at 1120px with 32px by 40px padding. Signed-out pages use a 460px column.

Spacing follows a 4px-based scale (4, 8, 12, 16, 20, 24, 32, 40). Sections are separated by 32px; stacks by 12px or 24px; list rows have 10px by 16px padding and a 56px minimum height (64px for walked grocery and food rows).

Breakpoints in use: 420px (tight grocery rows), 560px (form rows go multi-column, coming days go to six), 720px (two-column grids, Plan slots side by side, a 320px aside), 900px (sidebar shell and desktop layouts).

### Layout patterns
- **The aisle walk** (`.walk`): sticky aisle tabs (pills on phones, scrolling sideways under the top bar), then one section per aisle with a 1.375rem head led by its aisle dot and a count, items as separate rounded rows, and a "Next" link to the following aisle. From 900px it becomes a three-column grid: a 180px aisle index, the list, and a 280px sticky aside.
- **Tab index grammar** (`.walk-2`): Foods and Settings reuse the aisle tabs as a filter or section index (200px column on desktop); the current tab fills with the accent.
- **Plan day view**: a seven-day strip in a white tray (selected day filled with the accent, today's number in accent text, meal dots under each date), then the chosen day by breakfast, lunch and dinner slots (three columns from 720px), then the rest of the week as a grouped list with add buttons.
- **Plan week view**: on phones each day stacks its slots on Fill 2 and an empty day folds to one row of add buttons; from 900px a timetable of slot rows by day columns built with `grid-template-rows: subgrid`, a 92px label column with dotted slot labels, and today lifted out in white.
- **Today**: the next meal as a lifted hero, then today's meals as a grouped list, coming days as date tiles (three columns, six from 560px; free days on Fill 2), and lists and prep as figure cards.
- **Recipe page**: a strip of fact tiles (Makes, Prep, Cook), then ingredients beside the method (a 300 to 380px sticky ingredients column from 900px), with further details below.

## Elevation & Depth

Mostly flat with tonal layering: white surfaces on the grey ground do the work, and `--raise` is `none`. Separation inside a list is a 1px Line rule. The top bar and tab bar are translucent with `saturate(180%) blur(16px)`.

**Shadow Vocabulary**
- **Lift** (`0 6px 18px -8px rgb(0 0 0 / 0.18)`; dark: replaced by a `0 0 0 1px` Line 2 ring): only the Today hero, the next slot meal on Plan and today's column in the week view.
- **Segment** (`0 1px 3px rgb(0 0 0 / 0.12)`): the current pill in a segmented control.

**The One Lift Rule.** A lift marks "next" or "today", nothing else. Cards, lists and tiles stay flat.

## Shapes

Gently rounded, native-app corners: 14px (`--r-lg`) for lists, cards, tiles, slot meals and fieldsets; 10px (`--r`) for buttons, inputs, banners and small tiles; 8px (`--r-sm`) for sidebar rows and step counters; 6px for focus rings. Pills (999px) for tags, chips and phone aisle tabs. Checkboxes, radios, grocery ticks, avatars and every range dot are circles. Empty states and add targets use a 2px dashed Line 2 border. Buttons and cards have no borders.

**The Round Tick Rule.** Anything you tick is a circle that fills with the accent and a white check when done. Square checkboxes do not appear.

## Components

### Buttons
Soft, tinted and native. 44px tall, 18px side padding, 10px corners, 600 weight at 0.95rem, no border.
- **Primary** (`.btn-primary`): tomato fill, white text; hover #b0331f. One per view where possible.
- **Secondary** (`.btn`): tomato wash with tomato text; hover mixes 20% accent into the wash.
- **Ghost** (`.btn-ghost`): transparent with tomato text; hover shows the wash.
- **Danger** (`.btn-danger`): danger wash with danger text.
- **Small** (`.btn-sm`): 36px (40px on coarse pointers), 12px padding, 0.875rem.
- States: active nudges down 1px; disabled and `aria-disabled` drop to 45% opacity; an in-flight HTMX submit drops to 60% with a progress cursor. Hover tints are cancelled under `hover: none`.
- **Text link** (`.link`): a button styled as an underlined tomato-text link, for inline actions such as sign out.

### Lists and cards
- **Grouped list** (`.list`): a white 14px-cornered block, rows split by 1px Line rules. Rows (`.list-item`) are 56px with title (600), meta (small, Ink 2) and an end value; linked rows fill on hover and flash the wash on press.
- **Card** (`.card`): a white 14px block with 16px padding; consecutive cards sit 12px apart.
- **Fieldset**: a white card with its legend floated inside as a 1.0625rem heading; nested fieldsets sit on Fill.

### Inputs
White, 44px tall, 1px Line 2 border, 10px corners, always 1rem text so iOS never zooms. Hover darkens the border to Ink 2; focus switches the border to tomato with a 3px 28% tomato ring; invalid uses the danger border; disabled and readonly sit on Fill. Selects carry a chevron image. Checkboxes and radios are 24px circles with a Field ring; checked boxes fill with tomato and a white tick (dark: ink tick), checked radios show a 7px tomato ring.

### Tags, chips and dots
- **Tag** (`.tag`): a Fill pill (24px, 0.8125rem, 600) led by an 8px dot in its range colour. Used for meal times and food tags; past meal times use r0.
- **Chip** (`.chip`): a plain Fill pill for counts and states; warm and ok variants use the state washes.
- **Dot** (`.dot`): a bare 8px range circle (7px in the strip, 10px in slot names).

### Navigation
- **Tab bar**: five equal tabs, 24px outline icons over 0.6875rem labels, Ink 3 at rest and tomato text when current (icon stroke thickens to 2.3).
- **Top bar**: brand mark (a 30px tomato square with a white icon) and name on the left, 44px icon buttons on the right; the current one sits on the wash.
- **Sidebar** (desktop): Fill 2 panel, 36px rows with tomato-text icons; the current row fills with tomato and white text; a rule separates the secondary pages and the footer.
- **Segmented control** (`.seg`): a Fill 2 track with 32px pills (38px on coarse pointers); the current pill turns white with a small shadow. Works with links or radios.
- **Aisle tabs** (`.aisle-tab`): 40px white pills with a dot and a count; the current one fills with tomato.

### Signature components
- **Grocery item** (`.gi`): a 44px round tick, the name (600, 1.05 to 1.15rem), a bold quantity and an optional price input with a dashed border while empty. Done items fill the tick with tomato and strike the name through in Ink 3.
- **Today hero** (`.hero`): a lifted white block with a "Up next" line and time tag, the meal name at 1.6rem and a cost line.
- **Meal row** (`.meal`): a 76px time-tag column then the meal title and sub-line; past meals fade to Ink 2.
- **Slot meal** (`.slot-meal`): a white 14px block with a 1.25rem title; the next one gets a 2px tomato border and the lift; empty slots offer a dashed add target in tomato text.
- **Day strip** (`.strip`): seven 64px day cells in a white tray with meal dots.
- **Fact tile and figure card** (`.fact`, `.fig`, `.coming-day`): white 14px tiles with a 0.8125rem key and a large bold value.
- **Method steps** (`.steps`): numbered with 28px Ink squares holding the step number in Surface.
- **Banner** (`.banner`): state wash, state text, 1.5px border at 45% of the state colour, 600 weight.
- **Empty state** (`.empty`): centred, dashed Line 2 border on Surface, always with a next action.

## Do's and Don'ts

### Do:
- **Do** use the system font stack in `--font` and weights 400 to 700 only.
- **Do** put content in white grouped lists and cards (14px corners) on the #f2f2f7 ground, with the dark pair #000 ground and #1c1c1e surfaces.
- **Do** keep tomato (#c93c28, dark #ff6a55) for primary actions, selection, links and the current tab, and use tomato text (#b3341f) for accent-coloured text.
- **Do** make secondary actions tinted buttons (tomato wash with tomato text).
- **Do** mark meal times and aisles with 8px dots next to a written label, getting the class from `slot()` or `Palette`.
- **Do** keep every target at least 44px (`--tap`) and every input at 16px or larger on touch.
- **Do** give every new colour token its value in the dark block.
- **Do** make every flow work without JavaScript; HTMX `hx-boost` only enhances. No inline scripts or `on*=` attributes.
- **Do** write sentence case, plain copy with no exclamation marks and no emoji.
- **Do** add new CSS at the end of `assets/app.css` under a `/* ---------- <Area> ---------- */` heading, reusing existing classes first.
- **Do** reuse the aisle tab grammar for any list that needs a filter or section index.

### Don't:
- **Don't** load webfonts or use wide, condensed or extra-heavy cuts.
- **Don't** use range colours (r1 to r6) as fills, text colours, borders or backgrounds; they are dots only.
- **Don't** use member colours (m1 to m8) for anything but people.
- **Don't** introduce a second accent or an outlined secondary button.
- **Don't** add shadows to ordinary cards or lists; the lift is for the next meal and today only.
- **Don't** use square checkboxes or ticks.
- **Don't** bring back the rejected looks: cream paper and notebook textures, the cobalt supermarket shell, coloured page bands, wide display type or packaging-colour blocks.
- **Don't** let colour carry meaning alone; every dot sits next to its label.
