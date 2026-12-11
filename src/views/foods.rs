//! Foods: library, detail, editor (also the import review), conflict screen.

use maud::{Markup, html};
use uuid::Uuid;

use super::{back, button_form, empty, error_banner, icons, money, page_header, post_form, qty, label, Palette};
use crate::core::catalog::{Catalog, Cost, Estimate, Filter, Food, Line};
use crate::units;
use crate::web::Ctx;

/// "/foods?q=..&kind=..", leaving out blank values.
pub fn link(ctx: &Ctx, path: &str, pairs: &[(&str, &str)]) -> String {
    let mut q = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs.iter().filter(|(_, v)| !v.is_empty()) {
        q.append_pair(k, v);
    }
    let q = q.finish();
    if q.is_empty() { ctx.path(path) } else { ctx.path(&format!("{path}?{q}")) }
}

fn minutes(m: i32) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} hr"),
        (h, m) => format!("{h} hr {m} min"),
    }
}

fn meta(f: &Food) -> String {
    if f.is_recipe() {
        format!("Recipe · {}", qty(f.servings, if f.servings == 1.0 { "serving" } else { "servings" }))
    } else if f.unit.is_empty() {
        "Ingredient".into()
    } else {
        format!("Ingredient · measured in {}", f.unit)
    }
}

pub struct ListPage<'a> {
    pub filter: &'a Filter,
    pub palette: &'a Palette,
    pub foods: &'a [&'a Food],
    pub tags: Vec<String>,
    pub total: usize,
    pub page: usize,
    pub pages: usize,
}

pub fn list(ctx: &Ctx, d: &ListPage) -> Markup {
    let f = d.filter;
    let page_link = |kind: &str, tag: &str, page: usize| {
        let p = if page > 1 { page.to_string() } else { String::new() };
        link(ctx, "/foods", &[("q", &f.query), ("kind", kind), ("tag", tag), ("page", &p)])
    };
    let actions = html! {
        @if ctx.owner() {
            a class="btn" href=(ctx.path("/foods/import")) { (icons::link()) "Import from a link" }
            a class="btn btn-primary" href=(ctx.path("/foods/new")) { (icons::plus()) "Add food" }
        }
    };
    html! {
        (page_header("Foods", Some("Recipes and the ingredients in them."), actions))
        div class="walk walk-2" {
            nav class="aisle-tabs" aria-label="Tags" {
                a class="aisle-tab r0" href=(page_link(&f.kind, "", 1)) aria-current=[f.tag.is_empty().then_some("true")] { span { "All foods" } }
                @for t in &d.tags {
                    @if *t == f.tag {
                        a class=(format!("aisle-tab {}", d.palette.get(t))) aria-current="true" href=(page_link(&f.kind, "", 1)) title="Clear tag" { span { (label(t)) } span aria-hidden="true" { "×" } }
                    } @else {
                        a class=(format!("aisle-tab {}", d.palette.get(t))) href=(page_link(&f.kind, t, 1)) { span { (label(t)) } }
                    }
                }
            }
            div class="stack-lg walk-main" {
                div class="stack foods-filters" {
                    form method="get" action=(ctx.path("/foods")) class="search-row" role="search" {
                        input type="hidden" name="kind" value=(f.kind);
                        input type="hidden" name="tag" value=(f.tag);
                        input type="search" name="q" value=(f.query) placeholder="Search by name or another name it goes by" aria-label="Search foods";
                        button class="btn" type="submit" { "Search" }
                    }
                    nav class="seg" aria-label="Kind" {
                        @for (kind, label) in [("", "Everything"), ("recipe", "Recipes"), ("ingredient", "Ingredients")] {
                            a href=(page_link(kind, &f.tag, 1)) aria-current=[(f.kind == kind).then_some("page")] { (label) }
                        }
                    }
                }
                @if d.total == 0 {
                    @if !f.query.is_empty() || !f.tag.is_empty() || !f.kind.is_empty() {
                        (empty("Nothing matches", "Try a shorter search, or clear the filters.",
                            html! { a class="btn" href=(ctx.path("/foods")) { "Clear filters" } }))
                    } @else {
                        (empty("Add your first food", "Recipes and the ingredients that go into them all live here.", html! {
                            @if ctx.owner() { a class="btn btn-primary" href=(ctx.path("/foods/new")) { "Add a food" } }
                        }))
                    }
                } @else {
                    @if !f.tag.is_empty() {
                        div class=(format!("aisle-head {}", d.palette.get(&f.tag))) {
                            h2 { (label(&f.tag)) }
                            span class="count num" { (d.total) @if d.total == 1 { " food" } @else { " foods" } }
                        }
                    }
                    ul class="list walk-list food-list" {
                        @for food in d.foods {
                            li {
                                a class="list-item" href=(ctx.path(&format!("/foods/{}", food.id))) {
                                    span class=(if food.is_recipe() { "food-kind recipe" } else { "food-kind" }) aria-hidden="true" {
                                        @if food.is_recipe() { (icons::foods()) } @else { (icons::grocery()) }
                                    }
                                    div class="grow" {
                                        span class="title" { (food.name) }
                                        span class="meta" { (meta(food)) }
                                    }
                                    span class="food-tags" { @for t in food.tags.iter().take(2) { span class=(format!("tag {}", d.palette.get(t))) { (t) } } }
                                    (icons::chevron_right())
                                }
                            }
                        }
                    }
                    @if d.pages > 1 {
                        nav class="between foods-pager" aria-label="Pages" {
                            @if d.page > 1 { a class="btn btn-sm" href=(page_link(&f.kind, &f.tag, d.page - 1)) { "Previous" } } @else { span {} }
                            span class="muted small num" { "Page " (d.page) " of " (d.pages) " · " (d.total) " foods" }
                            @if d.page < d.pages { a class="btn btn-sm" href=(page_link(&f.kind, &f.tag, d.page + 1)) { "Next" } } @else { span {} }
                        }
                    }
                }
            }
        }
    }
}

