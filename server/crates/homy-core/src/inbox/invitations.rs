//! Invitations to events that came by email (iMIP, RFC 6047), for the member whose address got them.
//!
//! A newer version takes the place of the one before, and a cancellation takes it away. Accepting
//! adds the event to the member's calendar. The organizer hears of the answer only when the member has
//! a connected mail account that sends from the invited address: otherwise [`Answered::told`] is false.

use crate::apps::AppId;
use crate::auth::AuthContext;
use crate::calendar::{
    self, ics,
    ics::IcsEvent,
    scheduling::{self, Answer},
};
use crate::connections::{mail, oauth::Providers};
use crate::mailboxes::Parsed;
use crate::secret::ServerKey;
use crate::spaces::{Space, Viewer};
use crate::{Error, Result, new_id};
use chrono::{DateTime, Utc};
use homy_logs::{Entry, Level};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct MailInvitation {
    pub id: Uuid,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    /// Exclusive end, as for events.
    pub ends_at: DateTime<Utc>,
    pub all_day: bool,
    pub tz: String,
    pub location: String,
    pub notes: String,
    pub rrule: Option<String>,
    pub meeting_url: Option<String>,
    pub organizer_email: Option<String>,
    pub organizer_name: String,
    /// The member's address among the guests.
    pub invited_as: Option<String>,
    /// `waiting`, or `cancelled` when the organizer called off an event the member had added.
    pub status: String,
    /// The event in the member's calendar, once added: this is then a change of it.
    pub event_id: Option<Uuid>,
    pub received_at: DateTime<Utc>,
    /// Whether Homy can send the answer to the organizer.
    #[sqlx(default)]
    pub can_tell: bool,
}

const COLUMNS: &str = "id, title, starts_at, ends_at, all_day, tz, location, notes, rrule, meeting_url, \
     organizer_email, organizer_name, invited_as, status, event_id, received_at";

/// What came of an answer.
#[derive(Debug, Serialize, ToSchema)]
pub struct Answered {
    /// The event in the member's calendar, unless they declined.
    pub event_id: Option<Uuid>,
    /// Whether the organizer was sent the answer.
    pub told: bool,
}

/// What to do with an event its organizer cancelled.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CancelledAnswer {
    /// Take it out of my calendar; otherwise it stays.
    pub remove: bool,
}

/// The addresses that are the member's: their connected accounts and the one they sign in with.
async fn addresses(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT lower(address) FROM mailboxes WHERE household_id = $1 AND user_id = $2
         UNION SELECT lower(account) FROM connections WHERE household_id = $1 AND user_id = $2
         UNION SELECT lower(email) FROM users WHERE id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_all(db)
    .await?)
}

struct Known {
    id: Uuid,
    sequence: i32,
    status: String,
    event_id: Option<Uuid>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    location: String,
    rrule: Option<String>,
}

type KnownRow = (
    Uuid,
    i32,
    String,
    Option<Uuid>,
    DateTime<Utc>,
    DateTime<Utc>,
    String,
    Option<String>,
);

async fn known(db: &PgPool, ctx: &AuthContext, uid: &str) -> Result<Option<Known>> {
    let row: Option<KnownRow> = sqlx::query_as(
        "SELECT id, sequence, status, event_id, starts_at, ends_at, location, rrule
         FROM mail_invitations WHERE household_id = $1 AND user_id = $2 AND uid = $3",
    )
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(uid)
    .fetch_optional(db)
    .await?;
    Ok(row.map(
        |(id, sequence, status, event_id, starts_at, ends_at, location, rrule)| Known {
            id,
            sequence,
            status,
            event_id,
            starts_at,
            ends_at,
            location,
            rrule,
        },
    ))
}

fn cut(s: &str, max: usize) -> String {
    s.trim().chars().take(max).collect()
}

