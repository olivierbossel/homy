//! Guests of events: who is invited, their answers, and email invitations (iMIP) to guests
//! outside the household.
//!
//! Guests are rows of `event_attendees`. Each change that matters to guests bumps the event's
//! `sequence`; the `calendar.invite` job emails every outside guest whose `notified_seq` is
//! behind. Removed guests and deleted events get a `calendar.cancel` job carrying the CANCEL,
//! because their rows are gone by the time it runs. Only events of Homy's own calendars are
//! emailed: external calendars hand guests to their service.

use super::{COLUMNS, Event, ics, out_event};
use crate::{
    Error, Result,
    mail::{Mail, Mailer},
    secret::ServerKey,
    spaces::Viewer,
};
use chrono::Utc;
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

pub const MAX_GUESTS: usize = 100;
pub const ANSWERS: &[&str] = &["needs-action", "accepted", "tentative", "declined"];
pub const INVITE_JOB: &str = "calendar.invite";
pub const CANCEL_JOB: &str = "calendar.cancel";

/// A guest and their answer: `needs-action`, `accepted`, `tentative` or `declined`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Guest {
    pub email: String,
    #[serde(default)]
    pub name: String,
    /// The household member with this email.
    pub user_id: Option<Uuid>,
    pub partstat: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct NewGuest {
    pub email: String,
    #[serde(default)]
    pub name: String,
}

/// A guest to keep or add, and their answer when the source knows it (an ICS from a device).
#[derive(Debug, Clone)]
pub(crate) struct Wanted {
    pub email: String,
    pub name: String,
    pub partstat: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct Removed {
    pub email: String,
    pub name: String,
    pub user_id: Option<Uuid>,
    pub notified: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Changes {
    pub added: Vec<String>,
    pub removed: Vec<Removed>,
}

/// `bea@Example.com ` → `bea@example.com`; refuses what isn't an address.
pub fn clean_email(email: &str) -> Result<String> {
    let e = email
        .trim()
        .trim_start_matches("mailto:")
        .to_ascii_lowercase();
    let ok = match e.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !e
                    .chars()
                    .any(|c| c.is_whitespace() || "<>,;\"()[]\\:".contains(c))
                && e.matches('@').count() == 1
        }
        None => false,
    };
    if !ok || e.len() > 254 {
        return Err(Error::validation(format!(
            "not an email address: {}",
            email.trim()
        )));
    }
    Ok(e)
}

/// The guests a client asked for: cleaned, without duplicates or the organizer.
pub(crate) fn wanted(list: &[NewGuest], organizer: Option<&str>) -> Result<Vec<Wanted>> {
    let mut out: Vec<Wanted> = Vec::new();
    for g in list {
        let email = clean_email(&g.email)?;
        if Some(email.as_str()) == organizer || out.iter().any(|w| w.email == email) {
            continue;
        }
        out.push(Wanted {
            email,
            name: g.name.trim().chars().take(200).collect(),
            partstat: None,
        });
    }
    if out.len() > MAX_GUESTS {
        return Err(Error::validation(format!("at most {MAX_GUESTS} guests")));
    }
    Ok(out)
}

/// Guests read from an event's ICS (a device or a synced service), with their answers.
pub(crate) fn wanted_from_ics(list: &[ics::Attendee], organizer: Option<&str>) -> Vec<Wanted> {
    let mut out: Vec<Wanted> = Vec::new();
    for a in list {
        let Ok(email) = clean_email(&a.email) else {
            continue;
        };
        if Some(email.as_str()) == organizer || out.iter().any(|w| w.email == email) {
            continue;
        }
        out.push(Wanted {
            email,
            name: a.name.trim().chars().take(200).collect(),
            partstat: Some(a.partstat.clone()),
        });
        if out.len() >= MAX_GUESTS {
            break;
        }
    }
    out
}