pub struct Detail<'a> {
    pub food: &'a Food,
    pub palette: &'a Palette,
    pub servings: f64,
    pub lines: Vec<Line>,
    pub steps: Vec<String>,
    pub estimate: Estimate,
    pub cost: Option<&'a Cost>,
    pub used_in: Vec<&'a Food>,
}

pub fn detail(ctx: &Ctx, d: &Detail) -> Markup {
    let f = d.food;
    let base = format!("/foods/{}", f.id);
    let editable = ctx.owner() && !f.deleted;
    let actions = html! {
        @if editable {
            a class="btn btn-primary" href=(ctx.path(&format!("{base}/edit"))) { "Edit" }
            a class="btn" href=(link(ctx, "/grocery/generate", &[("food", &f.id.to_string()), ("servings", &units::format(d.servings))])) {
                (icons::grocery()) "Add to grocery list"
            }
            @if !f.source_url.is_empty() {
                (button_form(ctx, &format!("{base}/reimport"), "Re-import", "btn", None))
            }
            (button_form(ctx, &format!("{base}/delete"), "Delete", "btn btn-danger",
                Some("Remove this food? Meals and lists that used it keep showing it.")))
        }
    };
    html! {
        (back(ctx, "/foods", "Foods"))
        (page_header(&f.name, Some(if f.is_recipe() { "Recipe" } else { "Ingredient" }), actions))
        @if f.deleted {
            div class="banner banner-warn" role="status" {
                "This food was removed from Foods. It stays readable here for the meals and lists that used it."
            }
        }
        @let servings_word = |n: f64| qty(n, if n == 1.0 { "serving" } else { "servings" });
        div class="facts-strip" {
            @if f.is_recipe() {
                div class="fact" { span class="fact-k" { "Makes" } span class="fact-v num" { (units::format(f.servings)) } span class="fact-u" { @if f.servings == 1.0 { "serving" } @else { "servings" } @if let Some(y) = f.yield_amount { " · " (qty(y, &f.unit)) } } }
            } @else if !f.unit.is_empty() {
                div class="fact" { span class="fact-k" { "Measured in" } span class="fact-v" { (f.unit) } }
            }
            @if f.prep_min > 0 { div class="fact" { span class="fact-k" { "Prep" } span class="fact-v num" { (minutes(f.prep_min)) } } }
            @if f.cook_min > 0 { div class="fact" { span class="fact-k" { "Cook" } span class="fact-v num" { (minutes(f.cook_min)) } } }
            @if d.estimate.leaves > 0 && d.estimate.known() {
                div class="fact" { span class="fact-k" { "Estimated cost" } span class="fact-v num" { (money(d.estimate.total)) } span class="fact-u" { "for " (servings_word(d.servings)) } }
            }
        }
        @if !f.description.is_empty() || !f.tags.is_empty() || !f.aliases.is_empty() {
            section class="stack food-intro" {
                @if !f.description.is_empty() { p class="food-desc" { (f.description) } }
                @if !f.tags.is_empty() {
                    div class="cluster" {
                        @for t in &f.tags { a class=(format!("tag {}", d.palette.get(t))) href=(link(ctx, "/foods", &[("tag", t)])) { (t) } }
                    }
                }
                @if !f.aliases.is_empty() { p class="muted small" { "Also called " (f.aliases.join(", ")) } }
            }
        }
        @if f.is_recipe() || !d.steps.is_empty() {
            div class="cook" {
                @if f.is_recipe() {
                    section class="card cook-ingredients" {
                        div class="card-title" {
                            h2 { "Ingredients" }
                            form method="get" action=(ctx.path(&base)) class="cluster" {
                                label class="small muted" for="servings" { "Servings" }
                                input id="servings" class="food-scale" type="text" inputmode="decimal" name="servings" value=(units::format(d.servings));
                                button class="btn btn-sm" type="submit" { "Scale" }
                            }
                        }
                        ul class="ingredients" {
                            @for l in &d.lines {
                                li {
                                    span class="q num" { (qty(l.amount, &l.unit)) }
                                    span class="grow" {
                                        @if l.deleted {
                                            (l.name) span class="faint small" { " · no longer in Foods" }
                                        } @else {
                                            a href=(ctx.path(&format!("/foods/{}", l.food_id))) { (l.name) }
                                            @if l.is_recipe { span class="faint small" { " · a recipe of its own" } }
                                        }
                                        @if !l.variant.is_empty() { span class="muted" { ", " (l.variant) } }
                                    }
                                }
                            }
                        }
                    }
                }
                @if !d.steps.is_empty() {
                    section class="cook-method" {
                        h2 { "Method" }
                        ol class="steps" { @for s in &d.steps { li { (s) } } }
                    }
                }
            }
        }
        div class="food-more" {
            section class="card" {
                h2 { "About" }
                dl class="facts" {
                    dt { "Density" }
                    dd {
                        @if let Some(dens) = f.density {
                            span class="num" { (units::format(dens)) " g per ml" } " "
                            @if f.density_source == "custom" {
                                span class="chip chip-warm" { "Custom" }
                            } @else {
                                span class="chip" { "Starter value" }
                            }
                        } @else {
                            span class="muted" { "Not set, so cups and grams stay separate" }
                        }
                    }
                    @if let Some(c) = d.cost {
                        dt { "Last paid" } dd class="num" { (money(c.total)) " for " (qty(c.amount, &c.unit)) }
                    }
                    @if !f.source_url.is_empty() {
                        dt { "Source" }
                        dd {
                            @if crate::core::planner::valid_link(&f.source_url) {
                                a class="food-source" href=(f.source_url) rel="noopener noreferrer nofollow" target="_blank" { (f.source_url) }
                            } @else {
                                span class="food-source" { (f.source_url) }
                            }
                            @if let Some(at) = f.imported_at { br; span class="faint small" { "Imported " (at.format("%-d %b %Y")) } }
                        }
                    }
                }
            }
            @if d.estimate.leaves > 0 {
                section class="card" {
                    h2 { "Estimated cost" }
                    @if d.estimate.known() {
                        p class="food-cost num" { (money(d.estimate.total)) }
                        p class="muted small" {
                            "For " (servings_word(d.servings)) ". "
                            @if d.estimate.partial() {
                                (d.estimate.priced) " of " (d.estimate.leaves) " ingredients priced, so the real cost is higher."
                            } @else {
                                "Every ingredient priced."
                            }
                        }
                    } @else {
                        p class="muted small" { "No prices yet. Record what you pay on a grocery list to see an estimate." }
                    }
                }
            }
            @if !d.used_in.is_empty() {
                section {
                    h2 { "Used in" }
                    ul class="list" {
                        @for u in &d.used_in {
                            li { a class="list-item" href=(ctx.path(&format!("/foods/{}", u.id))) { span class="grow title" { (u.name) } (icons::chevron_right()) } }
                        }
                    }
                }
            }
        }
    }
}

