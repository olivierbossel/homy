//! Links to calendars: one or several calendars that anyone holding the link can see, without an
//! account. They follow the rules of the links to address books ([`crate::contacts::shares`]): the
//! creator's eyes as they are now, a password, an end, a guardian's approval for a child's.
//!
//! Visitors get the events of the calendars only: no bills, renewals or birthdays, no guests, and
//! the notes and meeting links only when the creator chose to include them. A link shows and
//! nothing more, unless its creator lets visitors change the events too, in the calendars the
//! creator can change themselves. They never invite anyone nor set a meeting link: what they
//! don't see of an event stays as it is.

use super::{Event, NewEvent, Occurrence, RangeQuery, SkipOccurrence, UpdateEvent, calendars, ics};
use crate::apps::{AppId, AppSet};
use crate::auth::{self, AuthContext};
use crate::households::Role;
use crate::invoices::double_option;
use crate::members::Profile;
use crate::secret::ServerKey;
use crate::share_links::{self, gone};
use crate::spaces::{self, Scope, Viewer};
use crate::{Error, Result, members, new_id};
use chrono::{DateTime, Datelike, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

const TOKEN_PREFIX: &str = "hk_";
/// Visitors can't fill a calendar beyond this many events.
const MAX_EVENTS: i64 = 20_000;
/// The only rules a visitor writes; a richer one of the event stays as it is.
const RULES: [&str; 4] = ["FREQ=DAILY", "FREQ=WEEKLY", "FREQ=MONTHLY", "FREQ=YEARLY"];

/// A new link to calendars.
#[derive(Debug, Deserialize, ToSchema)]
pub struct NewCalendarShare {
    /// The calendars it shows, at least one.
    pub calendar_ids: Vec<Uuid>,
    /// What visitors and the lists of links call it. Default: the names of its calendars.
    pub name: Option<String>,
    /// When the link stops working; none: until stopped.
    pub expires_at: Option<DateTime<Utc>>,
    /// Asked before anything is shown.
    pub password: Option<String>,
    /// Visitors may save the events as an .ics file. Default: yes.
    pub allow_download: Option<bool>,
    /// Visitors see the events' notes and meeting links. Default: no.
    pub include_notes: Option<bool>,
    /// Visitors may add, change and delete events. Default: no.
    pub allow_edit: Option<bool>,
}

/// A change to a link to calendars: what is left out stays as it is.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateCalendarShare {
    /// The calendars it shows, at least one. Those the caller doesn't see stay.
    pub calendar_ids: Option<Vec<Uuid>>,
    /// `null` or empty: the names of its calendars.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub name: Option<Option<String>>,
    /// `null`: until stopped.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<DateTime<Utc>>)]
    pub expires_at: Option<Option<DateTime<Utc>>>,
    /// `null` takes the password away. Visitors give a new one again.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub password: Option<Option<String>>,
    pub allow_download: Option<bool>,
    pub include_notes: Option<bool>,
    pub allow_edit: Option<bool>,
}

/// A link to calendars, as its creator and the household's managers see it.
#[derive(Debug, Serialize, ToSchema)]
pub struct CalendarShareLink {
    pub id: Uuid,
    /// The name its creator gave it, else the names of its calendars.
    pub name: String,
    /// The names of its calendars.
    pub lists: String,
    /// Its calendars that still exist and that the requesting member sees.
    pub calendar_ids: Vec<Uuid>,
    /// The secret part of the link: `/k/{token}`.
    pub token: String,
    /// The whole link on the public address, when remote access has one.
    pub url: Option<String>,
    /// `active`, `pending` (waiting for a guardian), `refused`, `revoked`, `expired` or `gone`
    /// (its calendars are deleted, or its creator can't see them any more).
    pub status: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub has_password: bool,
    pub allow_download: bool,
    pub include_notes: bool,
    /// Visitors may add, change and delete events.
    pub allow_edit: bool,
    pub views: i32,
    pub last_viewed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub created_by: Uuid,
    pub created_by_name: String,
    /// The member made it.
    pub mine: bool,
}

