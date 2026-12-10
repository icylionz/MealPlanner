//! Environment-driven configuration, loaded from `.env` locally.

use std::time::Duration;

use anyhow::{Context, bail};
use chrono_tz::Tz;
use ipnet::IpNet;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub base_path: String,
    pub database_url: String,
    pub session_cookie_name: String,
    pub session_secret: String,
    pub app_env: String,
    pub timezone: Tz,
    pub trusted_proxies: Vec<IpNet>,
    pub login_throttle_threshold: usize,
    pub login_throttle_window: Duration,
    pub login_throttle_block: Duration,
}

impl Config {
    pub fn production(&self) -> bool {
        self.app_env == "production"
    }

    pub fn load() -> anyhow::Result<Self> {
        let app_env = env("APP_ENV", "development");
        let mut session_secret = std::env::var("SESSION_SECRET").unwrap_or_default();
        if session_secret.is_empty() {
            if app_env == "production" {
                bail!("SESSION_SECRET is required in production");
            }
            session_secret = "dev-insecure-secret".into();
        }
        let database_url = std::env::var("DATABASE_URL").unwrap_or_default();
        if database_url.is_empty() {
            bail!("DATABASE_URL is required");
        }
        let trusted_proxies = std::env::var("TRUSTED_PROXY_CIDRS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.parse::<IpNet>().with_context(|| format!("TRUSTED_PROXY_CIDRS: {s}")))
            .collect::<anyhow::Result<_>>()?;
        Ok(Config {
            port: env("PORT", "8080").parse().context("PORT")?,
            base_path: normalize_base_path(&std::env::var("BASE_PATH").unwrap_or_default()),
            database_url,
            session_cookie_name: env("SESSION_COOKIE_NAME", "mealplanner_session"),
            session_secret,
            app_env,
            timezone: env("APP_TIMEZONE", "UTC").parse().map_err(|e| anyhow::anyhow!("APP_TIMEZONE: {e}"))?,
            trusted_proxies,
            login_throttle_threshold: env("LOGIN_THROTTLE_THRESHOLD", "5").parse().context("LOGIN_THROTTLE_THRESHOLD")?,
            login_throttle_window: parse_duration(&env("LOGIN_THROTTLE_WINDOW", "10m")).context("LOGIN_THROTTLE_WINDOW")?,
            login_throttle_block: parse_duration(&env("LOGIN_THROTTLE_BLOCK_DURATION", "15m"))
                .context("LOGIN_THROTTLE_BLOCK_DURATION")?,
        })
    }

    /// A config for tests: root mount, UTC, permissive throttle.
    pub fn test(database_url: &str) -> Self {
        Config {
            port: 0,
            base_path: String::new(),
            database_url: database_url.into(),
            session_cookie_name: "mp_test".into(),
            session_secret: "test-secret".into(),
            app_env: "test".into(),
            timezone: chrono_tz::UTC,
            trusted_proxies: vec![],
            login_throttle_threshold: 5,
            login_throttle_window: Duration::from_secs(600),
            login_throttle_block: Duration::from_secs(900),
        }
    }
}

/// Reads KEY=VALUE lines into the environment without overriding set values.
pub fn load_dotenv(path: &str) {
    let Ok(text) = std::fs::read_to_string(path) else { return };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let k = k.trim();
        if std::env::var_os(k).is_none() {
            // SAFETY: called once at startup before any threads are spawned.
            unsafe { std::env::set_var(k, v.trim().trim_matches(['"', '\''])) };
        }
    }
}

fn env(k: &str, def: &str) -> String {
    std::env::var(k).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| def.into())
}

pub fn normalize_base_path(p: &str) -> String {
    let p = p.trim().trim_matches('/');
    if p.is_empty() { String::new() } else { format!("/{p}") }
}

/// Parses Go-style durations such as `10m`, `90s`, `1h30m`.
pub fn parse_duration(s: &str) -> anyhow::Result<Duration> {
    let mut total = 0u64;
    let mut num = String::new();
    for ch in s.trim().chars() {
        if ch.is_ascii_digit() {
            num.push(ch);
            continue;
        }
        let n: u64 = num.parse().with_context(|| format!("bad duration {s:?}"))?;
        num.clear();
        total += match ch {
            'h' => n * 3600,
            'm' => n * 60,
            's' => n,
            _ => bail!("bad duration {s:?}"),
        };
    }
    if !num.is_empty() {
        bail!("bad duration {s:?}: missing unit");
    }
    Ok(Duration::from_secs(total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_path_is_normalized() {
        assert_eq!(normalize_base_path(""), "");
        assert_eq!(normalize_base_path("/"), "");
        assert_eq!(normalize_base_path("meals/"), "/meals");
        assert_eq!(normalize_base_path(" /a/b/ "), "/a/b");
    }

    #[test]
    fn durations_parse() {
        assert_eq!(parse_duration("10m").unwrap(), Duration::from_secs(600));
        assert_eq!(parse_duration("1h30m").unwrap(), Duration::from_secs(5400));
        assert!(parse_duration("10").is_err());
        assert!(parse_duration("3d").is_err());
    }
}
