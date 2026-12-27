//! Errors grouped into issues: what is broken, since when, whether a fix held, and telling the
//! installation's admins.

use super::{LogEntry, LogQuery, Reader, search};
use crate::channels::Apis;
use crate::error::{Error, Result};
use crate::mail::{Mail, Mailer};
use crate::new_id;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgPool, Postgres, QueryBuilder};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// A spike: at least this many errors of one issue in `SPIKE_MINUTES`…
const SPIKE: i64 = 20;
const SPIKE_MINUTES: i32 = 15;
/// …and this many times what is usual for such a time.
const SPIKE_TIMES: i64 = 5;
/// Issues named in one alert; the others are counted.
const NAMED: usize = 5;

#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct IssueQuery {
    /// `open`, `fixed` or `ignored`; all of them without it.
    pub status: Option<String>,
    pub app: Option<String>,
    /// Seen since this time.
    pub since: Option<DateTime<Utc>>,
}

/// The same error, however often it happened.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct LogIssue {
    pub id: Uuid,
    pub event: String,
    pub code: Option<String>,
    pub app: Option<String>,
    /// The route, the kind of job, or the line of code.
    pub place: Option<String>,
    /// Its latest message; installation admins only.
    pub message: Option<String>,
    /// `open`, `fixed` or `ignored`.
    pub status: String,
    /// The version that has the fix.
    pub fixed_in: Option<String>,
    /// How often it happened: in the household, for its owner.
    pub count: i64,
    pub first_seen: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
    pub first_version: String,
    pub last_version: String,
    /// When it came back after a fix.
    pub returned_at: Option<DateTime<Utc>>,
    /// Households it happened in; installation admins only.
    pub households: Option<i64>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct IssueNote {
    pub id: Uuid,
    pub at: DateTime<Utc>,
    pub user_name: Option<String>,
    /// Written by the member's agent.
    pub by_agent: bool,
    pub text: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IssueDetail {
    pub issue: LogIssue,
    /// Installation admins only.
    pub notes: Vec<IssueNote>,
    /// The latest times it happened, as far as they may be read.
    pub examples: Vec<LogEntry>,
    /// Server starts and settings changes in the day before it first happened.
    pub changes: Vec<LogEntry>,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct UpdateIssue {
    /// `open`, `fixed` or `ignored`.
    pub status: Option<String>,
    /// The version that has the fix; this server's when left out.
    pub fixed_in: Option<String>,
    pub note: Option<String>,
}

fn select(reader: &Reader) -> QueryBuilder<'static, Postgres> {
    match reader {
        Reader::Installation => QueryBuilder::new(
            "SELECT i.id, i.event, i.code, i.app, i.place, i.message, i.status, i.fixed_in,
                    i.count, i.first_seen, i.last_seen, i.first_version, i.last_version,
                    i.returned_at,
                    (SELECT count(*) FROM log_issue_households h WHERE h.issue_id = i.id)
                        AS households
             FROM log_issues i WHERE true",
        ),
        // The message may come from another household.
        Reader::Owner { household, .. } => {
            let mut q = QueryBuilder::new(
                "SELECT i.id, i.event, i.code, i.app, i.place, NULL::text AS message, i.status,
                        i.fixed_in, h.count, h.first_seen, h.last_seen, i.first_version,
                        i.last_version, i.returned_at, NULL::bigint AS households
                 FROM log_issues i JOIN log_issue_households h ON h.issue_id = i.id
                 WHERE h.household_id = ",
            );
            q.push_bind(*household);
            q
        }
    }
}

/// Issues, the latest first.
pub async fn list(db: &PgPool, reader: &Reader, f: &IssueQuery) -> Result<Vec<LogIssue>> {
    let mut q = select(reader);
    if let Some(s) = f.status.as_deref().filter(|s| !s.is_empty()) {
        q.push(" AND i.status = ").push_bind(status(s)?.to_string());
    }
    if let Some(a) = f.app.clone().filter(|s| !s.is_empty()) {
        q.push(" AND i.app = ").push_bind(a);
    }
    let seen = match reader {
        Reader::Installation => "i.last_seen",
        Reader::Owner { .. } => "h.last_seen",
    };
    if let Some(t) = f.since {
        q.push(format!(" AND {seen} >= ")).push_bind(t);
    }
    q.push(format!(" ORDER BY {seen} DESC, i.id LIMIT 200"));
    Ok(q.build_query_as().fetch_all(db).await?)
}

async fn one(db: &PgPool, reader: &Reader, id: Uuid) -> Result<LogIssue> {
    let mut q = select(reader);
    q.push(" AND i.id = ").push_bind(id);
    q.build_query_as()
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("issue"))
}