#[derive(Debug, Clone, FromRow)]
struct Row {
    id: Uuid,
    household_id: Uuid,
    created_by: Uuid,
    created_by_name: String,
    name: String,
    title: Option<String>,
    token_hash: Vec<u8>,
    token_sealed: Vec<u8>,
    expires_at: Option<DateTime<Utc>>,
    password_hash: Option<String>,
    allow_download: bool,
    include_notes: bool,
    allow_edit: bool,
    status: String,
    revoked_at: Option<DateTime<Utc>>,
    views: i32,
    last_viewed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    shared_ids: Vec<Uuid>,
}

const SELECT: &str = "SELECT s.id, s.household_id, s.created_by, u.name AS created_by_name, s.name, s.title, \
     s.token_hash, s.token_sealed, s.expires_at, s.password_hash, s.allow_download, \
     s.include_notes, s.allow_edit, s.status, s.revoked_at, s.views, s.last_viewed_at, s.created_at, \
     ARRAY(SELECT b.calendar_id FROM calendar_share_calendars b WHERE b.share_id = s.id) AS shared_ids \
     FROM calendar_shares s JOIN users u ON u.id = s.created_by";

fn is_manager(ctx: &AuthContext) -> bool {
    ctx.role >= Role::Admin
}

#[derive(Debug, Clone, FromRow)]
struct Cal {
    id: Uuid,
    name: String,
    color: String,
    space_id: Uuid,
    read_only: bool,
}

impl Cal {
    /// Whether the viewer can change its events.
    fn editable(&self, v: &Viewer) -> bool {
        !self.read_only && v.can_edit(self.space_id)
    }
}

/// Those of `ids` that the viewer sees, the Family's first.
async fn visible(db: &PgPool, v: &Viewer, ids: &[Uuid]) -> Result<Vec<Cal>> {
    Ok(sqlx::query_as(&format!(
        "SELECT b.id, b.name, b.color, b.space_id, (b.read_only OR b.source = 'ics') AS read_only
         FROM calendars b
         WHERE b.household_id = $1 AND b.id = ANY($2) AND {}
         ORDER BY space_kind(b.space_id) <> 'family', b.space_id, NOT b.is_default, b.position,
                  b.name",
        Viewer::sql("b.space_id", 3)
    ))
    .bind(v.household_id)
    .bind(ids)
    .bind(v.bind())
    .fetch_all(db)
    .await?)
}

