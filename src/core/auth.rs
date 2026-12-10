//! Accounts, sessions and the login throttle.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng};
use argon2::Argon2;
use chrono::Utc;
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use super::{Error, Metrics, Result, initials, invalid, is_unique};
use crate::store::accounts::{self, Account};
use crate::store::api_tokens::{self, ApiToken};
use crate::store::households::{self as hh_store, HouseholdRef, Member};

const SESSION_LIFETIME: chrono::TimeDelta = chrono::TimeDelta::days(30);

/// The signed-in caller of a request.
#[derive(Clone, Debug)]
pub struct Identity {
    /// The hashed session key.
    pub token: String,
    pub account: Account,
    pub households: Vec<HouseholdRef>,
    /// Active household; `None` before onboarding.
    pub household: Option<HouseholdRef>,
    pub member: Option<Member>,
    /// Set when the caller authenticated with an API token, not a session.
    pub api_token: Option<Uuid>,
}

impl Identity {
    pub fn owner(&self) -> bool {
        self.household.as_ref().is_some_and(|h| h.role == "owner")
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoginError {
    Bad,
    Throttled,
}

/// Failed-login throttle keyed by IP and by email.
pub struct Throttle {
    threshold: usize,
    window: Duration,
    block: Duration,
    attempts: Mutex<HashMap<String, Attempt>>,
}

#[derive(Default)]
struct Attempt {
    fails: Vec<Instant>,
    blocked_until: Option<Instant>,
}

impl Throttle {
    pub fn new(threshold: usize, window: Duration, block: Duration) -> Self {
        Throttle { threshold: threshold.max(1), window, block, attempts: Mutex::default() }
    }

    fn blocked(&self, keys: &[(String, usize)]) -> bool {
        let now = Instant::now();
        let map = self.attempts.lock().unwrap();
        keys.iter().any(|(k, _)| map.get(k).and_then(|a| a.blocked_until).is_some_and(|t| now < t))
    }

    /// Records a failure against each key; a key blocks once it reaches
    /// `threshold * factor` failures inside the window.
    fn fail(&self, keys: &[(String, usize)]) {
        let now = Instant::now();
        let mut map = self.attempts.lock().unwrap();
        for (k, factor) in keys {
            let a = map.entry(k.clone()).or_default();
            a.fails.retain(|t| now.duration_since(*t) < self.window);
            a.fails.push(now);
            if a.fails.len() >= self.threshold * factor {
                a.blocked_until = Some(now + self.block);
                a.fails.clear();
            }
        }
        if map.len() > 10_000 {
            let window = self.window;
            map.retain(|_, a| {
                a.fails.retain(|t| now.duration_since(*t) < window);
                a.blocked_until.is_some_and(|t| now < t) || !a.fails.is_empty()
            });
        }
    }

    fn clear(&self, key: &str) {
        self.attempts.lock().unwrap().remove(key);
    }
}

pub fn hash_token(raw: &str) -> String {
    hex::encode(Sha256::digest(raw.as_bytes()))
}

/// Longest password accepted; bounds the hashing cost of a request.
const MAX_PASSWORD: usize = 256;

fn hash_password(pw: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default().hash_password(pw.as_bytes(), &salt).map_err(|e| anyhow::anyhow!("hash: {e}"))?.to_string())
}

fn verify_password(pw: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok())
}

/// Argon2 is CPU-heavy: run it off the async workers.
async fn hash_password_blocking(pw: &str) -> Result<String> {
    let pw = pw.to_string();
    tokio::task::spawn_blocking(move || hash_password(&pw)).await.map_err(|e| anyhow::anyhow!(e))?
}

async fn verify_password_blocking(pw: &str, hash: &str) -> bool {
    let (pw, hash) = (pw.to_string(), hash.to_string());
    tokio::task::spawn_blocking(move || verify_password(&pw, &hash)).await.unwrap_or(false)
}

static DUMMY_HASH: LazyLock<String> = LazyLock::new(|| hash_password("not-a-real-password").unwrap());

pub fn normalize_email(s: &str) -> Result<String> {
    let s = s.trim();
    let ok = s.len() <= 254
        && !s.chars().any(char::is_whitespace)
        && s.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.') && !domain.contains('@')
        });
    if !ok {
        return invalid("Enter a valid email address");
    }
    Ok(s.to_lowercase())
}