pub async fn detail(db: &PgPool, reader: &Reader, id: Uuid) -> Result<IssueDetail> {
    let issue = one(db, reader, id).await?;
    let notes = match reader {
        Reader::Installation => {
            sqlx::query_as(
                "SELECT n.id, n.at, u.name AS user_name, n.by_agent, n.text
                 FROM log_issue_notes n LEFT JOIN users u ON u.id = n.user_id
                 WHERE n.issue_id = $1 ORDER BY n.at",
            )
            .bind(id)
            .fetch_all(db)
            .await?
        }
        Reader::Owner { .. } => vec![],
    };
    let examples = search(
        db,
        reader,
        &LogQuery {
            issue: Some(id),
            limit: Some(5),
            ..Default::default()
        },
    )
    .await?
    .entries;
    let mut changes = vec![];
    for event in ["server.", "settings."] {
        let page = search(
            db,
            reader,
            &LogQuery {
                event: Some(event.into()),
                from: Some(issue.first_seen - Duration::days(1)),
                to: Some(issue.first_seen),
                limit: Some(5),
                ..Default::default()
            },
        )
        .await?;
        changes.extend(page.entries);
    }
    Ok(IssueDetail {
        issue,
        notes,
        examples,
        changes,
    })
}

fn status(s: &str) -> Result<&str> {
    match s {
        "open" | "fixed" | "ignored" => Ok(s),
        _ => Err(Error::validation("status must be open, fixed or ignored")),
    }
}

