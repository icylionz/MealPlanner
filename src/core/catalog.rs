//! The household's whole food catalog, loaded per request: expansion of
//! recipes into leaf ingredients, aggregation, cycle checks and cost estimates.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::{Result, fold};
use crate::store::foods as store;
use crate::units::{self, Dimension};

/// Saving a recipe nested deeper than this shows a warning (FR8 AC3).
pub const NESTING_WARN_DEPTH: usize = 3;
/// Guards expansion against cycles that slipped past validation.
const MAX_EXPAND_DEPTH: usize = 16;

#[derive(Clone, Debug, Default)]
pub struct Food {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub prep_min: i32,
    pub cook_min: i32,
    pub servings: f64,
    pub yield_amount: Option<f64>,
    pub unit: String,
    pub density: Option<f64>,
    pub density_source: String,
    pub source_url: String,
    pub imported_at: Option<DateTime<Utc>>,
    pub version: i32,
    pub deleted: bool,
    pub aliases: Vec<String>,
    pub tags: Vec<String>,
    pub components: Vec<Component>,
}

impl Food {
    pub fn is_recipe(&self) -> bool {
        !self.components.is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct Component {
    pub id: Uuid,
    pub child_id: Uuid,
    pub amount: f64,
    pub unit: String,
    pub variant: String,
}

/// The latest recorded grocery cost for a food: `total` paid for `amount` `unit`.
#[derive(Clone, Debug, PartialEq)]
pub struct Cost {
    pub total: f64,
    pub amount: f64,
    pub unit: String,
}

#[derive(Default)]
pub struct Catalog {
    by_id: HashMap<Uuid, Food>,
    /// Non-deleted foods in name order.
    active: Vec<Uuid>,
    by_name: HashMap<String, Uuid>,
    costs: HashMap<Uuid, Cost>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Leaf {
    pub food_id: Uuid,
    pub name: String,
    pub amount: f64,
    pub unit: String,
    pub variant: String,
    /// The recipe whose line produced this leaf.
    pub recipe_id: Uuid,
    pub recipe_name: String,
    pub line_id: Option<Uuid>,
    pub meal_id: Option<Uuid>,
}

/// One direct component line of a recipe, scaled.
#[derive(Clone, Debug)]
pub struct Line {
    pub food_id: Uuid,
    pub name: String,
    pub amount: f64,
    pub unit: String,
    pub variant: String,
    pub is_recipe: bool,
    pub deleted: bool,
}

/// Leaves merged by food + normalized variant where units convert.
#[derive(Clone, Debug)]
pub struct Agg {
    pub food_id: Uuid,
    pub name: String,
    pub variant: String,
    pub amount: f64,
    pub unit: String,
    /// Set when the same food appears in units that could not be merged.
    pub review: String,
    pub sources: Vec<Leaf>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Estimate {
    pub total: f64,
    pub priced: usize,
    pub leaves: usize,
}

impl Estimate {
    pub fn known(&self) -> bool {
        self.priced > 0
    }
    pub fn partial(&self) -> bool {
        self.priced < self.leaves
    }
}

#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub query: String,
    pub tag: String,
    /// "", "recipe" or "ingredient".
    pub kind: String,
}

impl Catalog {
    pub async fn load(db: &PgPool, hh: Uuid) -> Result<Catalog> {
        let (foods, comps, aliases, tags, costs) = tokio::try_join!(
            store::list(db, hh),
            store::components(db, hh),
            store::aliases(db, hh),
            store::tags(db, hh),
            store::latest_costs(db, hh),
        )?;
        let mut foods: Vec<Food> = foods
            .into_iter()
            .map(|r| Food {
                id: r.id,
                name: r.name,
                description: r.description,
                prep_min: r.prep_time_min,
                cook_min: r.cook_time_min,
                servings: r.servings,
                yield_amount: r.yield_amount,
                unit: r.default_unit,
                density: r.density_g_per_ml,
                density_source: r.density_source,
                source_url: r.source_url,
                imported_at: r.source_last_imported_at,
                version: r.version,
                deleted: r.deleted_at.is_some(),
                ..Default::default()
            })
            .collect();
        let pos: HashMap<Uuid, usize> = foods.iter().enumerate().map(|(i, f)| (f.id, i)).collect();
        for c in comps {
            if let Some(&i) = pos.get(&c.parent_food_id) {
                foods[i].components.push(Component {
                    id: c.id,
                    child_id: c.child_food_id,
                    amount: c.amount,
                    unit: c.unit,
                    variant: c.variant_text,
                });
            }
        }
        for a in aliases {
            if let Some(&i) = pos.get(&a.food_id) {
                foods[i].aliases.push(a.text);
            }
        }
        for t in tags {
            if let Some(&i) = pos.get(&t.food_id) {
                foods[i].tags.push(t.text);
            }
        }
        let costs = costs
            .into_iter()
            .map(|c| (c.ingredient_id, Cost { total: c.cost, amount: c.amount, unit: c.unit }))
            .collect();
        Ok(Catalog::from_parts(foods, costs))
    }

    /// Builds a catalog from foods already in name order.
    pub fn from_parts(foods: Vec<Food>, costs: HashMap<Uuid, Cost>) -> Catalog {
        let active: Vec<Uuid> = foods.iter().filter(|f| !f.deleted).map(|f| f.id).collect();
        let mut by_name = HashMap::new();
        for f in foods.iter().filter(|f| !f.deleted) {
            for a in &f.aliases {
                by_name.insert(fold(a), f.id);
            }
        }
        // Names win over aliases; the first food of a name wins over later ones.
        for f in foods.iter().filter(|f| !f.deleted).rev() {
            by_name.insert(fold(&f.name), f.id);
        }
        Catalog { by_id: foods.into_iter().map(|f| (f.id, f)).collect(), active, by_name, costs }
    }

    pub fn get(&self, id: Uuid) -> Option<&Food> {
        self.by_id.get(&id)
    }

    /// The food's name, readable even after a soft delete.
    pub fn name(&self, id: Uuid) -> String {
        self.get(id).map_or_else(|| "Removed food".into(), |f| f.name.clone())
    }

    pub fn active(&self) -> impl Iterator<Item = &Food> {
        self.active.iter().map(|id| &self.by_id[id])
    }

    /// Exact (case and space-insensitive) match on name or alias.
    pub fn find(&self, name: &str) -> Option<&Food> {
        self.by_name.get(&fold(name)).and_then(|id| self.get(*id))
    }

    pub fn search(&self, f: &Filter) -> Vec<&Food> {
        let q = fold(&f.query);
        self.active()
            .filter(|food| match f.kind.as_str() {
                "recipe" => food.is_recipe(),
                "ingredient" => !food.is_recipe(),
                _ => true,
            })
            .filter(|food| f.tag.is_empty() || food.tags.iter().any(|t| t.eq_ignore_ascii_case(&f.tag)))
            .filter(|food| {
                q.is_empty() || fold(&food.name).contains(&q) || food.aliases.iter().any(|a| fold(a).contains(&q))
            })
            .collect()
    }

    /// Tags by use, most used first.
    pub fn tags(&self) -> Vec<String> {
        let mut n: HashMap<&str, usize> = HashMap::new();
        for f in self.active() {
            for t in &f.tags {
                *n.entry(t).or_default() += 1;
            }
        }
        let mut out: Vec<(&str, usize)> = n.into_iter().collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        out.into_iter().map(|(t, _)| t.to_string()).collect()
    }

    /// Active recipes that use `id` directly.
    pub fn used_in(&self, id: Uuid) -> Vec<&Food> {
        self.active().filter(|f| f.components.iter().any(|c| c.child_id == id)).collect()
    }

    /// True when `target` is reachable from `from` through components
    /// (including `from == target`): adding `from` under `target` would loop.
    pub fn reaches(&self, from: Uuid, target: Uuid) -> bool {
        let mut seen = HashSet::new();
        let mut stack = vec![from];
        while let Some(id) = stack.pop() {
            if id == target {
                return true;
            }
            if !seen.insert(id) {
                continue;
            }
            if let Some(f) = self.get(id) {
                stack.extend(f.components.iter().map(|c| c.child_id));
            }
        }
        false
    }

    /// Recipe nesting depth: 0 for an ingredient, 1 for a flat recipe.
    pub fn depth(&self, id: Uuid) -> usize {
        self.depth_from(id, 0)
    }

    fn depth_from(&self, id: Uuid, guard: usize) -> usize {
        match self.get(id) {
            Some(f) if f.is_recipe() && guard <= MAX_EXPAND_DEPTH => {
                1 + f.components.iter().map(|c| self.depth_from(c.child_id, guard + 1)).max().unwrap_or(0)
            }
            _ => 0,
        }
    }

    /// How many batches of recipe `f` an amount in `unit` represents.
    pub fn batches(&self, f: &Food, amount: f64, unit: &str) -> Option<f64> {
        match units::normalize(unit).as_str() {
            "serving" | "" => (f.servings > 0.0).then(|| amount / f.servings),
            "batch" => Some(amount),
            _ => {
                let y = f.yield_amount.filter(|y| *y > 0.0)?;
                if f.unit.is_empty() {
                    return None;
                }
                units::convert(amount, unit, &f.unit, f.density).ok().map(|c| c / y)
            }
        }
    }

    /// Expands a food at `servings` into leaf ingredient quantities.
    pub fn expand(&self, id: Uuid, servings: f64) -> Vec<Leaf> {
        let Some(f) = self.get(id) else { return vec![] };
        if servings <= 0.0 {
            return vec![];
        }
        if !f.is_recipe() {
            let mut amount = if f.servings > 0.0 { servings / f.servings } else { servings };
            if let Some(y) = f.yield_amount {
                amount *= y;
            }
            return vec![Leaf {
                food_id: f.id,
                name: f.name.clone(),
                amount,
                unit: f.unit.clone(),
                variant: String::new(),
                recipe_id: f.id,
                recipe_name: f.name.clone(),
                line_id: None,
                meal_id: None,
            }];
        }
        let factor = if f.servings > 0.0 { servings / f.servings } else { 1.0 };
        let mut out = vec![];
        self.expand_into(f, factor, 0, &mut out);
        out
    }

    fn expand_into(&self, f: &Food, factor: f64, depth: usize, out: &mut Vec<Leaf>) {
        for comp in &f.components {
            let Some(child) = self.get(comp.child_id) else { continue };
            let qty = comp.amount * factor;
            if child.is_recipe() && depth < MAX_EXPAND_DEPTH {
                if let Some(b) = self.batches(child, qty, &comp.unit) {
                    self.expand_into(child, b, depth + 1, out);
                    continue;
                }
            }
            out.push(Leaf {
                food_id: child.id,
                name: child.name.clone(),
                amount: qty,
                unit: comp.unit.clone(),
                variant: comp.variant.clone(),
                recipe_id: f.id,
                recipe_name: f.name.clone(),
                line_id: Some(comp.id),
                meal_id: None,
            });
        }
    }

    /// A recipe's direct component lines scaled to `servings`.
    pub fn lines(&self, id: Uuid, servings: f64) -> Vec<Line> {
        let Some(f) = self.get(id) else { return vec![] };
        let factor = if f.servings > 0.0 && servings > 0.0 { servings / f.servings } else { 1.0 };
        f.components
            .iter()
            .map(|c| {
                let child = self.get(c.child_id);
                Line {
                    food_id: c.child_id,
                    name: self.name(c.child_id),
                    amount: c.amount * factor,
                    unit: c.unit.clone(),
                    variant: c.variant.clone(),
                    is_recipe: child.is_some_and(Food::is_recipe),
                    deleted: child.is_some_and(|c| c.deleted),
                }
            })
            .collect()
    }

    /// Merges leaves of the same food and variant, converting units where it
    /// can; leaves that cannot be merged stay separate and are flagged.
    pub fn aggregate(&self, leaves: Vec<Leaf>) -> Vec<Agg> {
        let mut out: Vec<Agg> = vec![];
        let mut index: HashMap<(Uuid, String), Vec<usize>> = HashMap::new();
        for l in leaves {
            let key = (l.food_id, fold(&l.variant));
            let density = self.get(l.food_id).and_then(|f| f.density);
            let slots = index.entry(key).or_default();
            if let Some(&i) = slots.iter().find(|&&i| units::convert(l.amount, &l.unit, &out[i].unit, density).is_ok()) {
                out[i].amount += units::convert(l.amount, &l.unit, &out[i].unit, density).unwrap_or(0.0);
                out[i].sources.push(l);
                continue;
            }
            let mut a = Agg {
                food_id: l.food_id,
                name: l.name.clone(),
                variant: l.variant.trim().to_string(),
                amount: l.amount,
                unit: units::normalize(&l.unit),
                review: String::new(),
                sources: vec![],
            };
            if let Some(&first) = slots.first() {
                a.review = review_note(&out[first].unit, &a.unit);
                if out[first].review.is_empty() {
                    out[first].review = a.review.clone();
                }
            }
            a.sources.push(l);
            slots.push(out.len());
            out.push(a);
        }
        out.sort_by_key(|a| fold(&a.name));
        out
    }

    /// Estimated cost of `servings` of a food (FR19).
    pub fn estimate_servings(&self, id: Uuid, servings: f64) -> Estimate {
        let Some(f) = self.get(id) else { return Estimate::default() };
        if servings <= 0.0 {
            return Estimate::default();
        }
        if f.is_recipe() {
            return self.estimate(f, servings, "serving", 0);
        }
        match self.expand(id, servings).first() {
            Some(l) => self.estimate(f, l.amount, &l.unit, 0),
            None => Estimate::default(),
        }
    }

    /// Estimated cost of `amount` `unit` of a food: its own recorded cost if it
    /// has one, else the sum of its components, recursively.
    pub fn estimate(&self, f: &Food, amount: f64, unit: &str, depth: usize) -> Estimate {
        if let Some(cost) = self.costs.get(&f.id).filter(|c| c.amount > 0.0) {
            if f.is_recipe() {
                if let (Some(want), Some(had)) = (self.batches(f, amount, unit), self.batches(f, cost.amount, &cost.unit)) {
                    if had > 0.0 {
                        return Estimate { total: cost.total * want / had, priced: 1, leaves: 1 };
                    }
                }
            } else if let Ok(conv) = units::convert(amount, unit, &cost.unit, f.density) {
                return Estimate { total: cost.total / cost.amount * conv, priced: 1, leaves: 1 };
            }
        }
        if !f.is_recipe() || depth >= MAX_EXPAND_DEPTH {
            return Estimate { leaves: 1, ..Default::default() };
        }
        let Some(b) = self.batches(f, amount, unit) else {
            return Estimate { leaves: 1, ..Default::default() };
        };
        let mut total = Estimate::default();
        for comp in &f.components {
            let Some(child) = self.get(comp.child_id) else { continue };
            let e = self.estimate(child, comp.amount * b, &comp.unit, depth + 1);
            total.total += e.total;
            total.priced += e.priced;
            total.leaves += e.leaves;
        }
        total
    }

    pub fn cost_of(&self, id: Uuid) -> Option<&Cost> {
        self.costs.get(&id)
    }
}

fn review_note(a: &str, b: &str) -> String {
    let (da, db) = (units::dimension_of(a), units::dimension_of(b));
    if da != Dimension::Other && db != Dimension::Other && da != db {
        "Check the amounts: no density set, so volume and weight were kept apart".into()
    } else {
        "Check the amounts: these units can't be added together".into()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn food(name: &str, unit: &str) -> Food {
        Food { id: Uuid::new_v4(), name: name.into(), servings: 1.0, unit: unit.into(), ..Default::default() }
    }

    pub fn comp(child: &Food, amount: f64, unit: &str) -> Component {
        Component { id: Uuid::new_v4(), child_id: child.id, amount, unit: unit.into(), variant: String::new() }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    /// flour, milk, egg; batter (2 servings) = 200 g flour + 300 ml milk + 2 egg;
    /// pancakes (4 servings) = 1 batch batter + 1 egg.
    fn kitchen() -> (Catalog, Food, Food, Food, Food, Food) {
        let flour = food("Flour", "g");
        let mut milk = food("Milk", "ml");
        milk.density = Some(1.03);
        let egg = food("Egg", "each");
        let mut batter = food("Batter", "");
        batter.servings = 2.0;
        batter.components = vec![comp(&flour, 200.0, "g"), comp(&milk, 300.0, "ml"), comp(&egg, 2.0, "each")];
        let mut pancakes = food("Pancakes", "");
        pancakes.servings = 4.0;
        pancakes.components = vec![comp(&batter, 1.0, "batch"), comp(&egg, 1.0, "each")];
        let cat = Catalog::from_parts(
            vec![batter.clone(), egg.clone(), flour.clone(), milk.clone(), pancakes.clone()],
            HashMap::new(),
        );
        (cat, flour, milk, egg, batter, pancakes)
    }

    #[test]
    fn expands_nested_recipes_with_scaling() {
        let (cat, flour, _, egg, _, pancakes) = kitchen();
        let leaves = cat.expand(pancakes.id, 8.0); // double
        let flour_leaf = leaves.iter().find(|l| l.food_id == flour.id).unwrap();
        assert!(close(flour_leaf.amount, 400.0));
        let eggs: f64 = leaves.iter().filter(|l| l.food_id == egg.id).map(|l| l.amount).sum();
        assert!(close(eggs, 6.0));
    }

    #[test]
    fn expands_atomic_food_by_servings() {
        let (cat, flour, ..) = kitchen();
        let leaves = cat.expand(flour.id, 3.0);
        assert_eq!(leaves.len(), 1);
        assert!(close(leaves[0].amount, 3.0));
    }

    #[test]
    fn aggregates_convertible_units_and_flags_others() {
        let (cat, flour, milk, egg, ..) = kitchen();
        let leaf = |f: &Food, amount: f64, unit: &str| Leaf {
            food_id: f.id,
            name: f.name.clone(),
            amount,
            unit: unit.into(),
            variant: String::new(),
            recipe_id: f.id,
            recipe_name: String::new(),
            line_id: None,
            meal_id: None,
        };
        let aggs = cat.aggregate(vec![
            leaf(&flour, 100.0, "g"),
            leaf(&flour, 1.0, "kg"),
            leaf(&milk, 1.0, "cup"),
            leaf(&milk, 100.0, "g"),
            leaf(&egg, 2.0, "each"),
            leaf(&egg, 1.0, "cup"),
        ]);
        let flour_agg: Vec<_> = aggs.iter().filter(|a| a.food_id == flour.id).collect();
        assert_eq!(flour_agg.len(), 1);
        assert!(close(flour_agg[0].amount, 1100.0));
        assert_eq!(flour_agg[0].sources.len(), 2);
        // milk has a density, so cups and grams merge
        assert_eq!(aggs.iter().filter(|a| a.food_id == milk.id).count(), 1);
        let eggs: Vec<_> = aggs.iter().filter(|a| a.food_id == egg.id).collect();
        assert_eq!(eggs.len(), 2);
        assert!(eggs.iter().all(|a| !a.review.is_empty()));
        // sorted by name
        assert_eq!(aggs[0].name, "Egg");
    }

    #[test]
    fn detects_cycles_and_depth() {
        let (cat, flour, _, _, batter, pancakes) = kitchen();
        assert!(cat.reaches(pancakes.id, batter.id));
        assert!(!cat.reaches(batter.id, pancakes.id));
        assert!(cat.reaches(batter.id, batter.id));
        assert_eq!(cat.depth(pancakes.id), 2);
        assert_eq!(cat.depth(flour.id), 0);
    }

    #[test]
    fn finds_by_name_or_alias_and_searches() {
        let mut a = food("Spring onion", "each");
        a.aliases = vec!["Scallion".into()];
        a.tags = vec!["veg".into()];
        let b = food("Onion", "each");
        let cat = Catalog::from_parts(vec![b.clone(), a.clone()], HashMap::new());
        assert_eq!(cat.find("  SCALLION ").unwrap().id, a.id);
        assert_eq!(cat.find("onion").unwrap().id, b.id);
        assert_eq!(cat.search(&Filter { query: "scal".into(), ..Default::default() }).len(), 1);
        assert_eq!(cat.search(&Filter { query: "onion".into(), ..Default::default() }).len(), 2);
        assert_eq!(cat.search(&Filter { tag: "VEG".into(), ..Default::default() }).len(), 1);
        assert_eq!(cat.tags(), vec!["veg".to_string()]);
    }

    #[test]
    fn estimates_partial_cost_through_tree() {
        let (cat, flour, milk, _egg, _, pancakes) = kitchen();
        let mut costs = HashMap::new();
        costs.insert(flour.id, Cost { total: 2.0, amount: 1.0, unit: "kg".into() });
        costs.insert(milk.id, Cost { total: 1.03, amount: 1030.0, unit: "g".into() }); // via density
        let foods: Vec<Food> = cat.active().cloned().collect();
        let cat = Catalog::from_parts(foods, costs);
        let e = cat.estimate_servings(pancakes.id, 4.0);
        // flour 200 g = 0.40, milk 300 ml = 309 g = 0.309, eggs unpriced (2 leaves)
        assert!(close(e.total, 0.709), "{}", e.total);
        assert_eq!((e.priced, e.leaves), (2, 4));
        assert!(e.known() && e.partial());
        // scaling doubles the estimate
        assert!(close(cat.estimate_servings(pancakes.id, 8.0).total, 1.418));
    }

    #[test]
    fn recipe_with_own_cost_uses_it() {
        let (cat, .., batter, _) = kitchen();
        let mut costs = HashMap::new();
        costs.insert(batter.id, Cost { total: 5.0, amount: 2.0, unit: "serving".into() });
        let foods: Vec<Food> = cat.active().cloned().collect();
        let cat = Catalog::from_parts(foods, costs);
        let e = cat.estimate_servings(batter.id, 4.0);
        assert!(close(e.total, 10.0));
        assert_eq!((e.priced, e.leaves), (1, 1));
    }
}
