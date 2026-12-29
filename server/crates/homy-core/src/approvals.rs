//! Uploads a child asked to share with the Family, waiting for a guardian (owner or admin).

use crate::apps::AppId;
use crate::auth::AuthContext;
use crate::households::Role;
use crate::{Error, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

/// A document or photo waiting to be shared.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Approval {
    /// `document` or `photo`.
    pub kind: String,
    pub id: Uuid,
    /// The document's title, or the photo's file name.
    pub title: String,
    /// The child it belongs to.
    pub owner_id: Uuid,
    pub owner_name: String,
    /// The space the child wants to share it to (Family, or a shared space).
    pub space_id: Uuid,
    /// That space's name, for a shared space.
    pub space_name: Option<String>,
    pub requested_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct Decision {
    /// `true` shares it as asked; `false` leaves it in the child's own space.
    pub approve: bool,
}

/// What this guardian can decide on: uploads of the children they supervise, in the apps they use.
pub async fn list(db: &PgPool, ctx: &AuthContext) -> Result<Vec<Approval>> {
    if ctx.role < Role::Admin || ctx.supervised.is_empty() {
        return Ok(vec![]);
    }
    Ok(sqlx::query_as(
        "SELECT a.kind, a.id, a.title, s.owner_user_id AS owner_id, u.name AS owner_name,
                t.id AS space_id, t.name AS space_name, a.requested_at
         FROM (
           SELECT 'document' AS kind, d.id, d.title, d.space_id, d.requested_space_id,
                  d.family_requested_at AS requested_at
           FROM documents d
           WHERE $3 AND d.household_id = $1 AND d.family_requested_at IS NOT NULL
           UNION ALL
           SELECT 'photo', p.id, f.filename, p.space_id, p.requested_space_id, p.family_requested_at
           FROM photos p JOIN files f ON f.id = p.file_id
           WHERE $4 AND p.household_id = $1 AND p.family_requested_at IS NOT NULL
         ) a
         JOIN spaces s ON s.id = a.space_id AND s.owner_user_id = ANY($2)
         JOIN users u ON u.id = s.owner_user_id
         JOIN spaces t ON t.id = coalesce(a.requested_space_id,
                (SELECT id FROM spaces WHERE household_id = $1 AND kind = 'family'))
         ORDER BY a.requested_at",
    )
    .bind(ctx.household_id)
    .bind(&ctx.supervised)
    .bind(ctx.apps.contains(AppId::Documents))
    .bind(ctx.apps.contains(AppId::Photos))
    .fetch_all(db)
    .await?)
}

/// Which kind of link a child made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum LinkOf {
    Files,
    Calendar,
    Contacts,
    Todo,
}

/// A link a child made, which opens once a guardian agrees.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct PendingLink {
    pub of: LinkOf,
    pub id: Uuid,
    /// The link's name, else the names of what it shows.
    pub name: String,
    pub owner_id: Uuid,
    pub owner_name: String,
    /// Visitors may change what it shows.
    pub allow_edit: bool,
    pub has_password: bool,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// The links of the children this guardian supervises that wait for their OK. Each is answered in
/// its own app (`files_share::decide` and the same for calendars, contacts and to-do lists).
pub async fn links(db: &PgPool, ctx: &AuthContext) -> Result<Vec<PendingLink>> {
    if ctx.role < Role::Admin || ctx.supervised.is_empty() {
        return Ok(vec![]);
    }
    let of = |kind: &str, table: &str, on: &str| {
        format!(
            "SELECT '{kind}' AS of, l.id, coalesce(l.title, l.name) AS name,
                    l.created_by AS owner_id, u.name AS owner_name, l.allow_edit,
                    l.password_hash IS NOT NULL AS has_password, l.expires_at, l.created_at
             FROM {table} l JOIN users u ON u.id = l.created_by
             WHERE {on} AND l.household_id = $1 AND l.created_by = ANY($2)
               AND l.status = 'pending' AND l.revoked_at IS NULL
               AND (l.expires_at IS NULL OR l.expires_at > now())"
        )
    };
    Ok(sqlx::query_as(&format!(
        "{} UNION ALL {} UNION ALL {} UNION ALL {} ORDER BY created_at",
        of("files", "file_shares", "true"),
        of("calendar", "calendar_shares", "$3"),
        of("contacts", "contact_shares", "$4"),
        of("todo", "todo_shares", "$5"),
    ))
    .bind(ctx.household_id)
    .bind(&ctx.supervised)
    .bind(ctx.apps.contains(AppId::Calendar))
    .bind(ctx.apps.contains(AppId::Contacts))
    .bind(ctx.apps.contains(AppId::Todo))
    .fetch_all(db)
    .await?)
}

/// Share a waiting upload as the child asked, or leave it in the child's space.
pub async fn decide(
    db: &PgPool,
    ctx: &AuthContext,
    kind: &str,
    id: Uuid,
    approve: bool,
) -> Result<()> {
    ctx.require(Role::Admin)?;
    let (table, app) = match kind {
        "document" => ("documents", AppId::Documents),
        "photo" => ("photos", AppId::Photos),
        _ => return Err(Error::not_found("approval")),
    };
    ctx.apps.require(app)?;
    let waiting: Option<(Option<Uuid>, Uuid, Uuid)> = sqlx::query_as(&format!(
        "SELECT t.requested_space_id, t.space_id, s.owner_user_id FROM {table} t JOIN spaces s ON s.id = t.space_id
         WHERE t.id = $1 AND t.household_id = $2 AND t.family_requested_at IS NOT NULL
           AND s.owner_user_id = ANY($3)"
    ))
    .bind(id)
    .bind(ctx.household_id)
    .bind(&ctx.supervised)
    .fetch_optional(db)
    .await?;
    let Some((requested, before, child)) = waiting else {
        return Err(Error::not_found("approval"));
    };
    let target = match requested {
        Some(s) => s,
        None => crate::spaces::family_of(db, ctx.household_id).await?,
    };
    crate::spaces::set_awaiting(db, table, id, None).await?;
    if approve {
        // The item and its files go to the space the child asked for.
        crate::spaces::set_space(db, ctx.household_id, table, id, target).await?;
        // The child shared it; the guardian knows.
        crate::inbox::notices::shared(
            db,
            ctx.household_id,
            child,
            &[ctx.user_id],
            (kind, id),
            before,
            target,
        )
        .await;
    }
    Ok(())
}