/// Change an issue's status or add a note. The caller checks that it is an installation admin.
pub async fn update(
    db: &PgPool,
    id: Uuid,
    by: Uuid,
    by_agent: bool,
    u: UpdateIssue,
) -> Result<LogIssue> {
    let given = |s: Option<String>| s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let (note, fixed_in) = (given(u.note), given(u.fixed_in));
    if note.as_ref().is_some_and(|n| n.chars().count() > 4_000) {
        return Err(Error::validation("a note has 4000 characters at most"));
    }
    let new = u.status.as_deref().map(status).transpose()?;
    if fixed_in.is_some() && new != Some("fixed") {
        return Err(Error::validation("fixed_in goes with the status fixed"));
    }
    if fixed_in
        .as_ref()
        .is_some_and(|v| v.len() > 40 || !v.starts_with(|c: char| c.is_ascii_digit()))
    {
        return Err(Error::validation("fixed_in is a version, like 1.4.0"));
    }
    one(db, &Reader::Installation, id).await?;
    let mut tx = db.begin().await?;
    if let Some(s) = new {
        let version =
            (s == "fixed").then(|| fixed_in.unwrap_or_else(|| homy_logs::VERSION.to_string()));
        sqlx::query(
            "UPDATE log_issues SET status = $2, fixed_in = $3,
                    returned_at = CASE WHEN $2 = 'open' THEN returned_at END WHERE id = $1",
        )
        .bind(id)
        .bind(s)
        .bind(version)
        .execute(&mut *tx)
        .await?;
    }
    if let Some(n) = note {
        sqlx::query(
            "INSERT INTO log_issue_notes (id, issue_id, user_id, by_agent, text)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(new_id())
        .bind(id)
        .bind(by)
        .bind(by_agent)
        .bind(n)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    one(db, &Reader::Installation, id).await
}

// ---------------------------------------------------------------- comparing

/// One side of a comparison: a time, a version, or both.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Side {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub version: Option<String>,
}

/// How often each issue happened on two sides, per hour, the biggest differences first.
pub async fn compare(db: &PgPool, reader: &Reader, before: &Side, after: &Side) -> Result<Value> {
    let mut sides = vec![];
    for s in [before, after] {
        if s.version.is_none() && s.from.is_none() {
            return Err(Error::validation("each side needs a version or a from"));
        }
        let filter = |q: &mut QueryBuilder<'static, Postgres>| {
            if let Some(t) = s.from {
                q.push(" AND l.at >= ").push_bind(t);
            }
            if let Some(t) = s.to {
                q.push(" AND l.at < ").push_bind(t);
            }
            if let Some(v) = s.version.clone() {
                q.push(" AND l.version = ").push_bind(v);
            }
        };
        let mut q =
            QueryBuilder::new("SELECT count(*), min(l.at), max(l.at) FROM log_events l WHERE ");
        reader.push_visible(&mut q);
        filter(&mut q);
        let (entries, first, last): (i64, Option<DateTime<Utc>>, Option<DateTime<Utc>>) =
            q.build_query_as().fetch_one(db).await?;
        // A side that is still going ends now, whatever was asked.
        let start = s.from.or(first);
        let end = s.to.map(|t| t.min(Utc::now())).or(if s.version.is_some() {
            last
        } else {
            Some(Utc::now())
        });
        let hours = match (start, end) {
            (Some(a), Some(b)) => ((b - a).num_seconds() as f64 / 3600.0).max(1.0),
            _ => 1.0,
        };
        let mut q = QueryBuilder::new("SELECT l.issue_id, count(*) FROM log_events l WHERE ");
        reader.push_visible(&mut q);
        q.push(" AND l.issue_id IS NOT NULL");
        filter(&mut q);
        q.push(" GROUP BY 1");
        let counts: Vec<(Uuid, i64)> = q.build_query_as().fetch_all(db).await?;
        sides.push((entries, hours, counts));
    }
    let of = |side: usize, id: Uuid| -> i64 {
        let c = &sides[side].2;
        c.iter().find(|(i, _)| *i == id).map_or(0, |(_, n)| *n)
    };
    let mut ids: Vec<Uuid> = sides
        .iter()
        .flat_map(|s| s.2.iter().map(|(i, _)| *i))
        .collect();
    ids.sort();
    ids.dedup();
    let issues = list(db, reader, &IssueQuery::default()).await?;
    let round = |x: f64| (x * 100.0).round() / 100.0;
    let mut rows: Vec<(f64, Value)> = ids
        .into_iter()
        .map(|id| {
            let (b, a) = (of(0, id), of(1, id));
            let (rb, ra) = (b as f64 / sides[0].1, a as f64 / sides[1].1);
            let what = match (b, a) {
                (0, _) => "new",
                (_, 0) => "gone",
                _ if ra > rb * 1.5 => "more often",
                _ if ra < rb / 1.5 => "less often",
                _ => "the same",
            };
            let i = issues.iter().find(|i| i.id == id);
            (
                (ra - rb).abs(),
                json!({"issue": id, "event": i.map(|i| &i.event), "code": i.map(|i| &i.code),
                    "place": i.map(|i| &i.place), "status": i.map(|i| &i.status), "before": b,
                    "after": a, "before_per_hour": round(rb), "after_per_hour": round(ra),
                    "change": what}),
            )
        })
        .collect();
    rows.sort_by(|x, y| y.0.total_cmp(&x.0));
    rows.truncate(30);
    let side = |i: usize| json!({"entries": sides[i].0, "hours": round(sides[i].1)});
    Ok(json!({"before": side(0), "after": side(1),
        "issues": rows.into_iter().map(|r| r.1).collect::<Vec<_>>(),
        "note": "No entries on a side means nothing was kept then, not that nothing failed."}))
}