/// The creator's eyes, or `None` when they left the household or can't use Calendar.
async fn creator(db: &PgPool, household: Uuid, user: Uuid) -> Result<Option<Viewer>> {
    match members::context(db, household, user).await {
        Ok(ctx) if ctx.apps.contains(AppId::Calendar) => Ok(Some(Viewer::of(&ctx))),
        Ok(_) | Err(Error::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

fn title(calendars: &[Cal]) -> String {
    let names: Vec<&str> = calendars.iter().map(|b| b.name.as_str()).collect();
    names.join(", ")
}

/// Make a link to calendars the member sees. Guests don't share the household's calendars.
pub async fn create(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    input: NewCalendarShare,
) -> Result<CalendarShareLink> {
    if ctx.policy.profile == Profile::Guest {
        return Err(Error::Forbidden(
            "guests can't share calendars by link".into(),
        ));
    }
    let mut ids = input.calendar_ids;
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return Err(Error::validation("Pick at least one calendar."));
    }
    let me = Viewer::of(ctx);
    let shared = visible(db, &me, &ids).await?;
    if shared.len() != ids.len() {
        return Err(Error::not_found("calendar"));
    }
    let allow_edit = input.allow_edit.unwrap_or(false);
    if allow_edit && !shared.iter().any(|b| b.editable(&me)) {
        return Err(Error::validation(
            "You can't change the events of these calendars, so a link can't either.",
        ));
    }
    share_links::check_expiry(input.expires_at)?;
    let name = share_links::name(input.name.as_deref())?;
    let password_hash = share_links::password_hash(input.password.as_deref())?;
    let status = if spaces::needs_approval(db, ctx.household_id, ctx.user_id).await? {
        "pending"
    } else {
        "active"
    };
    let (token, hash) = auth::generate_token(TOKEN_PREFIX);
    let id = new_id();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO calendar_shares (id, household_id, created_by, name, token_hash, token_sealed,
            expires_at, password_hash, allow_download, include_notes, allow_edit, status,
            title)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(title(&shared))
    .bind(hash)
    .bind(key.seal(token.as_bytes()))
    .bind(input.expires_at)
    .bind(password_hash)
    .bind(input.allow_download.unwrap_or(true))
    .bind(input.include_notes.unwrap_or(false))
    .bind(allow_edit)
    .bind(status)
    .bind(name)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO calendar_share_calendars (share_id, calendar_id) SELECT $1, unnest($2::uuid[])",
    )
    .bind(id)
    .bind(&ids)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let row: Row = sqlx::query_as(&format!("{SELECT} WHERE s.id = $1"))
        .bind(id)
        .fetch_one(db)
        .await?;
    link(key, ctx, public_url, row, true, &shared)
}

/// Change a link (its creator, or a manager); its address stays the same. It works through its
/// creator's eyes, whoever changes it. A child who opens an approved link wider asks again.
pub async fn update(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    id: Uuid,
    input: UpdateCalendarShare,
) -> Result<CalendarShareLink> {
    let old: Row = sqlx::query_as(&format!(
        "{SELECT} WHERE s.id = $1 AND s.household_id = $2 AND ($3 OR s.created_by = $4)
           AND s.revoked_at IS NULL"
    ))
    .bind(id)
    .bind(ctx.household_id)
    .bind(is_manager(ctx))
    .bind(ctx.user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("link"))?;
    let me = Viewer::of(ctx);
    let eyes = creator(db, ctx.household_id, old.created_by)
        .await?
        .ok_or_else(|| Error::not_found("link"))?;
    let mut ids = old.shared_ids.clone();
    if let Some(mut picked) = input.calendar_ids {
        picked.sort();
        picked.dedup();
        if picked.is_empty() {
            return Err(Error::validation("Pick at least one calendar."));
        }
        let seen: Vec<Uuid> = visible(db, &me, &ids).await?.iter().map(|b| b.id).collect();
        let added: Vec<Uuid> = picked
            .iter()
            .copied()
            .filter(|i| !ids.contains(i))
            .collect();
        if visible(db, &me, &added).await?.len() != added.len()
            || visible(db, &eyes, &added).await?.len() != added.len()
        {
            return Err(Error::not_found("calendar"));
        }
        ids.retain(|i| picked.contains(i) || !seen.contains(i));
        ids.extend(added);
    }
    let more = ids.iter().any(|i| !old.shared_ids.contains(i));
    let shared = visible(db, &eyes, &ids).await?;
    let title_now = match &input.name {
        Some(n) => share_links::name(n.as_deref())?,
        None => old.title.clone(),
    };
    let expires_at = match input.expires_at {
        Some(at) => {
            share_links::check_expiry(at)?;
            at
        }
        None => old.expires_at,
    };
    let password = match &input.password {
        Some(p) => share_links::password_hash(p.as_deref())?,
        None => old.password_hash.clone(),
    };
    let allow_download = input.allow_download.unwrap_or(old.allow_download);
    let include_notes = input.include_notes.unwrap_or(old.include_notes);
    let mut allow_edit = input.allow_edit.unwrap_or(old.allow_edit);
    if allow_edit && !shared.iter().any(|b| b.editable(&eyes)) {
        if !old.allow_edit {
            return Err(Error::validation(
                "You can't change the events of these calendars, so a link can't either.",
            ));
        }
        allow_edit = false;
    }
    let wider = share_links::wider(
        (old.expires_at, expires_at),
        old.password_hash.is_some() && input.password.is_some(),
        &[
            (old.allow_download, allow_download),
            (old.include_notes, include_notes),
            (old.allow_edit, allow_edit),
            (false, more),
        ],
    );
    let asks = wider
        && old.status == "active"
        && spaces::needs_approval(db, ctx.household_id, ctx.user_id).await?;
    let names = if ids == old.shared_ids {
        old.name.clone()
    } else {
        title(&shared)
    };
    let mut tx = db.begin().await?;
    sqlx::query(
        "UPDATE calendar_shares SET name = $2, title = $3, expires_at = $4, password_hash = $5,
                allow_download = $6, include_notes = $7, allow_edit = $8,
                status = CASE WHEN $9 THEN 'pending' ELSE status END
         WHERE id = $1",
    )
    .bind(id)
    .bind(names)
    .bind(title_now)
    .bind(expires_at)
    .bind(password)
    .bind(allow_download)
    .bind(include_notes)
    .bind(allow_edit)
    .bind(asks)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM calendar_share_calendars WHERE share_id = $1 AND calendar_id <> ALL($2)",
    )
    .bind(id)
    .bind(&ids)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO calendar_share_calendars (share_id, calendar_id)
         SELECT $1, unnest($2::uuid[]) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(&ids)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let row: Row = sqlx::query_as(&format!("{SELECT} WHERE s.id = $1"))
        .bind(id)
        .fetch_one(db)
        .await?;
    let here = visible(db, &me, &ids).await?;
    link(key, ctx, public_url, row, !shared.is_empty(), &here)
}

