//! Household calendar: events with recurrence, money dates, ICS import/export and a private feed.

pub mod calendars;
pub mod dav;
pub mod ics;
pub mod meetings;
pub mod profiles;
pub mod providers;
pub mod reminders;
pub mod scheduling;
pub mod shares;
pub mod tools;

use crate::apps::{AppId, AppSet};
use crate::error::{Error, Result};
use crate::files_find::fold;
use crate::invoices::double_option;
use crate::spaces::{Scope, Space, SpaceFilter, Viewer};
use crate::{auth, new_id, subscriptions};
use chrono::{DateTime, Days, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use ics::local_to_utc;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Most occurrences returned per event and request.
const MAX_OCCURRENCES: u16 = 1000;
/// Longest range a single request may ask for.
const MAX_RANGE_DAYS: i64 = 400;

// ---------------------------------------------------------------- types

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Event {
    pub id: Uuid,
    pub uid: String,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    /// Exclusive end (for all-day events, the midnight after the last day).
    pub ends_at: DateTime<Utc>,
    pub all_day: bool,
    /// IANA time zone of the event's wall-clock times.
    pub tz: String,
    pub location: String,
    pub notes: String,
    /// RFC 5545 RRULE value (without `RRULE:`), e.g. `FREQ=WEEKLY;BYDAY=FR`.
    pub rrule: Option<String>,
    /// Start times of skipped occurrences.
    pub exdates: Vec<DateTime<Utc>>,
    /// `homy` or `ics`.
    pub source: String,
    /// The member whose own calendar holds it; `None` for the Family calendar.
    pub space_id: Uuid,
    pub calendar_id: Uuid,
    /// Minutes before the start at which to remind.
    pub reminders: Vec<i32>,
    /// For a changed occurrence of a series (from a calendar app): the series.
    pub parent_id: Option<Uuid>,
    /// For a changed occurrence: the start of the occurrence it replaces.
    pub recurrence_id: Option<DateTime<Utc>>,
    /// Who invited the guests (set once the event has guests).
    pub organizer_email: Option<String>,
    pub organizer_name: String,
    /// The video meeting link.
    pub meeting_url: Option<String>,
    /// Bumped when guests need to hear about a change.
    pub sequence: i32,
    #[sqlx(json)]
    pub guests: Vec<scheduling::Guest>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NewEvent {
    pub title: String,
    pub starts_at: DateTime<Utc>,
    /// Defaults to `starts_at` (+1 day for all-day events).
    pub ends_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub all_day: bool,
    /// IANA time zone; defaults to UTC.
    pub tz: Option<String>,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub notes: String,
    pub rrule: Option<String>,
    /// Minutes before the start; defaults to the calendar's default reminders.
    pub reminders: Option<Vec<i32>>,
    /// The calendar it goes to. Without one, the default calendar of `space`.
    pub calendar_id: Option<Uuid>,
    /// Defaults to where the member's new items go: their own space unless they chose Family.
    pub space: Option<Space>,
    /// Guests: household members or anyone by email.
    #[serde(default)]
    pub guests: Vec<scheduling::NewGuest>,
    /// A video meeting link (from `POST /calendar/meetings` or pasted).
    pub meeting_url: Option<String>,
    /// Where guests' answer links point (set by the server, not clients).
    #[serde(skip)]
    pub base_url: Option<String>,
}

/// Partial update; `rrule: null` makes the event non-recurring.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateEvent {
    pub title: Option<String>,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
    pub all_day: Option<bool>,
    pub tz: Option<String>,
    pub location: Option<String>,
    pub notes: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub rrule: Option<Option<String>>,
    pub reminders: Option<Vec<i32>>,
    /// Move it to another calendar.
    pub calendar_id: Option<Uuid>,
    /// Move it to the default calendar of the member's own space or of the Family's.
    pub space: Option<Space>,
    /// Replace the guests.
    pub guests: Option<Vec<scheduling::NewGuest>>,
    /// Set or (`null`) remove the meeting link.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub meeting_url: Option<Option<String>>,
    /// Where guests' answer links point (set by the server, not clients).
    #[serde(skip)]
    pub base_url: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SkipOccurrence {
    /// Start of the occurrence to skip, as returned by the range query.
    pub starts_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RangeQuery {
    /// First day (inclusive), in `tz`.
    pub from: NaiveDate,
    /// Last day (inclusive), in `tz`.
    pub to: NaiveDate,
    /// The client's IANA time zone (default UTC).
    pub tz: Option<String>,
    /// `all` (default), `mine` or `family`. Bills, renewals and birthdays belong to the Family.
    #[param(inline)]
    pub space: Option<SpaceFilter>,
    /// Only these calendars (comma-separated ids). Calendars the member hid are always left out.
    pub calendars: Option<String>,
    /// Also the open tasks with a day, when Todo is on.
    pub todo: Option<bool>,
}

/// One item on the calendar: an event occurrence or a money date.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Occurrence {
    /// Stable per occurrence.
    pub id: String,
    /// `event`, `invoice`, `renewal`, `cancel_by`, `birthday` or `todo`.
    pub kind: String,
    /// The event, invoice, subscription or task it comes from.
    pub ref_id: Uuid,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub all_day: bool,
    /// First day it covers, in the requested time zone (the event's own for all-day events).
    pub date: NaiveDate,
    /// Last day it covers (inclusive).
    pub end_date: NaiveDate,
    pub location: String,
    pub recurring: bool,
    pub amount_minor: Option<i64>,
    pub currency: Option<String>,
    /// For birthdays: the age reached that day, when the birth year is known.
    pub age: Option<i32>,
    /// The space it is in.
    pub space_id: Option<Uuid>,
    /// For events, their calendar.
    pub calendar_id: Option<Uuid>,
    /// For events, their calendar's color.
    pub color: Option<String>,
    /// An event the member is a guest of, in a calendar they don't see.
    #[serde(default)]
    pub invited: bool,
    /// For events, their video meeting link.
    pub meeting_url: Option<String>,
    /// One changed occurrence of a series (from a calendar app): it stays in the series' calendar.
    #[serde(default)]
    pub detached: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IcsImportResult {
    pub created: u32,
    pub updated: u32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FeedStatus {
    pub active: bool,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FeedToken {
    /// Shown once; append to `/api/calendar/feed.ics?token=`.
    pub token: String,
    pub created_at: DateTime<Utc>,
}

// ---------------------------------------------------------------- validation

pub fn parse_tz(tz: &str) -> Result<Tz> {
    tz.trim()
        .parse()
        .map_err(|_| Error::validation(format!("unknown time zone: {tz}")))
}

/// At most five reminders, from the start to four weeks before, without duplicates.
pub fn check_reminders(mut r: Vec<i32>) -> Result<Vec<i32>> {
    r.sort_unstable();
    r.dedup();
    if r.len() > 5
        || r.iter()
            .any(|m| !(0..=ics::MAX_REMINDER_MINUTES as i32).contains(m))
    {
        return Err(Error::validation(
            "reminders: at most five, from 0 minutes to 4 weeks before",
        ));
    }
    Ok(r)
}

fn clean_title(t: &str) -> Result<String> {
    let t = t.trim();
    if t.is_empty() {
        return Err(Error::validation("title is required"));
    }
    Ok(t.chars().take(300).collect())
}

fn midnight(d: NaiveDate, tz: Tz) -> DateTime<Utc> {
    local_to_utc(d.and_time(NaiveTime::MIN), tz)
}

/// Snap an all-day event to local midnights: start of its first day, end after its last.
fn normalize_all_day(
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    tz: Tz,
) -> (DateTime<Utc>, DateTime<Utc>) {
    let first = start.with_timezone(&tz).date_naive();
    let local_end = end.with_timezone(&tz);
    let mut last_excl = if local_end.time() == NaiveTime::MIN {
        local_end.date_naive()
    } else {
        local_end.date_naive() + Days::new(1)
    };
    if last_excl <= first {
        last_excl = first + Days::new(1);
    }
    (midnight(first, tz), midnight(last_excl, tz))
}

/// Bring an RRULE into the form the expander accepts: no `RRULE:` prefix, UNTIL in UTC.
fn normalize_rrule(rule: &str, tz: Tz) -> String {
    let rule = rule.trim();
    let rule = rule
        .strip_prefix("RRULE:")
        .or_else(|| rule.strip_prefix("rrule:"))
        .unwrap_or(rule);
    rule.split(';')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) if k.eq_ignore_ascii_case("UNTIL") && !v.ends_with('Z') => {
                let local = if v.len() == 8 {
                    NaiveDate::parse_from_str(v, "%Y%m%d")
                        .ok()
                        .and_then(|d| d.and_hms_opt(23, 59, 59))
                } else {
                    chrono::NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()
                };
                match local {
                    Some(l) => format!("UNTIL={}", local_to_utc(l, tz).format("%Y%m%dT%H%M%SZ")),
                    None => p.to_string(),
                }
            }
            _ => p.to_string(),
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn rule_set(start: DateTime<Utc>, tz: Tz, rule: &str) -> Result<rrule::RRuleSet> {
    let local = start.with_timezone(&tz).format("%Y%m%dT%H%M%S");
    format!("DTSTART;TZID={}:{local}\nRRULE:{rule}", tz.name())
        .parse::<rrule::RRuleSet>()
        .map_err(|e| Error::validation(format!("invalid recurrence: {e}")))
}

fn check_rrule(rule: Option<String>, start: DateTime<Utc>, tz: Tz) -> Result<Option<String>> {
    let Some(rule) = rule
        .map(|r| normalize_rrule(&r, tz))
        .filter(|r| !r.is_empty())
    else {
        return Ok(None);
    };
    if rule.len() > 500 || rule.contains('\n') {
        return Err(Error::validation("invalid recurrence"));
    }
    rule_set(start, tz, &rule)?;
    Ok(Some(rule))
}

// ---------------------------------------------------------------- CRUD

const COLUMNS: &str = "id, uid, title, starts_at, ends_at, all_day, tz, location, notes, rrule, \
                       exdates, source, space_id, calendar_id, reminders, parent_id, \
                       recurrence_id, organizer_email, organizer_name, meeting_url, sequence, \
                       (SELECT coalesce(json_agg(json_build_object('email', a.email, \
                           'name', a.name, 'user_id', a.user_id, 'partstat', a.partstat) \
                           ORDER BY a.created_at, a.email), '[]'::json) \
                        FROM event_attendees a WHERE a.event_id = events.id) AS guests, \
                       created_at, updated_at";

pub async fn get(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Event> {
    sqlx::query_as::<_, Event>(&format!(
        "SELECT {COLUMNS} FROM events WHERE id = $1 AND household_id = $2 AND {}",
        Viewer::sql("space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("event"))
}

struct Fields {
    title: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    all_day: bool,
    tz: Tz,
    rrule: Option<String>,
}

fn resolve(f: Fields) -> Result<Fields> {
    let title = clean_title(&f.title)?;
    let (starts_at, ends_at) = if f.all_day {
        normalize_all_day(f.starts_at, f.ends_at, f.tz)
    } else {
        if f.ends_at < f.starts_at {
            return Err(Error::validation("the end is before the start"));
        }
        (f.starts_at, f.ends_at)
    };
    let rrule = check_rrule(f.rrule, starts_at, f.tz)?;
    Ok(Fields {
        title,
        starts_at,
        ends_at,
        rrule,
        ..f
    })
}

/// A meeting link as given: an http(s) address, or nothing.
fn clean_meeting(url: Option<String>) -> Result<Option<String>> {
    let Some(u) = url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty()) else {
        return Ok(None);
    };
    if !(u.starts_with("https://") || u.starts_with("http://"))
        || u.len() > 2000
        || u.contains(char::is_whitespace)
    {
        return Err(Error::validation(
            "the meeting link must be an https:// address",
        ));
    }
    Ok(Some(u))
}

async fn email_of(conn: &mut sqlx::PgConnection, user: Option<Uuid>) -> Result<Option<String>> {
    let Some(u) = user else { return Ok(None) };
    Ok(
        sqlx::query_scalar("SELECT lower(email) FROM users WHERE id = $1")
            .bind(u)
            .fetch_optional(&mut *conn)
            .await?,
    )
}

async fn fetch(conn: &mut sqlx::PgConnection, id: Uuid) -> Result<Event> {
    Ok(
        sqlx::query_as::<_, Event>(&format!("SELECT {COLUMNS} FROM events WHERE id = $1"))
            .bind(id)
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// Refuse changes to events of read-only calendars (subscriptions, read-only remote ones).
async fn check_writable(db: &PgPool, v: &Viewer, ev: &Event) -> Result<()> {
    if calendars::get(db, v, ev.calendar_id).await?.read_only() {
        return Err(Error::validation("this calendar is read-only"));
    }
    Ok(())
}

pub async fn create(db: &PgPool, v: &Viewer, input: NewEvent) -> Result<Event> {
    let (household_id, user_id) = (v.household_id, v.user_id);
    let tz = parse_tz(input.tz.as_deref().unwrap_or("UTC"))?;
    let f = resolve(Fields {
        title: input.title,
        starts_at: input.starts_at,
        ends_at: input.ends_at.unwrap_or(input.starts_at),
        all_day: input.all_day,
        tz,
        rrule: input.rrule,
    })?;
    let meeting = clean_meeting(input.meeting_url)?;
    let cal = calendars::for_event(db, v, input.calendar_id, input.space, None).await?;
    let reminders = check_reminders(input.reminders.unwrap_or(cal.default_reminders.clone()))?;
    let id = new_id();
    let mut tx = db.begin().await?;
    let organizer = email_of(&mut tx, user_id).await?;
    let guests = scheduling::wanted(&input.guests, organizer.as_deref())?;
    sqlx::query(
        "INSERT INTO events (id, household_id, uid, title, starts_at, ends_at, all_day, tz,
                             location, notes, rrule, created_by, space_id, calendar_id, reminders,
                             dav_name, meeting_url)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $1::text || '.ics', $16)",
    )
    .bind(id)
    .bind(household_id)
    .bind(format!("{id}@homy"))
    .bind(&f.title)
    .bind(f.starts_at)
    .bind(f.ends_at)
    .bind(f.all_day)
    .bind(f.tz.name())
    .bind(input.location.trim())
    .bind(input.notes.trim())
    .bind(&f.rrule)
    .bind(user_id)
    .bind(cal.space_id)
    .bind(cal.id)
    .bind(&reminders)
    .bind(&meeting)
    .execute(&mut *tx)
    .await?;
    let mut changes = scheduling::Changes::default();
    if !guests.is_empty() {
        if let Some(u) = user_id {
            scheduling::set_organizer(&mut tx, id, u).await?;
        }
        changes = scheduling::replace(&mut tx, household_id, id, &guests).await?;
    }
    let ev = fetch(&mut tx, id).await?;
    scheduling::after_change(&mut tx, None, &ev, &changes, input.base_url.as_deref()).await?;
    tx.commit().await?;
    Ok(ev)
}

pub async fn update(db: &PgPool, v: &Viewer, id: Uuid, input: UpdateEvent) -> Result<Event> {
    let household_id = v.household_id;
    let cur = get(db, v, id).await?;
    check_writable(db, v, &cur).await?;
    let meeting = match input.meeting_url {
        Some(m) => clean_meeting(m)?,
        None => cur.meeting_url.clone(),
    };
    let target = if input.calendar_id.is_some()
        || input
            .space
            .is_some_and(|s| s != Space::Id(cur.space_id) && s != v.space_of(cur.space_id))
    {
        Some(calendars::for_event(db, v, input.calendar_id, input.space, Some(cur.space_id)).await?)
    } else {
        None
    };
    if let Some(cal) = target.filter(|c| c.id != cur.calendar_id) {
        sqlx::query(
            "UPDATE events SET calendar_id = $3, space_id = $4 WHERE (id = $1 OR parent_id = $1) AND household_id = $2",
        )
        .bind(id)
        .bind(household_id)
        .bind(cal.id)
        .bind(cal.space_id)
        .execute(db)
        .await
        .map_err(|e| match e {
            sqlx::Error::Database(d) if d.is_unique_violation() => {
                Error::Conflict("that calendar already has this event".into())
            }
            e => e.into(),
        })?;
    }
    let tz = parse_tz(input.tz.as_deref().unwrap_or(&cur.tz))?;
    let moved = input.starts_at.is_some_and(|s| s != cur.starts_at);
    let f = resolve(Fields {
        title: input.title.unwrap_or(cur.title.clone()),
        starts_at: input.starts_at.unwrap_or(cur.starts_at),
        ends_at: input.ends_at.unwrap_or(cur.ends_at),
        all_day: input.all_day.unwrap_or(cur.all_day),
        tz,
        rrule: input.rrule.unwrap_or(cur.rrule.clone()),
    })?;
    let reminders = check_reminders(input.reminders.unwrap_or(cur.reminders.clone()))?;
    let mut tx = db.begin().await?;
    // Skipped and changed occurrences belong to the old series once it moves.
    let exdates = if moved || f.rrule.is_none() {
        if cur.parent_id.is_none() {
            sqlx::query("DELETE FROM events WHERE parent_id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        vec![]
    } else {
        cur.exdates.clone()
    };
    let mut changes = scheduling::Changes::default();
    if let Some(list) = &input.guests {
        let organizer = match &cur.organizer_email {
            Some(e) => Some(e.clone()),
            None => email_of(&mut tx, v.user_id).await?,
        };
        let guests = scheduling::wanted(list, organizer.as_deref())?;
        if !guests.is_empty()
            && let Some(u) = v.user_id
        {
            scheduling::set_organizer(&mut tx, id, u).await?;
        }
        changes = scheduling::replace(&mut tx, household_id, id, &guests).await?;
    }
    // Edited in Homy: the VEVENT is generated again from the fields.
    sqlx::query(
        "UPDATE events SET title = $3, starts_at = $4, ends_at = $5, all_day = $6, tz = $7,
                location = $8, notes = $9, rrule = $10, exdates = $11, reminders = $12,
                meeting_url = $13, ics = NULL, updated_at = now()
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .bind(&f.title)
    .bind(f.starts_at)
    .bind(f.ends_at)
    .bind(f.all_day)
    .bind(f.tz.name())
    .bind(input.location.as_deref().unwrap_or(&cur.location).trim())
    .bind(input.notes.as_deref().unwrap_or(&cur.notes).trim())
    .bind(&f.rrule)
    .bind(&exdates)
    .bind(&reminders)
    .bind(&meeting)
    .execute(&mut *tx)
    .await?;
    let ev = fetch(&mut tx, id).await?;
    scheduling::after_change(
        &mut tx,
        Some(&cur),
        &ev,
        &changes,
        input.base_url.as_deref(),
    )
    .await?;
    let ev = fetch(&mut tx, id).await?;
    tx.commit().await?;
    Ok(ev)
}

pub async fn delete(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    let ev = get(db, v, id).await?;
    check_writable(db, v, &ev).await?;
    let mut tx = db.begin().await?;
    scheduling::before_delete(&mut tx, &ev).await?;
    // Deleting a changed occurrence skips it in its series.
    sqlx::query(
        "UPDATE events p SET exdates = array_append(p.exdates, c.recurrence_id), ics = NULL
         FROM events c WHERE c.id = $1 AND p.id = c.parent_id",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let r = sqlx::query("DELETE FROM events WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(v.household_id)
        .execute(&mut *tx)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("event"));
    }
    tx.commit().await?;
    Ok(())
}

/// Skip one occurrence of a recurring event.
pub async fn skip(db: &PgPool, v: &Viewer, id: Uuid, input: SkipOccurrence) -> Result<Event> {
    let household_id = v.household_id;
    let ev = get(db, v, id).await?;
    check_writable(db, v, &ev).await?;
    if ev.rrule.is_none() {
        return Err(Error::validation(
            "only recurring events have occurrences to skip",
        ));
    }
    if ev.exdates.contains(&input.starts_at) {
        return Ok(ev);
    }
    sqlx::query_as::<_, Event>(&format!(
        "UPDATE events SET exdates = array_append(exdates, $3), ics = NULL
         WHERE id = $1 AND household_id = $2 RETURNING {COLUMNS}"
    ))
    .bind(id)
    .bind(household_id)
    .bind(input.starts_at)
    .fetch_one(db)
    .await
    .map_err(Into::into)
}

// ---------------------------------------------------------------- expansion

fn day_span(start: DateTime<Utc>, end: DateTime<Utc>, tz: Tz) -> (NaiveDate, NaiveDate) {
    let first = start.with_timezone(&tz).date_naive();
    let last = if end > start {
        (end - chrono::Duration::seconds(1))
            .with_timezone(&tz)
            .date_naive()
    } else {
        first
    };
    (first, last.max(first))
}

/// Start times of the occurrences of `ev` overlapping `[wstart, wend)`.
fn occurrence_starts(ev: &Event, wstart: DateTime<Utc>, wend: DateTime<Utc>) -> Vec<DateTime<Utc>> {
    let dur = ev.ends_at - ev.starts_at;
    let overlaps = |s: DateTime<Utc>| s < wend && (s + dur > wstart || s >= wstart);
    let Some(rule) = &ev.rrule else {
        return if overlaps(ev.starts_at) {
            vec![ev.starts_at]
        } else {
            vec![]
        };
    };
    let tz: Tz = ev.tz.parse().unwrap_or(chrono_tz::UTC);
    let Ok(set) = rule_set(ev.starts_at, tz, rule) else {
        return vec![];
    };
    let rtz = rrule::Tz::Tz(tz);
    let from = (wstart - dur - chrono::Duration::seconds(1)).with_timezone(&rtz);
    let to = wend.with_timezone(&rtz);
    set.after(from)
        .before(to)
        .all(MAX_OCCURRENCES)
        .dates
        .into_iter()
        .map(|d| d.with_timezone(&Utc))
        .filter(|s| overlaps(*s) && !ev.exdates.contains(s))
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn money_item(
    id: String,
    kind: &str,
    ref_id: Uuid,
    title: String,
    date: NaiveDate,
    tz: Tz,
    amount_minor: i64,
    currency: String,
    space_id: Uuid,
) -> Occurrence {
    Occurrence {
        id,
        kind: kind.into(),
        ref_id,
        title,
        starts_at: midnight(date, tz),
        ends_at: midnight(date + Days::new(1), tz),
        all_day: true,
        date,
        end_date: date,
        location: String::new(),
        recurring: kind != "invoice",
        amount_minor: Some(amount_minor),
        currency: Some(currency),
        age: None,
        space_id: Some(space_id),
        calendar_id: None,
        color: None,
        invited: false,
        meeting_url: None,
        detached: false,
    }
}

#[derive(FromRow)]
struct InvoiceDue {
    id: Uuid,
    payee: String,
    amount_minor: i64,
    currency: String,
    due_date: NaiveDate,
    space_id: Uuid,
}

#[derive(FromRow)]
struct SubRow {
    id: Uuid,
    name: String,
    amount_minor: i64,
    currency: String,
    interval: String,
    interval_count: i32,
    anchor_date: NaiveDate,
    notice_days: Option<i32>,
    ends_on: Option<NaiveDate>,
    space_id: Uuid,
}

/// Items other apps put on the calendar in `[from, to]`, for the apps that are on: open bill due
/// dates (Invoices), renewals and cancel-by deadlines (Subscriptions) and birthdays (Contacts).
async fn linked_items(
    db: &PgPool,
    v: &Viewer,
    scope: &crate::spaces::Scope,
    apps: AppSet,
    from: NaiveDate,
    to: NaiveDate,
    tz: Tz,
) -> Result<Vec<Occurrence>> {
    let mut out = Vec::new();
    // Bills and renewals follow their own space.
    if apps.contains(AppId::Money) {
        out.extend(bill_dates(db, v, scope, from, to, tz).await?);
        out.extend(subscription_dates(db, v, scope, from, to, tz).await?);
    }
    // Birthdays follow the space of their address book.
    if apps.contains(AppId::Contacts) {
        out.extend(crate::contacts::birthday_items(db, v, scope, from, to, tz).await?);
    }
    Ok(out)
}

#[derive(FromRow)]
struct TaskDue {
    id: Uuid,
    title: String,
    due_date: NaiveDate,
    due_time: Option<NaiveTime>,
    repeats: bool,
    space_id: Uuid,
}

/// The open tasks and sub-tasks due between two days. One with a time takes half an hour. They are
/// only for the member's own calendar: neither feeds, links nor digests have them.
async fn task_dates(
    db: &PgPool,
    v: &Viewer,
    scope: &Scope,
    from: NaiveDate,
    to: NaiveDate,
    tz: Tz,
) -> Result<Vec<Occurrence>> {
    let tasks = sqlx::query_as::<_, TaskDue>(&format!(
        "SELECT t.id, t.title, t.due_date, t.due_time, t.repeat IS NOT NULL AS repeats, l.space_id
         FROM todo_tasks t JOIN todo_lists l ON l.id = t.list_id
         WHERE t.household_id = $1 AND t.completed_at IS NULL AND t.due_date BETWEEN $2 AND $3
           AND {} AND {}",
        Viewer::sql("l.space_id", 4),
        Scope::sql("l.space_id", 5)
    ))
    .bind(v.household_id)
    .bind(from)
    .bind(to)
    .bind(v.bind())
    .bind(scope.family)
    .bind(scope.owners.as_deref())
    .fetch_all(db)
    .await?;
    Ok(tasks
        .into_iter()
        .map(|t| {
            let (starts_at, ends_at) = match t.due_time {
                Some(h) => {
                    let at = ics::local_to_utc(t.due_date.and_time(h), tz);
                    (at, at + chrono::Duration::minutes(30))
                }
                None => (
                    midnight(t.due_date, tz),
                    midnight(t.due_date + Days::new(1), tz),
                ),
            };
            Occurrence {
                id: format!("todo:{}", t.id),
                kind: "todo".into(),
                ref_id: t.id,
                title: t.title,
                starts_at,
                ends_at,
                all_day: t.due_time.is_none(),
                date: t.due_date,
                end_date: t.due_date,
                location: String::new(),
                recurring: t.repeats,
                amount_minor: None,
                currency: None,
                age: None,
                space_id: Some(t.space_id),
                calendar_id: None,
                color: None,
                invited: false,
                meeting_url: None,
                detached: false,
            }
        })
        .collect())
}

async fn bill_dates(
    db: &PgPool,
    v: &Viewer,
    scope: &Scope,
    from: NaiveDate,
    to: NaiveDate,
    tz: Tz,
) -> Result<Vec<Occurrence>> {
    let mut out = Vec::new();
    let invoices = sqlx::query_as::<_, InvoiceDue>(
        &format!(
            "SELECT id, payee, amount_minor, currency, due_date, space_id FROM invoices
             WHERE household_id = $1 AND status = 'open' AND due_date BETWEEN $2 AND $3 AND {} AND {}",
            Viewer::sql("space_id", 4),
            Scope::sql("space_id", 5)
        ),
    )
    .bind(v.household_id)
    .bind(from)
    .bind(to)
    .bind(v.bind())
    .bind(scope.family)
    .bind(scope.owners.as_deref())
    .fetch_all(db)
    .await?;
    for i in invoices {
        out.push(money_item(
            format!("invoice:{}", i.id),
            "invoice",
            i.id,
            i.payee,
            i.due_date,
            tz,
            i.amount_minor,
            i.currency,
            i.space_id,
        ));
    }
    Ok(out)
}

async fn subscription_dates(
    db: &PgPool,
    v: &Viewer,
    scope: &Scope,
    from: NaiveDate,
    to: NaiveDate,
    tz: Tz,
) -> Result<Vec<Occurrence>> {
    let mut out = Vec::new();
    let subs = sqlx::query_as::<_, SubRow>(&format!(
        "SELECT id, name, amount_minor, currency, interval, interval_count, anchor_date,
                    notice_days, ends_on, space_id
             FROM subscriptions WHERE household_id = $1 AND status = 'active' AND {} AND {}",
        Viewer::sql("space_id", 2),
        Scope::sql("space_id", 3)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .bind(scope.family)
    .bind(scope.owners.as_deref())
    .fetch_all(db)
    .await?;
    for s in subs {
        let count = s.interval_count.max(1) as u32;
        let notice = s.notice_days.unwrap_or(0).max(0) as u64;
        let horizon = to + Days::new(notice);
        let mut k = subscriptions::first_index_on_or_after(s.anchor_date, &s.interval, count, from);
        while let Some(r) = subscriptions::occurrence(s.anchor_date, &s.interval, count, k) {
            if r > horizon || s.ends_on.is_some_and(|e| r > e) {
                break;
            }
            if r <= to {
                out.push(money_item(
                    format!("renewal:{}:{r}", s.id),
                    "renewal",
                    s.id,
                    s.name.clone(),
                    r,
                    tz,
                    s.amount_minor,
                    s.currency.clone(),
                    s.space_id,
                ));
            }
            if notice > 0
                && let Some(c) = r.checked_sub_days(Days::new(notice))
                && c >= from
                && c <= to
            {
                out.push(money_item(
                    format!("cancel_by:{}:{r}", s.id),
                    "cancel_by",
                    s.id,
                    s.name.clone(),
                    c,
                    tz,
                    s.amount_minor,
                    s.currency.clone(),
                    s.space_id,
                ));
            }
            k += 1;
        }
    }
    Ok(out)
}

/// Everything on the calendar between two days (inclusive) in the client's time zone, leaving out
/// the calendars the member hid.
pub async fn range(
    db: &PgPool,
    v: &Viewer,
    apps: AppSet,
    q: RangeQuery,
) -> Result<Vec<Occurrence>> {
    let only = match q
        .calendars
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        Some(list) => Some(
            list.split(',')
                .map(|id| {
                    Uuid::parse_str(id.trim()).map_err(|_| Error::validation("invalid calendar id"))
                })
                .collect::<Result<Vec<_>>>()?,
        ),
        None => None,
    };
    let cals: Vec<_> = calendars::list(db, v)
        .await?
        .into_iter()
        .filter(|c| !c.hidden && only.as_ref().is_none_or(|o| o.contains(&c.id)))
        .collect();
    let wanted = q.todo == Some(true) && apps.contains(AppId::Todo);
    let (from, to, scope) = (q.from, q.to, v.scope(q.space));
    let tz = parse_tz(q.tz.as_deref().unwrap_or("UTC"))?;
    let mut out = range_in(db, v, apps, q, &cals, true).await?;
    if wanted {
        out.extend(task_dates(db, v, &scope, from, to, tz).await?);
        in_order(&mut out);
    }
    Ok(out)
}

fn in_order(items: &mut [Occurrence]) {
    items.sort_by(|a, b| {
        (a.date, !a.all_day, a.starts_at, &a.title).cmp(&(
            b.date,
            !b.all_day,
            b.starts_at,
            &b.title,
        ))
    });
}

/// The range over the given calendars (which the viewer can see).
pub async fn range_in(
    db: &PgPool,
    v: &Viewer,
    apps: AppSet,
    q: RangeQuery,
    cals: &[calendars::Calendar],
    invited: bool,
) -> Result<Vec<Occurrence>> {
    let scope = v.scope(q.space);
    range_over(db, v, apps, q, cals, invited, scope).await
}

/// [`range_in`] over the spaces of `scope`, whatever the member selected.
async fn range_over(
    db: &PgPool,
    v: &Viewer,
    apps: AppSet,
    q: RangeQuery,
    cals: &[calendars::Calendar],
    invited: bool,
    scope: Scope,
) -> Result<Vec<Occurrence>> {
    let household_id = v.household_id;
    let ids: Vec<Uuid> = cals.iter().map(|c| c.id).collect();
    let color = |id: Uuid| cals.iter().find(|c| c.id == id).map(|c| c.color.clone());
    let tz = parse_tz(q.tz.as_deref().unwrap_or("UTC"))?;
    if q.to < q.from {
        return Err(Error::validation("`to` is before `from`"));
    }
    if (q.to - q.from).num_days() > MAX_RANGE_DAYS {
        return Err(Error::validation("range is too long"));
    }
    let wstart = midnight(q.from, tz);
    let wend = midnight(q.to + Days::new(1), tz);
    let events = sqlx::query_as::<_, Event>(&format!(
        "SELECT {COLUMNS} FROM events
         WHERE household_id = $1 AND starts_at < $3
           AND (rrule IS NOT NULL OR ends_at > $2 OR starts_at >= $2)
           AND (({} AND calendar_id = ANY($6))
                OR EXISTS (SELECT 1 FROM event_attendees a WHERE a.event_id = events.id
                           AND a.user_id = $7 AND a.partstat <> 'declined'))",
        Scope::sql("space_id", 4)
    ))
    .bind(household_id)
    .bind(wstart - chrono::Duration::days(1))
    .bind(wend + chrono::Duration::days(1))
    .bind(scope.family)
    .bind(&scope.owners)
    .bind(&ids)
    // Events the member is invited to show unless they look at the Family's only.
    .bind(
        v.user_id
            .filter(|_| invited && q.space != Some(SpaceFilter::Family)),
    )
    .fetch_all(db)
    .await?;
    // Occurrences a calendar app changed are shown by their own rows instead.
    let series: Vec<Uuid> = events
        .iter()
        .filter(|e| e.rrule.is_some())
        .map(|e| e.id)
        .collect();
    let overridden: Vec<(Uuid, DateTime<Utc>)> = if series.is_empty() {
        vec![]
    } else {
        sqlx::query_as("SELECT parent_id, recurrence_id FROM events WHERE parent_id = ANY($1)")
            .bind(&series)
            .fetch_all(db)
            .await?
    };

    let mut out = Vec::new();
    for ev in &events {
        let dur = ev.ends_at - ev.starts_at;
        // All-day events keep their own calendar days; timed ones are shown in the client's zone.
        let span_tz: Tz = if ev.all_day {
            ev.tz.parse().unwrap_or(tz)
        } else {
            tz
        };
        // All-day events are matched by calendar day, so look a day either side for them.
        let (lo, hi) = if ev.all_day {
            (
                wstart - chrono::Duration::days(1),
                wend + chrono::Duration::days(1),
            )
        } else {
            (wstart, wend)
        };
        for s in occurrence_starts(ev, lo, hi) {
            if ev.rrule.is_some() && overridden.contains(&(ev.id, s)) {
                continue;
            }
            let (date, end_date) = day_span(s, s + dur, span_tz);
            if ev.all_day && (end_date < q.from || date > q.to) {
                continue;
            }
            out.push(Occurrence {
                id: format!("{}:{}", ev.id, s.timestamp()),
                kind: "event".into(),
                ref_id: ev.id,
                title: ev.title.clone(),
                starts_at: s,
                ends_at: s + dur,
                all_day: ev.all_day,
                date,
                end_date,
                location: ev.location.clone(),
                recurring: ev.rrule.is_some(),
                amount_minor: None,
                currency: None,
                age: None,
                space_id: Some(ev.space_id),
                calendar_id: Some(ev.calendar_id),
                color: color(ev.calendar_id),
                invited: !ids.contains(&ev.calendar_id),
                meeting_url: ev.meeting_url.clone(),
                detached: ev.parent_id.is_some(),
            });
        }
    }
    out.extend(linked_items(db, v, &scope, apps, q.from, q.to, tz).await?);
    in_order(&mut out);
    Ok(out)
}

/// Every event of `cals` that the viewer sees, whatever they hide or select in their own view.
async fn in_calendars(db: &PgPool, v: &Viewer, cals: &[Uuid]) -> Result<Vec<Event>> {
    Ok(sqlx::query_as::<_, Event>(&format!(
        "SELECT {COLUMNS} FROM events
         WHERE household_id = $1 AND calendar_id = ANY($2) AND {}
         ORDER BY starts_at, id",
        Viewer::sql("space_id", 3)
    ))
    .bind(v.household_id)
    .bind(cals)
    .bind(v.bind())
    .fetch_all(db)
    .await?)
}

/// Whether an occurrence of the event starts at `at`.
async fn occurs_at(db: &PgPool, v: &Viewer, id: Uuid, at: DateTime<Utc>) -> Result<bool> {
    let ev = get(db, v, id).await?;
    Ok(occurrence_starts(&ev, at, at + chrono::Duration::seconds(1)).contains(&at))
}

// ---------------------------------------------------------------- Search

/// How far a search looks for the closest occurrence of a repeating event, on each side of today.
const SEARCH_DAYS: i64 = 400;
/// How many matching events a search dates and sorts.
const SEARCH_MATCHES: usize = 500;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct EventSearchQuery {
    /// Words of the title or the place, whatever their case and accents.
    pub q: String,
    /// IANA time zone the days are given in (default UTC).
    pub tz: Option<String>,
    /// 1 to 50, 10 by default.
    pub limit: Option<usize>,
}

/// Events whose title and place hold every word, among those the calendar shows the member: their
/// selected spaces, without the calendars they hid, and what they are invited to. Each event comes
/// once, at its next occurrence, or its last one when it is over. The next ones first, then the
/// most recent.
pub async fn search(
    db: &PgPool,
    v: &Viewer,
    q: EventSearchQuery,
    now: DateTime<Utc>,
) -> Result<Vec<Occurrence>> {
    let tz = parse_tz(q.tz.as_deref().unwrap_or("UTC"))?;
    let words: Vec<String> = fold(&q.q).split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return Ok(vec![]);
    }
    let cals: Vec<_> = calendars::list(db, v)
        .await?
        .into_iter()
        .filter(|c| !c.hidden)
        .collect();
    let ids: Vec<Uuid> = cals.iter().map(|c| c.id).collect();
    let scope = v.scope(None);
    let texts: Vec<(Uuid, String, String)> = sqlx::query_as(&format!(
        "SELECT id, title, location FROM events
         WHERE household_id = $1
           AND (({} AND calendar_id = ANY($4))
                OR EXISTS (SELECT 1 FROM event_attendees a WHERE a.event_id = events.id
                           AND a.user_id = $5 AND a.partstat <> 'declined'))
         ORDER BY rrule IS NULL, starts_at DESC",
        Scope::sql("space_id", 2)
    ))
    .bind(v.household_id)
    .bind(scope.family)
    .bind(&scope.owners)
    .bind(&ids)
    .bind(v.user_id)
    .fetch_all(db)
    .await?;
    let found: Vec<Uuid> = texts
        .into_iter()
        .filter(|(_, title, location)| {
            let text = fold(&format!("{title} {location}"));
            words.iter().all(|w| text.contains(w.as_str()))
        })
        .map(|(id, ..)| id)
        .take(SEARCH_MATCHES)
        .collect();
    if found.is_empty() {
        return Ok(vec![]);
    }
    let events = sqlx::query_as::<_, Event>(&format!(
        "SELECT {COLUMNS} FROM events WHERE household_id = $1 AND id = ANY($2)"
    ))
    .bind(v.household_id)
    .bind(&found)
    .fetch_all(db)
    .await?;
    // Occurrences a calendar app changed have rows of their own.
    let overridden: Vec<(Uuid, DateTime<Utc>)> = sqlx::query_as(
        "SELECT parent_id, recurrence_id FROM events
         WHERE parent_id = ANY($1) AND recurrence_id IS NOT NULL",
    )
    .bind(&found)
    .fetch_all(db)
    .await?;

    let mut out: Vec<Occurrence> = events
        .iter()
        // One changed occurrence of a series that is found too: the series stands for it.
        .filter(|e| e.parent_id.is_none_or(|p| !found.contains(&p)))
        .map(|ev| {
            let kept = |s: &DateTime<Utc>| !overridden.contains(&(ev.id, *s));
            let reach = chrono::Duration::days(SEARCH_DAYS);
            let start = if ev.rrule.is_none() {
                ev.starts_at
            } else {
                occurrence_starts(ev, now, now + reach)
                    .into_iter()
                    .find(kept)
                    .or_else(|| {
                        occurrence_starts(ev, now - reach, now)
                            .into_iter()
                            .rfind(kept)
                    })
                    .unwrap_or(ev.starts_at)
            };
            let end = start + (ev.ends_at - ev.starts_at);
            // All-day events keep their own calendar days; timed ones are shown in the client's zone.
            let span_tz: Tz = if ev.all_day {
                ev.tz.parse().unwrap_or(tz)
            } else {
                tz
            };
            let (date, end_date) = day_span(start, end, span_tz);
            let calendar = cals.iter().find(|c| c.id == ev.calendar_id);
            Occurrence {
                id: format!("{}:{}", ev.id, start.timestamp()),
                kind: "event".into(),
                ref_id: ev.id,
                title: ev.title.clone(),
                starts_at: start,
                ends_at: end,
                all_day: ev.all_day,
                date,
                end_date,
                location: ev.location.clone(),
                recurring: ev.rrule.is_some(),
                amount_minor: None,
                currency: None,
                age: None,
                space_id: Some(ev.space_id),
                calendar_id: Some(ev.calendar_id),
                color: calendar.map(|c| c.color.clone()),
                invited: calendar.is_none(),
                meeting_url: ev.meeting_url.clone(),
                detached: ev.parent_id.is_some(),
            }
        })
        .collect();
    out.sort_by_key(|o| {
        let at = o.starts_at.timestamp();
        let over = o.ends_at < now;
        (over, if over { -at } else { at }, o.ref_id)
    });
    out.truncate(q.limit.unwrap_or(10).clamp(1, 50));
    Ok(out)
}

// ---------------------------------------------------------------- ICS

/// Import events from an ICS file, updating those whose UID already exists.
pub async fn import_ics(
    db: &PgPool,
    v: &Viewer,
    bytes: &[u8],
    tz: &str,
    calendar_id: Option<Uuid>,
    space: Option<Space>,
) -> Result<IcsImportResult> {
    let (household_id, user_id) = (v.household_id, v.user_id);
    let cal = calendars::for_event(db, v, calendar_id, space, None).await?;
    let tz = parse_tz(tz)?;
    let text = String::from_utf8_lossy(bytes);
    let events = ics::parse(&text, tz).map_err(Error::validation)?;
    let mut res = IcsImportResult {
        created: 0,
        updated: 0,
    };
    let mut tx = db.begin().await?;
    // Changed occurrences come in through CalDAV; an imported file keeps its series.
    for e in events.into_iter().filter(|e| e.recurrence_id.is_none()) {
        let ev_tz: Tz = e.tz.parse().unwrap_or(tz);
        let title = if e.title.trim().is_empty() {
            "(untitled)".to_string()
        } else {
            e.title
        };
        // A rule we can't expand is dropped rather than failing the whole import.
        let rrule = check_rrule(e.rrule, e.starts_at, ev_tz).ok().flatten();
        let (starts_at, ends_at) = if e.all_day {
            normalize_all_day(e.starts_at, e.ends_at, ev_tz)
        } else {
            (e.starts_at, e.ends_at)
        };
        let (inserted,): (bool,) = sqlx::query_as(
            "INSERT INTO events (id, household_id, uid, title, starts_at, ends_at, all_day, tz,
                                 location, notes, rrule, exdates, source, created_by, space_id,
                                 calendar_id, reminders, dav_name)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, 'ics', $13, $14, $15, $16,
                     $1::text || '.ics')
             ON CONFLICT (calendar_id, uid) WHERE parent_id IS NULL DO UPDATE SET
                reminders = EXCLUDED.reminders, ics = NULL,
                title = EXCLUDED.title, starts_at = EXCLUDED.starts_at, ends_at = EXCLUDED.ends_at,
                all_day = EXCLUDED.all_day, tz = EXCLUDED.tz, location = EXCLUDED.location,
                notes = EXCLUDED.notes, rrule = EXCLUDED.rrule, exdates = EXCLUDED.exdates
             RETURNING (xmax = 0)",
        )
        .bind(new_id())
        .bind(household_id)
        .bind(e.uid.chars().take(500).collect::<String>())
        .bind(title.trim().chars().take(300).collect::<String>())
        .bind(starts_at)
        .bind(ends_at)
        .bind(e.all_day)
        .bind(ev_tz.name())
        .bind(e.location.trim())
        .bind(e.notes.trim())
        .bind(&rrule)
        .bind(&e.exdates)
        .bind(user_id)
        .bind(cal.space_id)
        .bind(cal.id)
        .bind(check_reminders(e.reminders).unwrap_or_default())
        .fetch_one(&mut *tx)
        .await?;
        if inserted {
            res.created += 1;
        } else {
            res.updated += 1;
        }
    }
    tx.commit().await?;
    Ok(res)
}

/// A member's calendar as ICS: their events and the Family's, plus money dates from a month ago
/// to a year ahead.
pub async fn export_ics(db: &PgPool, v: &Viewer, apps: AppSet, today: NaiveDate) -> Result<String> {
    let household_id = v.household_id;
    let (name,): (String,) = sqlx::query_as("SELECT name FROM households WHERE id = $1")
        .bind(household_id)
        .fetch_one(db)
        .await?;
    let events = sqlx::query_as::<_, Event>(&format!(
        "SELECT {COLUMNS} FROM events WHERE household_id = $1 AND {} ORDER BY starts_at",
        Viewer::sql("space_id", 2)
    ))
    .bind(household_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let mut out: Vec<ics::OutEvent> = events.into_iter().map(out_event).collect();
    let from = today - Days::new(31);
    let to = today + Days::new(366);
    // An export is everything the member sees, whichever spaces they selected.
    let all = Scope {
        family: true,
        owners: v.bind(),
    };
    for m in linked_items(db, v, &all, apps, from, to, chrono_tz::UTC).await? {
        let amount = m
            .amount_minor
            .zip(m.currency.as_deref())
            .map(|(a, c)| crate::money::format_plain(a, c))
            .unwrap_or_default();
        let title = match m.kind.as_str() {
            "invoice" => format!("💳 {} · {amount}", m.title),
            "renewal" => format!("↻ {} · {amount}", m.title),
            "birthday" => format!("🎂 {}", m.title),
            _ => format!("⚠ Cancel {} by today", m.title),
        };
        out.push(ics::OutEvent::new(
            format!("{}@homy", m.id.replace(':', "-")),
            title,
            m.starts_at,
            m.ends_at,
            true,
            "UTC".into(),
            String::new(),
            String::new(),
        ));
    }
    Ok(ics::write(&name, &out, Utc::now()))
}

/// The VEVENT Homy writes for an event, from its fields.
pub(crate) fn out_event(e: Event) -> ics::OutEvent {
    ics::OutEvent {
        rrule: e.rrule,
        exdates: e.exdates,
        recurrence_id: e.recurrence_id,
        reminders: e.reminders,
        organizer: e.organizer_email.map(|email| ics::Person {
            email,
            name: e.organizer_name,
        }),
        attendees: e
            .guests
            .into_iter()
            .map(|g| ics::Attendee {
                email: g.email,
                name: g.name,
                partstat: g.partstat,
            })
            .collect(),
        meeting_url: e.meeting_url,
        sequence: e.sequence,
        ..ics::OutEvent::new(
            e.uid,
            e.title,
            e.starts_at,
            e.ends_at,
            e.all_day,
            e.tz,
            e.location,
            e.notes,
        )
    }
}

// ---------------------------------------------------------------- feed

pub async fn feed_status(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<FeedStatus> {
    let row: Option<(DateTime<Utc>,)> = sqlx::query_as(
        "SELECT created_at FROM calendar_feeds WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(FeedStatus {
        active: row.is_some(),
        created_at: row.map(|r| r.0),
    })
}

/// Create the member's feed token, replacing any previous one.
pub async fn rotate_feed(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<FeedToken> {
    let (token, hash) = auth::generate_token("hcal_");
    let (created_at,): (DateTime<Utc>,) = sqlx::query_as(
        "INSERT INTO calendar_feeds (household_id, user_id, token_hash) VALUES ($1, $2, $3)
         ON CONFLICT (household_id, user_id)
         DO UPDATE SET token_hash = EXCLUDED.token_hash, created_at = now()
         RETURNING created_at",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(hash)
    .fetch_one(db)
    .await?;
    Ok(FeedToken { token, created_at })
}

pub async fn revoke_feed(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM calendar_feeds WHERE household_id = $1 AND user_id = $2")
        .bind(household_id)
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

/// The household and member a feed token belongs to.
pub async fn feed_owner(db: &PgPool, token: &str) -> Result<(Uuid, Uuid)> {
    sqlx::query_as("SELECT household_id, user_id FROM calendar_feeds WHERE token_hash = $1")
        .bind(auth::hash_token(token))
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("calendar feed"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn until_becomes_utc() {
        let z = chrono_tz::Europe::Zurich;
        assert_eq!(
            normalize_rrule("RRULE:FREQ=WEEKLY;UNTIL=20261231", z),
            "FREQ=WEEKLY;UNTIL=20261231T225959Z"
        );
        assert_eq!(
            normalize_rrule("FREQ=DAILY;COUNT=3", z),
            "FREQ=DAILY;COUNT=3"
        );
    }

    #[test]
    fn all_day_snaps_to_midnight() {
        let z = chrono_tz::Europe::Zurich;
        let s = Utc.with_ymd_and_hms(2026, 12, 24, 10, 0, 0).unwrap();
        let (a, b) = normalize_all_day(s, s, z);
        assert_eq!(
            a.with_timezone(&z).to_rfc3339(),
            "2026-12-24T00:00:00+01:00"
        );
        assert_eq!(
            b.with_timezone(&z).to_rfc3339(),
            "2026-12-25T00:00:00+01:00"
        );
        assert_eq!(day_span(a, b, z), (s.date_naive(), s.date_naive()));
    }
}