/// Keep the invitation a message carries, for the member to answer. Returns the ones that changed.
pub async fn receive(db: &PgPool, ctx: &AuthContext, msg: &Parsed) -> Result<Vec<Uuid>> {
    let Some(text) = &msg.invitation else {
        return Ok(vec![]);
    };
    let object = ics::parse_object(text, chrono_tz::UTC).map_err(Error::validation)?;
    // A change of one occurrence of a series has no event of its own here.
    let Some(ev) = object
        .events
        .into_iter()
        .find(|e| e.recurrence_id.is_none())
    else {
        return Ok(vec![]);
    };
    let uid = cut(&ev.uid, 500);
    let before = known(db, ctx, &uid).await?;
    // Mail can arrive out of order: an older version says nothing new.
    if before.as_ref().is_some_and(|b| ev.sequence < b.sequence) {
        return Ok(vec![]);
    }
    match object.method.as_deref() {
        Some("CANCEL") => cancelled(db, before, ev.sequence).await,
        Some("REQUEST") => requested(db, ctx, &uid, ev, text, before).await,
        // An answer to someone else's invitation, or a calendar that was only sent.
        _ => Ok(vec![]),
    }
}

async fn cancelled(db: &PgPool, before: Option<Known>, sequence: i32) -> Result<Vec<Uuid>> {
    let Some(b) = before else {
        return Ok(vec![]);
    };
    // In the calendar: the member says whether it goes. Otherwise there is nothing left to answer.
    let status = if b.event_id.is_some() {
        "cancelled"
    } else {
        "gone"
    };
    sqlx::query(
        "UPDATE mail_invitations SET status = $2, sequence = $3, received_at = now() WHERE id = $1",
    )
    .bind(b.id)
    .bind(status)
    .bind(sequence)
    .execute(db)
    .await?;
    Ok(vec![b.id])
}

async fn requested(
    db: &PgPool,
    ctx: &AuthContext,
    uid: &str,
    ev: IcsEvent,
    text: &str,
    before: Option<Known>,
) -> Result<Vec<Uuid>> {
    if ev.rrule.is_none() && ev.ends_at < Utc::now() {
        return Ok(vec![]);
    }
    let mine = addresses(db, ctx.household_id, ctx.user_id).await?;
    let organizer = ev
        .organizer
        .as_ref()
        .and_then(|o| scheduling::clean_email(&o.email).ok());
    if organizer.as_ref().is_some_and(|o| mine.contains(o)) {
        return Ok(vec![]);
    }
    let invited_as = ev
        .attendees
        .iter()
        .filter_map(|a| scheduling::clean_email(&a.email).ok())
        .find(|a| mine.contains(a));
    let same = before.as_ref().is_some_and(|b| {
        b.starts_at == ev.starts_at
            && b.ends_at == ev.ends_at
            && b.location == ev.location.trim()
            && b.rrule == ev.rrule
    });
    // An answer holds until the time or the place changes, or it comes back after a cancellation.
    let answered = |b: &&Known| ["accepted", "tentative", "declined"].contains(&b.status.as_str());
    let status = match before.as_ref().filter(answered) {
        Some(b) if same => b.status.clone(),
        _ => "waiting".to_string(),
    };
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO mail_invitations (id, household_id, user_id, uid, sequence, ics, title, starts_at,
             ends_at, all_day, tz, location, notes, rrule, meeting_url, organizer_email,
             organizer_name, invited_as, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19)
         ON CONFLICT (household_id, user_id, uid) DO UPDATE SET
             sequence = EXCLUDED.sequence, ics = EXCLUDED.ics, title = EXCLUDED.title,
             starts_at = EXCLUDED.starts_at, ends_at = EXCLUDED.ends_at, all_day = EXCLUDED.all_day,
             tz = EXCLUDED.tz, location = EXCLUDED.location, notes = EXCLUDED.notes,
             rrule = EXCLUDED.rrule, meeting_url = EXCLUDED.meeting_url,
             organizer_email = EXCLUDED.organizer_email, organizer_name = EXCLUDED.organizer_name,
             invited_as = EXCLUDED.invited_as, status = EXCLUDED.status, received_at = now()
         RETURNING id",
    )
    .bind(new_id())
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(uid)
    .bind(ev.sequence)
    .bind(text)
    .bind(cut(&ev.title, 300))
    .bind(ev.starts_at)
    .bind(ev.ends_at)
    .bind(ev.all_day)
    .bind(&ev.tz)
    .bind(ev.location.trim())
    .bind(ev.notes.trim())
    .bind(&ev.rrule)
    .bind(&ev.meeting_url)
    .bind(organizer)
    .bind(cut(
        ev.organizer.as_ref().map(|o| o.name.as_str()).unwrap_or(""),
        200,
    ))
    .bind(invited_as)
    .bind(status)
    .fetch_one(db)
    .await?;
    Ok(vec![id])
}

