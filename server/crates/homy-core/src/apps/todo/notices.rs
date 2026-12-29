//! Messages about tasks in the member's linked chats: those due, those given to them, and comments
//! on the tasks they made, do or commented on. Never about what they did themselves.

use crate::apps::AppId;
use crate::calendar::ics::local_to_utc;
use crate::channels::Apis;
use crate::spaces::Viewer;
use crate::{Result, digests, members, new_id};
use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::BTreeMap;
use utoipa::ToSchema;
use uuid::Uuid;

/// A reminder whose time passed less than this long ago is still sent (missed ticks, restarts).
const LOOKBACK_MINUTES: i64 = 10;
/// When a task due on a day, without a time, is told.
const MORNING: NaiveTime = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
/// How much of a comment is shown.
const MAX_EXCERPT: usize = 200;
/// Tasks named in one message.
const MAX_LINES: usize = 20;

/// Whether the member's chats hear of their tasks, and whether they can.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct TodoMessages {
    pub on: bool,
    /// Telegram and WhatsApp chats they linked: without one, nothing is sent.
    pub linked_chats: i64,
    /// The household lets them use chats.
    pub channels_allowed: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetTodoMessages {
    pub on: bool,
}

pub async fn settings(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<TodoMessages> {
    Ok(sqlx::query_as(
        "SELECT todo_messages AS \"on\", channels_allowed,
                (SELECT count(*) FROM channel_links c
                 WHERE c.household_id = m.household_id AND c.user_id = m.user_id) AS linked_chats
         FROM household_members m WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_one(db)
    .await?)
}

pub async fn set(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    input: SetTodoMessages,
) -> Result<TodoMessages> {
    sqlx::query(
        "UPDATE household_members SET todo_messages = $3 WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(input.on)
    .execute(db)
    .await?;
    settings(db, household_id, user_id).await
}

// ---------------------------------------------------------------- what to tell

/// `task` was given to `user`: tell them, unless they took it themselves.
pub(super) async fn given(
    tx: &mut sqlx::PgConnection,
    v: &Viewer,
    task: Uuid,
    user: Option<Uuid>,
) -> Result<()> {
    let Some(user) = user.filter(|u| Some(*u) != v.user_id) else {
        return Ok(());
    };
    sqlx::query(
        "INSERT INTO todo_notices (id, household_id, user_id, task_id, by_user)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(new_id())
    .bind(v.household_id)
    .bind(user)
    .bind(task)
    .bind(v.user_id)
    .execute(&mut *tx)
    .await?;
    if let Some(by) = v.user_id {
        crate::inbox::notices::given(tx, v.household_id, by, task, user).await?;
    }
    Ok(())
}

/// A comment was written: tell who made the task, does it, or commented on it before.
pub(super) async fn commented(
    tx: &mut sqlx::PgConnection,
    v: &Viewer,
    task: Uuid,
    comment: Uuid,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO todo_notices (id, household_id, user_id, task_id, comment_id, by_user)
         SELECT gen_random_uuid(), $1, w.who, $2, $3, $4
         FROM (SELECT created_by AS who FROM todo_tasks WHERE id = $2
               UNION SELECT assignee_id FROM todo_tasks WHERE id = $2
               UNION SELECT created_by FROM todo_comments WHERE task_id = $2) w
         WHERE w.who IS NOT NULL AND w.who IS DISTINCT FROM $4",
    )
    .bind(v.household_id)
    .bind(task)
    .bind(comment)
    .bind(v.user_id)
    .execute(tx)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------- telling

/// The member as they are now, when their chats may hear of tasks.
async fn listener(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<Option<Viewer>> {
    // Someone who left, or a guest whose time is over, has no context.
    let Ok(ctx) = members::context(db, household_id, user_id).await else {
        return Ok(None);
    };
    if !ctx.apps.contains(AppId::Todo) || !ctx.policy.channels_allowed {
        return Ok(None);
    }
    let s = settings(db, household_id, user_id).await?;
    Ok((s.on && s.linked_chats > 0).then(|| Viewer::of(&ctx)))
}

fn excerpt(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MAX_EXCERPT {
        return line;
    }
    let cut: String = line.chars().take(MAX_EXCERPT).collect();
    format!("{}…", cut.trim_end())
}

#[derive(FromRow)]
struct Due {
    id: Uuid,
    household_id: Uuid,
    title: String,
    list: String,
    due_date: NaiveDate,
    due_time: Option<NaiveTime>,
    who: Uuid,
}

fn due_line(d: &Due, fr: bool) -> String {
    let when = match d.due_time {
        Some(t) => t.format("%H:%M").to_string(),
        None if fr => "aujourd'hui".into(),
        None => "today".into(),
    };
    format!("⏰ {} · {when} ({})", d.title, d.list)
}

/// Tell the tasks that are due, each to whoever does it: the person it was given to, else the owner
/// of the list when it is their own.
async fn remind(db: &PgPool, apis: &Apis, now: DateTime<Utc>) -> Result<usize> {
    // Wherever the member is, their day is at most one away.
    let rows: Vec<Due> = sqlx::query_as(
        "SELECT t.id, t.household_id, t.title, l.name AS list, t.due_date, t.due_time,
                coalesce(t.assignee_id, s.owner_user_id) AS who
         FROM todo_tasks t JOIN todo_lists l ON l.id = t.list_id JOIN spaces s ON s.id = l.space_id
         WHERE t.completed_at IS NULL AND NOT l.template AND t.due_date BETWEEN $1 AND $2
           AND coalesce(t.assignee_id, s.owner_user_id) IS NOT NULL
         ORDER BY t.due_date, t.due_time NULLS FIRST, t.position, t.id",
    )
    .bind(now.date_naive() - Duration::days(1))
    .bind(now.date_naive() + Duration::days(1))
    .fetch_all(db)
    .await?;
    let mut by: BTreeMap<(Uuid, Uuid), Vec<Due>> = BTreeMap::new();
    for r in rows {
        by.entry((r.household_id, r.who)).or_default().push(r);
    }
    let mut sent = 0;
    for ((household, user), dues) in by {
        let (tz, lang) = digests::locale(db, household, user).await?;
        let time =
            |d: &Due| -> NaiveDateTime { d.due_date.and_time(d.due_time.unwrap_or(MORNING)) };
        let ringing: Vec<&Due> = dues
            .iter()
            .filter(|d| {
                let at = local_to_utc(time(d), tz);
                at <= now && at > now - Duration::minutes(LOOKBACK_MINUTES)
            })
            .collect();
        if ringing.is_empty() || listener(db, household, user).await?.is_none() {
            continue;
        }
        let mut lines = Vec::new();
        for d in ringing {
            let claimed = sqlx::query(
                "INSERT INTO todo_reminders_sent (task_id, user_id, due_at)
                 VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
            )
            .bind(d.id)
            .bind(user)
            .bind(time(d))
            .execute(db)
            .await?;
            if claimed.rows_affected() == 1 {
                lines.push(due_line(d, lang == "fr"));
            }
        }
        sent += tell(db, apis, household, user, lines, &lang).await?;
    }
    sqlx::query("DELETE FROM todo_reminders_sent WHERE due_at < $1")
        .bind(now.naive_utc() - Duration::days(3))
        .execute(db)
        .await?;
    Ok(sent)
}

#[derive(FromRow)]
struct Notice {
    household_id: Uuid,
    user_id: Uuid,
    task_id: Uuid,
    space_id: Uuid,
    title: String,
    list: String,
    by: Option<String>,
    comment: Option<String>,
    /// It is a comment, or the task is still theirs to do.
    current: bool,
}

fn notice_line(n: &Notice, fr: bool) -> String {
    let by = n.by.as_deref().unwrap_or("Homy");
    let (title, list) = (&n.title, &n.list);
    match (&n.comment, fr) {
        (Some(c), false) => format!("💬 {by} on “{title}”: {}", excerpt(c)),
        (Some(c), true) => format!("💬 {by}, à propos de « {title} » : {}", excerpt(c)),
        (None, false) => format!("📋 {by} gave you “{title}” ({list})"),
        (None, true) => format!("📋 {by} vous a confié « {title} » ({list})"),
    }
}

/// Send what waits. Each notice is taken first, so that several servers send it once.
async fn send_notices(db: &PgPool, apis: &Apis) -> Result<usize> {
    let rows: Vec<Notice> = sqlx::query_as(
        "WITH taken AS (DELETE FROM todo_notices RETURNING *)
         SELECT n.household_id, n.user_id, n.task_id, l.space_id, t.title, l.name AS list, b.name AS by,
                c.body AS comment,
                (n.comment_id IS NOT NULL
                 OR (t.assignee_id IS NOT DISTINCT FROM n.user_id AND t.completed_at IS NULL)) AS current
         FROM taken n JOIN todo_tasks t ON t.id = n.task_id JOIN todo_lists l ON l.id = t.list_id
              LEFT JOIN users b ON b.id = n.by_user LEFT JOIN todo_comments c ON c.id = n.comment_id
         ORDER BY n.created_at, n.id",
    )
    .fetch_all(db)
    .await?;
    let mut by: BTreeMap<(Uuid, Uuid), Vec<Notice>> = BTreeMap::new();
    for r in rows.into_iter().filter(|r| r.current) {
        by.entry((r.household_id, r.user_id)).or_default().push(r);
    }
    let mut sent = 0;
    for ((household, user), notices) in by {
        let Some(v) = listener(db, household, user).await? else {
            continue;
        };
        let (_, lang) = digests::locale(db, household, user).await?;
        let mut given: Vec<Uuid> = Vec::new();
        let mut lines = Vec::new();
        for n in notices.iter().filter(|n| v.can_see(n.space_id)) {
            // Given, taken back and given again within the minute: said once.
            if n.comment.is_none() {
                if given.contains(&n.task_id) {
                    continue;
                }
                given.push(n.task_id);
            }
            lines.push(notice_line(n, lang == "fr"));
        }
        sent += tell(db, apis, household, user, lines, &lang).await?;
    }
    Ok(sent)
}

/// One message with these lines. Returns 1 when a chat got it.
async fn tell(
    db: &PgPool,
    apis: &Apis,
    household: Uuid,
    user: Uuid,
    mut lines: Vec<String>,
    lang: &str,
) -> Result<usize> {
    if lines.is_empty() {
        return Ok(0);
    }
    let more = lines.len().saturating_sub(MAX_LINES);
    if more > 0 {
        lines.truncate(MAX_LINES);
        lines.push(match lang {
            "fr" => format!("… et {more} de plus"),
            _ => format!("… and {more} more"),
        });
    }
    let got = digests::deliver(db, apis, household, user, &lines.join("\n")).await?;
    Ok(usize::from(got > 0))
}

/// Send the reminders due at `now` and what else waits. Returns how many messages were sent.
pub async fn run_due(db: &PgPool, apis: &Apis, now: DateTime<Utc>) -> Result<usize> {
    Ok(remind(db, apis, now).await? + send_notices(db, apis).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_comments_are_cut() {
        assert_eq!(excerpt(" Yes,\n do it "), "Yes, do it");
        let cut = excerpt(&"é".repeat(300));
        assert_eq!(cut.chars().count(), 201);
        assert!(cut.ends_with('…'));
    }
}
