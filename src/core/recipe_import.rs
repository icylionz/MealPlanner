//! Recipe import from a public page: fetch it safely, find the schema.org
//! Recipe in its JSON-LD and map it onto a `FoodInput` for the owner to review.

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use scraper::{Html, Selector};
use serde_json::Value;
use url::{Host, Url};

use super::foods::{FoodInput, LineInput};
use super::{Error, Metrics, Result};
use crate::units::{self, Dimension};

const MAX_BYTES: usize = 4 << 20;

/// Fetches `raw` and returns the mapped recipe, unsaved.
pub async fn fetch(metrics: &Metrics, raw: &str) -> Result<FoodInput> {
    let res = fetch_inner(raw.trim()).await;
    if let Err(e) = &res {
        metrics.inc("import_failures_total{kind=\"url\"}");
        tracing::warn!(url = raw, error = %e, "recipe import failed");
    }
    res
}

async fn fetch_inner(raw: &str) -> Result<FoodInput> {
    let bad_link = || Error::Invalid("Paste a full link that starts with http:// or https://.".into());
    let url = Url::parse(raw).map_err(|_| bad_link())?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err(bad_link());
    }
    if !public_host(&url) {
        return Err(unreachable());
    }
    let mut res = client()
        .get(url.clone())
        .header("User-Agent", "Mozilla/5.0 (compatible; HouseholdMeals/1.0; recipe import)")
        .header("Accept", "text/html,application/xhtml+xml")
        .send()
        .await
        .map_err(|_| unreachable())?;
    if !res.status().is_success() {
        return Err(Error::Invalid(format!(
            "That page answered with an error ({}), so there was nothing to read.",
            res.status().as_u16()
        )));
    }
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| Error::Invalid("That page couldn't be read. Try again in a moment.".into()))? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_BYTES {
            return Err(Error::Invalid("That page is too large to read.".into()));
        }
    }
    let mut input = parse_html(&String::from_utf8_lossy(&body)).ok_or_else(|| {
        Error::Invalid("That page doesn't share recipe details in a form Meals can read. You can still add the recipe by hand.".into())
    })?;
    input.source_url = url.to_string();
    input.imported = true;
    Ok(input)
}

fn unreachable() -> Error {
    Error::Invalid("That page couldn't be reached. Check the link and try again.".into())
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .connect_timeout(Duration::from_secs(5))
            .no_proxy()
            .dns_resolver(Arc::new(PublicOnly))
            .redirect(reqwest::redirect::Policy::custom(|a| {
                if a.previous().len() >= 5 {
                    a.error("too many redirects")
                } else if !matches!(a.url().scheme(), "http" | "https") || !public_host(a.url()) {
                    a.error("redirect to a non-public address")
                } else {
                    a.follow()
                }
            }))
            .build()
            .expect("http client")
    })
}

/// Resolves names but drops private, loopback and link-local addresses, so an
/// import link can't reach the server's own network.
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0)).await?.filter(|a| public_ip(a.ip())).collect();
            if addrs.is_empty() {
                return Err(format!("{host} has no public address").into());
            }
            Ok(Box::new(addrs.into_iter()) as Addrs)
        })
    }
}

/// False for IP-literal hosts that are not public (names are checked at resolve time).
fn public_host(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(ip)) => public_ip(IpAddr::V4(ip)),
        Some(Host::Ipv6(ip)) => public_ip(IpAddr::V6(ip)),
        Some(Host::Domain(d)) => !d.eq_ignore_ascii_case("localhost") && !d.to_ascii_lowercase().ends_with(".localhost"),
        None => false,
    }
}

fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_broadcast()
                || v.is_documentation()
                || v.is_unspecified()
                || v.is_multicast()
                || o[0] == 0
                || o[0] >= 240
                || (o[0] == 100 && (64..128).contains(&o[1]))
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || (o[0] == 198 && (18..20).contains(&o[1])))
        }
        IpAddr::V6(v) => {
            if let Some(v4) = v.to_ipv4_mapped() {
                return public_ip(IpAddr::V4(v4));
            }
            let seg = v.segments();
            // IPv4-compatible, NAT64 and 6to4 addresses embed an IPv4 target.
            if seg[..6] == [0; 6] || seg[..6] == [0x64, 0xff9b, 0, 0, 0, 0] || seg[0] == 0x2002 {
                return false;
            }
            let s = seg[0];
            !(v.is_loopback() || v.is_unspecified() || v.is_multicast() || (s & 0xfe00) == 0xfc00 || (s & 0xffc0) == 0xfe80)
        }
    }
}

