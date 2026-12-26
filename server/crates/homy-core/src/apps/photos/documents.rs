//! Photos that look like documents, found without AI (see [`homy_models::paper`]). It is a guess,
//! so nothing moves by itself: members send each one to the Inbox, or keep it as a photo.

use super::analysis::{self, PhotoTask};
use super::{Photo, SELECT};
use crate::ai::{AiDefaults, Choice};
use crate::error::Result;
use crate::models::Models;
use crate::spaces::{self, Viewer};
use crate::storage::Stores;
use sqlx::PgPool;
use uuid::Uuid;

/// Suggestions shown at once.
const MAX: i64 = 200;

/// Record whether a photo looks like a document. One a member kept as a photo stays one.
pub(super) async fn suggest(db: &PgPool, id: Uuid, found: bool) -> Result<()> {
    sqlx::query(
        "UPDATE photos SET document_guess = CASE WHEN $2 THEN 'suggested' END
         WHERE id = $1 AND document_guess IS DISTINCT FROM 'kept'",
    )
    .bind(id)
    .bind(found)
    .execute(db)
    .await?;
    Ok(())
}

/// Whether the household gets suggestions: documents are found the simple way, and may go to the
/// Inbox.
async fn on(db: &PgPool, d: &AiDefaults, m: &Models, household_id: Uuid) -> Result<bool> {
    let s = super::settings::get(db, household_id).await?;
    Ok(s.documents_to_inbox
        && s.allows(PhotoTask::PhotoDocuments)
        && matches!(
            analysis::choice(db, household_id, d, m, PhotoTask::PhotoDocuments).await?,
            Choice::Simple
        ))
}

/// The photos that look like documents and wait for an answer, newest first.
pub async fn suggestions(
    db: &PgPool,
    d: &AiDefaults,
    m: &Models,
    v: &Viewer,
) -> Result<Vec<Photo>> {
    if !on(db, d, m, v.household_id).await? {
        return Ok(Vec::new());
    }
    Ok(sqlx::query_as::<_, Photo>(&format!(
        "{SELECT} WHERE p.household_id = $1 AND {} AND p.kind = 'photo' AND p.status = 'ready'
           AND p.document_guess = 'suggested' AND p.document_kind IS NULL
         ORDER BY coalesce(p.taken_at, p.created_at) DESC, p.id DESC LIMIT $3",
        Viewer::sql("p.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .bind(MAX)
    .fetch_all(db)
    .await?)
}

/// Whether this photo is one of the suggestions.
pub(super) async fn suggested(
    db: &PgPool,
    d: &AiDefaults,
    m: &Models,
    household_id: Uuid,
    id: Uuid,
) -> Result<bool> {
    let guess: bool = sqlx::query_scalar(
        "SELECT kind = 'photo' AND document_kind IS NULL
                AND document_guess IS NOT DISTINCT FROM 'suggested'
         FROM photos WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .fetch_one(db)
    .await?;
    Ok(guess && on(db, d, m, household_id).await?)
}

/// A member's answer: a document goes to their Inbox and leaves Photos; a photo stays, and is not
/// suggested again.
pub async fn answer(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    user_id: Uuid,
    id: Uuid,
    document: bool,
) -> Result<()> {
    spaces::editable_space(db, v, "photos", id).await?;
    if document {
        super::smart_sort::to_inbox(db, storage, v, user_id, id, String::new()).await?;
        return Ok(());
    }
    sqlx::query("UPDATE photos SET document_guess = 'kept' WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(v.household_id)
        .execute(db)
        .await?;
    Ok(())
}
