//! The signatures a member draws and keeps, to put on PDFs. They are drawings, not certified
//! electronic signatures. Nobody else sees them, admins included: they are sealed with the server's
//! key, so `.homy` archives, read on other servers, leave them out.

use crate::secret::ServerKey;
use crate::{Error, Result, new_id};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

/// How many a member keeps: a signature, initials, and room to try again.
pub const MAX: i64 = 5;
const MAX_STROKES: usize = 200;
const MAX_POINTS: usize = 20_000;

/// Lines drawn with a finger, a pen or a mouse.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, ToSchema)]
pub struct Drawing {
    /// The size of the drawing, in the units of the points.
    pub width: f32,
    pub height: f32,
    /// One line each: x and y of its points, one after the other.
    pub strokes: Vec<Vec<f32>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Signature {
    pub id: Uuid,
    pub drawing: Drawing,
    pub created_at: DateTime<Utc>,
}

impl Drawing {
    fn validate(&self) -> Result<()> {
        let size = |v: f32| v.is_finite() && v > 0.0 && v <= 10_000.0;
        let points: usize = self.strokes.iter().map(Vec::len).sum();
        let ok = size(self.width)
            && size(self.height)
            && !self.strokes.is_empty()
            && self.strokes.len() <= MAX_STROKES
            && points <= MAX_POINTS * 2
            && self
                .strokes
                .iter()
                .all(|s| s.len() >= 2 && s.len() % 2 == 0 && s.iter().all(|v| v.is_finite()));
        if ok {
            Ok(())
        } else {
            Err(Error::validation("This drawing can't be kept."))
        }
    }
}

/// The member's own signatures, the latest first.
pub async fn list(
    db: &PgPool,
    key: &ServerKey,
    household_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<Signature>> {
    let rows: Vec<(Uuid, Vec<u8>, DateTime<Utc>)> = sqlx::query_as(
        "SELECT id, sealed, created_at FROM signatures
         WHERE household_id = $1 AND user_id = $2 ORDER BY created_at DESC, id DESC",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|(id, sealed, created_at)| {
            let drawing = serde_json::from_slice(&key.open(&sealed)?).map_err(Error::internal)?;
            Ok(Signature {
                id,
                drawing,
                created_at,
            })
        })
        .collect()
}

pub async fn add(
    db: &PgPool,
    key: &ServerKey,
    household_id: Uuid,
    user_id: Uuid,
    drawing: Drawing,
) -> Result<Signature> {
    drawing.validate()?;
    let sealed = key.seal(&serde_json::to_vec(&drawing).map_err(Error::internal)?);
    let id = new_id();
    let mut tx = db.begin().await?;
    // One at a time for a member, so that two devices don't pass the limit together.
    sqlx::query(
        "SELECT 1 FROM household_members WHERE household_id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(household_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    let created_at: Option<DateTime<Utc>> = sqlx::query_scalar(
        "INSERT INTO signatures (id, household_id, user_id, sealed)
         SELECT $1, $2, $3, $4
         WHERE (SELECT count(*) FROM signatures WHERE household_id = $2 AND user_id = $3) < $5
         RETURNING created_at",
    )
    .bind(id)
    .bind(household_id)
    .bind(user_id)
    .bind(sealed)
    .bind(MAX)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let created_at = created_at.ok_or_else(|| {
        Error::Conflict("You already keep 5 signatures: delete one first.".into())
    })?;
    Ok(Signature {
        id,
        drawing,
        created_at,
    })
}

pub async fn delete(db: &PgPool, household_id: Uuid, user_id: Uuid, id: Uuid) -> Result<()> {
    let done =
        sqlx::query("DELETE FROM signatures WHERE id = $1 AND household_id = $2 AND user_id = $3")
            .bind(id)
            .bind(household_id)
            .bind(user_id)
            .execute(db)
            .await?;
    if done.rows_affected() == 0 {
        return Err(Error::not_found("signature"));
    }
    Ok(())
}
