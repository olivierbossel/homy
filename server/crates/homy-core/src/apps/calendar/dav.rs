//! CalDAV storage: calendar objects (a series and its changed occurrences, under one resource
//! name) and the change log behind sync tokens and ETags.

use super::calendars::Calendar;
use super::{COLUMNS, Event, check_reminders, check_rrule, normalize_all_day, out_event};
use crate::error::{Error, Result};
use crate::new_id;
use crate::spaces::Viewer;
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use sqlx::{FromRow, PgPool};
use std::collections::BTreeMap;
use uuid::Uuid;

/// A calendar object's name and ETag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectInfo {
    pub name: String,
    pub etag: String,
}

/// A calendar object, rendered as iCalendar.
#[derive(Debug, Clone)]
pub struct Object {
    pub name: String,
    pub etag: String,
    pub ics: String,
}

pub fn etag(seq: i64) -> String {
    format!("\"{seq}\"")
}

/// The calendar's sync position: its CTag and sync token.
pub async fn position(db: &PgPool, calendar_id: Uuid) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT coalesce(max(seq), 0) FROM calendar_changes WHERE calendar_id = $1",
    )
    .bind(calendar_id)
    .fetch_one(db)
    .await?)
}

/// Names and ETags of every object of a calendar, or of those named.
pub async fn list(
    db: &PgPool,
    calendar_id: Uuid,
    names: Option<&[String]>,
) -> Result<Vec<ObjectInfo>> {
    let rows: Vec<(String, Option<i64>)> = sqlx::query_as(
        "SELECT e.dav_name,
                (SELECT max(c.seq) FROM calendar_changes c
                  WHERE c.calendar_id = e.calendar_id AND c.dav_name = e.dav_name)
         FROM events e
         WHERE e.calendar_id = $1 AND e.parent_id IS NULL
           AND ($2::text[] IS NULL OR e.dav_name = ANY($2))
         ORDER BY e.dav_name",
    )
    .bind(calendar_id)
    .bind(names)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(name, seq)| ObjectInfo {
            name,
            etag: etag(seq.unwrap_or(0)),
        })
        .collect())
}

#[derive(FromRow)]
struct Row {
    #[sqlx(flatten)]
    ev: Event,
    dav_name: String,
    ics: Option<String>,
    ics_tz: Option<String>,
}

/// The objects of a calendar (or those named), rendered.
pub async fn get_many(
    db: &PgPool,
    calendar_id: Uuid,
    names: Option<&[String]>,
) -> Result<Vec<Object>> {
    let infos = list(db, calendar_id, names).await?;
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS}, dav_name, ics, ics_tz FROM events
         WHERE calendar_id = $1 AND ($2::text[] IS NULL OR dav_name = ANY($2))
         ORDER BY parent_id NULLS FIRST, recurrence_id"
    ))
    .bind(calendar_id)
    .bind(names)
    .fetch_all(db)
    .await?;
    let mut by_name: BTreeMap<String, (String, Vec<crate::ics::OutEvent>)> = BTreeMap::new();
    for r in rows {
        let entry = by_name.entry(r.dav_name).or_default();
        if r.ev.parent_id.is_none() {
            entry.0 = r.ics_tz.unwrap_or_default();
        }
        entry.1.push(crate::ics::OutEvent {
            raw: r.ics,
            ..out_event(r.ev)
        });
    }
    let now = Utc::now();
    Ok(infos
        .into_iter()
        .filter_map(|i| {
            let (tz, events) = by_name.remove(&i.name)?;
            Some(Object {
                ics: crate::ics::write_object(&events, &tz, now),
                name: i.name,
                etag: i.etag,
            })
        })
        .collect())
}

