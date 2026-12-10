//! Business logic. Handlers call services here; services own transactions and
//! are the only callers of `crate::store`.

pub mod auth;
pub mod catalog;
pub mod foods;
pub mod grocery;
pub mod households;
pub mod planner;
pub mod prep;
pub mod recipe_import;
pub mod transfer;

use std::collections::BTreeMap;
use std::sync::Mutex;

use chrono::{NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not found")]
    NotFound,
    #[error("forbidden")]
    Forbidden,
    /// A validation failure whose message is safe to show.
    #[error("{0}")]
    Invalid(String),
    /// The record changed since the caller loaded it.
    #[error("edit conflict")]
    Conflict,
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        match e {
            sqlx::Error::RowNotFound => Error::NotFound,
            e => Error::Internal(e.into()),
        }
    }
}

pub fn invalid<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(msg.into()))
}

/// True when a database error is a unique-constraint violation.
pub fn is_unique(e: &sqlx::Error) -> bool {
    e.as_database_error().and_then(|d| d.code()).is_some_and(|c| c == "23505")
}

/// Today's calendar date in the app timezone.
pub fn today(tz: Tz) -> NaiveDate {
    Utc::now().with_timezone(&tz).date_naive()
}

/// Now as a wall-clock time in the app timezone.
pub fn now_time(tz: Tz) -> NaiveTime {
    Utc::now().with_timezone(&tz).time()
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

/// Accepts "HH:MM" only.
pub fn valid_time(s: &str) -> bool {
    s.len() == 5 && NaiveTime::parse_from_str(s, "%H:%M").is_ok()
}

/// Lower-cases and collapses whitespace, for name matching.
pub fn fold(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Up to two upper-case initials from a display name.
pub fn initials(name: &str) -> String {
    let out: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .flat_map(char::to_uppercase)
        .take(2)
        .collect();
    if out.is_empty() { "?".into() } else { out }
}

/// The counters PRD 5.6 asks for, exposed at /metrics.
#[derive(Default)]
pub struct Metrics(Mutex<BTreeMap<String, f64>>);

impl Metrics {
    pub fn add(&self, name: &str, v: f64) {
        *self.0.lock().unwrap().entry(name.into()).or_default() += v;
    }

    pub fn inc(&self, name: &str) {
        self.add(name, 1.0);
    }

    pub fn snapshot(&self) -> BTreeMap<String, f64> {
        self.0.lock().unwrap().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_take_two_words() {
        assert_eq!(initials("ada lovelace byron"), "AL");
        assert_eq!(initials("  "), "?");
        assert_eq!(initials("émile"), "É");
    }

    #[test]
    fn fold_collapses() {
        assert_eq!(fold("  Olive   OIL "), "olive oil");
    }

    #[test]
    fn times_validate() {
        assert!(valid_time("07:30"));
        assert!(!valid_time("7:30"));
        assert!(!valid_time("25:00"));
    }
}