/// A row as a member sees it. `alive`: its creator still sees one of its calendars; `here`: those of
/// them the requesting member sees.
fn link(
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    r: Row,
    alive: bool,
    here: &[Cal],
) -> Result<CalendarShareLink> {
    let token = String::from_utf8(key.open(&r.token_sealed)?).map_err(Error::internal)?;
    // The names as they are now, unless some of the calendars are gone or not the member's to see.
    let lists = if !here.is_empty() && here.len() == r.shared_ids.len() {
        title(here)
    } else {
        r.name.clone()
    };
    Ok(CalendarShareLink {
        id: r.id,
        name: r.title.clone().unwrap_or_else(|| lists.clone()),
        lists,
        calendar_ids: here.iter().map(|b| b.id).collect(),
        url: public_url.map(|u| format!("{}/k/{token}", u.trim_end_matches('/'))),
        token,
        status: status_of(&r, alive).into(),
        expires_at: r.expires_at,
        has_password: r.password_hash.is_some(),
        allow_download: r.allow_download,
        include_notes: r.include_notes,
        allow_edit: r.allow_edit,
        views: r.views,
        last_viewed_at: r.last_viewed_at,
        created_at: r.created_at,
        created_by: r.created_by,
        created_by_name: r.created_by_name,
        mine: r.created_by == ctx.user_id,
    })
}

/// The member's links, or every link of the household for a manager (`all`), newest first.
pub async fn list(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    all: bool,
) -> Result<Vec<CalendarShareLink>> {
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "{SELECT} WHERE s.household_id = $1 AND ($2 OR s.created_by = $3)
         ORDER BY s.created_at DESC"
    ))
    .bind(ctx.household_id)
    .bind(all && is_manager(ctx))
    .bind(ctx.user_id)
    .fetch_all(db)
    .await?;
    let me = Viewer::of(ctx);
    let mut creators: HashMap<Uuid, Option<Viewer>> = HashMap::new();
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        if let std::collections::hash_map::Entry::Vacant(slot) = creators.entry(r.created_by) {
            slot.insert(creator(db, r.household_id, r.created_by).await?);
        }
        let alive = match creators.get(&r.created_by).and_then(Option::as_ref) {
            Some(v) => !visible(db, v, &r.shared_ids).await?.is_empty(),
            None => false,
        };
        let here = visible(db, &me, &r.shared_ids).await?;
        out.push(link(key, ctx, public_url, r, alive, &here)?);
    }
    Ok(out)
}

fn status_of(r: &Row, alive: bool) -> &'static str {
    share_links::status(&r.status, r.revoked_at, r.expires_at, alive)
}