/// What waits for the member, unless a calendar they see has the event already: a connected
/// calendar gets it from its own service, and is where it is answered.
pub async fn list(db: &PgPool, ctx: &AuthContext, v: &Viewer) -> Result<Vec<MailInvitation>> {
    let mut found = sqlx::query_as::<_, MailInvitation>(&format!(
        "SELECT {COLUMNS} FROM mail_invitations i
         WHERE i.household_id = $1 AND i.user_id = $2
           AND ((i.status = 'waiting' AND (i.rrule IS NOT NULL OR i.ends_at > now()))
                OR (i.status = 'cancelled' AND i.event_id IS NOT NULL))
           AND NOT EXISTS (SELECT 1 FROM events e WHERE e.household_id = $1 AND e.uid = i.uid
                             AND e.id IS DISTINCT FROM i.event_id AND {})
         ORDER BY i.received_at DESC LIMIT 100",
        Viewer::sql("e.space_id", 3)
    ))
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    if found.is_empty() {
        return Ok(found);
    }
    let senders = mail::senders(db, ctx.household_id, ctx.user_id).await?;
    for i in &mut found {
        i.can_tell = i.organizer_email.is_some()
            && i.invited_as
                .as_ref()
                .is_some_and(|a| senders.iter().any(|s| s.address.eq_ignore_ascii_case(a)));
    }
    Ok(found)
}

#[derive(FromRow)]
struct Stored {
    #[sqlx(flatten)]
    invitation: MailInvitation,
    uid: String,
    sequence: i32,
    ics: String,
}

async fn waiting(db: &PgPool, ctx: &AuthContext, id: Uuid, status: &str) -> Result<Stored> {
    if !ctx.apps.contains(AppId::Calendar) {
        return Err(Error::not_found("invitation"));
    }
    sqlx::query_as::<_, Stored>(&format!(
        "SELECT {COLUMNS}, uid, sequence, ics FROM mail_invitations
         WHERE id = $1 AND household_id = $2 AND user_id = $3 AND status = $4"
    ))
    .bind(id)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(status)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("invitation"))
}