/// The editor's echo of what was typed, so errors and "more rows" keep it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FoodForm {
    pub id: Option<Uuid>,
    pub version: i32,
    pub name: String,
    pub description: String,
    pub servings: String,
    pub prep: String,
    pub cook: String,
    pub yield_amount: String,
    pub unit: String,
    pub density: String,
    pub aliases: String,
    pub tags: String,
    pub steps: String,
    pub source_url: String,
    pub imported: bool,
    pub lines: Vec<LineRow>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineRow {
    pub amount: String,
    pub unit: String,
    pub name: String,
    pub variant: String,
}

impl LineRow {
    pub fn blank(&self) -> bool {
        self.name.trim().is_empty() && self.amount.trim().is_empty()
    }

    fn text(&self) -> String {
        let mut s = [self.amount.trim(), self.unit.trim(), self.name.trim()].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" ");
        if !self.variant.trim().is_empty() {
            s = format!("{s}, {}", self.variant.trim());
        }
        s
    }
}

/// Names (and aliases) the component picker offers.
pub fn picker_names(cat: &Catalog) -> Vec<String> {
    cat.active().flat_map(|f| std::iter::once(f.name.clone()).chain(f.aliases.iter().cloned())).collect()
}

pub fn editor(ctx: &Ctx, f: &FoodForm, names: &[String], error: Option<&str>, conflict: Option<&FoodForm>) -> Markup {
    let (title, action, back) = match f.id {
        Some(id) => (if f.imported { "Review the re-import" } else { "Edit food" }, format!("/foods/{id}"), format!("/foods/{id}")),
        None => (if f.imported { "Review the import" } else { "Add a food" }, "/foods".to_string(), "/foods".to_string()),
    };
    let subtitle = f.imported.then_some("Check what came across from the page and fix anything before saving.");
    html! {
        (page_header(title, subtitle, html! {}))
        (error_banner(error))
        @if let Some(saved) = conflict { (conflict_panel(ctx, saved, f)) }
        (post_form(ctx, &action, "stack-lg food-editor", html! {
            input type="hidden" name="version" value=(f.version);
            @if f.imported { input type="hidden" name="imported" value="1"; }
            section class="card stack" {
                div class="field" {
                    label for="name" { "Name" }
                    input id="name" type="text" name="name" value=(f.name) required autofocus[f.id.is_none() && !f.imported];
                }
                div class="field" {
                    label for="description" { "Description" }
                    textarea id="description" name="description" rows="3" { (f.description) }
                }
                div class="form-row" {
                    div class="field" {
                        label for="servings" { "Servings" }
                        input id="servings" type="text" inputmode="decimal" name="servings" value=(f.servings);
                    }
                    div class="field" {
                        label for="prep" { "Prep minutes" }
                        input id="prep" type="number" min="0" name="prep" value=(f.prep);
                    }
                    div class="field" {
                        label for="cook" { "Cook minutes" }
                        input id="cook" type="number" min="0" name="cook" value=(f.cook);
                    }
                }
                div class="form-row" {
                    div class="field" {
                        label for="yield" { "Makes (amount)" }
                        input id="yield" type="text" inputmode="decimal" name="yield" value=(f.yield_amount);
                    }
                    div class="field" {
                        label for="unit" { "Unit" }
                        input id="unit" type="text" name="unit" value=(f.unit) list="unit-list" autocomplete="off";
                        span class="hint" { "How it's measured, like g, ml or each." }
                    }
                    div class="field" {
                        label for="density" { "Density (g per ml)" }
                        input id="density" type="text" inputmode="decimal" name="density" value=(f.density);
                        span class="hint" { "Lets cups and grams be added together. Leave blank if unknown." }
                    }
                }
                div class="grid-2" {
                    div class="field" {
                        label for="aliases" { "Other names" }
                        textarea id="aliases" name="aliases" rows="2" { (f.aliases) }
                        span class="hint" { "Separate with commas or new lines, like scallion, green onion." }
                    }
                    div class="field" {
                        label for="tags" { "Tags" }
                        input id="tags" type="text" name="tags" value=(f.tags);
                        span class="hint" { "Separate with commas." }
                    }
                }
                div class="field" {
                    label for="source_url" { "Source link" }
                    input id="source_url" type="url" name="source_url" value=(f.source_url) placeholder="https://";
                }
            }
            fieldset class="stack" {
                legend { "Ingredients" }
                p class="hint" {
                    "Pick a food or type a new ingredient; new names are added to Foods. "
                    "Notes like chopped go in the last box. Clear a row to remove it."
                }
                div class="editor-rows" {
                    @for (i, l) in f.lines.iter().enumerate() {
                        div class="editor-row" {
                            div class="field wide" {
                                label for=(format!("ln{i}")) { "Food" }
                                input id=(format!("ln{i}")) type="text" name="line_name" value=(l.name) list="food-names" autocomplete="off";
                            }
                            div class="field" {
                                label for=(format!("la{i}")) { "Amount" }
                                input id=(format!("la{i}")) type="text" inputmode="decimal" name="line_amount" value=(l.amount) placeholder="1 1/2";
                            }
                            div class="field" {
                                label for=(format!("lu{i}")) { "Unit" }
                                input id=(format!("lu{i}")) type="text" name="line_unit" value=(l.unit) list="unit-list" autocomplete="off";
                            }
                            div class="field wide" {
                                label for=(format!("lv{i}")) { "Notes" }
                                input id=(format!("lv{i}")) type="text" name="line_variant" value=(l.variant) placeholder="chopped";
                            }
                        }
                    }
                }
                div { button class="btn btn-sm" type="submit" name="op" value="more" formnovalidate { (icons::plus()) "Add more rows" } }
            }
            section class="card stack" {
                div class="field" {
                    label for="steps" { "Method" }
                    textarea id="steps" name="steps" rows="8" { (f.steps) }
                    span class="hint" { "One step per line." }
                }
            }
            div class="form-actions" {
                button class="btn btn-primary" type="submit" name="op" value="save" {
                    @if conflict.is_some() { "Save my changes" } @else { "Save" }
                }
                a class="btn btn-ghost" href=(ctx.path(&back)) { "Cancel" }
            }
            datalist id="food-names" { @for n in names { option value=(n) {} } }
            datalist id="unit-list" {
                @for u in units::known().chain(["each", "clove", "pinch", "slice", "can", "bunch", "serving", "batch"]) { option value=(u) {} }
            }
        }))
    }
}