/// Stop a link (its creator, or a manager).
pub async fn revoke(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    let done = sqlx::query(
        "UPDATE calendar_shares SET revoked_at = coalesce(revoked_at, now())
         WHERE id = $1 AND household_id = $2 AND ($3 OR created_by = $4)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(is_manager(ctx))
    .bind(ctx.user_id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::not_found("link"));
    }
    Ok(())
}

/// Delete a link that doesn't work any more (its creator, or a manager).
pub async fn forget(db: &PgPool, key: &ServerKey, ctx: &AuthContext, id: Uuid) -> Result<()> {
    let links = list(db, key, ctx, None, true).await?;
    let link = links
        .iter()
        .find(|l| l.id == id)
        .ok_or_else(|| Error::not_found("link"))?;
    share_links::check_over(&link.status)?;
    sqlx::query("DELETE FROM calendar_shares WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(ctx.household_id)
        .execute(db)
        .await?;
    Ok(())
}

/// A guardian lets a child's link work, or refuses it.
pub async fn decide(db: &PgPool, ctx: &AuthContext, id: Uuid, approve: bool) -> Result<()> {
    ctx.require(Role::Admin)?;
    let done = sqlx::query(
        "UPDATE calendar_shares SET status = $4
         WHERE id = $1 AND household_id = $2 AND status = 'pending' AND created_by = ANY($3)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(&ctx.supervised)
    .bind(if approve { "active" } else { "refused" })
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::not_found("link"));
    }
    Ok(())
}

// ---------------------------------------------------------------- the visitor's side

/// A calendar seen through a link.
#[derive(Debug, Serialize, ToSchema)]
pub struct SharedCalendar {
    pub id: Uuid,
    pub name: String,
    pub color: String,
    /// Visitors may add, change and delete its events.
    pub can_edit: bool,
}

/// An event seen through a link.
#[derive(Debug, Serialize, ToSchema)]
pub struct SharedEvent {
    pub id: Uuid,
    pub calendar_id: Uuid,
    pub title: String,
    pub starts_at: DateTime<Utc>,
    /// Exclusive end (for all-day events, the midnight after the last day).
    pub ends_at: DateTime<Utc>,
    pub all_day: bool,
    pub tz: String,
    pub location: String,
    /// Empty unless the link includes notes.
    pub notes: String,
    pub rrule: Option<String>,
    /// None unless the link includes notes.
    pub meeting_url: Option<String>,
}

impl From<Event> for SharedEvent {
    fn from(e: Event) -> Self {
        SharedEvent {
            id: e.id,
            calendar_id: e.calendar_id,
            title: e.title,
            starts_at: e.starts_at,
            ends_at: e.ends_at,
            all_day: e.all_day,
            tz: e.tz,
            location: e.location,
            notes: e.notes,
            rrule: e.rrule,
            meeting_url: e.meeting_url,
        }
    }
}

/// What a visitor writes of an event. A field left out stays as it is.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct SharedEventInput {
    /// The calendar a new event goes to: one of the link's. An event keeps its calendar.
    pub calendar_id: Option<Uuid>,
    /// Needed for a new event.
    pub title: Option<String>,
    /// Needed for a new event.
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
    pub all_day: Option<bool>,
    /// IANA time zone; a new event is in UTC without one.
    pub tz: Option<String>,
    pub location: Option<String>,
    /// Left out by the server unless the link includes notes.
    pub notes: Option<String>,
    /// `FREQ=DAILY`, `FREQ=WEEKLY`, `FREQ=MONTHLY` or `FREQ=YEARLY`; `null` for no repeat.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub rrule: Option<Option<String>>,
}