/// Finds a schema.org Recipe in the page's JSON-LD blocks.
pub fn parse_html(page: &str) -> Option<FoodInput> {
    let doc = Html::parse_document(page);
    let sel = Selector::parse("script").expect("selector");
    doc.select(&sel)
        .filter(|s| s.value().attr("type").is_some_and(|t| t.trim().eq_ignore_ascii_case("application/ld+json")))
        .filter_map(|s| serde_json::from_str::<Value>(&s.text().collect::<String>()).ok())
        .find_map(|v| find_recipe(&v, 0).map(map_recipe))
}

fn find_recipe(v: &Value, depth: usize) -> Option<&Value> {
    if depth > 8 {
        return None;
    }
    match v {
        Value::Array(items) => items.iter().find_map(|e| find_recipe(e, depth + 1)),
        Value::Object(o) => {
            if is_type(o.get("@type"), "Recipe") {
                return Some(v);
            }
            ["@graph", "mainEntity", "mainEntityOfPage"].iter().find_map(|k| o.get(*k).and_then(|e| find_recipe(e, depth + 1)))
        }
        _ => None,
    }
}

fn is_type(v: Option<&Value>, want: &str) -> bool {
    match v {
        Some(Value::String(s)) => s.eq_ignore_ascii_case(want),
        Some(Value::Array(a)) => a.iter().any(|e| e.as_str().is_some_and(|s| s.eq_ignore_ascii_case(want))),
        _ => false,
    }
}

fn map_recipe(r: &Value) -> FoodInput {
    let mut input = FoodInput {
        name: text(&r["name"]),
        description: text(&r["description"]),
        servings: first_number(&r["recipeYield"]).filter(|n| *n > 0.0).unwrap_or(1.0),
        prep_min: iso_minutes(&text(&r["prepTime"])),
        cook_min: iso_minutes(&text(&r["cookTime"])),
        ..Default::default()
    };
    for key in ["recipeCategory", "recipeCuisine", "keywords"] {
        for t in strings_of(&r[key]) {
            for part in t.split(',').map(str::trim) {
                if !part.is_empty() && part.len() <= 30 && input.tags.len() < 8 {
                    input.tags.push(part.to_string());
                }
            }
        }
    }
    input.lines = strings_of(&r["recipeIngredient"]).iter().filter_map(|l| parse_ingredient(l)).collect();
    input.steps = instructions(&r["recipeInstructions"], 0);
    input
}

/// Plain text from a JSON-LD value: tags stripped, entities decoded, spaces collapsed.
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => {
            let plain = if s.contains(['<', '&']) {
                Html::parse_fragment(s).root_element().text().collect::<String>()
            } else {
                s.clone()
            };
            plain.split_whitespace().collect::<Vec<_>>().join(" ")
        }
        Value::Number(n) => n.to_string(),
        Value::Object(o) => {
            let t = o.get("text").map(text).unwrap_or_default();
            if t.is_empty() { o.get("name").map(text).unwrap_or_default() } else { t }
        }
        Value::Array(a) => a.first().map(text).unwrap_or_default(),
        _ => String::new(),
    }
}

fn strings_of(v: &Value) -> Vec<String> {
    match v {
        Value::Array(a) => a.iter().map(text).filter(|s| !s.is_empty()).collect(),
        Value::Null => vec![],
        v => Some(text(v)).filter(|s| !s.is_empty()).into_iter().collect(),
    }
}

fn instructions(v: &Value, depth: usize) -> Vec<String> {
    if depth > 4 {
        return vec![];
    }
    match v {
        Value::String(s) => s.lines().map(|l| text(&Value::String(l.into()))).filter(|s| !s.is_empty()).collect(),
        Value::Array(a) => a.iter().flat_map(|e| instructions(e, depth + 1)).collect(),
        Value::Object(o) if is_type(o.get("@type"), "HowToSection") || o.contains_key("itemListElement") => {
            instructions(&v["itemListElement"], depth + 1)
        }
        Value::Object(_) => Some(text(v)).filter(|s| !s.is_empty()).into_iter().collect(),
        _ => vec![],
    }
}

/// The first number in a yield like 4, "4 servings", "Serves 4-6" or ["4", "4 servings"].
fn first_number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let start = s.find(|c: char| c.is_ascii_digit())?;
            let rest = &s[start..];
            let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(rest.len());
            rest[..end].trim_end_matches(['.', ',']).replace(',', ".").parse().ok()
        }
        Value::Array(a) => a.iter().find_map(|e| first_number(e).filter(|n| *n > 0.0)),
        _ => None,
    }
}

