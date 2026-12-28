//! The blur of a photo: its [ThumbHash](https://evanw.github.io/thumbhash/), small enough to come
//! with the lists, which apps show until the photo itself is there.

use crate::error::{Error, Result};
use crate::files;
use crate::storage::Stores;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sqlx::PgPool;
use uuid::Uuid;

/// The largest side ThumbHash reads.
const SIDE: u32 = 100;
/// How many photos the backfill looks up at once.
const BATCH: i64 = 200;

/// The ThumbHash of an image, as base64.
pub fn thumbhash(img: &image::DynamicImage) -> String {
    let small = super::shrink(img, SIDE).to_rgba8();
    let (w, h) = (small.width() as usize, small.height() as usize);
    STANDARD.encode(thumbhash::rgba_to_thumb_hash(w, h, small.as_raw()))
}

/// Give photos made before there were blurs theirs, from their thumbnails. One after the other, so
/// that it stays unnoticed; a thumbnail that can't be read is left for the next start.
pub async fn backfill_all(db: &PgPool, storage: &Stores) -> Result<()> {
    let (mut after, mut done) = (Uuid::nil(), 0u64);
    loop {
        let batch: Vec<(Uuid, Uuid, Uuid)> = sqlx::query_as(
            "SELECT id, household_id, thumb_file_id FROM photos
             WHERE thumbhash IS NULL AND thumb_file_id IS NOT NULL AND id > $1
             ORDER BY id LIMIT $2",
        )
        .bind(after)
        .bind(BATCH)
        .fetch_all(db)
        .await?;
        let Some(last) = batch.last() else { break };
        after = last.0;
        for (id, household_id, thumb) in batch {
            match of_file(db, storage, household_id, thumb).await {
                Ok(hash) => {
                    // Only while it still has the thumbnail that was read.
                    done += sqlx::query(
                        "UPDATE photos SET thumbhash = $3 WHERE id = $1 AND thumb_file_id = $2",
                    )
                    .bind(id)
                    .bind(thumb)
                    .bind(hash)
                    .execute(db)
                    .await?
                    .rows_affected();
                }
                Err(e) => tracing::warn!(photo = %id, "cannot make a photo's blur: {e}"),
            }
        }
    }
    if done > 0 {
        tracing::info!(photos = done, "older photos have their blur");
    }
    Ok(())
}

async fn of_file(db: &PgPool, storage: &Stores, household_id: Uuid, file: Uuid) -> Result<String> {
    let f = files::content(db, storage, household_id, file).await?;
    tokio::task::spawn_blocking(move || {
        image::load_from_memory(&f.bytes).map(|img| thumbhash(&img))
    })
    .await
    .map_err(Error::internal)?
    .map_err(Error::internal)
}