impl SharedEventInput {
    /// Refuse what a member's app never sends: anyone holding the link can write here, and an
    /// endless rule or a date in another age would keep the server busy at every visit.
    fn check(&self, cur: Option<&Event>) -> Result<()> {
        if let Some(Some(rule)) = &self.rrule {
            let kept = cur.and_then(|e| e.rrule.as_deref()) == Some(rule.as_str());
            if !kept && !RULES.contains(&rule.as_str()) {
                return Err(Error::validation("This link only takes simple repeats."));
            }
        }
        let starts = self.starts_at.or(cur.map(|e| e.starts_at));
        let ends = self.ends_at.or(cur.map(|e| e.ends_at));
        let moved = self.starts_at.is_some() || self.ends_at.is_some();
        for t in [starts, ends].into_iter().flatten().filter(|_| moved) {
            if !(1970..=2200).contains(&t.year()) {
                return Err(Error::validation("Pick a date between 1970 and 2200."));
            }
        }
        if let (true, Some(s), Some(e)) = (moved, starts, ends)
            && e - s > Duration::days(400)
        {
            return Err(Error::validation("An event lasts at most 400 days."));
        }
        let long = |s: &Option<String>, max| s.as_ref().is_some_and(|s| s.chars().count() > max);
        if long(&self.location, 500) || long(&self.notes, 10_000) {
            return Err(Error::validation("This text is too long."));
        }
        Ok(())
    }
}

/// A link opened by a visitor.
pub struct Opened {
    pub id: Uuid,
    pub allow_download: bool,
    pub expires_at: Option<DateTime<Utc>>,
    /// A password is needed and the visitor hasn't given it.
    pub locked: bool,
    /// Visitors see the notes and meeting links.
    pub include_notes: bool,
    allow_edit: bool,
    title: Option<String>,
    calendars: Vec<Cal>,
    /// The creator's eyes.
    viewer: Viewer,
}

async fn row_of(db: &PgPool, token: &str) -> Result<Row> {
    let r: Option<Row> = sqlx::query_as(&format!("{SELECT} WHERE s.token_hash = $1"))
        .bind(auth::hash_token(token))
        .fetch_optional(db)
        .await?;
    r.filter(|r| status_of(r, true) == "active")
        .ok_or_else(gone)
}

/// Open a link: 404 when it doesn't work (unknown, stopped, expired, waiting, or none of its
/// calendars is left). `grant` is what [`unlock`] gave for a link with a password.
pub async fn open(db: &PgPool, token: &str, grant: Option<&str>) -> Result<Opened> {
    let r = row_of(db, token).await?;
    let viewer = creator(db, r.household_id, r.created_by)
        .await?
        .ok_or_else(gone)?;
    let calendars = visible(db, &viewer, &r.shared_ids).await?;
    if calendars.is_empty() {
        return Err(gone());
    }
    Ok(Opened {
        id: r.id,
        allow_download: r.allow_download,
        expires_at: r.expires_at,
        locked: share_links::grant(&r.token_hash, r.password_hash.as_deref())
            .is_some_and(|want| grant != Some(want.as_str())),
        include_notes: r.include_notes,
        allow_edit: r.allow_edit,
        title: r.title,
        calendars,
        viewer,
    })
}

/// Check a link's password; the answer is the grant to send with every request.
pub async fn unlock(db: &PgPool, token: &str, password: &str) -> Result<String> {
    let r = row_of(db, token).await?;
    share_links::unlock(r.id, &r.token_hash, r.password_hash.as_deref(), password)
}