/// Make an event's guests exactly `wanted`, keeping answers of guests who stay (unless the
/// source gives one). Matches emails to household members.
pub(crate) async fn replace(
    conn: &mut PgConnection,
    household_id: Uuid,
    event_id: Uuid,
    wanted: &[Wanted],
) -> Result<Changes> {
    let current: Vec<(String, String, Option<Uuid>, Option<i32>)> = sqlx::query_as(
        "SELECT lower(email), name, user_id, notified_seq FROM event_attendees WHERE event_id = $1",
    )
    .bind(event_id)
    .fetch_all(&mut *conn)
    .await?;
    let emails: Vec<String> = wanted.iter().map(|w| w.email.clone()).collect();
    let members: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT lower(u.email), u.id FROM users u
         JOIN household_members m ON m.user_id = u.id AND m.household_id = $1
         WHERE lower(u.email) = ANY($2)",
    )
    .bind(household_id)
    .bind(&emails)
    .fetch_all(&mut *conn)
    .await?;
    let mut changes = Changes::default();
    for (email, name, user_id, notified) in &current {
        if !emails.contains(email) {
            changes.removed.push(Removed {
                email: email.clone(),
                name: name.clone(),
                user_id: *user_id,
                notified: notified.is_some(),
            });
        }
    }
    if !changes.removed.is_empty() {
        let gone: Vec<String> = changes.removed.iter().map(|r| r.email.clone()).collect();
        sqlx::query("DELETE FROM event_attendees WHERE event_id = $1 AND lower(email) = ANY($2)")
            .bind(event_id)
            .bind(&gone)
            .execute(&mut *conn)
            .await?;
    }
    for w in wanted {
        if !current.iter().any(|c| c.0 == w.email) {
            changes.added.push(w.email.clone());
        }
        let member = members.iter().find(|m| m.0 == w.email).map(|m| m.1);
        sqlx::query(
            "INSERT INTO event_attendees (id, event_id, household_id, email, name, user_id, partstat)
             VALUES ($1, $2, $3, $4, $5, $6, coalesce($7, 'needs-action'))
             ON CONFLICT (event_id, lower(email)) DO UPDATE SET
                 name = CASE WHEN EXCLUDED.name <> '' THEN EXCLUDED.name ELSE event_attendees.name END,
                 user_id = EXCLUDED.user_id,
                 partstat = coalesce($7, event_attendees.partstat)",
        )
        .bind(Uuid::now_v7())
        .bind(event_id)
        .bind(household_id)
        .bind(&w.email)
        .bind(&w.name)
        .bind(member)
        .bind(w.partstat.as_deref().filter(|p| ANSWERS.contains(p)))
        .execute(&mut *conn)
        .await?;
    }
    Ok(changes)
}

/// Make the member the event's organizer if it has none yet.
pub(crate) async fn set_organizer(
    conn: &mut PgConnection,
    event_id: Uuid,
    user_id: Uuid,
) -> Result<()> {
    sqlx::query(
        "UPDATE events e SET organizer_email = lower(u.email), organizer_name = u.name
         FROM users u WHERE e.id = $1 AND u.id = $2 AND e.organizer_email IS NULL",
    )
    .bind(event_id)
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Whether guests need to hear about a change between two versions of an event.
pub(crate) fn significant(a: &Event, b: &Event) -> bool {
    a.title != b.title
        || a.starts_at != b.starts_at
        || a.ends_at != b.ends_at
        || a.all_day != b.all_day
        || a.rrule != b.rrule
        || a.location != b.location
        || a.meeting_url != b.meeting_url
}

async fn is_local(conn: &mut PgConnection, event_id: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT c.account_id IS NULL AND c.source = 'local'
         FROM events e JOIN calendars c ON c.id = e.calendar_id WHERE e.id = $1",
    )
    .bind(event_id)
    .fetch_optional(&mut *conn)
    .await?
    .unwrap_or(false))
}