/// What changed in a calendar since a sync position: each name with its ETag, or `None` when it
/// is gone; and the new position.
pub async fn changes(
    db: &PgPool,
    calendar_id: Uuid,
    since: i64,
) -> Result<(Vec<(String, Option<String>)>, i64)> {
    let now = position(db, calendar_id).await?;
    if since > now || since < 0 {
        return Err(Error::validation("invalid sync token"));
    }
    let names: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT dav_name FROM calendar_changes
         WHERE calendar_id = $1 AND seq > $2 AND seq <= $3",
    )
    .bind(calendar_id)
    .bind(since)
    .bind(now)
    .fetch_all(db)
    .await?;
    let current = list(db, calendar_id, Some(&names)).await?;
    let out = names
        .into_iter()
        .map(|n| {
            let tag = current.iter().find(|c| c.name == n).map(|c| c.etag.clone());
            (n, tag)
        })
        .collect();
    Ok((out, now))
}

/// The outcome of a PUT.
#[derive(Debug, PartialEq, Eq)]
pub enum Put {
    Created(String),
    Updated(String),
}

/// Preconditions of a write: `If-Match` (an ETag or `*`) and `If-None-Match: *`.
#[derive(Debug, Default, Clone)]
pub struct Preconditions {
    pub if_match: Option<String>,
    pub if_none_match_any: bool,
}

/// The message of the [`Error::Conflict`] a failed precondition gives (HTTP 412 in CalDAV).
pub const PRECONDITION_FAILED: &str = "precondition failed";

/// Check `If-Match`/`If-None-Match` against an object's current ETag (`None`: it doesn't exist).
pub fn check_pre(pre: &Preconditions, current: Option<&str>) -> Result<()> {
    let failed = || Error::Conflict(PRECONDITION_FAILED.into());
    if pre.if_none_match_any && current.is_some() {
        return Err(failed());
    }
    match (pre.if_match.as_deref().map(str::trim), current) {
        (None, _) => Ok(()),
        (Some("*"), Some(_)) => Ok(()),
        (Some(m), Some(c)) if m.split(',').any(|t| t.trim() == c) => Ok(()),
        _ => Err(failed()),
    }
}

struct Fields {
    title: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    tz: Tz,
    rrule: Option<String>,
    reminders: Vec<i32>,
}

fn fields(e: &crate::ics::IcsEvent) -> Fields {
    let tz: Tz = e.tz.parse().unwrap_or(chrono_tz::UTC);
    let (starts_at, ends_at) = if e.all_day {
        normalize_all_day(e.starts_at, e.ends_at, tz)
    } else {
        (e.starts_at, e.ends_at.max(e.starts_at))
    };
    let title = e.title.trim();
    let mut reminders = e.reminders.clone();
    reminders.truncate(5);
    Fields {
        title: if title.is_empty() {
            "(untitled)".into()
        } else {
            title.chars().take(300).collect()
        },
        starts_at,
        ends_at,
        tz,
        // A rule Homy can't expand is kept in the raw VEVENT but not expanded here.
        rrule: check_rrule(e.rrule.clone(), starts_at, tz).ok().flatten(),
        reminders: check_reminders(reminders).unwrap_or_default(),
    }
}

async fn current_etag(
    db: &mut sqlx::PgConnection,
    calendar_id: Uuid,
    name: &str,
) -> Result<Option<String>> {
    let seq: Option<i64> = sqlx::query_scalar(
        "SELECT max(seq) FROM calendar_changes WHERE calendar_id = $1 AND dav_name = $2",
    )
    .bind(calendar_id)
    .bind(name)
    .fetch_one(&mut *db)
    .await?;
    Ok(seq.map(etag))
}

/// Store a calendar object sent by a client under `name` in `cal` (which the viewer can see).
pub async fn put(
    db: &PgPool,
    v: &Viewer,
    cal: &Calendar,
    name: &str,
    body: &str,
    pre: &Preconditions,
) -> Result<Put> {
    if cal.read_only() {
        return Err(Error::Forbidden("this calendar is read-only".into()));
    }
    let mut tx = db.begin().await?;
    let put = put_in(&mut tx, v, cal, name, body, pre).await?;
    tx.commit().await?;
    Ok(put)
}