pub async fn signup(db: &PgPool, name: &str, email: &str, password: &str) -> Result<Account> {
    let name = name.trim();
    if name.is_empty() {
        return invalid("Tell us what to call you");
    }
    let email = normalize_email(email)?;
    if password.chars().count() < 8 {
        return invalid("Use a password of at least eight characters");
    }
    if password.chars().count() > MAX_PASSWORD {
        return invalid("Use a password of at most 256 characters");
    }
    let hash = hash_password_blocking(password).await?;
    match accounts::create_account(db, &email, &hash, name).await {
        Err(e) if is_unique(&e) => invalid("That email already has an account. Try signing in"),
        r => Ok(r?),
    }
}

pub async fn login(
    db: &PgPool,
    throttle: &Throttle,
    metrics: &Metrics,
    email: &str,
    password: &str,
    ip: &str,
) -> Result<std::result::Result<Account, LoginError>> {
    let email = email.trim().to_lowercase();
    // Per account, and per address with a higher bar: behind a proxy that
    // hides client addresses, a low per-IP limit would lock everyone out.
    let keys = [(format!("email:{email}"), 1), (format!("ip:{ip}"), 10)];
    if throttle.blocked(&keys) {
        metrics.inc("login_attempts_total{result=\"throttled\"}");
        return Ok(Err(LoginError::Throttled));
    }
    let acc = accounts::account_by_email(db, &email).await?;
    let hash = acc.as_ref().map_or(DUMMY_HASH.as_str(), |a| a.password_hash.as_str());
    let ok = password.len() <= 4 * MAX_PASSWORD && verify_password_blocking(password, hash).await;
    match acc {
        Some(acc) if ok => {
            throttle.clear(&keys[0].0);
            metrics.inc("login_attempts_total{result=\"success\"}");
            Ok(Ok(acc))
        }
        _ => {
            throttle.fail(&keys);
            metrics.inc("login_attempts_total{result=\"failure\"}");
            tracing::warn!(email = %email, ip = %ip, "login failed");
            Ok(Err(LoginError::Bad))
        }
    }
}

/// Starts a session and returns the raw token for the cookie.
pub async fn start_session(db: &PgPool, account: Uuid) -> Result<String> {
    let mut buf = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut buf);
    let raw = hex::encode(buf);
    accounts::delete_expired_sessions(db).await?;
    accounts::create_session(db, &hash_token(&raw), account, Utc::now() + SESSION_LIFETIME).await?;
    Ok(raw)
}

/// Resolves a raw session token into the caller, choosing a default active
/// household when none is set.
pub async fn resolve(db: &PgPool, raw: &str) -> Result<Option<Identity>> {
    if raw.is_empty() {
        return Ok(None);
    }
    let token = hash_token(raw);
    let Some(sess) = accounts::session(db, &token).await? else { return Ok(None) };
    let account = accounts::account(db, sess.account_id).await?;
    let households = hh_store::for_account(db, account.id).await?;
    let mut household = households.iter().find(|h| Some(h.id) == sess.active_household_id).cloned();
    if household.is_none() && !households.is_empty() {
        household = Some(households[0].clone());
        accounts::set_session_household(db, &token, Some(households[0].id)).await?;
    }
    let member = match &household {
        Some(h) => hh_store::member(db, h.id, account.id).await?,
        None => None,
    };
    Ok(Some(Identity { token, account, households, household, member, api_token: None }))
}

/// API tokens are shown once; this prefix makes a leaked one recognisable.
const API_TOKEN_PREFIX: &str = "mp_";
const MAX_API_TOKENS: usize = 20;

/// Creates a named API token and returns the raw value, the only time it is
/// available.
pub async fn create_api_token(db: &PgPool, account: Uuid, name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return invalid("Give the token a name, like the app that will use it");
    }
    if name.chars().count() > 100 {
        return invalid("Use a name of at most 100 characters");
    }
    if api_tokens::list(db, account).await?.len() >= MAX_API_TOKENS {
        return invalid("You have 20 tokens already. Revoke one you no longer use first");
    }
    let mut buf = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut buf);
    let raw = format!("{API_TOKEN_PREFIX}{}", hex::encode(buf));
    api_tokens::create(db, account, name, &hash_token(&raw)).await?;
    Ok(raw)
}

