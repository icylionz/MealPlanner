//! Cooking quantities: unit normalisation, conversion within a dimension and,
//! given a density, between volume and weight.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    /// Countable or unknown units: each, clove, pinch.
    Other,
    Mass,
    Volume,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConvertError {
    #[error("no density for a volume to weight conversion")]
    NoDensity,
    #[error("units cannot be converted")]
    Incompatible,
}

/// Units that convert, with their factor to grams or millilitres.
const TABLE: &[(&str, Dimension, f64)] = &[
    ("g", Dimension::Mass, 1.0),
    ("kg", Dimension::Mass, 1000.0),
    ("mg", Dimension::Mass, 0.001),
    ("oz", Dimension::Mass, 28.349523125),
    ("lb", Dimension::Mass, 453.59237),
    ("ml", Dimension::Volume, 1.0),
    ("l", Dimension::Volume, 1000.0),
    ("tsp", Dimension::Volume, 4.92892159375),
    ("tbsp", Dimension::Volume, 14.78676478125),
    ("cup", Dimension::Volume, 236.5882365),
    ("floz", Dimension::Volume, 29.5735295625),
    ("pt", Dimension::Volume, 473.176473),
    ("qt", Dimension::Volume, 946.352946),
    ("gal", Dimension::Volume, 3785.411784),
];

const ALIASES: &[(&str, &str)] = &[
    ("milligram", "mg"), ("milligrams", "mg"), ("gram", "g"), ("grams", "g"), ("gr", "g"), ("gm", "g"),
    ("kilogram", "kg"), ("kilograms", "kg"), ("kgs", "kg"), ("kilo", "kg"), ("kilos", "kg"),
    ("ounce", "oz"), ("ounces", "oz"), ("pound", "lb"), ("pounds", "lb"), ("lbs", "lb"),
    ("millilitre", "ml"), ("millilitres", "ml"), ("milliliter", "ml"), ("milliliters", "ml"), ("mls", "ml"),
    ("litre", "l"), ("litres", "l"), ("liter", "l"), ("liters", "l"), ("lt", "l"),
    ("teaspoon", "tsp"), ("teaspoons", "tsp"), ("tsps", "tsp"), ("t", "tsp"),
    ("tablespoon", "tbsp"), ("tablespoons", "tbsp"), ("tbsps", "tbsp"), ("tbs", "tbsp"), ("tbl", "tbsp"),
    ("cups", "cup"), ("c", "cup"),
    ("fl oz", "floz"), ("fl. oz", "floz"), ("fl. oz.", "floz"), ("fluid ounce", "floz"), ("fluid ounces", "floz"),
    ("pint", "pt"), ("pints", "pt"), ("quart", "qt"), ("quarts", "qt"), ("gallon", "gal"), ("gallons", "gal"),
    ("servings", "serving"), ("serves", "serving"), ("portion", "serving"), ("portions", "serving"),
    ("batches", "batch"),
    ("ea", "each"), ("pc", "each"), ("pcs", "each"), ("piece", "each"), ("pieces", "each"), ("whole", "each"),
    ("cloves", "clove"), ("pinches", "pinch"), ("slices", "slice"), ("cans", "can"), ("tins", "can"), ("tin", "can"),
    ("bunches", "bunch"), ("sprigs", "sprig"), ("sticks", "stick"), ("packets", "packet"), ("packs", "packet"),
    ("pack", "packet"), ("heads", "head"), ("stalks", "stalk"), ("handfuls", "handful"), ("leaves", "leaf"),
];

/// Maps a typed unit ("Tablespoons", "fl oz") to its canonical form. Unknown
/// units come back lower-cased and trimmed.
pub fn normalize(u: &str) -> String {
    let t = u.trim();
    let u = t.strip_suffix('.').unwrap_or(t).trim().to_lowercase();
    ALIASES.iter().find(|(a, _)| *a == u).map(|(_, c)| (*c).to_string()).unwrap_or(u)
}

fn lookup(u: &str) -> Option<(Dimension, f64)> {
    TABLE.iter().find(|(n, _, _)| *n == u).map(|(_, d, f)| (*d, *f))
}

pub fn dimension_of(u: &str) -> Dimension {
    lookup(&normalize(u)).map_or(Dimension::Other, |(d, _)| d)
}

/// The convertible units, for editors and pickers.
pub fn known() -> impl Iterator<Item = &'static str> {
    TABLE.iter().map(|(n, _, _)| *n)
}

