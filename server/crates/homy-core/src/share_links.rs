//! The rules every share link follows, whatever it opens (files, folders, documents, albums, address
//! books, calendars): its name, its password and how many wrong ones it takes, the grant a right one
//! gives, and whether it still works. A new kind of link uses them, and writes none of its own.

use crate::{Error, Result, auth};
use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

const MIN_PASSWORD: usize = 4;
const MAX_NAME: usize = 100;
/// How many wrong passwords a link takes in a while.
const MAX_GUESSES: usize = 10;
const GUESSES_FOR: Duration = Duration::from_secs(5 * 60);

/// The hash to keep of the password given for a new link; none for a blank one.
pub(crate) fn password_hash(password: Option<&str>) -> Result<Option<String>> {
    let Some(p) = password.map(str::trim).filter(|p| !p.is_empty()) else {
        return Ok(None);
    };
    if p.chars().count() < MIN_PASSWORD {
        return Err(Error::validation(format!(
            "Use at least {MIN_PASSWORD} characters for the password."
        )));
    }
    Ok(Some(auth::hash_password(p)?))
}

/// The name given to a link; none for a blank one, which goes by the name of what it shares.
pub(crate) fn name(name: Option<&str>) -> Result<Option<String>> {
    let Some(n) = name.map(str::trim).filter(|n| !n.is_empty()) else {
        return Ok(None);
    };
    if n.chars().count() > MAX_NAME {
        return Err(Error::validation(format!(
            "Use at most {MAX_NAME} characters for the link's name."
        )));
    }
    Ok(Some(n.to_string()))
}

/// A link's last day, which must be ahead.
pub(crate) fn check_expiry(expires_at: Option<DateTime<Utc>>) -> Result<()> {
    if expires_at.is_some_and(|t| t <= Utc::now()) {
        return Err(Error::validation("Pick a date in the future."));
    }
    Ok(())
}

/// What proves the password was given: it changes with the link and its password, and only the
/// server can make it. None for a link without a password.
pub(crate) fn grant(token_hash: &[u8], password_hash: Option<&str>) -> Option<String> {
    let pw = password_hash?;
    let mut h = Sha256::new();
    h.update(token_hash);
    h.update(b":");
    h.update(pw.as_bytes());
    Some(hex::encode(h.finalize()))
}

/// Count a guess of a link's password, or take back a right one. Too many wrong ones, and the link
/// takes no more for a while.
fn guess(link: Uuid, right: bool) -> bool {
    static SEEN: LazyLock<Mutex<HashMap<Uuid, (Instant, usize)>>> = LazyLock::new(Default::default);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    seen.retain(|_, (since, _)| since.elapsed() < GUESSES_FOR);
    let (_, n) = seen.entry(link).or_insert((Instant::now(), 0));
    if right {
        *n = n.saturating_sub(1);
        return true;
    }
    *n += 1;
    *n <= MAX_GUESSES
}

/// Check the password a visitor gave; the answer is the grant.
pub(crate) fn unlock(
    link: Uuid,
    token_hash: &[u8],
    password_hash: Option<&str>,
    given: &str,
) -> Result<String> {
    let Some(hash) = password_hash else {
        return Ok(String::new());
    };
    // Counted first, so that many at once are no way around it.
    if !guess(link, false) {
        return Err(Error::TooMany(
            "Too many wrong passwords. Try again in a few minutes.".into(),
        ));
    }
    if !auth::verify_password(given.trim(), hash) {
        return Err(Error::Unauthorized("That's not the password.".into()));
    }
    guess(link, true);
    Ok(grant(token_hash, Some(hash)).unwrap_or_default())
}

/// `active`, `pending` (waiting for a guardian), `refused`, `revoked`, `expired` or `gone`.
/// `alive`: its creator still sees something of what it shares.
pub(crate) fn status(
    stored: &str,
    revoked_at: Option<DateTime<Utc>>,
    expires_at: Option<DateTime<Utc>>,
    alive: bool,
) -> &'static str {
    if revoked_at.is_some() {
        "revoked"
    } else if stored == "pending" {
        "pending"
    } else if stored == "refused" {
        "refused"
    } else if expires_at.is_some_and(|t| t <= Utc::now()) {
        "expired"
    } else if !alive {
        "gone"
    } else {
        "active"
    }
}

