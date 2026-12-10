//! Household lifecycle: create, join, invites, members, ownership.

use chrono::{TimeDelta, Utc};
use rand::Rng;
use sqlx::PgPool;
use uuid::Uuid;

use super::{Error, Metrics, Result, initials, invalid};
use crate::store::accounts::Account;
use crate::store::households::{self as store, Invite, MemberRow};

const MEMBER_COLOURS: i64 = 8;
const INVITE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

/// Creates a household owned by `account`, seeded from the Starter Template.
pub async fn create(db: &PgPool, account: &Account, name: &str) -> Result<Uuid> {
    let name = name.trim();
    if name.is_empty() {
        return invalid("Give your household a name");
    }
    let mut tx = db.begin().await?;
    let id = store::create(&mut *tx, name).await?;
    store::create_member(&mut *tx, id, account.id, "owner", &initials(&account.name), "1").await?;
    store::clone_template(&mut tx, id).await?;
    tx.commit().await?;
    Ok(id)
}

/// Accepts an invite code, or a pasted invite link.
pub async fn join(db: &PgPool, metrics: &Metrics, account: &Account, code: &str) -> Result<Uuid> {
    let mut code = code.trim();
    if let Some(i) = code.rfind("/join/") {
        code = &code[i + "/join/".len()..];
    }
    let mut tx = db.begin().await?;
    let Some(hh) = store::use_invite(&mut *tx, code).await? else {
        return invalid("That invite isn't valid any more. Ask for a new one");
    };
    if store::member(&mut *tx, hh, account.id).await?.is_some() {
        return invalid("You're already in that household");
    }
    let n = store::count_members(&mut *tx, hh).await?;
    let colour = (n % MEMBER_COLOURS + 1).to_string();
    store::create_member(&mut *tx, hh, account.id, "member", &initials(&account.name), &colour).await?;
    tx.commit().await?;
    metrics.inc("invite_acceptances_total");
    Ok(hh)
}

pub async fn members(db: &PgPool, hh: Uuid) -> Result<Vec<MemberRow>> {
    Ok(store::members(db, hh).await?)
}

pub async fn invites(db: &PgPool, hh: Uuid) -> Result<Vec<Invite>> {
    Ok(store::invites(db, hh).await?)
}

pub async fn rename(db: &PgPool, hh: Uuid, name: &str) -> Result<()> {
    let name = name.trim();
    if name.is_empty() {
        return invalid("Give your household a name");
    }
    Ok(store::rename(db, hh, name).await?)
}

pub fn invite_code() -> String {
    let mut rng = rand::thread_rng();
    (0..10).map(|_| INVITE_ALPHABET[rng.gen_range(0..INVITE_ALPHABET.len())] as char).collect()
}

pub async fn create_invite(db: &PgPool, hh: Uuid, actor: Uuid, days: i64, max_uses: i32) -> Result<()> {
    if !(1..=90).contains(&days) {
        return invalid("Choose between 1 and 90 days");
    }
    if max_uses < 0 {
        return invalid("Uses can't be negative");
    }
    let expires = Utc::now() + TimeDelta::days(days);
    let max = (max_uses > 0).then_some(max_uses);
    Ok(store::create_invite(db, hh, &invite_code(), expires, max, actor).await?)
}

pub async fn revoke_invite(db: &PgPool, hh: Uuid, invite: Uuid) -> Result<()> {
    Ok(store::revoke_invite(db, hh, invite).await?)
}

/// Removes a non-owner member; their sessions drop this household at once.
pub async fn remove_member(db: &PgPool, hh: Uuid, member: Uuid) -> Result<()> {
    let mut tx = db.begin().await?;
    let account = store::delete_member(&mut *tx, hh, member).await?.ok_or(Error::NotFound)?;
    store::clear_sessions_household(&mut *tx, account, hh).await?;
    tx.commit().await?;
    Ok(())
}

/// Promotes `target` to owner and demotes `current` to member.
pub async fn transfer_ownership(db: &PgPool, hh: Uuid, current: Uuid, target: Uuid) -> Result<()> {
    if current == target {
        return invalid("You're already the owner");
    }
    let mut tx = db.begin().await?;
    if store::set_role(&mut *tx, hh, target, "owner").await? == 0 {
        return Err(Error::NotFound);
    }
    store::set_role(&mut *tx, hh, current, "member").await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn invite_codes_use_unambiguous_alphabet() {
        let c = super::invite_code();
        assert_eq!(c.len(), 10);
        assert!(c.bytes().all(|b| super::INVITE_ALPHABET.contains(&b)));
    }
}
