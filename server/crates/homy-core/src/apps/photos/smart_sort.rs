//! Smart sorting after analysis: a photo of a document or a receipt that a phone just backed up
//! (with smart sorting on) goes to the Inbox, to be filed like any other paper. Phones already
//! sort the screenshots they flag themselves (see [`super::devices`]).

use crate::error::Result;
use crate::files;
use crate::inbox::{self, Incoming};
use crate::spaces::Viewer;
use crate::storage::Stores;
use sqlx::PgPool;
use uuid::Uuid;

/// Only photos backed up this recently move: older ones stay where members know them.
const RECENT_HOURS: i32 = 24;

pub async fn after_analysis(db: &PgPool, storage: &Stores, id: Uuid) -> Result<()> {
    let found: Option<(Uuid, Uuid, String, String, Uuid)> = sqlx::query_as(
        "SELECT p.household_id, d.user_id, d.name, a.local_id, a.device_id
         FROM photos p
         JOIN device_assets a ON a.photo_id = p.id
         JOIN devices d ON d.id = a.device_id
         WHERE p.id = $1 AND p.kind = 'photo' AND p.document_kind IN ('document', 'receipt')
           AND coalesce((d.settings->>'smart_sort')::boolean, true)
           AND a.backed_up_at > now() - make_interval(hours => $2)
         LIMIT 1",
    )
    .bind(id)
    .bind(RECENT_HOURS)
    .fetch_optional(db)
    .await?;
    let Some((household_id, user_id, device, local_id, device_id)) = found else {
        return Ok(());
    };
    if !super::settings::get(db, household_id)
        .await?
        .documents_to_inbox
    {
        return Ok(());
    }
    let file_id: Uuid = sqlx::query_scalar("SELECT file_id FROM photos WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await?;
    let f = files::content(db, storage, household_id, file_id).await?;
    let item = inbox::receive(
        db,
        storage,
        household_id,
        user_id,
        Incoming {
            filename: f.filename,
            mime: Some(f.mime),
            bytes: f.bytes,
            source: "app".into(),
            note: format!("From {device}"),
        },
    )
    .await?;
    sqlx::query(
        "UPDATE device_assets SET photo_id = NULL, inbox_item_id = $3,
                file_id = (SELECT file_id FROM inbox_items WHERE id = $3)
         WHERE device_id = $1 AND local_id = $2 AND photo_id = $4",
    )
    .bind(device_id)
    .bind(&local_id)
    .bind(item.id)
    .bind(id)
    .execute(db)
    .await?;
    super::delete(db, storage, &Viewer::system(household_id), id).await?;
    tracing::info!(photo = %id, inbox_item = %item.id, "photo of a document moved to the inbox");
    Ok(())
}