// ---------------------------------------------------------------- alerts

#[derive(Debug, FromRow)]
struct Due {
    event: String,
    place: Option<String>,
    /// `new`, `returned` or `spike`.
    why: String,
}

/// What admins should hear about now, marked as told. Told once however many servers run, and
/// at most once a day for each issue.
async fn due(db: &PgPool) -> Result<Vec<Due>> {
    Ok(sqlx::query_as(
        "WITH recent AS (
             SELECT issue_id, count(*) AS n FROM log_events
             WHERE issue_id IS NOT NULL AND at > now() - make_interval(mins => $1)
             GROUP BY 1
         ), usual AS (
             SELECT e.issue_id, count(*) / (7 * 24 * 60 / $1) AS n FROM log_events e
             JOIN recent r ON r.issue_id = e.issue_id AND r.n >= $2
             WHERE e.at BETWEEN now() - interval '7 days' AND now() - make_interval(mins => $1)
             GROUP BY 1
         ), picked AS (
             SELECT i.id, CASE
                 WHEN i.returned_at > coalesce(i.alerted_at, '-infinity') THEN 'returned'
                 WHEN i.alerted_at IS NULL AND i.first_seen > now() - interval '1 day' THEN 'new'
                 WHEN r.n >= $2 AND r.n >= $3 * coalesce(u.n, 0) THEN 'spike'
             END AS why
             FROM log_issues i
             LEFT JOIN recent r ON r.issue_id = i.id
             LEFT JOIN usual u ON u.issue_id = i.id
             WHERE i.status = 'open'
               AND (i.alerted_at IS NULL OR i.alerted_at < now() - interval '1 day')
         )
         UPDATE log_issues i SET alerted_at = now() FROM picked p
         WHERE i.id = p.id AND p.why IS NOT NULL
           AND (i.alerted_at IS NULL OR i.alerted_at < now() - interval '1 day')
         RETURNING i.event, i.place, p.why",
    )
    .bind(SPIKE_MINUTES)
    .bind(SPIKE)
    .bind(SPIKE_TIMES)
    .fetch_all(db)
    .await?)
}