pub async fn api_tokens(db: &PgPool, account: Uuid) -> Result<Vec<ApiToken>> {
    Ok(api_tokens::list(db, account).await?)
}

pub async fn revoke_api_token(db: &PgPool, account: Uuid, id: Uuid) -> Result<()> {
    match api_tokens::delete(db, account, id).await? {
        0 => Err(Error::NotFound),
        _ => Ok(()),
    }
}

/// Resolves a raw API token into the caller, like `resolve` does for sessions.
pub async fn resolve_api_token(db: &PgPool, raw: &str) -> Result<Option<Identity>> {
    if !raw.starts_with(API_TOKEN_PREFIX) {
        return Ok(None);
    }
    let token = hash_token(raw);
    let Some(t) = api_tokens::touch(db, &token).await? else { return Ok(None) };
    let account = accounts::account(db, t.account_id).await?;
    let households = hh_store::for_account(db, account.id).await?;
    let mut household = households.iter().find(|h| Some(h.id) == t.active_household_id).cloned();
    if household.is_none() && !households.is_empty() {
        household = Some(households[0].clone());
        api_tokens::set_household(db, t.id, Some(households[0].id)).await?;
    }
    let member = match &household {
        Some(h) => hh_store::member(db, h.id, account.id).await?,
        None => None,
    };
    Ok(Some(Identity { token, account, households, household, member, api_token: Some(t.id) }))
}

pub async fn logout(db: &PgPool, raw: &str) -> Result<()> {
    Ok(accounts::delete_session(db, &hash_token(raw)).await?)
}

pub async fn switch_household(db: &PgPool, id: &Identity, hh: Uuid) -> Result<()> {
    hh_store::member(db, hh, id.account.id).await?.ok_or(Error::NotFound)?;
    match id.api_token {
        Some(t) => Ok(api_tokens::set_household(db, t, Some(hh)).await?),
        None => Ok(accounts::set_session_household(db, &id.token, Some(hh)).await?),
    }
}

pub async fn update_profile(db: &PgPool, account: Uuid, name: &str, email: &str) -> Result<()> {
    let name = name.trim();
    if name.is_empty() {
        return invalid("Your name can't be empty");
    }
    let email = normalize_email(email)?;
    let mut tx = db.begin().await?;
    if let Err(e) = accounts::update_profile(&mut *tx, account, name, &email).await {
        return if is_unique(&e) { invalid("That email is already used by another account") } else { Err(e.into()) };
    }
    hh_store::update_initials(&mut *tx, account, &initials(name)).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn change_password(db: &PgPool, id: &Identity, current: &str, next: &str) -> Result<()> {
    if current.len() > 4 * MAX_PASSWORD || !verify_password_blocking(current, &id.account.password_hash).await {
        return invalid("That isn't your current password");
    }
    if next.chars().count() < 8 {
        return invalid("Use a new password of at least eight characters");
    }
    if next.chars().count() > MAX_PASSWORD {
        return invalid("Use a password of at most 256 characters");
    }
    let hash = hash_password_blocking(next).await?;
    let mut tx = db.begin().await?;
    accounts::update_password(&mut *tx, id.account.id, &hash).await?;
    accounts::delete_other_sessions(&mut *tx, id.account.id, &id.token).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails_validate() {
        assert_eq!(normalize_email(" Ada@Example.com ").unwrap(), "ada@example.com");
        for bad in ["", "ada", "ada@", "@x.com", "ada@localhost", "a b@x.com", "a@b@c.com", "ada@x."] {
            assert!(normalize_email(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn passwords_round_trip() {
        let h = hash_password("correct horse").unwrap();
        assert!(verify_password("correct horse", &h));
        assert!(!verify_password("wrong", &h));
        assert!(!verify_password("x", "not-a-hash"));
    }

    #[test]
    fn throttle_blocks_after_threshold() {
        let t = Throttle::new(3, Duration::from_secs(60), Duration::from_secs(60));
        let keys = [("email:a".to_string(), 1), ("ip:1".to_string(), 10)];
        t.fail(&keys);
        t.fail(&keys);
        assert!(!t.blocked(&keys));
        t.fail(&keys);
        assert!(t.blocked(&keys));
        assert!(t.blocked(&[("email:a".to_string(), 1)]));
        assert!(!t.blocked(&[("email:b".to_string(), 1), ("ip:1".to_string(), 10)]));
    }
}