/// After a change: bump the sequence when it matters, and queue emails for an event of a Homy
/// calendar (new guests, updates and cancellations). `before` is the event before the change
/// (`None` for a new one); `base_url` is where answer links point.
pub(crate) async fn after_change(
    conn: &mut PgConnection,
    before: Option<&Event>,
    after: &Event,
    changes: &Changes,
    base_url: Option<&str>,
) -> Result<()> {
    if !is_local(conn, after.id).await? {
        return Ok(());
    }
    let bump = before.is_some_and(|b| significant(b, after)) && !after.guests.is_empty();
    if bump {
        sqlx::query("UPDATE events SET sequence = sequence + 1 WHERE id = $1")
            .bind(after.id)
            .execute(&mut *conn)
            .await?;
    }
    let notified: Vec<&Removed> = changes
        .removed
        .iter()
        .filter(|r| r.notified && r.user_id.is_none())
        .collect();
    if !notified.is_empty() {
        let mut ev = before.cloned().unwrap_or_else(|| after.clone());
        ev.sequence += 1;
        queue_cancel(
            conn,
            &ev,
            notified
                .iter()
                .map(|r| (r.email.clone(), r.name.clone()))
                .collect(),
        )
        .await?;
    }
    let outside = after.guests.iter().any(|g| g.user_id.is_none());
    if outside && (bump || !changes.added.is_empty()) {
        let household = after_household(conn, after.id).await?;
        homy_jobs::enqueue(
            &mut *conn,
            homy_jobs::NewJob::new(
                INVITE_JOB,
                json!({"event_id": after.id, "base_url": base_url}),
            )
            .household(household)
            .max_attempts(8),
        )
        .await?;
    }
    Ok(())
}

