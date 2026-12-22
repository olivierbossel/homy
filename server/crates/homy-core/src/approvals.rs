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

/// A document or photo waiting to go to the Family.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Approval {
    /// `document` or `photo`.
    pub kind: String,
    pub id: Uuid,
    /// The document's title, or the photo's file name.
    pub title: String,
    pub owner_id: Uuid,
    pub owner_name: String,
    pub requested_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct Decision {
    /// `true` shares it with the Family; `false` leaves it in the child's own space.
    pub approve: bool,
}

/// What this guardian can decide on: uploads of the children they supervise, in the apps they use.
pub async fn list(db: &PgPool, ctx: &AuthContext) -> Result<Vec<Approval>> {
    if ctx.role < Role::Admin || ctx.supervised.is_empty() {
        return Ok(vec![]);
    }
    Ok(sqlx::query_as(
        "SELECT * FROM (
           SELECT 'document' AS kind, d.id, d.title, d.owner_id, u.name AS owner_name,
                  d.family_requested_at AS requested_at
           FROM documents d JOIN users u ON u.id = d.owner_id
           WHERE $3 AND d.household_id = $1 AND d.family_requested_at IS NOT NULL
             AND d.owner_id = ANY($2)
           UNION ALL
           SELECT 'photo', p.id, f.filename, p.owner_id, u.name, p.family_requested_at
           FROM photos p JOIN files f ON f.id = p.file_id JOIN users u ON u.id = p.owner_id
           WHERE $4 AND p.household_id = $1 AND p.family_requested_at IS NOT NULL
             AND p.owner_id = ANY($2)
         ) a ORDER BY requested_at",
    )
    .bind(ctx.household_id)
    .bind(&ctx.supervised)
    .bind(ctx.apps.contains(AppId::Documents))
    .bind(ctx.apps.contains(AppId::Photos))
    .fetch_all(db)
    .await?)
}

/// Share a waiting upload with the Family, or leave it in the child's space.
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
    let mut tx = db.begin().await?;
    let owner: Option<Uuid> = sqlx::query_scalar(&format!(
        "UPDATE {table} SET family_requested_at = NULL,
                owner_id = CASE WHEN $4 THEN NULL ELSE owner_id END
         WHERE id = $1 AND household_id = $2 AND family_requested_at IS NOT NULL
           AND owner_id = ANY($3)
         RETURNING id"
    ))
    .bind(id)
    .bind(ctx.household_id)
    .bind(&ctx.supervised)
    .bind(approve)
    .fetch_optional(&mut *tx)
    .await?;
    if owner.is_none() {
        return Err(Error::not_found("approval"));
    }
    if approve {
        // The files follow the item into the Family space.
        let files = if table == "photos" {
            "f.id IN (t.file_id, t.thumb_file_id, t.preview_file_id, t.motion_file_id, t.video_file_id)"
        } else {
            "f.id = t.file_id"
        };
        sqlx::query(&format!(
            "UPDATE files f SET owner_id = NULL FROM {table} t WHERE t.id = $1 AND {files}"
        ))
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}