/// Minutes in an ISO 8601 duration such as PT1H30M or P1DT2H; 0 if unreadable.
pub fn iso_minutes(s: &str) -> i32 {
    let s = s.trim().to_ascii_uppercase();
    let Some(rest) = s.strip_prefix('P') else { return 0 };
    let (mut total, mut num, mut in_time) = (0.0, String::new(), false);
    for c in rest.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' | '.' => num.push(c),
            _ => {
                let Ok(n) = num.parse::<f64>() else { return 0 };
                num.clear();
                total += n * match (c, in_time) {
                    ('W', false) => 7.0 * 1440.0,
                    ('D', false) => 1440.0,
                    ('H', true) => 60.0,
                    ('M', true) => 1.0,
                    ('S', true) => 1.0 / 60.0,
                    _ => return 0,
                };
            }
        }
    }
    if num.is_empty() { total.round() as i32 } else { 0 }
}

const COUNTABLE: &[&str] =
    &["clove", "pinch", "slice", "can", "bunch", "sprig", "stick", "packet", "head", "stalk", "handful", "each", "leaf"];

fn is_unit(word: &str) -> Option<String> {
    let u = units::normalize(word);
    (units::dimension_of(&u) != Dimension::Other || COUNTABLE.contains(&u.as_str())).then_some(u)
}

fn is_amount(word: &str) -> bool {
    !word.is_empty()
        && word.chars().any(|c| c.is_ascii_digit() || "½⅓⅔¼¾⅛⅜⅝⅞".contains(c))
        && word.chars().all(|c| c.is_ascii_digit() || "./,½⅓⅔¼¾⅛⅜⅝⅞".contains(c))
}