fn words(lang: &str, due: &[Due], reports: usize, link: Option<&str>) -> (String, String) {
    let fr = lang == "fr";
    let subject = match (fr, due.len()) {
        (false, 0) => "Homy: a member reported a problem".to_string(),
        (true, 0) => "Homy : un membre a signalé un problème".to_string(),
        (false, 1) => "Homy: a problem on your server".to_string(),
        (false, n) => format!("Homy: {n} problems on your server"),
        (true, 1) => "Homy : un problème sur votre serveur".to_string(),
        (true, n) => format!("Homy : {n} problèmes sur votre serveur"),
    };
    let mut text = subject.clone();
    for d in due.iter().take(NAMED) {
        let why = match (d.why.as_str(), fr) {
            ("returned", false) => "is back after a fix",
            ("returned", true) => "est de retour après une correction",
            ("spike", false) => "happens much more than usual",
            ("spike", true) => "arrive bien plus que d'habitude",
            (_, false) => "is new",
            (_, true) => "est nouveau",
        };
        let place = d
            .place
            .as_ref()
            .map(|p| format!(" ({p})"))
            .unwrap_or_default();
        text.push_str(&format!("\n• {}{place} {why}", d.event));
    }
    if due.len() > NAMED {
        let n = due.len() - NAMED;
        text.push_str(&if fr {
            format!("\n… et {n} de plus")
        } else {
            format!("\n… and {n} more")
        });
    }
    if reports > 0 && (!due.is_empty() || reports > 1) {
        text.push_str(&if fr {
            format!("\n• Problèmes signalés par des membres : {reports}")
        } else {
            format!("\n• Problems reported by members: {reports}")
        });
    }
    match link {
        Some(l) => text.push_str(&format!("\n{l}")),
        None if fr => text.push_str("\nVoir Installation → Journaux dans Homy."),
        None => text.push_str("\nSee Installation → Logs in Homy."),
    }
    (subject, text)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Tell the installation's admins, in their chats and by email, about new, returned and
/// spiking issues, and about what members reported. Returns how many there are. Nothing here is logged as an error: a chat that is
/// down must not raise the next alert.
pub async fn alert(
    db: &PgPool,
    apis: &Apis,
    mailer: Option<&Mailer>,
    public_url: Option<&str>,
) -> Result<usize> {
    let due = due(db).await?;
    // Who reported, so that nobody is told of their own report.
    let reporters: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE problem_reports SET alerted_at = now()
         WHERE alerted_at IS NULL AND handled_at IS NULL RETURNING user_id",
    )
    .fetch_all(db)
    .await?;
    if due.is_empty() && reporters.is_empty() {
        return Ok(0);
    }
    let link = public_url.map(|u| format!("{}/admin?tab=logs", u.trim_end_matches('/')));
    let admins: Vec<(Uuid, String, String)> =
        sqlx::query_as("SELECT id, email, name FROM users WHERE is_admin")
            .fetch_all(db)
            .await?;
    for (user, email, name) in admins {
        let reports = reporters.iter().filter(|r| **r != user).count();
        if due.is_empty() && reports == 0 {
            continue;
        }
        // Each chat once, though it may be linked in several households.
        let chats: Vec<(Uuid, String, String)> = sqlx::query_as(
            "SELECT DISTINCT ON (channel, external_id) household_id, channel, external_id
             FROM channel_links WHERE user_id = $1 ORDER BY channel, external_id, created_at",
        )
        .bind(user)
        .fetch_all(db)
        .await?;
        let lang = crate::members::preferences(db, user).await?.language;
        let (subject, text) = words(
            lang.as_deref().unwrap_or("en"),
            &due,
            reports,
            link.as_deref(),
        );
        for (h, channel, to) in chats {
            if let Err(e) = crate::channels::send_text(db, apis, h, &channel, &to, &text).await {
                tracing::warn!("alert not sent: {e}");
            }
        }
        if let Some(m) = mailer {
            let html = format!("<p>{}</p>", escape(&text).replace('\n', "<br>"));
            let mail = Mail {
                to_email: email,
                to_name: name,
                from_name: None,
                reply_to: None,
                subject,
                text,
                html,
                calendar: None,
            };
            if let Err(e) = m.send(&mail).await {
                tracing::warn!("alert not sent: {e}");
            }
        }
    }
    Ok(due.len() + reporters.len())
}

/// Open issues that are new or came back in the last week, and open reports, for the app to show.
pub async fn fresh(db: &PgPool) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM log_issues WHERE status = 'open'
                   AND greatest(first_seen, returned_at) > now() - interval '7 days')
              + (SELECT count(*) FROM problem_reports WHERE handled_at IS NULL)",
    )
    .fetch_one(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alerts_name_a_few_and_count_the_rest() {
        let due: Vec<Due> = (0..7)
            .map(|i| Due {
                event: format!("job.failed{i}"),
                place: Some("mail.sync".into()),
                why: "new".into(),
            })
            .collect();
        let (subject, text) = words("en", &due, 0, None);
        assert_eq!(subject, "Homy: 7 problems on your server");
        assert!(text.contains("• job.failed0 (mail.sync) is new"));
        assert!(text.contains("… and 2 more") && !text.contains("job.failed6"));
        assert!(
            words("fr", &due, 0, Some("https://h/admin"))
                .1
                .ends_with("https://h/admin")
        );
        assert_eq!(
            words("en", &[], 1, None).1.lines().next(),
            Some("Homy: a member reported a problem")
        );
        assert!(
            words("en", &due, 2, None)
                .1
                .contains("reported by members: 2")
        );
    }
}