/// Returns `qty` expressed in unit `to`. `density` is grams per millilitre and
/// is consulted only when the units differ in dimension.
pub fn convert(qty: f64, from: &str, to: &str, density: Option<f64>) -> Result<f64, ConvertError> {
    let (f, t) = (normalize(from), normalize(to));
    if f == t {
        return Ok(qty);
    }
    let (Some((fd, ff)), Some((td, tf))) = (lookup(&f), lookup(&t)) else {
        return Err(ConvertError::Incompatible);
    };
    let mut base = qty * ff;
    if fd != td {
        let d = density.filter(|d| *d > 0.0).ok_or(ConvertError::NoDensity)?;
        if fd == Dimension::Volume {
            base *= d; // ml -> g
        } else {
            base /= d; // g -> ml
        }
    }
    Ok(base / tf)
}

/// The units an amount in `from` can be converted to.
pub fn targets(from: &str, density: Option<f64>) -> Vec<&'static str> {
    let from = normalize(from);
    let Some((fd, _)) = lookup(&from) else { return vec![] };
    let has_density = density.is_some_and(|d| d > 0.0);
    TABLE
        .iter()
        .filter(|(n, d, _)| *n != from && (*d == fd || has_density))
        .map(|(n, _, _)| *n)
        .collect()
}

/// Prints an amount without float noise: 2, 0.5, 1.25, 1200.
pub fn format(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let p = if v.abs() >= 100.0 { 0 } else if v.abs() >= 10.0 { 1 } else { 2 };
    let mut s = format!("{v:.p$}");
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if s.is_empty() || s == "-0" { "0".into() } else { s }
}

const FRACTIONS: &[(char, f64)] = &[
    ('½', 0.5), ('⅓', 1.0 / 3.0), ('⅔', 2.0 / 3.0), ('¼', 0.25), ('¾', 0.75),
    ('⅛', 0.125), ('⅜', 0.375), ('⅝', 0.625), ('⅞', 0.875),
];

/// Reads "2", "1.5", "1/2", "1 1/2" and "1½".
pub fn parse_amount(s: &str) -> Option<f64> {
    let mut s = s.trim().replace(',', ".");
    let mut total = 0.0;
    let mut seen = false;
    for (sym, v) in FRACTIONS {
        if s.contains(*sym) {
            total += v;
            seen = true;
            s = s.replace(*sym, " ");
        }
    }
    for part in s.split_whitespace() {
        if let Some((n, d)) = part.split_once('/') {
            let (n, d): (f64, f64) = (n.parse().ok()?, d.parse().ok()?);
            if d == 0.0 {
                return None;
            }
            total += n / d;
        } else {
            total += part.parse::<f64>().ok()?;
        }
        seen = true;
    }
    (seen && total.is_finite()).then_some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn normalizes_aliases() {
        assert_eq!(normalize(" Tablespoons "), "tbsp");
        assert_eq!(normalize("fl oz"), "floz");
        assert_eq!(normalize("tsp."), "tsp");
        assert_eq!(normalize("Bunch"), "bunch");
        assert_eq!(normalize("cloves"), "clove");
    }

    #[test]
    fn converts_within_dimension() {
        assert!(close(convert(1.0, "kg", "g", None).unwrap(), 1000.0));
        assert!(close(convert(3.0, "tsp", "tbsp", None).unwrap(), 1.0));
        assert!(close(convert(5.0, "each", "Each", None).unwrap(), 5.0));
    }

    #[test]
    fn converts_across_dimension_with_density() {
        assert!(close(convert(100.0, "ml", "g", Some(0.5)).unwrap(), 50.0));
        assert!(close(convert(50.0, "g", "ml", Some(0.5)).unwrap(), 100.0));
        assert_eq!(convert(1.0, "cup", "g", None), Err(ConvertError::NoDensity));
        assert_eq!(convert(1.0, "each", "g", Some(1.0)), Err(ConvertError::Incompatible));
    }

    #[test]
    fn lists_targets() {
        assert!(targets("g", None).contains(&"kg"));
        assert!(!targets("g", None).contains(&"ml"));
        assert!(targets("g", Some(1.0)).contains(&"ml"));
        assert!(targets("each", Some(1.0)).is_empty());
    }

    #[test]
    fn formats_amounts() {
        assert_eq!(format(2.0), "2");
        assert_eq!(format(0.5), "0.5");
        assert_eq!(format(1.25), "1.25");
        assert_eq!(format(12.34), "12.3");
        assert_eq!(format(1200.4), "1200");
        assert_eq!(format(-0.0001), "0");
        assert_eq!(format(f64::NAN), "0");
    }

    #[test]
    fn parses_amounts() {
        assert_eq!(parse_amount("2"), Some(2.0));
        assert_eq!(parse_amount("1,5"), Some(1.5));
        assert_eq!(parse_amount("1/2"), Some(0.5));
        assert_eq!(parse_amount("1 1/2"), Some(1.5));
        assert_eq!(parse_amount("1½"), Some(1.5));
        assert_eq!(parse_amount(""), None);
        assert_eq!(parse_amount("1/0"), None);
        assert_eq!(parse_amount("abc"), None);
    }
}