/// Splits "2 cups flour, sifted" into amount, unit, name and variant. Lines
/// without a leading amount count as one of the thing.
pub fn parse_ingredient(line: &str) -> Option<LineInput> {
    // Parenthesised notes become part of the variant.
    let (mut rest, mut notes) = (String::new(), vec![]);
    let mut depth = 0;
    let mut note = String::new();
    for c in line.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    notes.push(note.trim().to_string());
                    note.clear();
                }
            }
            _ if depth > 0 => note.push(c),
            _ => rest.push(c),
        }
    }
    notes.retain(|n| !n.is_empty());

    let mut words: Vec<String> = rest.split_whitespace().map(str::to_string).collect();
    // "400g flour": split a number glued to its unit.
    if let Some(first) = words.first().cloned()
        && let Some(i) = first.find(|c: char| c.is_alphabetic())
        && i > 0
        && is_amount(&first[..i])
        && is_unit(&first[i..]).is_some()
    {
        words.splice(0..1, [first[..i].to_string(), first[i..].to_string()]);
    }
    let mut amount = 1.0;
    let mut taken = 0;
    // A range "1-2" or "1 to 2" keeps the lower bound.
    if let Some(first) = words.first()
        && let Some((lo, _)) = first.split_once(['-', '–']).filter(|(lo, hi)| is_amount(lo) && is_amount(hi))
        && let Some(a) = units::parse_amount(lo)
    {
        amount = a;
        taken = 1;
    }
    if taken == 0 {
        let n = words.iter().take(2).take_while(|w| is_amount(w)).count();
        if let Some(a) = (n > 0).then(|| units::parse_amount(&words[..n].join(" "))).flatten().filter(|a| *a > 0.0) {
            amount = a;
            taken = n;
            if words.len() > taken + 1 && matches!(words[taken].as_str(), "-" | "–" | "to") && is_amount(&words[taken + 1]) {
                taken += 2;
            }
        }
    }
    words.drain(..taken);

    let mut unit = String::new();
    if words.len() > 1 {
        let two = words.get(..2).map(|w| w.join(" "));
        if let Some(u) = two.filter(|_| words.len() > 2).and_then(|t| is_unit(&t)).filter(|u| u == "floz") {
            unit = u;
            words.drain(..2);
        } else if let Some(u) = is_unit(words[0].trim_end_matches('.')) {
            unit = u;
            words.remove(0);
        }
        if !unit.is_empty() && words.len() > 1 && words[0].eq_ignore_ascii_case("of") {
            words.remove(0);
        }
    }
    let mut name = words.join(" ");
    if let Some((head, tail)) = name.split_once(',') {
        notes.insert(0, tail.trim().to_string());
        name = head.trim().to_string();
    }
    notes.retain(|n| !n.is_empty());
    let mut chars = name.trim().chars();
    let name: String = chars.next().map(|c| c.to_uppercase().chain(chars).collect())?;
    Some(LineInput { amount, unit, name, variant: notes.join(", ") })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(s: &str) -> (f64, String, String, String) {
        let l = parse_ingredient(s).unwrap();
        (l.amount, l.unit, l.name, l.variant)
    }

    #[test]
    fn parses_ingredient_lines() {
        assert_eq!(line("2 cups flour, sifted"), (2.0, "cup".into(), "Flour".into(), "sifted".into()));
        assert_eq!(line("1 1/2 tbsp olive oil"), (1.5, "tbsp".into(), "Olive oil".into(), String::new()));
        assert_eq!(line("½ tsp salt"), (0.5, "tsp".into(), "Salt".into(), String::new()));
        assert_eq!(line("3 cloves garlic (minced)"), (3.0, "clove".into(), "Garlic".into(), "minced".into()));
        assert_eq!(line("400g canned tomatoes"), (400.0, "g".into(), "Canned tomatoes".into(), String::new()));
        assert_eq!(line("1-2 tbsp. of honey"), (1.0, "tbsp".into(), "Honey".into(), String::new()));
        assert_eq!(line("2 to 3 eggs"), (2.0, String::new(), "Eggs".into(), String::new()));
        assert_eq!(line("8 fl oz milk"), (8.0, "floz".into(), "Milk".into(), String::new()));
        assert_eq!(line("salt and pepper, to taste"), (1.0, String::new(), "Salt and pepper".into(), "to taste".into()));
        assert!(parse_ingredient("  ").is_none());
        assert!(parse_ingredient("(optional)").is_none());
    }

    #[test]
    fn reads_iso_durations() {
        assert_eq!(iso_minutes("PT1H30M"), 90);
        assert_eq!(iso_minutes("PT45M"), 45);
        assert_eq!(iso_minutes("P1DT2H"), 1560);
        assert_eq!(iso_minutes("pt20m30s"), 21);
        assert_eq!(iso_minutes("PT0.5H"), 30);
        assert_eq!(iso_minutes("20 minutes"), 0);
        assert_eq!(iso_minutes(""), 0);
    }

    #[test]
    fn reads_yields() {
        let n = |v: Value| first_number(&v);
        assert_eq!(n(serde_json::json!(4)), Some(4.0));
        assert_eq!(n(serde_json::json!("Serves 4-6")), Some(4.0));
        assert_eq!(n(serde_json::json!(["", "6 servings"])), Some(6.0));
        assert_eq!(n(serde_json::json!("2.5 cups")), Some(2.5));
        assert_eq!(n(serde_json::json!("a loaf")), None);
    }

    #[test]
    fn finds_recipe_in_graph_with_sections() {
        let page = r#"<html><head>
            <script type="application/ld+json">{"@type":"WebSite","name":"Blog"}</script>
            <script type="application/ld+json">{"@context":"https://schema.org","@graph":[
              {"@type":"WebPage","name":"x"},
              {"@type":["Recipe","Thing"],"name":"Tomato &amp; basil soup",
               "description":"<p>Bright and <b>quick</b>.</p>",
               "recipeYield":["4","4 bowls"],"prepTime":"PT15M","cookTime":"PT1H",
               "recipeCategory":"Soup","keywords":"vegetarian, quick",
               "recipeIngredient":["2 cups tomatoes, chopped","1 onion"],
               "recipeInstructions":[
                 {"@type":"HowToSection","name":"Base","itemListElement":[
                   {"@type":"HowToStep","text":"Chop the onion."},
                   {"@type":"HowToStep","text":"Soften it."}]},
                 {"@type":"HowToStep","text":"Add tomatoes."}]}
            ]}</script></head><body></body></html>"#;
        let r = parse_html(page).unwrap();
        assert_eq!(r.name, "Tomato & basil soup");
        assert_eq!(r.description, "Bright and quick.");
        assert_eq!((r.servings, r.prep_min, r.cook_min), (4.0, 15, 60));
        assert_eq!(r.tags, vec!["Soup", "vegetarian", "quick"]);
        assert_eq!(r.lines.len(), 2);
        assert_eq!(r.lines[0].variant, "chopped");
        assert_eq!(r.lines[1], LineInput { amount: 1.0, unit: String::new(), name: "Onion".into(), variant: String::new() });
        assert_eq!(r.steps, vec!["Chop the onion.", "Soften it.", "Add tomatoes."]);
    }

    #[test]
    fn reads_string_instructions_and_rejects_pages_without_recipe() {
        let page = r#"<script type="application/ld+json">[{"@type":"Recipe","name":"Toast",
            "recipeInstructions":"Toast the bread.\nButter it."}]</script>"#;
        assert_eq!(parse_html(page).unwrap().steps, vec!["Toast the bread.", "Butter it."]);
        assert!(parse_html("<p>No recipe here</p>").is_none());
        assert!(parse_html(r#"<script type="application/ld+json">{not json</script>"#).is_none());
    }

    #[test]
    fn blocks_private_addresses() {
        for ip in ["127.0.0.1", "10.1.2.3", "192.168.0.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "::1", "fd00::1", "fe80::1", "::ffff:127.0.0.1"] {
            assert!(!public_ip(ip.parse().unwrap()), "{ip}");
        }
        assert!(public_ip("93.184.216.34".parse().unwrap()));
        assert!(!public_host(&Url::parse("http://localhost:8080/").unwrap()));
        assert!(!public_host(&Url::parse("http://[::1]/").unwrap()));
    }
}
