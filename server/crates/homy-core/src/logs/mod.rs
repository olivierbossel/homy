//! Reading the logs: installation admins read them all; a household's owner reads the
//! household's, without what happens in spaces they don't see.

pub mod app;
pub mod issues;
pub mod reports;
pub mod tools;

use crate::auth::AuthContext;
use crate::error::{Error, Result};
use crate::households::Role;
use chrono::{DateTime, Utc};
use homy_logs::Level;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, PgPool, Postgres, QueryBuilder};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Entries a page has unless asked otherwise, and at most.
const PAGE: i64 = 100;
const MAX_PAGE: i64 = 200;
/// Entries of one trace shown at most.
const MAX_TRACE: i64 = 1_000;

/// Whose logs may be read.
#[derive(Debug, Clone)]
pub enum Reader {
    /// An admin of the installation.
    Installation,
    /// The owner of a household.
    Owner {
        household: Uuid,
        /// The spaces they see.
        spaces: Vec<Uuid>,
        /// Themselves and the children they look after.
        members: Vec<Uuid>,
    },
}

impl Reader {
    /// The member as the owner of their household; 403 for anyone else.
    pub fn owner(ctx: &AuthContext) -> Result<Self> {
        ctx.require(Role::Owner)?;
        let mut members = ctx.supervised.clone();
        members.push(ctx.user_id);
        Ok(Reader::Owner {
            household: ctx.household_id,
            spaces: ctx.spaces.visible.clone(),
            members,
        })
    }

    /// SQL true for entries whose words are kept from this reader: another member's, where the
    /// space isn't known.
    fn push_limited(&self, q: &mut QueryBuilder<Postgres>) {
        match self {
            Reader::Installation => {
                q.push("false");
            }
            Reader::Owner { members, .. } => {
                q.push("(l.space_id IS NULL AND l.user_id IS NOT NULL AND NOT l.user_id = ANY(")
                    .push_bind(members.clone())
                    .push("))");
            }
        }
    }

    fn push_visible(&self, q: &mut QueryBuilder<Postgres>) {
        match self {
            Reader::Installation => {
                q.push("true");
            }
            Reader::Owner {
                household, spaces, ..
            } => {
                q.push("l.household_id = ")
                    .push_bind(*household)
                    .push(" AND (l.space_id IS NULL OR l.space_id = ANY(")
                    .push_bind(spaces.clone())
                    .push("))");
            }
        }
    }
}