/// Whether a change opens a link wider: a later end, another password or none, or more allowed
/// (`allows`: before and after, for each thing visitors get). A child then asks again.
pub(crate) fn wider(
    ends: (Option<DateTime<Utc>>, Option<DateTime<Utc>>),
    password_changed: bool,
    allows: &[(bool, bool)],
) -> bool {
    let longer = match ends {
        (Some(_), None) => true,
        (Some(was), Some(is)) => is > was,
        (None, _) => false,
    };
    longer || password_changed || allows.iter().any(|(was, is)| *is && !*was)
}

/// Only a link that doesn't work any more is deleted for good: stopping comes first.
pub(crate) fn check_over(status: &str) -> Result<()> {
    if matches!(status, "revoked" | "refused" | "expired" | "gone") {
        return Ok(());
    }
    Err(Error::Conflict("Stop this link first.".into()))
}

/// What a visitor is told whatever the reason: a link that doesn't work says nothing more.
pub(crate) fn gone() -> Error {
    Error::NotFound("This link doesn't work any more.".into())
}

pub(crate) fn locked() -> Error {
    Error::Unauthorized("This link needs its password.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn grants_follow_the_link_and_its_password() {
        assert_eq!(grant(&[1], None), None);
        let a = grant(&[1], Some("$argon2id$a"));
        assert!(a.is_some());
        assert_ne!(a, grant(&[1], Some("$argon2id$b")));
        assert_ne!(a, grant(&[2], Some("$argon2id$a")));
    }

    #[test]
    fn names_are_blank_or_short_enough() {
        assert_eq!(name(None).unwrap(), None);
        assert_eq!(name(Some("  ")).unwrap(), None);
        assert_eq!(name(Some(" Parents ")).unwrap().unwrap(), "Parents");
        assert!(name(Some(&"é".repeat(100))).is_ok());
        assert!(name(Some(&"é".repeat(101))).is_err());
    }

    #[test]
    fn passwords_are_blank_or_long_enough() {
        assert_eq!(password_hash(None).unwrap(), None);
        assert_eq!(password_hash(Some("  ")).unwrap(), None);
        assert!(password_hash(Some("abc")).is_err());
        assert!(password_hash(Some("cake")).unwrap().is_some());
    }

    #[test]
    fn a_link_takes_ten_wrong_passwords() {
        let (one, other) = (Uuid::new_v4(), Uuid::new_v4());
        assert!((0..MAX_GUESSES).all(|_| guess(one, false)));
        assert!(!guess(one, false));
        assert!(guess(other, false), "each link has its own count");
        assert!((0..50).all(|_| guess(other, false) && guess(other, true)));
    }

    #[test]
    fn wider_links_ask_again() {
        let now = Utc::now();
        let (soon, late) = (Some(now), Some(now + Duration::days(1)));
        assert!(wider((soon, late), false, &[]));
        assert!(wider((soon, None), false, &[]));
        assert!(!wider((late, soon), false, &[]));
        assert!(!wider((None, soon), false, &[(true, false), (true, true)]));
        assert!(wider((None, None), true, &[]));
        assert!(wider((None, None), false, &[(false, false), (false, true)]));
    }

    #[test]
    fn only_links_that_are_over_are_deleted() {
        assert!(
            ["revoked", "refused", "expired", "gone"]
                .iter()
                .all(|s| check_over(s).is_ok())
        );
        assert!(["active", "pending"].iter().all(|s| check_over(s).is_err()));
    }

    #[test]
    fn statuses() {
        let past = Some(Utc::now() - Duration::hours(1));
        assert_eq!(status("active", None, None, true), "active");
        assert_eq!(status("active", None, None, false), "gone");
        assert_eq!(status("active", None, past, true), "expired");
        assert_eq!(status("pending", None, past, true), "pending");
        assert_eq!(status("refused", None, None, true), "refused");
        assert_eq!(status("pending", past, None, true), "revoked");
    }
}
