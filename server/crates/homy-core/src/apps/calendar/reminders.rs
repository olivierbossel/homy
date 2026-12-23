//! Event reminders sent to the member's linked chats. Calendar apps ring the same reminders on
//! their own, from the VALARMs Homy writes.

use super::{COLUMNS, Event, occurrence_starts};
use crate::apps::AppId;
use crate::channels::Apis;
use crate::error::Result;
use chrono::{DateTime, Duration, Utc};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

/// A reminder whose time passed less than this long ago is still sent (missed ticks, restarts).
const LOOKBACK_MINUTES: i64 = 10;

#[derive(FromRow)]
struct Row {
    #[sqlx(flatten)]
    ev: Event,
    household_id: Uuid,
    created_by: Option<Uuid>,
    /// Whose personal space the event is in, if it is in one.
    space_owner: Option<Uuid>,
}

/// Who gets an event's reminders: the owner of a private event, else the member who created it.
fn recipient(r: &Row) -> Option<Uuid> {
    r.space_owner.or(r.created_by)
}

fn message(ev: &Event, start: DateTime<Utc>, tz: chrono_tz::Tz, lang: &str) -> String {
    let local = start.with_timezone(&tz);
    let when = if ev.all_day {
        local.format("%d.%m").to_string()
    } else {
        local.format("%H:%M").to_string()
    };
    let mut text = format!("⏰ {} · {when}", ev.title);
    if !ev.location.is_empty() {
        text.push_str(&format!(" · {}", ev.location));
    }
    if ev.all_day {
        text.push_str(if lang == "fr" {
            " (toute la journée)"
        } else {
            " (all day)"
        });
    }
    text
}

/// Send the reminders due at `now`; each is claimed first, so concurrent servers send it once.
/// Returns how many were sent.
pub async fn run_due(db: &PgPool, apis: &Apis, now: DateTime<Utc>) -> Result<usize> {
    let horizon = Duration::minutes(super::ics::MAX_REMINDER_MINUTES + LOOKBACK_MINUTES);
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS}, household_id, created_by,
                (SELECT s.owner_user_id FROM spaces s WHERE s.id = events.space_id AND s.kind = 'personal')
                    AS space_owner
         FROM events
         WHERE cardinality(reminders) > 0
           AND (rrule IS NOT NULL OR (starts_at > $1 AND starts_at <= $2))"
    ))
    .bind(now - Duration::minutes(LOOKBACK_MINUTES))
    .bind(now + horizon)
    .fetch_all(db)
    .await?;
    let mut sent = 0;
    for r in rows {
        let Some(user) = recipient(&r) else {
            continue;
        };
        let max = r.ev.reminders.iter().copied().max().unwrap_or(0) as i64;
        let from = now - Duration::minutes(LOOKBACK_MINUTES);
        let starts = occurrence_starts(
            &r.ev,
            from,
            now + Duration::minutes(max) + Duration::seconds(1),
        );
        for start in starts {
            for &m in &r.ev.reminders {
                let at = start - Duration::minutes(m as i64);
                if at > now || at <= from {
                    continue;
                }
                // The member must still be in the household, with Calendar and chats on.
                let Ok(ctx) = crate::members::context(db, r.household_id, user).await else {
                    continue;
                };
                if !ctx.apps.contains(AppId::Calendar) || !ctx.policy.channels_allowed {
                    continue;
                }
                // A calendar app changed this occurrence: its own row reminds instead.
                if r.ev.rrule.is_some()
                    && sqlx::query_scalar::<_, bool>(
                        "SELECT EXISTS (SELECT 1 FROM events WHERE parent_id = $1 AND recurrence_id = $2)",
                    )
                    .bind(r.ev.id)
                    .bind(start)
                    .fetch_one(db)
                    .await?
                {
                    continue;
                }
                let claimed = sqlx::query(
                    "INSERT INTO calendar_reminders_sent (event_id, occurrence_start, minutes)
                     VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
                )
                .bind(r.ev.id)
                .bind(start)
                .bind(m)
                .execute(db)
                .await?
                .rows_affected()
                    == 1;
                if !claimed {
                    continue;
                }
                let (tz, lang) = crate::digests::locale(db, r.household_id, user).await?;
                let text = message(&r.ev, start, tz, &lang);
                if crate::digests::deliver(db, apis, r.household_id, user, &text).await? > 0 {
                    sent += 1;
                }
            }
        }
    }
    // Claims older than the longest reminder are no longer needed.
    sqlx::query("DELETE FROM calendar_reminders_sent WHERE occurrence_start < $1")
        .bind(now - Duration::days(2))
        .execute(db)
        .await?;
    Ok(sent)
}