/// Which entries to read. Every filter given must match.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LogQuery {
    /// From this time on.
    pub from: Option<DateTime<Utc>>,
    /// Before this time.
    pub to: Option<DateTime<Utc>>,
    /// At least this serious: `debug`, `info`, `warn` or `error`.
    pub level: Option<String>,
    /// Installation admins only.
    pub household: Option<Uuid>,
    pub member: Option<Uuid>,
    pub space: Option<Uuid>,
    pub app: Option<String>,
    /// `server`, `job`, `app` or `agent`.
    pub source: Option<String>,
    /// The name of what happened (`job.failed`), or the start of it (`job.`).
    pub event: Option<String>,
    pub code: Option<String>,
    /// Part of a route or a kind of job.
    pub route: Option<String>,
    pub job: Option<Uuid>,
    pub trace: Option<Uuid>,
    /// The errors of one issue.
    pub issue: Option<Uuid>,
    /// Words of the message or the details.
    pub text: Option<String>,
    /// `next` of the page before.
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct LogEntry {
    pub id: Uuid,
    pub at: DateTime<Utc>,
    pub level: String,
    /// `server`, `job`, `app` or `agent`.
    pub source: String,
    /// A stable name for what happened (`job.failed`).
    pub event: String,
    /// `null` when `limited`.
    pub message: Option<String>,
    pub code: Option<String>,
    pub trace_id: Option<Uuid>,
    pub household_id: Option<Uuid>,
    pub household_name: Option<String>,
    pub space_id: Option<Uuid>,
    /// `family`, `personal` or `shared`.
    pub space_kind: Option<String>,
    pub user_id: Option<Uuid>,
    pub user_name: Option<String>,
    pub app: Option<String>,
    /// The method and route of a request, or the kind of a job.
    pub route: Option<String>,
    pub status: Option<i16>,
    pub duration_ms: Option<i64>,
    pub job_id: Option<Uuid>,
    pub item_id: Option<Uuid>,
    pub version: String,
    /// The issue an error belongs to.
    pub issue_id: Option<Uuid>,
    #[schema(value_type = Object)]
    pub details: Value,
    /// Another member's: only what happened technically is shown.
    pub limited: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct LogPage {
    /// Newest first.
    pub entries: Vec<LogEntry>,
    /// Pass it as `cursor` for older entries.
    pub next: Option<String>,
}

#[derive(FromRow)]
struct Row {
    id: Uuid,
    at: DateTime<Utc>,
    level: i16,
    source: String,
    event: String,
    message: String,
    code: Option<String>,
    trace_id: Option<Uuid>,
    household_id: Option<Uuid>,
    household_name: Option<String>,
    space_id: Option<Uuid>,
    space_kind: Option<String>,
    user_id: Option<Uuid>,
    user_name: Option<String>,
    app: Option<String>,
    route: Option<String>,
    status: Option<i16>,
    duration_ms: Option<i64>,
    job_id: Option<Uuid>,
    item_id: Option<Uuid>,
    version: String,
    issue_id: Option<Uuid>,
    details: Value,
    limited: bool,
}

impl From<Row> for LogEntry {
    fn from(r: Row) -> Self {
        let l = r.limited;
        LogEntry {
            id: r.id,
            at: r.at,
            level: Level::of(r.level).as_str().into(),
            source: r.source,
            event: r.event,
            message: (!l).then_some(r.message),
            code: r.code,
            trace_id: r.trace_id,
            household_id: r.household_id,
            household_name: r.household_name,
            space_id: r.space_id,
            space_kind: r.space_kind,
            user_id: r.user_id,
            user_name: r.user_name,
            app: r.app,
            route: r.route,
            status: r.status,
            duration_ms: r.duration_ms,
            job_id: r.job_id,
            item_id: if l { None } else { r.item_id },
            version: r.version,
            issue_id: r.issue_id,
            details: if l {
                Value::Object(Default::default())
            } else {
                r.details
            },
            limited: l,
        }
    }
}

fn select(reader: &Reader) -> QueryBuilder<'static, Postgres> {
    let mut q = QueryBuilder::new(
        "SELECT l.id, l.at, l.level, l.source, l.event, l.message, l.code, l.trace_id,
                l.household_id, h.name AS household_name, l.space_id, s.kind AS space_kind,
                l.user_id, u.name AS user_name, l.app, l.route, l.status, l.duration_ms, l.job_id,
                l.item_id, l.version, l.issue_id, l.details, ",
    );
    reader.push_limited(&mut q);
    q.push(
        " AS limited FROM log_events l
         LEFT JOIN households h ON h.id = l.household_id
         LEFT JOIN spaces s ON s.id = l.space_id
         LEFT JOIN users u ON u.id = l.user_id
         WHERE ",
    );
    reader.push_visible(&mut q);
    q
}

fn cursor_of(e: &LogEntry) -> String {
    format!("{}_{}", e.at.timestamp_micros(), e.id)
}

fn parse_cursor(c: &str) -> Result<(DateTime<Utc>, Uuid)> {
    c.split_once('_')
        .and_then(|(t, id)| {
            Some((
                DateTime::from_timestamp_micros(t.parse().ok()?)?,
                id.parse().ok()?,
            ))
        })
        .ok_or_else(|| Error::validation("invalid cursor"))
}