/// [`put`] inside a transaction, without the read-only check (external calendar sync uses it).
pub async fn put_in(
    tx: &mut sqlx::PgConnection,
    v: &Viewer,
    cal: &Calendar,
    name: &str,
    body: &str,
    pre: &Preconditions,
) -> Result<Put> {
    let obj = crate::ics::parse_object(body, chrono_tz::UTC).map_err(Error::validation)?;
    let Some(master) = obj.events.first().filter(|e| e.recurrence_id.is_none()) else {
        return Err(Error::validation("the object has no event series"));
    };
    if obj.events.iter().any(|e| e.uid != master.uid) {
        return Err(Error::validation("all events of an object share one UID"));
    }
    let uid: String = master.uid.chars().take(500).collect();
    let existing: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM events
         WHERE calendar_id = $1 AND dav_name = $2 AND parent_id IS NULL FOR UPDATE",
    )
    .bind(cal.id)
    .bind(name)
    .fetch_optional(&mut *tx)
    .await?;
    let cur_tag = match existing {
        Some(_) => current_etag(&mut *tx, cal.id, name).await?,
        None => None,
    };
    check_pre(pre, cur_tag.as_deref())?;
    let clash: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM events
         WHERE calendar_id = $1 AND uid = $2 AND parent_id IS NULL AND dav_name <> $3",
    )
    .bind(cal.id)
    .bind(&uid)
    .bind(name)
    .fetch_optional(&mut *tx)
    .await?;
    if clash.is_some() {
        return Err(Error::Conflict(
            "another object of this calendar has this UID".into(),
        ));
    }

    let before = match existing {
        Some(id) => Some(super::fetch(&mut *tx, id).await?),
        None => None,
    };
    let f = fields(master);
    let raw = master.raw.join("\r\n");
    let id = match existing {
        Some(id) => {
            sqlx::query(
                "UPDATE events SET uid = $2, title = $3, starts_at = $4, ends_at = $5,
                        all_day = $6, tz = $7, location = $8, notes = $9, rrule = $10,
                        exdates = $11, reminders = $12, ics = $13, ics_tz = $14
                 WHERE id = $1",
            )
            .bind(id)
            .bind(&uid)
            .bind(&f.title)
            .bind(f.starts_at)
            .bind(f.ends_at)
            .bind(master.all_day)
            .bind(f.tz.name())
            .bind(master.location.trim())
            .bind(master.notes.trim())
            .bind(&f.rrule)
            .bind(&master.exdates)
            .bind(&f.reminders)
            .bind(&raw)
            .bind(&obj.timezones)
            .execute(&mut *tx)
            .await?;
            sqlx::query("DELETE FROM events WHERE parent_id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            id
        }
        None => {
            let id = new_id();
            insert(
                &mut *tx,
                v,
                cal,
                id,
                None,
                &uid,
                name,
                master,
                &f,
                &raw,
                &obj.timezones,
            )
            .await?;
            id
        }
    };
    schedule(&mut *tx, v, id, master, before.as_ref()).await?;
    for child in obj.events.iter().skip(1) {
        let cf = fields(child);
        let craw = child.raw.join("\r\n");
        insert(
            &mut *tx,
            v,
            cal,
            new_id(),
            Some(id),
            &uid,
            name,
            child,
            &cf,
            &craw,
            "",
        )
        .await?;
    }
    let tag = current_etag(&mut *tx, cal.id, name)
        .await?
        .unwrap_or_else(|| etag(0));
    Ok(if existing.is_some() {
        Put::Updated(tag)
    } else {
        Put::Created(tag)
    })
}

