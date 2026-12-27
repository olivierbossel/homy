//! Groups errors that are the same problem.

use crate::{Entry, Level, VERSION};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use uuid::Uuid;

/// Where an entry happened: a line of code, else its route or kind of job.
pub(crate) fn place(e: &Entry) -> Option<String> {
    e.details
        .get("at")
        .and_then(|v| v.as_str())
        .map(String::from)
        .or_else(|| e.ctx.route.clone())
}

/// A message without what changes each time: numbers, ids, quoted words.
pub(crate) fn shape(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut chars = message.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '"' | '`') {
            // Quoted words, when the quote closes.
            let rest: String = chars.clone().collect();
            if let Some(end) = rest.find(c) {
                let skip = rest[..end].chars().count() + 1;
                chars.nth(skip - 1);
                out.push('*');
                continue;
            }
            out.push(c);
        } else if c.is_alphanumeric() {
            let mut word = String::from(c);
            while let Some(n) = chars.peek() {
                if n.is_alphanumeric() || (*n == '-' && word.chars().any(|c| c.is_ascii_digit())) {
                    word.push(*n);
                    chars.next();
                } else {
                    break;
                }
            }
            if word.chars().any(|c| c.is_ascii_digit()) {
                out.push('*');
            } else {
                out.push_str(&word);
            }
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The same for two errors that are the same problem.
pub(crate) fn fingerprint(e: &Entry) -> String {
    // A line moves with every change of its file: the file is enough.
    let place = place(e).map(|p| match p.rsplit_once(':') {
        Some((file, line)) if line.bytes().all(|b| b.is_ascii_digit()) => file.to_string(),
        _ => p,
    });
    let mut h = Sha256::new();
    for part in [
        Some(e.event.as_str()),
        e.code.as_deref(),
        e.ctx.app,
        place.as_deref(),
        Some(shape(&e.message).as_str()),
    ] {
        h.update(part.unwrap_or_default());
        h.update([0]);
    }
    h.finalize()
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `1.10.0` as numbers, to compare; a part that isn't a number counts as 0.
fn numbers(version: &str) -> [u64; 3] {
    let mut out = [0; 3];
    let core = version.split(['-', '+']).next().unwrap_or_default();
    for (o, p) in out.iter_mut().zip(core.split('.')) {
        *o = p.parse().unwrap_or(0);
    }
    out
}

/// Whether an error seen in `version` means that the fix made in `fixed_in` didn't hold.
pub fn returned(fixed_in: &str, version: &str) -> bool {
    numbers(version) >= numbers(fixed_in)
}

/// The issue of each error in the batch, made or counted up. Other entries have none.
pub(crate) async fn group(
    tx: &mut sqlx::PgConnection,
    batch: &[Entry],
) -> sqlx::Result<Vec<Option<Uuid>>> {
    let mut out = vec![None; batch.len()];
    let mut same: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, e) in batch.iter().enumerate() {
        if e.level == Level::Error {
            same.entry(fingerprint(e)).or_default().push(i);
        }
    }
    // Always in the same order: two servers of one installation can't block each other.
    let mut same: Vec<_> = same.into_iter().collect();
    same.sort();
    for (print, at) in same {
        let (first, last) = (&batch[at[0]], &batch[at[at.len() - 1]]);
        let version = |e: &Entry| e.version.clone().unwrap_or_else(|| VERSION.into());
        let (id, status, fixed_in): (Uuid, String, Option<String>) = sqlx::query_as(
            "INSERT INTO log_issues (id, fingerprint, event, code, app, place, message, count,
                 first_seen, last_seen, first_version, last_version)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
             ON CONFLICT (fingerprint) DO UPDATE SET
                 count = log_issues.count + EXCLUDED.count,
                 last_seen = greatest(log_issues.last_seen, EXCLUDED.last_seen),
                 last_version = EXCLUDED.last_version, message = EXCLUDED.message,
                 place = EXCLUDED.place
             RETURNING id, status, fixed_in",
        )
        .bind(Uuid::now_v7())
        .bind(&print)
        .bind(&last.event)
        .bind(&last.code)
        .bind(last.ctx.app)
        .bind(place(last))
        .bind(&last.message)
        .bind(at.len() as i64)
        .bind(first.at)
        .bind(last.at)
        .bind(version(first))
        .bind(version(last))
        .fetch_one(&mut *tx)
        .await?;
        if status == "fixed"
            && let Some(f) = fixed_in
            && at.iter().any(|i| returned(&f, &version(&batch[*i])))
        {
            sqlx::query(
                "UPDATE log_issues SET status = 'open', fixed_in = NULL, returned_at = now()
                 WHERE id = $1",
            )
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        let mut homes: HashMap<Uuid, (i64, usize, usize)> = HashMap::new();
        for i in &at {
            if let Some(h) = batch[*i].ctx.household_id {
                let e = homes.entry(h).or_insert((0, *i, *i));
                e.0 += 1;
                e.2 = *i;
            }
            out[*i] = Some(id);
        }
        for (h, (n, a, b)) in homes {
            // A household deleted meanwhile is left out.
            sqlx::query(
                "INSERT INTO log_issue_households (issue_id, household_id, count, first_seen, last_seen)
                 SELECT $1, h.id, $3, $4, $5 FROM households h WHERE h.id = $2
                 ON CONFLICT (issue_id, household_id) DO UPDATE SET
                     count = log_issue_households.count + EXCLUDED.count,
                     last_seen = greatest(log_issue_households.last_seen, EXCLUDED.last_seen)",
            )
            .bind(id)
            .bind(h)
            .bind(n)
            .bind(batch[a].at)
            .bind(batch[b].at)
            .execute(&mut *tx)
            .await?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(message: &str, at: &str) -> Entry {
        Entry::new(Level::Error, "job.failed", message)
            .code("internal")
            .with("at", at)
    }

    #[test]
    fn variable_parts_do_not_split_an_issue() {
        assert_eq!(shape("no row 42 in \"Ana's\" list"), "no row * in * list");
        assert_eq!(
            shape("job 0198c1de-5a0b-7c11-8f00-1234567890ab  took 12ms"),
            "job * took *"
        );
        assert_eq!(shape("a lone \" quote"), "a lone \" quote");
        let a = fingerprint(&error("timeout after 30s", "src/mail.rs:10"));
        assert_eq!(
            a,
            fingerprint(&error("timeout after 31s", "src/mail.rs:12"))
        );
        assert_ne!(
            a,
            fingerprint(&error("refused after 30s", "src/mail.rs:10"))
        );
        assert_ne!(a, fingerprint(&error("timeout after 30s", "src/dav.rs:10")));
    }

    #[test]
    fn only_versions_with_the_fix_reopen() {
        assert!(returned("1.2.0", "1.2.0"));
        assert!(returned("1.9.0", "1.10.0"));
        assert!(!returned("1.2.0", "1.1.9"));
    }
}