fn like(s: &str) -> String {
    s.trim()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// A page of entries, newest first.
pub async fn search(db: &PgPool, reader: &Reader, f: &LogQuery) -> Result<LogPage> {
    let limit = f.limit.unwrap_or(PAGE).clamp(1, MAX_PAGE);
    let given = |s: &Option<String>| {
        s.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    };
    let mut q = select(reader);
    if let Some(t) = f.from {
        q.push(" AND l.at >= ").push_bind(t);
    }
    if let Some(t) = f.to {
        q.push(" AND l.at < ").push_bind(t);
    }
    if let Some(l) = given(&f.level) {
        let l = Level::parse(&l)
            .ok_or_else(|| Error::validation("level must be debug, info, warn or error"))?;
        q.push(" AND l.level >= ").push_bind(l as i16);
    }
    for (col, id) in [
        ("household_id", f.household),
        ("user_id", f.member),
        ("space_id", f.space),
        ("job_id", f.job),
        ("trace_id", f.trace),
        ("issue_id", f.issue),
    ] {
        if let Some(id) = id {
            q.push(format!(" AND l.{col} = ")).push_bind(id);
        }
    }
    for (col, v) in [("app", &f.app), ("source", &f.source), ("code", &f.code)] {
        if let Some(v) = given(v) {
            q.push(format!(" AND l.{col} = ")).push_bind(v);
        }
    }
    if let Some(e) = given(&f.event) {
        q.push(" AND l.event LIKE ").push_bind(if e.ends_with('.') {
            format!("{}%", like(&e))
        } else {
            like(&e)
        });
    }
    if let Some(r) = given(&f.route) {
        q.push(" AND l.route ILIKE ")
            .push_bind(format!("%{}%", like(&r)));
    }
    if let Some(t) = given(&f.text) {
        let t = format!("%{}%", like(&t));
        q.push(" AND (l.message ILIKE ")
            .push_bind(t.clone())
            .push(" OR l.details::text ILIKE ")
            .push_bind(t)
            // Searching must not tell what isn't shown.
            .push(") AND NOT ");
        reader.push_limited(&mut q);
    }
    if let Some(c) = given(&f.cursor) {
        let (at, id) = parse_cursor(&c)?;
        q.push(" AND (l.at, l.id) < (")
            .push_bind(at)
            .push(", ")
            .push_bind(id)
            .push(")");
    }
    q.push(" ORDER BY l.at DESC, l.id DESC LIMIT ")
        .push_bind(limit + 1);
    let mut entries: Vec<LogEntry> = q
        .build_query_as::<Row>()
        .fetch_all(db)
        .await?
        .into_iter()
        .map(Into::into)
        .collect();
    let more = entries.len() as i64 > limit;
    entries.truncate(limit as usize);
    Ok(LogPage {
        next: more.then(|| entries.last().map(cursor_of)).flatten(),
        entries,
    })
}

/// Everything one action caused that the reader may see, in order.
pub async fn trace(db: &PgPool, reader: &Reader, id: Uuid) -> Result<Vec<LogEntry>> {
    traces(db, reader, &[id]).await
}

/// The same for several actions.
async fn traces(db: &PgPool, reader: &Reader, ids: &[Uuid]) -> Result<Vec<LogEntry>> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let mut q = select(reader);
    q.push(" AND l.trace_id = ANY(")
        .push_bind(ids.to_vec())
        .push(")");
    q.push(" ORDER BY l.at, l.id LIMIT ").push_bind(MAX_TRACE);
    Ok(q.build_query_as::<Row>()
        .fetch_all(db)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// How much disk the logs take, and since when they are kept.
pub async fn usage(db: &PgPool) -> Result<(i64, Option<DateTime<Utc>>)> {
    let bytes: i64 = sqlx::query_scalar(
        "SELECT coalesce(sum(pg_total_relation_size(inhrelid)), 0)::bigint FROM pg_inherits
         WHERE inhparent = 'log_events'::regclass",
    )
    .fetch_one(db)
    .await?;
    let since = sqlx::query_scalar("SELECT min(at) FROM log_events")
        .fetch_one(db)
        .await?;
    Ok((bytes, since))
}
