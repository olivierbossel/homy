//! Problems members report in their own words, apart from the logs, which never hold any.

use super::issues::{self, LogIssue};
use super::{LogEntry, Reader, app, traces};
use crate::auth::AuthContext;
use crate::error::{Error, Result};
use crate::new_id;
use chrono::{DateTime, Utc};
use homy_logs::{Entry, Level};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool, Postgres, QueryBuilder};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

const MAX_TEXT: usize = 4_000;
const MAX_TRACES: usize = 10;
const PER_HOUR: i64 = 10;

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewReport {
    /// What went wrong, in the member's words.
    pub text: String,
    /// The pattern of the screen (`/documents/$id`), never the address.
    pub screen: Option<String>,
    /// The app's version.
    pub version: String,
    /// `web`, `desktop`, `ios` or `android`.
    pub platform: Option<String>,
    /// What the app did just before, oldest first.
    #[serde(default)]
    pub traces: Vec<Uuid>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct ProblemReport {
    pub id: Uuid,
    pub at: DateTime<Utc>,
    pub household_id: Uuid,
    pub household_name: String,
    pub user_id: Uuid,
    pub user_name: String,
    pub text: String,
    pub screen: Option<String>,
    pub version: String,
    pub platform: Option<String>,
    pub traces: Vec<Uuid>,
    pub handled_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReportDetail {
    pub report: ProblemReport,
    /// What the app did just before, as far as it may be read, oldest first.
    pub entries: Vec<LogEntry>,
    /// The issues it met, and the open ones of the same screen.
    pub issues: Vec<LogIssue>,
}

#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReportQuery {
    /// `true` for the handled ones, `false` for the open ones; all of them without it.
    pub handled: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct HandleReport {
    pub handled: bool,
}

/// Any member may report a problem. The log says that they did, without their words.
pub async fn create(db: &PgPool, ctx: &AuthContext, r: NewReport) -> Result<Uuid> {
    let text = r.text.trim();
    if text.is_empty() {
        return Err(Error::validation("say what went wrong"));
    }
    if text.chars().count() > MAX_TEXT {
        return Err(Error::validation("a report has 4000 characters at most"));
    }
    let version = app::version(&r.version)?;
    let lately: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM problem_reports WHERE user_id = $1 AND at > now() - interval '1 hour'",
    )
    .bind(ctx.user_id)
    .fetch_one(db)
    .await?;
    if lately >= PER_HOUR {
        return Err(Error::TooMany(
            "you reported many problems already: try again in an hour".into(),
        ));
    }
    let id = new_id();
    let last = r.traces.len().saturating_sub(MAX_TRACES);
    sqlx::query(
        "INSERT INTO problem_reports
             (id, household_id, user_id, text, screen, version, platform, traces)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(text)
    .bind(app::screen(r.screen.as_deref()))
    .bind(version)
    .bind(app::word(r.platform.as_deref()))
    .bind(&r.traces[last..])
    .execute(db)
    .await?;
    homy_logs::set(|d| d.item_id = Some(id));
    Entry::new(
        Level::Info,
        "report.created",
        "a member reported a problem in the app",
    )
    .record();
    Ok(id)
}

fn select(reader: &Reader) -> QueryBuilder<'static, Postgres> {
    let mut q = QueryBuilder::new(
        "SELECT r.id, r.at, r.household_id, h.name AS household_name, r.user_id,
                u.name AS user_name, r.text, r.screen, r.version, r.platform, r.traces, r.handled_at
         FROM problem_reports r
         JOIN households h ON h.id = r.household_id
         JOIN users u ON u.id = r.user_id
         WHERE ",
    );
    match reader {
        Reader::Installation => {
            q.push("true");
        }
        Reader::Owner { household, .. } => {
            q.push("r.household_id = ").push_bind(*household);
        }
    }
    q
}

/// The reports the reader may see, the latest first.
pub async fn list(db: &PgPool, reader: &Reader, f: &ReportQuery) -> Result<Vec<ProblemReport>> {
    let mut q = select(reader);
    if let Some(h) = f.handled {
        q.push(" AND (r.handled_at IS NOT NULL) = ").push_bind(h);
    }
    q.push(" ORDER BY r.at DESC, r.id DESC LIMIT 200");
    Ok(q.build_query_as().fetch_all(db).await?)
}

pub async fn detail(db: &PgPool, reader: &Reader, id: Uuid) -> Result<ReportDetail> {
    let mut q = select(reader);
    q.push(" AND r.id = ").push_bind(id);
    let report: ProblemReport = q
        .build_query_as()
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("report"))?;
    let entries = traces(db, reader, &report.traces).await?;
    let met: Vec<Uuid> = entries.iter().filter_map(|e| e.issue_id).collect();
    let issues = issues::list(db, reader, &Default::default())
        .await?
        .into_iter()
        .filter(|i| {
            met.contains(&i.id)
                || (i.status == "open" && i.place.is_some() && i.place == report.screen)
        })
        .take(10)
        .collect();
    Ok(ReportDetail {
        report,
        entries,
        issues,
    })
}

/// Mark a report as handled, or not. The caller checks that it is an installation admin.
pub async fn handle(db: &PgPool, id: Uuid, handled: bool) -> Result<()> {
    let done = sqlx::query(
        "UPDATE problem_reports SET handled_at = CASE WHEN $2 THEN coalesce(handled_at, now()) END
         WHERE id = $1",
    )
    .bind(id)
    .bind(handled)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::not_found("report"));
    }
    Ok(())
}