async fn settle(db: &PgPool, id: Uuid, status: &str, event_id: Option<Uuid>) -> Result<()> {
    sqlx::query("UPDATE mail_invitations SET status = $2, event_id = $3 WHERE id = $1")
        .bind(id)
        .bind(status)
        .bind(event_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Take the event out of the calendar; it may be gone already.
async fn remove_event(db: &PgPool, v: &Viewer, event_id: Option<Uuid>) -> Result<()> {
    match event_id {
        None => Ok(()),
        Some(id) => match calendar::delete(db, v, id).await {
            Err(Error::NotFound(_)) => Ok(()),
            other => other,
        },
    }
}

/// Answer an invitation: the event joins the member's calendar, or leaves it when they decline, and
/// the organizer is told if Homy can.
pub async fn answer(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    id: Uuid,
    input: Answer,
) -> Result<Answered> {
    let answer = scheduling::check_answer(&input.answer)?;
    let stored = waiting(db, ctx, id, "waiting").await?;
    let v = Viewer::of(ctx);
    let i = &stored.invitation;
    let event_id = if answer == "declined" {
        remove_event(db, &v, i.event_id).await?;
        None
    } else {
        Some(add(db, &v, &stored).await?)
    };
    settle(db, id, answer, event_id).await?;
    // The answer is kept whatever happens to the mail; the member hears if it didn't leave.
    let told = match tell(db, p, key, ctx, &stored, answer).await {
        Ok(told) => told,
        Err(e) => {
            Entry::new(
                Level::Warn,
                "inbox.invitation_reply_failed",
                "the answer to an invitation wasn't sent",
            )
            .code(e.code())
            .with("invitation_id", id.to_string())
            .record();
            false
        }
    };
    Ok(Answered { event_id, told })
}

/// Add the event to the member's calendar, or change the one that is there.
async fn add(db: &PgPool, v: &Viewer, stored: &Stored) -> Result<Uuid> {
    let i = &stored.invitation;
    let current: Option<Uuid> = match i.event_id {
        Some(e) => {
            sqlx::query_scalar("SELECT calendar_id FROM events WHERE id = $1 AND household_id = $2")
                .bind(e)
                .bind(v.household_id)
                .fetch_optional(db)
                .await?
        }
        None => None,
    };
    let space = current.is_none().then_some(Space::Mine);
    let cal = calendar::calendars::for_event(db, v, current, space, None).await?;
    calendar::import_ics(db, v, stored.ics.as_bytes(), &i.tz, Some(cal.id), None).await?;
    sqlx::query_scalar(
        "SELECT id FROM events WHERE calendar_id = $1 AND uid = $2 AND parent_id IS NULL",
    )
    .bind(cal.id)
    .bind(&stored.uid)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::validation("this invitation has no event Homy can read"))
}

/// Send the answer from the invited address, when one of the member's accounts can.
async fn tell(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    stored: &Stored,
    answer: &str,
) -> Result<bool> {
    let i = &stored.invitation;
    let (Some(organizer), Some(me)) = (&i.organizer_email, &i.invited_as) else {
        return Ok(false);
    };
    let senders = mail::senders(db, ctx.household_id, ctx.user_id).await?;
    let Some(account) = senders.iter().find(|s| s.address.eq_ignore_ascii_case(me)) else {
        return Ok(false);
    };
    let name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = $1")
        .bind(ctx.user_id)
        .fetch_one(db)
        .await?;
    let reply = reply_ics(stored, organizer, me, &name, answer, Utc::now());
    let msg = mail::calendar_reply(&mail::CalendarReply {
        from: (&name, me),
        to: (&i.organizer_name, organizer),
        subject: &format!("{}: {}", said(answer), i.title),
        text: &format!("{name} answered: {}.\n\n{}\n", said(answer), i.title),
        ics: &reply,
    })?;
    mail::deliver(db, p, key, account, msg).await?;
    Ok(true)
}

fn said(answer: &str) -> &'static str {
    match answer {
        "accepted" => "Accepted",
        "tentative" => "Maybe",
        _ => "Declined",
    }
}

fn reply_ics(
    stored: &Stored,
    organizer: &str,
    me: &str,
    name: &str,
    answer: &str,
    now: DateTime<Utc>,
) -> String {
    let i = &stored.invitation;
    let out = ics::OutEvent {
        organizer: Some(ics::Person {
            email: organizer.to_string(),
            name: i.organizer_name.clone(),
        }),
        // Only the one who answers.
        attendees: vec![ics::Attendee {
            email: me.to_string(),
            name: name.to_string(),
            partstat: answer.to_string(),
        }],
        rrule: i.rrule.clone(),
        sequence: stored.sequence,
        ..ics::OutEvent::new(
            stored.uid.clone(),
            i.title.clone(),
            i.starts_at,
            i.ends_at,
            i.all_day,
            i.tz.clone(),
            i.location.clone(),
            String::new(),
        )
    };
    ics::write_itip("REPLY", &[out], now)
}

/// The organizer cancelled an event the member had added: take it out, or keep it.
pub async fn answer_cancelled(
    db: &PgPool,
    ctx: &AuthContext,
    id: Uuid,
    input: CancelledAnswer,
) -> Result<()> {
    let stored = waiting(db, ctx, id, "cancelled").await?;
    if input.remove {
        remove_event(db, &Viewer::of(ctx), stored.invitation.event_id).await?;
    }
    settle(db, id, "gone", None).await
}