async fn after_household(conn: &mut PgConnection, event_id: Uuid) -> Result<Uuid> {
    Ok(
        sqlx::query_scalar("SELECT household_id FROM events WHERE id = $1")
            .bind(event_id)
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// Queue a CANCEL to these guests for this version of the event.
async fn queue_cancel(
    conn: &mut PgConnection,
    ev: &Event,
    to: Vec<(String, String)>,
) -> Result<()> {
    if to.is_empty() {
        return Ok(());
    }
    let household = after_household(conn, ev.id).await?;
    let mut out = out_event(ev.clone());
    out.attendees
        .retain(|a| to.iter().any(|(e, _)| *e == a.email));
    for (email, name) in &to {
        if !out.attendees.iter().any(|a| a.email == *email) {
            out.attendees.push(ics::Attendee {
                email: email.clone(),
                name: name.clone(),
                partstat: "needs-action".into(),
            });
        }
    }
    let text = ics::write_itip("CANCEL", &[out], Utc::now());
    homy_jobs::enqueue(
        &mut *conn,
        homy_jobs::NewJob::new(
            CANCEL_JOB,
            json!({
                "to": to,
                "ics": text,
                "title": ev.title,
                "when": when(ev, "en"),
                "organizer": [ev.organizer_name, ev.organizer_email],
            }),
        )
        .household(household)
        .max_attempts(8),
    )
    .await?;
    Ok(())
}

/// Before an event is deleted: cancel it for outside guests who were emailed.
pub(crate) async fn before_delete(conn: &mut PgConnection, ev: &Event) -> Result<()> {
    if !is_local(conn, ev.id).await? {
        return Ok(());
    }
    let to: Vec<(String, String)> = sqlx::query_as(
        "SELECT email, name FROM event_attendees
         WHERE event_id = $1 AND user_id IS NULL AND notified_seq IS NOT NULL",
    )
    .bind(ev.id)
    .fetch_all(&mut *conn)
    .await?;
    let mut ev = ev.clone();
    ev.sequence += 1;
    queue_cancel(conn, &ev, to).await
}

// ---------------------------------------------------------------- members' answers

/// An event the member is a guest of (whatever calendar it is in).
pub async fn get_invited(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Event> {
    let user = v.user_id.ok_or_else(|| Error::not_found("event"))?;
    sqlx::query_as::<_, Event>(&format!(
        "SELECT {COLUMNS} FROM events WHERE id = $1 AND household_id = $2
         AND EXISTS (SELECT 1 FROM event_attendees a WHERE a.event_id = events.id AND a.user_id = $3)"
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(user)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("event"))
}

/// Upcoming events the member was invited to and hasn't answered.
pub async fn invitations(db: &PgPool, v: &Viewer) -> Result<Vec<Event>> {
    let user = v.user_id.ok_or_else(|| Error::not_found("member"))?;
    Ok(sqlx::query_as::<_, Event>(&format!(
        "SELECT {COLUMNS} FROM events WHERE household_id = $1
           AND (rrule IS NOT NULL OR ends_at > now())
           AND EXISTS (SELECT 1 FROM event_attendees a WHERE a.event_id = events.id
                       AND a.user_id = $2 AND a.partstat = 'needs-action')
         ORDER BY starts_at LIMIT 50"
    ))
    .bind(v.household_id)
    .bind(user)
    .fetch_all(db)
    .await?)
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct Answer {
    /// `accepted`, `tentative` or `declined`.
    pub answer: String,
}

pub(crate) fn check_answer(a: &str) -> Result<&str> {
    match a {
        "accepted" | "tentative" | "declined" => Ok(a),
        _ => Err(Error::validation(
            "the answer is accepted, tentative or declined",
        )),
    }
}

/// Record a guest's answer and let devices and services know (the event changes).
async fn record(db: &PgPool, attendee: Uuid, answer: &str) -> Result<Uuid> {
    let mut tx = db.begin().await?;
    let event: Uuid = sqlx::query_scalar(
        "UPDATE event_attendees SET partstat = $2, responded_at = now() WHERE id = $1
         RETURNING event_id",
    )
    .bind(attendee)
    .bind(answer)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| Error::not_found("invitation"))?;
    sqlx::query("UPDATE events SET ics = NULL, updated_at = now() WHERE id = $1")
        .bind(event)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(event)
}

/// The member answers an invitation.
pub async fn answer(db: &PgPool, v: &Viewer, event_id: Uuid, input: Answer) -> Result<Event> {
    let answer = check_answer(&input.answer)?;
    let user = v.user_id.ok_or_else(|| Error::not_found("event"))?;
    let attendee: Uuid = sqlx::query_scalar(
        "SELECT a.id FROM event_attendees a JOIN events e ON e.id = a.event_id
         WHERE a.event_id = $1 AND a.user_id = $2 AND e.household_id = $3",
    )
    .bind(event_id)
    .bind(user)
    .bind(v.household_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("invitation"))?;
    record(db, attendee, answer).await?;
    get_invited(db, v, event_id).await
}

// ---------------------------------------------------------------- outside guests' answers

const SIGNED: &str = "calendar-answer:";

/// The private answer link token of a guest: their row id, signed with the server key.
pub fn token(key: &ServerKey, attendee: Uuid) -> String {
    format!("{attendee}.{}", key.sign(&format!("{SIGNED}{attendee}")))
}

fn attendee_of(key: &ServerKey, token: &str) -> Result<Uuid> {
    let (id, sig) = token
        .split_once('.')
        .ok_or_else(|| Error::not_found("invitation"))?;
    let id: Uuid = id.parse().map_err(|_| Error::not_found("invitation"))?;
    if !key.verify(&format!("{SIGNED}{id}"), sig) {
        return Err(Error::not_found("invitation"));
    }
    Ok(id)
}

/// What the answer page shows.
#[derive(Debug, Clone)]
pub struct GuestView {
    pub title: String,
    pub when: String,
    pub location: String,
    pub meeting_url: Option<String>,
    pub organizer: String,
    pub guest: String,
    pub partstat: String,
}

pub async fn guest_view(db: &PgPool, key: &ServerKey, token: &str) -> Result<GuestView> {
    let id = attendee_of(key, token)?;
    let (event_id, email, partstat): (Uuid, String, String) = sqlx::query_as(
        "SELECT event_id, email, partstat FROM event_attendees WHERE id = $1 AND user_id IS NULL",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("invitation"))?;
    let ev = sqlx::query_as::<_, Event>(&format!("SELECT {COLUMNS} FROM events WHERE id = $1"))
        .bind(event_id)
        .fetch_one(db)
        .await?;
    Ok(GuestView {
        when: when(&ev, "en"),
        organizer: organizer_label(&ev),
        title: ev.title,
        location: ev.location,
        meeting_url: ev.meeting_url,
        guest: email,
        partstat,
    })
}

pub async fn answer_by_token(
    db: &PgPool,
    key: &ServerKey,
    token: &str,
    answer: &str,
) -> Result<()> {
    let answer = check_answer(answer)?;
    let id = attendee_of(key, token)?;
    let outside: bool =
        sqlx::query_scalar("SELECT user_id IS NULL FROM event_attendees WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await?
            .ok_or_else(|| Error::not_found("invitation"))?;
    if !outside {
        return Err(Error::not_found("invitation"));
    }
    record(db, id, answer).await?;
    Ok(())
}

// ---------------------------------------------------------------- emails

fn organizer_label(ev: &Event) -> String {
    match (&ev.organizer_email, ev.organizer_name.trim()) {
        (Some(e), "") => e.clone(),
        (Some(e), n) => format!("{n} <{e}>"),
        (None, _) => String::new(),
    }
}

/// "Thursday 24 December 2026, 19:00–23:00 (Europe/Zurich)", or the dates of an all-day event.
pub fn when(ev: &Event, _lang: &str) -> String {
    let tz: Tz = ev.tz.parse().unwrap_or(chrono_tz::UTC);
    let s = ev.starts_at.with_timezone(&tz);
    let e = ev.ends_at.with_timezone(&tz);
    let mut out = if ev.all_day {
        let last = (ev.ends_at - chrono::Duration::seconds(1)).with_timezone(&tz);
        if last.date_naive() > s.date_naive() {
            format!(
                "{} – {}",
                s.format("%A %-d %B %Y"),
                last.format("%A %-d %B %Y")
            )
        } else {
            s.format("%A %-d %B %Y").to_string()
        }
    } else if e.date_naive() == s.date_naive() {
        format!(
            "{}, {}–{} ({})",
            s.format("%A %-d %B %Y"),
            s.format("%H:%M"),
            e.format("%H:%M"),
            tz.name()
        )
    } else {
        format!(
            "{} – {} ({})",
            s.format("%A %-d %B %Y %H:%M"),
            e.format("%A %-d %B %Y %H:%M"),
            tz.name()
        )
    };
    if ev.rrule.is_some() {
        out.push_str(", repeating");
    }
    out
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn invite_mail(
    ev: &Event,
    to: (&str, &str),
    link: Option<&str>,
    update: bool,
    ics_text: String,
) -> Mail {
    let organizer = if ev.organizer_name.trim().is_empty() {
        ev.organizer_email.clone().unwrap_or_default()
    } else {
        ev.organizer_name.trim().to_string()
    };
    let subject = if update {
        format!("Updated invitation: {}", ev.title)
    } else {
        format!("Invitation: {}", ev.title)
    };
    let when = when(ev, "en");
    let mut text = format!("{organizer} invites you to {}.\n\nWhen: {when}\n", ev.title);
    let mut html = format!(
        "<p>{} invites you to <strong>{}</strong>.</p><p>When: {}</p>",
        esc(&organizer),
        esc(&ev.title),
        esc(&when)
    );
    if !ev.location.is_empty() {
        text.push_str(&format!("Where: {}\n", ev.location));
        html.push_str(&format!("<p>Where: {}</p>", esc(&ev.location)));
    }
    if let Some(u) = &ev.meeting_url {
        text.push_str(&format!("Join: {u}\n"));
        html.push_str(&format!("<p>Join: <a href=\"{0}\">{0}</a></p>", esc(u)));
    }
    if !ev.notes.is_empty() {
        text.push_str(&format!("\n{}\n", ev.notes));
        html.push_str(&format!("<p>{}</p>", esc(&ev.notes).replace('\n', "<br>")));
    }
    if let Some(l) = link {
        text.push_str(&format!("\nAnswer: {l}\n"));
        html.push_str(&format!(
            "<p><a href=\"{}\">Will you come? Answer here</a></p>",
            esc(l)
        ));
    }
    Mail {
        to_email: to.0.to_string(),
        to_name: to.1.to_string(),
        from_name: Some(format!("{organizer} (via Homy)")),
        reply_to: ev
            .organizer_email
            .clone()
            .map(|e| (ev.organizer_name.clone(), e)),
        subject,
        text,
        html,
        calendar: Some(("REQUEST".into(), ics_text)),
    }
}

/// The `calendar.invite` job: email outside guests who haven't heard of this version yet.
/// Returns how many were emailed. Without SMTP, nothing is sent.
pub async fn send_invites(
    db: &PgPool,
    mailer: Option<&Mailer>,
    key: &ServerKey,
    event_id: Uuid,
    base_url: Option<&str>,
) -> Result<usize> {
    let Some(mailer) = mailer else {
        return Ok(0);
    };
    let Some(ev) =
        sqlx::query_as::<_, Event>(&format!("SELECT {COLUMNS} FROM events WHERE id = $1"))
            .bind(event_id)
            .fetch_optional(db)
            .await?
    else {
        return Ok(0);
    };
    let pending: Vec<(Uuid, String, String, Option<i32>)> = sqlx::query_as(
        "SELECT id, email, name, notified_seq FROM event_attendees
         WHERE event_id = $1 AND user_id IS NULL
           AND (notified_seq IS NULL OR notified_seq < $2)",
    )
    .bind(event_id)
    .bind(ev.sequence)
    .fetch_all(db)
    .await?;
    // Changed occurrences go with their series.
    let overrides = sqlx::query_as::<_, Event>(&format!(
        "SELECT {COLUMNS} FROM events WHERE parent_id = $1 ORDER BY recurrence_id"
    ))
    .bind(event_id)
    .fetch_all(db)
    .await?;
    let mut items = vec![out_event(ev.clone())];
    items.extend(overrides.into_iter().map(out_event));
    let text = ics::write_itip("REQUEST", &items, Utc::now());
    let mut sent = 0;
    for (id, email, name, notified) in pending {
        let link = base_url.map(|b| {
            format!(
                "{}/api/calendar/answer/{}",
                b.trim_end_matches('/'),
                token(key, id)
            )
        });
        let mail = invite_mail(
            &ev,
            (&email, &name),
            link.as_deref(),
            notified.is_some(),
            text.clone(),
        );
        mailer.send(&mail).await.map_err(Error::internal)?;
        sqlx::query("UPDATE event_attendees SET notified_seq = $2 WHERE id = $1")
            .bind(id)
            .bind(ev.sequence)
            .execute(db)
            .await?;
        sent += 1;
    }
    Ok(sent)
}

#[derive(Debug, Deserialize)]
pub struct CancelJob {
    pub to: Vec<(String, String)>,
    pub ics: String,
    pub title: String,
    pub when: String,
    pub organizer: (String, Option<String>),
}

/// The `calendar.cancel` job.
pub async fn send_cancel(mailer: Option<&Mailer>, job: CancelJob) -> Result<usize> {
    let Some(mailer) = mailer else {
        return Ok(0);
    };
    let (org_name, org_email) = job.organizer;
    let organizer = if org_name.trim().is_empty() {
        org_email.clone().unwrap_or_default()
    } else {
        org_name.trim().to_string()
    };
    for (email, name) in &job.to {
        let text = format!("{} was cancelled.\n\nWhen: {}\n", job.title, job.when);
        let html = format!(
            "<p><strong>{}</strong> was cancelled.</p><p>When: {}</p>",
            esc(&job.title),
            esc(&job.when)
        );
        mailer
            .send(&Mail {
                to_email: email.clone(),
                to_name: name.clone(),
                from_name: Some(format!("{organizer} (via Homy)")),
                reply_to: org_email.clone().map(|e| (org_name.clone(), e)),
                subject: format!("Cancelled: {}", job.title),
                text,
                html,
                calendar: Some(("CANCEL".into(), job.ics.clone())),
            })
            .await
            .map_err(Error::internal)?;
    }
    Ok(job.to.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails_are_cleaned() {
        assert_eq!(clean_email(" Bea@Example.COM ").unwrap(), "bea@example.com");
        assert_eq!(clean_email("mailto:a@b.ch").unwrap(), "a@b.ch");
        for bad in [
            "",
            "bea",
            "@x.ch",
            "a@b",
            "a b@c.ch",
            "a@@b.ch",
            "a@b.ch,c@d.ch",
            "a@.ch",
        ] {
            assert!(clean_email(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn wanted_drops_duplicates_and_the_organizer() {
        let list = [
            NewGuest {
                email: "a@x.ch".into(),
                name: "A".into(),
            },
            NewGuest {
                email: "A@x.ch".into(),
                name: String::new(),
            },
            NewGuest {
                email: "me@x.ch".into(),
                name: String::new(),
            },
        ];
        let w = wanted(&list, Some("me@x.ch")).unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].email, "a@x.ch");
    }

    #[test]
    fn tokens_are_signed() {
        let key = ServerKey::from_bytes([7; 32]);
        let id = Uuid::now_v7();
        let t = token(&key, id);
        assert_eq!(attendee_of(&key, &t).unwrap(), id);
        let other = Uuid::now_v7();
        let forged = format!("{other}.{}", t.split_once('.').unwrap().1);
        assert!(attendee_of(&key, &forged).is_err());
        assert!(attendee_of(&ServerKey::from_bytes([8; 32]), &t).is_err());
    }
}