/// FR16: the saved version beside what this person tried to save.
fn conflict_panel(ctx: &Ctx, saved: &FoodForm, mine: &FoodForm) -> Markup {
    let lines = |f: &FoodForm| f.lines.iter().filter(|l| !l.blank()).map(LineRow::text).collect::<Vec<_>>().join("\n");
    let rows: Vec<(&str, String, String)> = [
        ("Name", saved.name.clone(), mine.name.clone()),
        ("Description", saved.description.clone(), mine.description.clone()),
        ("Servings", saved.servings.clone(), mine.servings.clone()),
        ("Prep minutes", saved.prep.clone(), mine.prep.clone()),
        ("Cook minutes", saved.cook.clone(), mine.cook.clone()),
        ("Makes", saved.yield_amount.clone(), mine.yield_amount.clone()),
        ("Unit", saved.unit.clone(), mine.unit.clone()),
        ("Density", saved.density.clone(), mine.density.clone()),
        ("Other names", saved.aliases.clone(), mine.aliases.clone()),
        ("Tags", saved.tags.clone(), mine.tags.clone()),
        ("Source link", saved.source_url.clone(), mine.source_url.clone()),
        ("Ingredients", lines(saved), lines(mine)),
        ("Method", saved.steps.trim().to_string(), mine.steps.trim().to_string()),
    ]
    .into_iter()
    .filter(|(_, a, b)| a.trim() != b.trim())
    .collect();
    html! {
        section class="card stack food-conflict" role="alert" {
            h2 { "Someone saved this food while you were editing" }
            p class="muted" {
                "Here is what changed. Your version is still in the form below: save it to replace theirs, "
                "or keep the saved version."
            }
            @if rows.is_empty() {
                p { "Their save matches yours." }
            } @else {
                div class="table-wrap" {
                    table {
                        thead { tr { th { "Field" } th { "Saved now" } th { "Your changes" } } }
                        tbody {
                            @for (label, a, b) in &rows {
                                tr { th scope="row" { (label) } td class="pre" { (a) } td class="pre" { (b) } }
                            }
                        }
                    }
                }
            }
            @if let Some(id) = saved.id {
                div { a class="btn" href=(ctx.path(&format!("/foods/{id}"))) { "Keep the saved version" } }
            }
        }
    }
}

pub fn import(ctx: &Ctx, url: &str, error: Option<&str>) -> Markup {
    html! {
        (page_header("Import a recipe", Some("Paste a link to a recipe page. You'll review everything before it's saved."), html! {}))
        section class="card stack food-import" {
            (error_banner(error))
            (post_form(ctx, "/foods/import", "stack", html! {
                div class="field" {
                    label for="url" { "Recipe link" }
                    input id="url" type="url" name="url" value=(url) placeholder="https://" required autofocus;
                    span class="hint" { "Works with most recipe sites that publish recipe details for search engines." }
                }
                div class="form-actions" {
                    button class="btn btn-primary" type="submit" { "Fetch recipe" }
                    a class="btn btn-ghost" href=(ctx.path("/foods")) { "Cancel" }
                }
            }))
        }
    }
}