/// Count a visit.
pub async fn viewed(db: &PgPool, id: Uuid) -> Result<()> {
    sqlx::query(
        "UPDATE calendar_shares SET views = views + 1, last_viewed_at = now() WHERE id = $1",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

impl Opened {
    fn require_unlocked(&self) -> Result<()> {
        if self.locked {
            Err(share_links::locked())
        } else {
            Ok(())
        }
    }

    fn title(&self) -> String {
        (self.title.clone()).unwrap_or_else(|| title(&self.calendars))
    }

    /// What it is called; empty while locked.
    pub fn name(&self) -> String {
        if self.locked {
            String::new()
        } else {
            self.title()
        }
    }

    fn can_edit(&self, c: &Cal) -> bool {
        self.allow_edit && c.editable(&self.viewer)
    }

    /// Its calendars; none while locked.
    pub fn calendars(&self) -> Vec<SharedCalendar> {
        if self.locked {
            return vec![];
        }
        (self.calendars.iter())
            .map(|c| SharedCalendar {
                id: c.id,
                name: c.name.clone(),
                color: c.color.clone(),
                can_edit: self.can_edit(c),
            })
            .collect()
    }

    /// Take away what isn't the visitor's to know.
    fn screen(&self, e: &mut Event) {
        if !self.include_notes {
            e.notes.clear();
            e.meeting_url = None;
        }
        e.guests.clear();
        e.organizer_email = None;
        e.organizer_name.clear();
        e.reminders.clear();
    }

    fn shown(&self, mut e: Event) -> SharedEvent {
        self.screen(&mut e);
        e.into()
    }

    /// The events of its calendars between two days, whatever the creator hides or selects in
    /// their own view.
    pub async fn range(&self, db: &PgPool, mut q: RangeQuery) -> Result<Vec<Occurrence>> {
        self.require_unlocked()?;
        q.space = None;
        q.calendars = None;
        let ids: Vec<Uuid> = self.calendars.iter().map(|c| c.id).collect();
        let cals: Vec<_> = (calendars::list(db, &self.viewer).await?.into_iter())
            .filter(|c| ids.contains(&c.id))
            .collect();
        let all = Scope {
            family: true,
            owners: self.viewer.bind(),
        };
        let none = AppSet::none();
        let mut out = super::range_over(db, &self.viewer, none, q, &cals, false, all).await?;
        for o in &mut out {
            o.space_id = None;
            if !self.include_notes {
                o.meeting_url = None;
            }
        }
        Ok(out)
    }

    /// An event of its calendars, as it is.
    async fn event(&self, db: &PgPool, id: Uuid) -> Result<(Event, &Cal)> {
        self.require_unlocked()?;
        let e = super::get(db, &self.viewer, id).await?;
        let c = (self.calendars.iter())
            .find(|c| c.id == e.calendar_id)
            .ok_or_else(|| Error::not_found("event"))?;
        Ok((e, c))
    }

    pub async fn get(&self, db: &PgPool, id: Uuid) -> Result<SharedEvent> {
        Ok(self.shown(self.event(db, id).await?.0))
    }

    fn require_edit(&self, c: &Cal) -> Result<()> {
        if self.can_edit(c) {
            Ok(())
        } else {
            Err(Error::Forbidden(
                "This link doesn't let you change events.".into(),
            ))
        }
    }

    async fn editable(&self, db: &PgPool, id: Uuid) -> Result<Event> {
        let (e, c) = self.event(db, id).await?;
        self.require_edit(c)?;
        Ok(e)
    }

    /// Keep that a visitor changed something: which link, what they did, never the content.
    fn log(&self, what: &str, event: Uuid) {
        homy_logs::Entry::new(
            homy_logs::Level::Info,
            "calendar.link_changed",
            format!("a visitor {what} an event"),
        )
        .with("link", self.id.to_string())
        .with("event_id", event.to_string())
        .record();
    }

    /// Add an event to one of its calendars (the first one that can change when none is named).
    pub async fn add(&self, db: &PgPool, input: SharedEventInput) -> Result<SharedEvent> {
        self.require_unlocked()?;
        let cal = match input.calendar_id {
            Some(id) => (self.calendars.iter().find(|c| c.id == id))
                .ok_or_else(|| Error::not_found("calendar"))?,
            None => (self.calendars.iter().find(|c| self.can_edit(c)))
                .or(self.calendars.first())
                .ok_or_else(gone)?,
        };
        self.require_edit(cal)?;
        input.check(None)?;
        let starts_at = input
            .starts_at
            .ok_or_else(|| Error::validation("starts_at is required"))?;
        let held: i64 = sqlx::query_scalar("SELECT count(*) FROM events WHERE calendar_id = $1")
            .bind(cal.id)
            .fetch_one(db)
            .await?;
        if held >= MAX_EVENTS {
            return Err(Error::validation("This calendar is full."));
        }
        let new = NewEvent {
            title: input.title.unwrap_or_default(),
            starts_at,
            ends_at: input.ends_at,
            all_day: input.all_day.unwrap_or(false),
            tz: input.tz,
            location: input.location.unwrap_or_default(),
            notes: (input.notes.filter(|_| self.include_notes)).unwrap_or_default(),
            rrule: input.rrule.flatten(),
            calendar_id: Some(cal.id),
            ..Default::default()
        };
        let e = super::create(db, &self.viewer, new).await?;
        self.log("added", e.id);
        Ok(self.shown(e))
    }

    /// Change one of its events. Guests already invited hear about it, as when a member does it;
    /// `base_url` is where the answer links of their emails point.
    pub async fn change(
        &self,
        db: &PgPool,
        id: Uuid,
        input: SharedEventInput,
        base_url: Option<String>,
    ) -> Result<SharedEvent> {
        let cur = self.editable(db, id).await?;
        input.check(Some(&cur))?;
        let change = UpdateEvent {
            title: input.title,
            starts_at: input.starts_at,
            ends_at: input.ends_at,
            all_day: input.all_day,
            tz: input.tz,
            location: input.location,
            notes: input.notes.filter(|_| self.include_notes),
            rrule: input.rrule,
            base_url,
            ..Default::default()
        };
        let e = super::update(db, &self.viewer, id, change).await?;
        self.log("changed", id);
        Ok(self.shown(e))
    }

    /// Delete one of its events, with every occurrence when it repeats.
    pub async fn remove(&self, db: &PgPool, id: Uuid) -> Result<()> {
        self.editable(db, id).await?;
        super::delete(db, &self.viewer, id).await?;
        self.log("deleted", id);
        Ok(())
    }

    /// Skip one occurrence of an event that repeats.
    pub async fn skip(&self, db: &PgPool, id: Uuid, at: SkipOccurrence) -> Result<SharedEvent> {
        self.editable(db, id).await?;
        if !super::occurs_at(db, &self.viewer, id, at.starts_at).await? {
            return Err(Error::not_found("occurrence"));
        }
        let e = super::skip(db, &self.viewer, id, at).await?;
        self.log("skipped an occurrence of", id);
        Ok(self.shown(e))
    }

    /// Its events as an .ics file, with a file name.
    pub async fn ics(&self, db: &PgPool) -> Result<(String, String)> {
        self.require_unlocked()?;
        if !self.allow_download {
            return Err(Error::Forbidden(
                "This link doesn't allow downloads.".into(),
            ));
        }
        let ids: Vec<Uuid> = self.calendars.iter().map(|c| c.id).collect();
        let events = super::in_calendars(db, &self.viewer, &ids).await?;
        let out: Vec<_> = (events.into_iter())
            .map(|mut e| {
                self.screen(&mut e);
                super::out_event(e)
            })
            .collect();
        let name = self.title();
        let text = ics::write(&name, &out, Utc::now());
        Ok((format!("{}.ics", file_name(&name)), text))
    }
}

/// A name that every system takes for a file.
fn file_name(name: &str) -> String {
    let clean: String = (name.chars())
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '-'
            } else {
                c
            }
        })
        .take(80)
        .collect();
    clean.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> Option<DateTime<Utc>> {
        Some(s.parse().unwrap())
    }

    #[test]
    fn visitors_write_simple_rules_and_near_dates() {
        let rule = |r: &str| SharedEventInput {
            rrule: Some(Some(r.into())),
            ..Default::default()
        };
        assert!(rule("FREQ=WEEKLY").check(None).is_ok());
        assert!(rule("FREQ=SECONDLY").check(None).is_err());
        assert!(rule("FREQ=DAILY;INTERVAL=1").check(None).is_err());
        let when = |s: &str, e: &str| SharedEventInput {
            starts_at: at(s),
            ends_at: at(e),
            ..Default::default()
        };
        let ok = when("2026-12-29T10:00:00Z", "2026-12-29T11:00:00Z");
        assert!(ok.check(None).is_ok());
        let old = when("0900-01-01T10:00:00Z", "0900-01-01T11:00:00Z");
        assert!(old.check(None).is_err());
        let long = when("2026-01-01T10:00:00Z", "2029-01-01T11:00:00Z");
        assert!(long.check(None).is_err());
    }

    #[test]
    fn file_names() {
        assert_eq!(file_name("School / Club: 2026"), "School - Club- 2026");
    }
}
