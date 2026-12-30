//! Digests: a short daily or weekly message in the member's linked chats (Telegram, WhatsApp)
//! with what matters for them: calendar, bills, chores, tasks, things to review, memories. Built from
//! the member's own view (their apps, what they can see), without AI.

use crate::apps::AppId;
use crate::apps::{calendar, chores, invoices, photos, shopping, todo};
use crate::channels::{self, Apis};
use crate::error::{Error, Result};
use crate::inbox::{self, InboxQuery};
use crate::members::{self, Profile};
use crate::money;
use crate::rewards::wins;
use crate::spaces::Viewer;
use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveDateTime, Timelike, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

pub const EVERY: [&str; 3] = ["off", "daily", "weekly"];
/// Most lines a section lists before "and N more".
const MAX_LINES: usize = 6;

/// A member's digest in the current household.
#[derive(Debug, Serialize, ToSchema)]
pub struct DigestSettings {
    /// `off`, `daily` or `weekly`.
    pub every: String,
    /// Local hour it is sent at, 0–23.
    pub hour: i16,
    /// Day of a weekly digest, ISO (1 = Monday … 7 = Sunday).
    pub weekday: i16,
    /// Chats the member linked in this household; digests need one.
    pub linked_chats: i64,
    /// The owner allows this member's chat channels.
    pub channels_allowed: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetDigest {
    /// `off`, `daily` or `weekly`.
    pub every: String,
    pub hour: Option<i16>,
    pub weekday: Option<i16>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DigestPreview {
    /// The message, or `None` when there is nothing to tell (no digest would be sent).
    pub text: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DigestSent {
    /// Chats it went to.
    pub sent: i64,
}

#[derive(FromRow)]
struct Row {
    digest: String,
    digest_hour: i16,
    digest_weekday: i16,
}

/// The member's time zone and language: their preferences, else their first linked chat's.
pub(crate) async fn locale(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<(Tz, String)> {
    let prefs = members::preferences(db, user_id).await?;
    let link: Option<(String, String)> = sqlx::query_as(
        "SELECT tz, lang FROM channel_links WHERE household_id = $1 AND user_id = $2
         ORDER BY created_at LIMIT 1",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    let tz = prefs
        .time_zone
        .or_else(|| link.as_ref().map(|l| l.0.clone()))
        .and_then(|t| t.parse().ok())
        .unwrap_or(chrono_tz::UTC);
    let lang = prefs
        .language
        .or_else(|| link.map(|l| l.1))
        .filter(|l| l == "fr")
        .unwrap_or_else(|| "en".into());
    Ok((tz, lang))
}

async fn linked_chats(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM channel_links WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_one(db)
    .await?)
}

pub async fn settings(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<DigestSettings> {
    let r: Row = sqlx::query_as(
        "SELECT digest, digest_hour, digest_weekday FROM household_members
         WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let ctx = members::context(db, household_id, user_id).await?;
    Ok(DigestSettings {
        every: r.digest,
        hour: r.digest_hour,
        weekday: r.digest_weekday,
        linked_chats: linked_chats(db, household_id, user_id).await?,
        channels_allowed: ctx.policy.channels_allowed,
    })
}

/// Change the member's digest. Turning it on needs chat channels and a linked chat; when today's
/// hour has already passed, the first digest comes at the next slot.
pub async fn set(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    input: SetDigest,
) -> Result<DigestSettings> {
    if !EVERY.contains(&input.every.as_str()) {
        return Err(Error::validation("every must be off, daily or weekly"));
    }
    let current = settings(db, household_id, user_id).await?;
    let hour = input.hour.unwrap_or(current.hour);
    let weekday = input.weekday.unwrap_or(current.weekday);
    if !(0..=23).contains(&hour) {
        return Err(Error::validation("hour must be 0 to 23"));
    }
    if !(1..=7).contains(&weekday) {
        return Err(Error::validation(
            "weekday must be 1 (Monday) to 7 (Sunday)",
        ));
    }
    if input.every != "off" {
        if !current.channels_allowed {
            return Err(Error::Forbidden(
                "chat apps are turned off for you; the household owner can turn them on".into(),
            ));
        }
        if current.linked_chats == 0 {
            return Err(Error::Conflict(
                "link Telegram or WhatsApp first: digests are sent there".into(),
            ));
        }
    }
    let (tz, _) = locale(db, household_id, user_id).await?;
    let local = Utc::now().with_timezone(&tz).naive_local();
    let last_on = (local.hour() as i16 >= hour).then(|| local.date());
    sqlx::query(
        "UPDATE household_members
            SET digest = $3, digest_hour = $4, digest_weekday = $5, digest_last_on = $6
          WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(&input.every)
    .bind(hour)
    .bind(weekday)
    .bind(last_on)
    .execute(db)
    .await?;
    settings(db, household_id, user_id).await
}

/// Whether a digest is due at `local` (the member's local time).
pub fn is_due(
    every: &str,
    hour: i16,
    weekday: i16,
    last_on: Option<NaiveDate>,
    local: NaiveDateTime,
) -> bool {
    let today = local.date();
    let slot = match every {
        "daily" => true,
        "weekly" => today.weekday().number_from_monday() as i16 == weekday,
        _ => false,
    };
    slot && local.hour() as i16 >= hour && last_on.is_none_or(|d| d < today)
}

// ---------------------------------------------------------------- content

struct Words {
    daily_title: &'static str,
    weekly_title: &'static str,
    calendar: &'static str,
    bills: &'static str,
    chores: &'static str,
    todo: &'static str,
    rewards: &'static str,
    to_agree_one: &'static str,
    to_agree_other: &'static str,
    to_give_one: &'static str,
    to_give_other: &'static str,
    today: &'static str,
    late: &'static str,
    more: &'static str,
    overdue: &'static str,
    due_today: &'static str,
    due_tomorrow: &'static str,
    due_on: &'static str,
    to_approve_one: &'static str,
    to_approve_other: &'static str,
    review_one: &'static str,
    review_other: &'static str,
    shopping_one: &'static str,
    shopping_other: &'static str,
    photos_one: &'static str,
    photos_other: &'static str,
    new_photos_one: &'static str,
    new_photos_other: &'static str,
    footer: &'static str,
    weekdays: [&'static str; 7],
    months: [&'static str; 12],
}

const EN: Words = Words {
    daily_title: "Good morning {name}! Your day, {date}",
    weekly_title: "Your week, {name}: from {date}",
    calendar: "Calendar",
    bills: "Bills",
    chores: "Chores",
    todo: "To do",
    rewards: "Rewards",
    to_agree_one: "{n} reward waiting for your OK",
    to_agree_other: "{n} rewards waiting for your OK",
    to_give_one: "{n} reward to give",
    to_give_other: "{n} rewards to give",
    today: "today",
    late: "late",
    more: "and {n} more",
    overdue: "overdue",
    due_today: "due today",
    due_tomorrow: "due tomorrow",
    due_on: "due {date}",
    to_approve_one: "{n} chore waiting for your OK",
    to_approve_other: "{n} chores waiting for your OK",
    review_one: "{n} item to review in your Inbox",
    review_other: "{n} items to review in your Inbox",
    shopping_one: "{n} item on your shopping lists",
    shopping_other: "{n} items on your shopping lists",
    photos_one: "{n} photo taken on this day in earlier years",
    photos_other: "{n} photos taken on this day in earlier years",
    new_photos_one: "{n} new Family photo from others",
    new_photos_other: "{n} new Family photos from others",
    footer: "Change or stop this in Homy: Settings → My account.",
    weekdays: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    months: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
};

const FR: Words = Words {
    daily_title: "Bonjour {name} ! Votre journée, {date}",
    weekly_title: "Votre semaine, {name} : dès le {date}",
    calendar: "Agenda",
    bills: "Factures",
    chores: "Tâches",
    todo: "À faire",
    rewards: "Récompenses",
    to_agree_one: "{n} récompense attend votre OK",
    to_agree_other: "{n} récompenses attendent votre OK",
    to_give_one: "{n} récompense à donner",
    to_give_other: "{n} récompenses à donner",
    today: "aujourd’hui",
    late: "en retard",
    more: "et {n} de plus",
    overdue: "en retard",
    due_today: "à payer aujourd’hui",
    due_tomorrow: "à payer demain",
    due_on: "à payer le {date}",
    to_approve_one: "{n} tâche attend votre OK",
    to_approve_other: "{n} tâches attendent votre OK",
    review_one: "{n} élément à vérifier dans la boîte de réception",
    review_other: "{n} éléments à vérifier dans la boîte de réception",
    shopping_one: "{n} article sur vos listes de courses",
    shopping_other: "{n} articles sur vos listes de courses",
    photos_one: "{n} photo prise ce jour-là les années passées",
    photos_other: "{n} photos prises ce jour-là les années passées",
    new_photos_one: "{n} nouvelle photo de famille ajoutée par d’autres",
    new_photos_other: "{n} nouvelles photos de famille ajoutées par d’autres",
    footer: "Pour modifier ou arrêter : Homy → Réglages → Mon compte.",
    weekdays: ["lun", "mar", "mer", "jeu", "ven", "sam", "dim"],
    months: [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ],
};

fn count(one: &str, other: &str, n: i64) -> String {
    (if n == 1 { one } else { other }).replace("{n}", &n.to_string())
}

fn day(w: &Words, d: NaiveDate) -> String {
    let wd = w.weekdays[d.weekday().num_days_from_monday() as usize];
    let month = w.months[d.month0() as usize];
    format!("{wd} {} {month}", d.day())
}

fn short_day(w: &Words, d: NaiveDate) -> String {
    format!(
        "{} {}",
        w.weekdays[d.weekday().num_days_from_monday() as usize],
        d.day()
    )
}

fn section(out: &mut Vec<String>, title: &str, lines: Vec<String>, w: &Words) {
    if lines.is_empty() {
        return;
    }
    let mut s = format!("**{title}**");
    for l in lines.iter().take(MAX_LINES) {
        s.push_str(&format!("\n- {l}"));
    }
    if lines.len() > MAX_LINES {
        let more = w
            .more
            .replace("{n}", &(lines.len() - MAX_LINES).to_string());
        s.push_str(&format!("\n- {more}"));
    }
    out.push(s);
}

/// The member's digest for `today` (`weekly` looks 7 days ahead), or `None` when there is
/// nothing to tell.
pub async fn build(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    today: NaiveDate,
    weekly: bool,
) -> Result<Option<String>> {
    let ctx = members::context(db, household_id, user_id).await?;
    let (tz, lang) = locale(db, household_id, user_id).await?;
    let w = if lang == "fr" { &FR } else { &EN };
    let v = Viewer::of(&ctx);
    let apps = ctx.apps;
    let last = today + Days::new(if weekly { 6 } else { 0 });
    let mut sections = Vec::new();

    if apps.contains(AppId::Calendar) {
        let items = calendar::range(
            db,
            &v,
            apps,
            calendar::RangeQuery {
                from: today,
                to: last,
                tz: Some(tz.name().to_string()),
                space: None,
                calendars: None,
                todo: None,
            },
        )
        .await?;
        let lines = items
            .iter()
            // Bills have their own section.
            .filter(|o| o.kind != "invoice")
            .map(|o| {
                let time = (!o.all_day)
                    .then(|| o.starts_at.with_timezone(&tz).format("%H:%M").to_string());
                match (weekly, time) {
                    (false, Some(t)) => format!("{t} {}", o.title),
                    (false, None) => o.title.clone(),
                    (true, Some(t)) => format!("{} {t}: {}", short_day(w, o.date), o.title),
                    (true, None) => format!("{}: {}", short_day(w, o.date), o.title),
                }
            })
            .collect();
        section(&mut sections, w.calendar, lines, w);
    }

    if apps.contains(AppId::Money) {
        let horizon = today + Days::new(if weekly { 7 } else { 2 });
        let s = invoices::summary(db, &v, today).await?;
        let lines = s
            .next
            .iter()
            .filter_map(|b| {
                let due = b.due_date?;
                let when = if due < today {
                    w.overdue.to_string()
                } else if due == today {
                    w.due_today.to_string()
                } else if due == today + Days::new(1) {
                    w.due_tomorrow.to_string()
                } else if due <= horizon {
                    w.due_on.replace("{date}", &short_day(w, due))
                } else {
                    return None;
                };
                Some(format!(
                    "{} · {} · {when}",
                    b.payee,
                    money::format_plain(b.amount_minor, &b.currency)
                ))
            })
            .collect();
        section(&mut sections, w.bills, lines, w);
    }

    if apps.contains(AppId::Chores) {
        let board = chores::board(db, &ctx, today).await?;
        let mut lines: Vec<String> = board
            .chores
            .iter()
            .filter(|c| c.done.is_none() && c.assignee_id.is_none_or(|a| a == user_id))
            .map(|c| c.title.clone())
            .collect();
        if !board.pending.is_empty() {
            lines.push(count(
                w.to_approve_one,
                w.to_approve_other,
                board.pending.len() as i64,
            ));
        }
        section(&mut sections, w.chores, lines, w);
    }

    if apps.contains(AppId::Rewards) {
        let agree = wins::waiting(db, &ctx).await?.len() as i64;
        let give = wins::to_give(db, &ctx).await?.len() as i64;
        let mut lines = vec![];
        if agree > 0 {
            lines.push(count(w.to_agree_one, w.to_agree_other, agree));
        }
        if give > 0 {
            lines.push(count(w.to_give_one, w.to_give_other, give));
        }
        section(&mut sections, w.rewards, lines, w);
    }

    if apps.contains(AppId::Todo) {
        let lines = todo::tasks::mine(db, &v)
            .await?
            .iter()
            .filter_map(|t| {
                let due = t.task.due_date.filter(|d| *d <= last)?;
                let when = if due < today {
                    w.late.to_string()
                } else {
                    let time = t.task.due_time.map(|h| h.format("%H:%M").to_string());
                    let day = if due == today {
                        w.today.to_string()
                    } else {
                        short_day(w, due)
                    };
                    match time {
                        Some(h) => format!("{day} {h}"),
                        None => day,
                    }
                };
                Some(format!("{} · {when}", t.task.title))
            })
            .collect();
        section(&mut sections, w.todo, lines, w);
    }

    let mut notes = Vec::new();
    if ctx.policy.profile != Profile::Guest {
        let review = inbox::list(
            db,
            &v,
            InboxQuery {
                status: Some("review".into()),
                limit: Some(1),
            },
        )
        .await?
        .counts
        .review;
        if review > 0 {
            notes.push(count(w.review_one, w.review_other, review));
        }
    }
    if weekly && apps.contains(AppId::Shopping) {
        let n = shopping::open_count(db, &v).await?;
        if n > 0 {
            notes.push(count(w.shopping_one, w.shopping_other, n));
        }
    }
    if apps.contains(AppId::Photos) {
        let prefs = photos::preferences::get(db, &v).await?;
        if !weekly && prefs.on_this_day {
            let n = photos::on_this_day(db, &v, today).await?.len() as i64;
            if n > 0 {
                notes.push(count(w.photos_one, w.photos_other, n));
            }
        }
        if prefs.new_photos {
            let n = photos::new_family_photos(db, &v, if weekly { 7 } else { 1 }).await?;
            if n > 0 {
                notes.push(count(w.new_photos_one, w.new_photos_other, n));
            }
        }
    }

    if sections.is_empty() && notes.is_empty() {
        return Ok(None);
    }
    let name: String = sqlx::query_scalar("SELECT name FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(db)
        .await?;
    let first = name.split_whitespace().next().unwrap_or("").to_string();
    let title = if weekly {
        w.weekly_title
    } else {
        w.daily_title
    }
    .replace("{name}", &first)
    .replace("{date}", &day(w, today));
    let mut text = format!("**{title}**");
    for s in sections {
        text.push_str("\n\n");
        text.push_str(&s);
    }
    if !notes.is_empty() {
        text.push('\n');
        for n in notes {
            text.push_str(&format!("\n{n}"));
        }
    }
    text.push_str(&format!("\n\n{}", w.footer));
    Ok(Some(text))
}

/// Today's digest for the member as they set it up (daily when off), for the preview.
pub async fn preview(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<DigestPreview> {
    let s = settings(db, household_id, user_id).await?;
    let (tz, _) = locale(db, household_id, user_id).await?;
    let today = Utc::now().with_timezone(&tz).date_naive();
    Ok(DigestPreview {
        text: build(db, household_id, user_id, today, s.every == "weekly").await?,
    })
}

/// Send `text` to every chat the member linked in the household; returns how many got it.
pub async fn deliver(
    db: &PgPool,
    apis: &Apis,
    household_id: Uuid,
    user_id: Uuid,
    text: &str,
) -> Result<i64> {
    let links: Vec<(String, String)> = sqlx::query_as(
        "SELECT channel, external_id FROM channel_links WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let mut sent = 0;
    for (channel, to) in links {
        let r = channels::send_text(db, apis, household_id, &channel, &to, text).await;
        match r {
            Ok(()) => sent += 1,
            Err(e) => {
                tracing::warn!(household = %household_id, user = %user_id, %channel, "digest not sent: {e}")
            }
        }
    }
    Ok(sent)
}

/// "Send me one now": today's digest (daily when off) to the member's chats.
pub async fn send_now(
    db: &PgPool,
    apis: &Apis,
    household_id: Uuid,
    user_id: Uuid,
) -> Result<DigestSent> {
    let s = settings(db, household_id, user_id).await?;
    if !s.channels_allowed {
        return Err(Error::Forbidden(
            "chat apps are turned off for you; the household owner can turn them on".into(),
        ));
    }
    if s.linked_chats == 0 {
        return Err(Error::Conflict(
            "link Telegram or WhatsApp first: digests are sent there".into(),
        ));
    }
    let text = preview(db, household_id, user_id)
        .await?
        .text
        .ok_or_else(|| Error::Conflict("nothing to tell you right now".into()))?;
    let sent = deliver(db, apis, household_id, user_id, &text).await?;
    if sent == 0 {
        return Err(Error::Unavailable(
            "your chats couldn't be reached; check Settings → Channels".into(),
        ));
    }
    Ok(DigestSent { sent })
}

#[derive(FromRow)]
struct DueRow {
    household_id: Uuid,
    user_id: Uuid,
    digest: String,
    digest_hour: i16,
    digest_weekday: i16,
    digest_last_on: Option<NaiveDate>,
}

/// Send every digest due at `now`. Each is claimed before it is sent, so concurrent servers
/// never send one twice; a failed send is not retried. Returns how many were sent.
pub async fn run_due(db: &PgPool, apis: &Apis, now: DateTime<Utc>) -> Result<usize> {
    let rows: Vec<DueRow> = sqlx::query_as(
        "SELECT household_id, user_id, digest, digest_hour, digest_weekday, digest_last_on
           FROM household_members WHERE digest <> 'off' AND channels_allowed",
    )
    .fetch_all(db)
    .await?;
    let mut sent = 0;
    for r in rows {
        let (tz, _) = locale(db, r.household_id, r.user_id).await?;
        let local = now.with_timezone(&tz).naive_local();
        if !is_due(
            &r.digest,
            r.digest_hour,
            r.digest_weekday,
            r.digest_last_on,
            local,
        ) {
            continue;
        }
        let today = local.date();
        let claimed = sqlx::query(
            "UPDATE household_members SET digest_last_on = $3
              WHERE household_id = $1 AND user_id = $2
                AND (digest_last_on IS NULL OR digest_last_on < $3)",
        )
        .bind(r.household_id)
        .bind(r.user_id)
        .bind(today)
        .execute(db)
        .await?
        .rows_affected()
            == 1;
        if !claimed {
            continue;
        }
        // An expired guest (or a member who left) has no context: nothing to send.
        let text = match build(db, r.household_id, r.user_id, today, r.digest == "weekly").await {
            Ok(Some(t)) => t,
            Ok(None) => continue,
            Err(e) => {
                tracing::info!(household = %r.household_id, user = %r.user_id, "no digest: {e}");
                continue;
            }
        };
        if deliver(db, apis, r.household_id, r.user_id, &text).await? > 0 {
            sent += 1;
        }
    }
    Ok(sent)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(date: &str, hour: u32) -> NaiveDateTime {
        NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .unwrap()
            .and_hms_opt(hour, 30, 0)
            .unwrap()
    }

    #[test]
    fn daily_is_due_once_after_its_hour() {
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        assert!(!is_due("daily", 7, 1, None, at("2026-12-22", 6)));
        assert!(is_due("daily", 7, 1, None, at("2026-12-22", 7)));
        assert!(is_due(
            "daily",
            7,
            1,
            Some(d("2026-12-21")),
            at("2026-12-22", 9)
        ));
        assert!(!is_due(
            "daily",
            7,
            1,
            Some(d("2026-12-22")),
            at("2026-12-22", 9)
        ));
        assert!(!is_due("off", 7, 1, None, at("2026-12-22", 9)));
    }

    #[test]
    fn weekly_is_due_on_its_weekday() {
        // 2026-12-21 is a Monday.
        assert!(is_due("weekly", 8, 1, None, at("2026-12-21", 8)));
        assert!(!is_due("weekly", 8, 1, None, at("2026-12-22", 8)));
        assert!(is_due("weekly", 8, 2, None, at("2026-12-22", 8)));
    }

    #[test]
    fn days_read_naturally() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
        assert_eq!(day(&EN, d), "Tue 22 December");
        assert_eq!(day(&FR, d), "mar 22 décembre");
        assert_eq!(
            count(EN.review_one, EN.review_other, 1),
            "1 item to review in your Inbox"
        );
    }
}
