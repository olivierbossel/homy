//! Assistant tools of the Photos app.

use crate::assistant::{ToolCtx, obj, parse, spec};
use crate::error::{Error, Result};
use crate::photos::{self, PhotoQuery};
use serde::Deserialize;
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &[];

pub fn tools() -> Vec<homy_ai::ToolSpec> {
    vec![spec(
        "find_photos",
        "Find the household's photos: how many there are per month, or the photos of one month \
         (YYYY-MM) or one album (by name). Photos are shown in the Photos app; you cannot see them.",
        obj(
            json!({
                "month": {"type": "string", "description": "YYYY-MM"},
                "album": {"type": "string", "description": "Album name, or part of it"},
            }),
            &[],
        ),
    )]
}

#[derive(Deserialize)]
struct FindInput {
    month: Option<String>,
    album: Option<String>,
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "find_photos" => {
            let i: FindInput = parse(input)?;
            let albums = photos::albums(ctx.db, &ctx.viewer).await?;
            let album = match i.album.as_deref().map(str::to_lowercase) {
                Some(q) => Some(
                    albums
                        .iter()
                        .find(|a| a.name.to_lowercase().contains(&q))
                        .ok_or_else(|| Error::not_found("album"))?,
                ),
                None => None,
            };
            if i.month.is_none() && album.is_none() {
                let months = photos::months(ctx.db, &ctx.viewer, None).await?;
                return Ok(json!({
                    "months": months.iter().take(24).map(|m| json!({"month": m.month, "photos": m.count})).collect::<Vec<_>>(),
                    "albums": albums.iter().map(|a| json!({
                        "name": a.name,
                        "in": a.parent_id.and_then(|p| albums.iter().find(|x| x.id == p)).map(|p| &p.name),
                        "photos": a.photo_count,
                        "sub_albums": a.album_count,
                        "private": a.owner_id.is_some(),
                    })).collect::<Vec<_>>(),
                }));
            }
            let page = photos::list(
                ctx.db,
                &ctx.viewer,
                PhotoQuery {
                    month: i.month,
                    album_id: album.map(|a| a.id),
                    nested: Some(true),
                    limit: Some(30),
                    ..Default::default()
                },
            )
            .await?;
            Ok(json!({
                "total": page.total,
                "album": album.map(|a| &a.name),
                "photos": page.items.iter().map(|p| json!({
                    "id": p.id,
                    "taken": p.when().format("%Y-%m-%d %H:%M").to_string(),
                    "filename": p.filename,
                    "private": p.owner_id.is_some(),
                })).collect::<Vec<_>>(),
            }))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}
