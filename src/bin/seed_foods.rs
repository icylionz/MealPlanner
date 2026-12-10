//! Enriches the Starter Template with raw ingredients from the UK CoFID 2021
//! dataset. Households created afterwards start with them. Idempotent: foods
//! already in the template, by name, are left alone.
//!
//!     seed-foods                  download from gov.uk and seed
//!     seed-foods -file cofid.xlsx
//!     seed-foods -dry-run         parse and report without writing

use anyhow::{Context, bail};
use mealplanner::{cofid, config};

const USAGE: &str = "usage: seed-foods [-file cofid.xlsx] [-url URL] [-dry-run]";

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("seed-foods: {e:#}");
        std::process::exit(1);
    }
}

async fn run() -> anyhow::Result<()> {
    let (mut file, mut url, mut dry) = (None, cofid::DATASET_URL.to_string(), false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.trim_start_matches('-') {
            "file" => file = Some(args.next().context(USAGE)?),
            "url" => url = args.next().context(USAGE)?,
            "dry-run" => dry = true,
            "h" | "help" => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => bail!("unknown argument {a:?}\n{USAGE}"),
        }
    }

    let data = match &file {
        Some(path) => std::fs::read(path).with_context(|| format!("read {path}"))?,
        None => {
            println!("downloading {url}");
            cofid::fetch(&url).await?
        }
    };
    let all = cofid::parse(&data)?;
    let seeds = cofid::select(&all);
    println!("parsed {} foods, {} raw ingredients", all.len(), seeds.len());
    if dry {
        return Ok(());
    }

    config::load_dotenv(".env");
    let dsn = std::env::var("DATABASE_URL").ok().filter(|s| !s.is_empty()).context("DATABASE_URL is required")?;
    let db = mealplanner::connect(&dsn).await?;
    let added = cofid::seed(&db, &seeds).await?;
    println!("added {added} foods to the Starter Template ({} already there)", seeds.len() - added);
    Ok(())
}
