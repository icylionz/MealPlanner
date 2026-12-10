//! Reads the UK Composition of Foods Integrated Dataset (CoFID 2021)
//! workbook and picks out raw ingredients for the Starter Template.

use std::collections::HashSet;
use std::io::Cursor;
use std::time::Duration;

use anyhow::{Context, bail};
use calamine::{Reader, Xlsx, open_workbook_from_rs};
use sqlx::PgPool;

use crate::store::households::TEMPLATE_ID;

/// The CoFID 2021 workbook published on gov.uk.
pub const DATASET_URL: &str = "https://assets.publishing.service.gov.uk/media/60538b91e90e07527df82ae4/McCance_Widdowsons_Composition_of_Foods_Integrated_Dataset_2021..xlsx";

const SHEET: &str = "1.3 Proximates";
const MAX_DOWNLOAD: usize = 64 << 20;

/// One row of the dataset.
#[derive(Clone, Debug, PartialEq)]
pub struct Food {
    pub code: String,
    pub name: String,
    pub group: String,
}

/// A raw ingredient ready for the catalog.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seed {
    pub name: String,
    /// The dataset's own name, kept searchable.
    pub alias: String,
    pub tag: String,
}

/// Downloads the workbook.
pub async fn fetch(url: &str) -> anyhow::Result<Vec<u8>> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(120)).build()?;
    let res = client.get(url).send().await?.error_for_status().context("download")?;
    let body = res.bytes().await?;
    if body.len() > MAX_DOWNLOAD {
        bail!("download is larger than {} MB", MAX_DOWNLOAD >> 20);
    }
    Ok(body.to_vec())
}

/// Every food row of the Proximates sheet.
pub fn parse(xlsx: &[u8]) -> anyhow::Result<Vec<Food>> {
    let mut wb: Xlsx<_> = open_workbook_from_rs(Cursor::new(xlsx)).context("not an xlsx file")?;
    let sheet = wb.sheet_names().into_iter().find(|n| n.trim() == SHEET).with_context(|| format!("sheet {SHEET:?} not found"))?;
    let range = wb.worksheet_range(&sheet)?;
    let off = range.start().map_or(0, |s| s.1 as usize);
    let rows = range.rows().map(|r| {
        let col = |c: usize| c.checked_sub(off).and_then(|i| r.get(i)).map(|d| d.to_string()).unwrap_or_default();
        [col(0), col(1), col(3)]
    });
    let out = parse_rows(rows);
    if out.is_empty() {
        bail!("sheet {SHEET:?} has no food rows");
    }
    Ok(out)
}

/// Keeps rows whose column A is a food code ("13-145") and B a name; D is the group.
pub fn parse_rows(rows: impl IntoIterator<Item = [String; 3]>) -> Vec<Food> {
    rows.into_iter()
        .filter_map(|[a, b, d]| {
            let (code, name) = (a.trim(), b.trim());
            let ok = code.split_once('-').is_some_and(|(x, y)| {
                x.len() == 2 && (3..=5).contains(&y.len()) && (x.chars().chain(y.chars())).all(|c| c.is_ascii_digit())
            });
            (ok && !name.is_empty()).then(|| Food { code: code.into(), name: name.into(), group: d.trim().into() })
        })
        .collect()
}

fn group_tag(group: &str) -> &'static str {
    match group.chars().next().map(|c| c.to_ascii_uppercase()) {
        Some('A') => "cereals",
        Some('B') => "dairy",
        Some('C') => "eggs",
        Some('D') => "vegetables",
        Some('F') => "fruit",
        Some('G') => "nuts and seeds",
        Some('H') => "herbs and spices",
        Some('J') => "fish",
        Some('M') => "meat",
        Some('O') => "fats and oils",
        Some('S') => "sugars",
        _ => "",
    }
}

/// Keeps raw ingredients and tidies their names: "Onions, raw" becomes
/// "Onions", with the dataset name kept as an alias. Names repeat after
/// tidying; the first wins.
pub fn select(all: &[Food]) -> Vec<Seed> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for f in all {
        let lower = f.name.to_lowercase();
        if !lower.contains(", raw") && !lower.ends_with(" raw") {
            continue;
        }
        let mut name = f.name.clone();
        for cut in [", raw", " raw"] {
            if let Some(i) = name.to_ascii_lowercase().find(cut) {
                name.replace_range(i..i + cut.len(), "");
            }
        }
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let name = name.trim_matches([' ', ',']).to_string();
        if name.is_empty() || !seen.insert(name.to_lowercase()) {
            continue;
        }
        let alias = if name.eq_ignore_ascii_case(&f.name) { String::new() } else { f.name.clone() };
        out.push(Seed { tag: group_tag(&f.group).into(), name, alias });
    }
    out
}

/// Adds seeds the Starter Template doesn't have yet, by name. Returns how
/// many were added.
pub async fn seed(db: &PgPool, seeds: &[Seed]) -> anyhow::Result<usize> {
    let mut tx = db.begin().await?;
    let have: HashSet<String> = crate::store::foods::list(&mut *tx, TEMPLATE_ID).await?.into_iter().map(|f| f.name.to_lowercase()).collect();
    let mut added = 0;
    for s in seeds.iter().filter(|s| !have.contains(&s.name.to_lowercase())) {
        let id: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO foods (household_id, name, servings, default_unit, density_source) VALUES ($1, $2, 1, 'g', 'none') RETURNING id",
        )
        .bind(TEMPLATE_ID)
        .bind(&s.name)
        .fetch_one(&mut *tx)
        .await?;
        if !s.alias.is_empty() {
            sqlx::query("INSERT INTO food_aliases (food_id, alias) VALUES ($1, $2)").bind(id).bind(&s.alias).execute(&mut *tx).await?;
        }
        if !s.tag.is_empty() {
            sqlx::query("INSERT INTO food_tags (food_id, tag) VALUES ($1, $2) ON CONFLICT DO NOTHING").bind(id).bind(&s.tag).execute(&mut *tx).await?;
        }
        added += 1;
    }
    tx.commit().await?;
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(a: &str, b: &str, d: &str) -> [String; 3] {
        [a.into(), b.into(), d.into()]
    }

    #[test]
    fn parses_and_selects() {
        let foods = parse_rows([
            row("Food Code", "Food Name", "Group"),
            row("13-145", "Onions, raw", "DG"),
            row("13-146", "Onions, boiled", "DG"),
            row("18-001", "Beef, mince, raw", "MAC"),
            row("1-2", "Bad code, raw", "DG"),
            row("13-147", "", "DG"),
        ]);
        assert_eq!(foods.len(), 3);
        assert_eq!(foods[0], Food { code: "13-145".into(), name: "Onions, raw".into(), group: "DG".into() });
        let seeds = select(&foods);
        assert_eq!(seeds.len(), 2);
        assert_eq!(seeds[0], Seed { name: "Onions".into(), alias: "Onions, raw".into(), tag: "vegetables".into() });
        assert_eq!(seeds[1].name, "Beef, mince");
        assert_eq!(seeds[1].tag, "meat");
    }

    #[test]
    fn first_tidied_name_wins() {
        let seeds = select(&parse_rows([row("11-001", "Apples, raw", "FA"), row("11-002", "Apples raw", "F")]));
        assert_eq!(seeds, vec![Seed { name: "Apples".into(), alias: "Apples, raw".into(), tag: "fruit".into() }]);
    }

    #[test]
    fn rejects_other_files() {
        assert!(parse(b"not a zip").is_err());
    }
}
