//! Calendars: named, colored collections of events, in the Family space or a member's own.
//!
//! Each space has a default calendar (made on first use) that events go to when they only name a
//! space. `events.space_id` always equals its calendar's `space_id`, so the space rules of
//! [`crate::spaces`] apply to events unchanged.
//!
//! Every member sees the Family calendars and adds events to them, but only the owner and admins
//! (`manager`) create, change or delete Family calendars; members manage their own.

use crate::error::{Error, Result};
use crate::new_id;
use crate::palette::check_color;
use crate::spaces::{Space, Viewer};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

/// What agents (the assistant, MCP clients and chat channels) may do with a calendar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum AgentAccess {
    /// Agents don't see it.
    None,
    /// Agents read its events.
    Read,
    /// Agents read, add, change and delete its events.
    #[default]
    Write,
}

impl AgentAccess {
    pub fn as_str(self) -> &'static str {
        match self {
            AgentAccess::None => "none",
            AgentAccess::Read => "read",
            AgentAccess::Write => "write",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "write" => AgentAccess::Write,
            "read" => AgentAccess::Read,
            _ => AgentAccess::None,
        }
    }
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Calendar {
    pub id: Uuid,
    pub name: String,
    /// One of `violet`, `blue`, `teal`, `green`, `amber`, `orange`, `red`, `pink`.
    pub color: String,
    /// The space it is in; its events follow it.
    pub space_id: Uuid,
    /// `local`, or where an external calendar comes from (`caldav`, `google`, `microsoft`, `ics`).
    pub source: String,
    /// `none`, `read` or `write`.
    pub agent_access: String,
    /// The calendar events of its space go to when no calendar is named. It can't be deleted.
    pub is_default: bool,
    pub position: i32,
    /// Reminders (minutes before) new events get when they don't name their own.
    pub default_reminders: Vec<i32>,
    /// Hidden from the requesting member's view.
    pub hidden: bool,
    /// The external account it comes from (`None` for a calendar on Homy).
    pub account_id: Option<Uuid>,
    /// Nobody can change its events in Homy: an ICS link, or a provider calendar this account
    /// can only read.
    pub read_only: bool,
    /// When it last synced with its provider.
    pub synced_at: Option<DateTime<Utc>>,
    /// Why the last sync failed, if it did.
    pub sync_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Calendar {
    pub fn access(&self) -> AgentAccess {
        AgentAccess::parse(&self.agent_access)
    }

    pub fn space(&self) -> Space {
        Space::Id(self.space_id)
    }

    /// Nobody can change its events in Homy.
    pub fn read_only(&self) -> bool {
        self.read_only || self.source == "ics"
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewCalendar {
    pub name: String,
    /// Defaults to `violet`.
    pub color: Option<String>,
    /// Defaults to where the member's new items go: their own space unless they chose Family.
    pub space: Option<Space>,
    /// Defaults to `write`.
    pub agent_access: Option<AgentAccess>,
    /// Minutes before; defaults to none.
    pub default_reminders: Option<Vec<i32>>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateCalendar {
    pub name: Option<String>,
    pub color: Option<String>,
    pub agent_access: Option<AgentAccess>,
    /// Move it, with its events, to the member's own space or to the Family's.
    pub space: Option<Space>,
    /// Hide it from (or show it in) the requesting member's view.
    pub hidden: Option<bool>,
    pub position: Option<i32>,
    pub default_reminders: Option<Vec<i32>>,
}

fn require_manager(manager: bool) -> Result<()> {
    if manager {
        Ok(())
    } else {
        Err(Error::Forbidden(
            "only the owner and admins manage Family calendars".into(),
        ))
    }
}

fn clean_name(n: &str) -> Result<String> {
    let n = n.trim();
    if n.is_empty() {
        return Err(Error::validation("name is required"));
    }
    Ok(n.chars().take(100).collect())
}

const COLUMNS: &str = "c.id, c.name, c.color, c.space_id, c.source, c.agent_access, c.is_default, \
                       c.position, c.default_reminders, (h.user_id IS NOT NULL) AS hidden, c.account_id, \
                       (c.read_only OR c.source = 'ics') AS read_only, c.synced_at, c.sync_error, \
                       c.created_at, c.updated_at";

/// The default calendar of a space, made if missing.
pub async fn ensure_default(db: &PgPool, household_id: Uuid, space: Uuid) -> Result<Uuid> {
    let find = || {
        sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM calendars
             WHERE household_id = $1 AND space_id = $2 AND is_default",
        )
        .bind(household_id)
        .bind(space)
    };
    if let Some(id) = find().fetch_optional(db).await? {
        return Ok(id);
    }
    // Agents could always add events, so default calendars stay writable for them.
    let color = crate::palette::default_color_sql("calendars");
    sqlx::query(&format!(
        "INSERT INTO calendars (id, household_id, space_id, name, color, agent_access, is_default)
         SELECT $1, $2, s.id,
                CASE s.kind WHEN 'family' THEN 'Family' WHEN 'personal' THEN 'Personal' ELSE s.name END,
                {color}, 'write', true
         FROM spaces s WHERE s.id = $3 AND s.household_id = $2
         ON CONFLICT (space_id) WHERE is_default DO NOTHING",
    ))
    .bind(new_id())
    .bind(household_id)
    .bind(space)
    .execute(db)
    .await?;
    Ok(find().fetch_one(db).await?)
}

/// The calendars the viewer can see, Family first. Makes the Family default and the member's own.
pub async fn list(db: &PgPool, v: &Viewer) -> Result<Vec<Calendar>> {
    ensure_default(db, v.household_id, v.family(db).await?).await?;
    if let Some(p) = v.personal() {
        ensure_default(db, v.household_id, p).await?;
    }
    Ok(sqlx::query_as::<_, Calendar>(&format!(
        "SELECT {COLUMNS} FROM calendars c
         LEFT JOIN calendar_hidden h ON h.calendar_id = c.id AND h.user_id = $2
         WHERE c.household_id = $1 AND {}
         ORDER BY space_kind(c.space_id) <> 'family', c.space_id, NOT c.is_default, c.position, c.name",
        Viewer::sql("c.space_id", 3)
    ))
    .bind(v.household_id)
    .bind(v.user_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?)
}

pub async fn get(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Calendar> {
    sqlx::query_as::<_, Calendar>(&format!(
        "SELECT {COLUMNS} FROM calendars c
         LEFT JOIN calendar_hidden h ON h.calendar_id = c.id AND h.user_id = $3
         WHERE c.id = $1 AND c.household_id = $2 AND {}",
        Viewer::sql("c.space_id", 4)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.user_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("calendar"))
}

/// The calendar a new or moved event goes to: the one named, else the default of `space`.
/// `current` is the event's space when moving it, so a supervisor keeps a child's event theirs.
pub async fn for_event(
    db: &PgPool,
    v: &Viewer,
    calendar_id: Option<Uuid>,
    space: Option<Space>,
    current: Option<Uuid>,
) -> Result<Calendar> {
    let id = match calendar_id {
        Some(id) => id,
        None => {
            let space = match (space, current) {
                (Some(Space::Mine), Some(c)) if !v.is_family(c) && v.personal() != Some(c) => c,
                (None, Some(c)) => c,
                (s, _) => v.resolve_new(db, s).await?,
            };
            ensure_default(db, v.household_id, space).await?
        }
    };
    let cal = get(db, v, id).await?;
    v.require_edit(cal.space_id)?;
    if cal.read_only() {
        return Err(Error::validation("this calendar is read-only"));
    }
    Ok(cal)
}

/// Calendar colors as hex, for clients and providers.
pub const HEX: &[(&str, &str)] = &[
    ("violet", "#8E6CD8"),
    ("blue", "#3B82F6"),
    ("teal", "#14B8A6"),
    ("green", "#22C55E"),
    ("amber", "#F59E0B"),
    ("orange", "#F97316"),
    ("red", "#EF4444"),
    ("pink", "#EC4899"),
];

pub fn hex_of(color: &str) -> &'static str {
    HEX.iter()
        .find(|(n, _)| *n == color)
        .map(|(_, h)| *h)
        .unwrap_or("#8E6CD8")
}

/// The Homy color nearest to `#rrggbb` (or `#rrggbbaa`), if it is one.
pub fn nearest_color(hex: &str) -> Option<&'static str> {
    let rgb = |h: &str| -> Option<(i32, i32, i32)> {
        let h = h.trim().trim_start_matches('#');
        let p = |i: usize| i32::from_str_radix(h.get(i..i + 2)?, 16).ok();
        Some((p(0)?, p(2)?, p(4)?))
    };
    let (r, g, b) = rgb(hex)?;
    HEX.iter()
        .filter_map(|(n, h)| {
            let (r2, g2, b2) = rgb(h)?;
            Some((n, (r - r2).pow(2) + (g - g2).pow(2) + (b - b2).pow(2)))
        })
        .min_by_key(|(_, d)| *d)
        .map(|(n, _)| *n)
}

/// A provider's color as a Homy color; violet when there is none.
pub fn color_from_hex(hex: Option<&str>) -> &'static str {
    hex.and_then(nearest_color).unwrap_or("violet")
}

/// Create a calendar; a Family one needs a `manager` (the owner or an admin).
pub async fn create(
    db: &PgPool,
    v: &Viewer,
    manager: bool,
    input: NewCalendar,
) -> Result<Calendar> {
    create_with_id(db, v, manager, new_id(), input).await
}

/// Create a calendar with an id the client chose (CalDAV MKCALENDAR names its URL).
pub async fn create_with_id(
    db: &PgPool,
    v: &Viewer,
    manager: bool,
    id: Uuid,
    input: NewCalendar,
) -> Result<Calendar> {
    let name = clean_name(&input.name)?;
    let color = check_color(input.color.as_deref().unwrap_or("violet"))?;
    let owner = v.resolve_new(db, input.space).await?;
    if v.is_family(owner) {
        require_manager(manager)?;
    }
    let reminders = super::check_reminders(input.default_reminders.unwrap_or_default())?;
    sqlx::query(
        "INSERT INTO calendars (id, household_id, space_id, name, color, agent_access, position,
                                created_by, default_reminders)
         VALUES ($1, $2, $3, $4, $5, $6,
                 (SELECT coalesce(max(position), 0) + 1 FROM calendars
                  WHERE household_id = $2 AND space_id = $3), $7, $8)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(owner)
    .bind(&name)
    .bind(color)
    .bind(input.agent_access.unwrap_or_default().as_str())
    .bind(v.user_id)
    .bind(&reminders)
    .execute(db)
    .await?;
    get(db, v, id).await
}

/// Change a calendar. Any member may hide or show it; changing a Family calendar, or moving one
/// into or out of the Family space, needs a `manager`.
pub async fn update(
    db: &PgPool,
    v: &Viewer,
    manager: bool,
    id: Uuid,
    input: UpdateCalendar,
) -> Result<Calendar> {
    let cur = get(db, v, id).await?;
    let changes = input.name.is_some()
        || input.color.is_some()
        || input.agent_access.is_some()
        || input.position.is_some()
        || input.default_reminders.is_some()
        || input.space.is_some_and(|s| s != cur.space());
    let target = match input.space {
        Some(s) => Some(v.resolve(db, s).await?),
        None => None,
    };
    if changes && (v.is_family(cur.space_id) || target.is_some_and(|t| v.is_family(t))) {
        require_manager(manager)?;
    }
    if changes {
        v.require_edit(cur.space_id)?;
    }
    let name = input.name.as_deref().map(clean_name).transpose()?;
    let color = input.color.as_deref().map(check_color).transpose()?;
    let default_reminders = input
        .default_reminders
        .map(super::check_reminders)
        .transpose()?;
    let mut tx = db.begin().await?;
    if let Some(owner) = target.filter(|t| *t != cur.space_id) {
        // A default is the default of its new space, unless that one has its own.
        sqlx::query(
            "UPDATE calendars SET space_id = $2, is_default = is_default AND NOT EXISTS (
                 SELECT 1 FROM calendars o WHERE o.space_id = $2 AND o.is_default)
             WHERE id = $1",
        )
        .bind(id)
        .bind(owner)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE events SET space_id = $2 WHERE calendar_id = $1")
            .bind(id)
            .bind(owner)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "UPDATE calendars SET name = coalesce($2, name), color = coalesce($3, color),
                agent_access = coalesce($4, agent_access), position = coalesce($5, position),
                default_reminders = coalesce($6, default_reminders)
         WHERE id = $1",
    )
    .bind(id)
    .bind(name)
    .bind(color)
    .bind(input.agent_access.map(AgentAccess::as_str))
    .bind(input.position)
    .bind(default_reminders)
    .execute(&mut *tx)
    .await?;
    if let (Some(hidden), Some(user)) = (input.hidden, v.user_id) {
        let sql = if hidden {
            "INSERT INTO calendar_hidden (calendar_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING"
        } else {
            "DELETE FROM calendar_hidden WHERE calendar_id = $1 AND user_id = $2"
        };
        sqlx::query(sql)
            .bind(id)
            .bind(user)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    // The space it left gets a new, empty default.
    if cur.is_default && target.is_some_and(|t| t != cur.space_id) {
        ensure_default(db, v.household_id, cur.space_id).await?;
    }
    get(db, v, id).await
}

/// Delete a calendar and its events; a Family one needs a `manager`.
pub async fn delete(db: &PgPool, v: &Viewer, manager: bool, id: Uuid) -> Result<()> {
    let cal = get(db, v, id).await?;
    if v.is_family(cal.space_id) {
        require_manager(manager)?;
    }
    v.require_edit(cal.space_id)?;
    if cal.is_default {
        return Err(Error::validation("a default calendar can't be deleted"));
    }
    sqlx::query("DELETE FROM calendars WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(v.household_id)
        .execute(db)
        .await?;
    sqlx::query("DELETE FROM calendar_changes WHERE calendar_id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_round_trip() {
        for a in [AgentAccess::None, AgentAccess::Read, AgentAccess::Write] {
            assert_eq!(AgentAccess::parse(a.as_str()), a);
        }
        assert!(clean_name("  ").is_err());
    }
}