/// Keep the organizer, guests and meeting link a client sent. For an event of a Homy calendar
/// that a member organizes, outside guests are emailed like for an event made in the app.
async fn schedule(
    tx: &mut sqlx::PgConnection,
    v: &Viewer,
    id: Uuid,
    master: &crate::ics::IcsEvent,
    before: Option<&Event>,
) -> Result<()> {
    let organizer = master.organizer.as_ref().and_then(|o| {
        super::scheduling::clean_email(&o.email)
            .ok()
            .map(|e| (e, o.name.trim().to_string()))
    });
    let meeting = master
        .meeting_url
        .clone()
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
        .map(|u| u.chars().take(2000).collect::<String>());
    sqlx::query(
        "UPDATE events SET organizer_email = $2, organizer_name = $3, meeting_url = $4,
                sequence = greatest(sequence, $5)
         WHERE id = $1",
    )
    .bind(id)
    .bind(organizer.as_ref().map(|o| o.0.as_str()))
    .bind(organizer.as_ref().map(|o| o.1.as_str()).unwrap_or(""))
    .bind(&meeting)
    .bind(master.sequence)
    .execute(&mut *tx)
    .await?;
    let wanted = super::scheduling::wanted_from_ics(
        &master.attendees,
        organizer.as_ref().map(|o| o.0.as_str()),
    );
    if organizer.is_none()
        && !wanted.is_empty()
        && let Some(u) = v.user_id
    {
        super::scheduling::set_organizer(&mut *tx, id, u).await?;
    }
    let changes = super::scheduling::replace(&mut *tx, v.household_id, id, &wanted).await?;
    let after = super::fetch(&mut *tx, id).await?;
    // Only a member's own event sends email: a copy of someone else's invitation does not.
    let by_member = match &after.organizer_email {
        None => true,
        Some(email) => {
            sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM users u
                JOIN household_members m ON m.user_id = u.id AND m.household_id = $1
                WHERE lower(u.email) = $2)",
            )
            .bind(v.household_id)
            .bind(email)
            .fetch_one(&mut *tx)
            .await?
        }
    };
    if by_member {
        super::scheduling::after_change(&mut *tx, before, &after, &changes, None).await?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn insert(
    tx: &mut sqlx::PgConnection,
    v: &Viewer,
    cal: &Calendar,
    id: Uuid,
    parent: Option<Uuid>,
    uid: &str,
    name: &str,
    e: &crate::ics::IcsEvent,
    f: &Fields,
    raw: &str,
    timezones: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO events (id, household_id, uid, title, starts_at, ends_at, all_day, tz,
                             location, notes, rrule, exdates, created_by, owner_id, calendar_id,
                             reminders, parent_id, recurrence_id, dav_name, ics, ics_tz)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
                 $19, $20, $21)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(uid)
    .bind(&f.title)
    .bind(f.starts_at)
    .bind(f.ends_at)
    .bind(e.all_day)
    .bind(f.tz.name())
    .bind(e.location.trim())
    .bind(e.notes.trim())
    .bind(if parent.is_some() {
        None
    } else {
        f.rrule.clone()
    })
    .bind(if parent.is_some() {
        vec![]
    } else {
        e.exdates.clone()
    })
    .bind(v.user_id)
    .bind(cal.owner_id)
    .bind(cal.id)
    .bind(&f.reminders)
    .bind(parent)
    .bind(parent.and(e.recurrence_id))
    .bind(name)
    .bind(raw)
    .bind((!timezones.is_empty()).then_some(timezones))
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Delete a calendar object.
pub async fn delete(db: &PgPool, calendar_id: Uuid, name: &str, pre: &Preconditions) -> Result<()> {
    let mut tx = db.begin().await?;
    let existing: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM events
         WHERE calendar_id = $1 AND dav_name = $2 AND parent_id IS NULL FOR UPDATE",
    )
    .bind(calendar_id)
    .bind(name)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(id) = existing else {
        return Err(Error::not_found("event"));
    };
    let tag = current_etag(&mut tx, calendar_id, name).await?;
    check_pre(pre, tag.as_deref())?;
    sqlx::query("DELETE FROM events WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preconditions() {
        let pre = |m: Option<&str>, n: bool| Preconditions {
            if_match: m.map(String::from),
            if_none_match_any: n,
        };
        assert!(check_pre(&pre(None, true), None).is_ok());
        assert!(check_pre(&pre(None, true), Some("\"3\"")).is_err());
        assert!(check_pre(&pre(Some("\"3\""), false), Some("\"3\"")).is_ok());
        assert!(check_pre(&pre(Some("\"2\""), false), Some("\"3\"")).is_err());
        assert!(check_pre(&pre(Some("*"), false), None).is_err());
        assert!(check_pre(&pre(None, false), Some("\"3\"")).is_ok());
    }
}
