//! Assistant tools of the Photos app.

use crate::assistant::{ToolCtx, obj, parse, spec};
use crate::error::{Error, Result};
use crate::photos::{self, PhotoQuery, explore, people};
use serde::Deserialize;
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &[];

pub fn tools() -> Vec<homy_ai::ToolSpec> {
    vec![
        spec(
            "search_photos",
            "Search the household's photos by what they show (\"dog on the beach\"), a person's \
             name, a place (city or country) and dates. Without any input, lists the people and \
             places known. Photos are shown in the Photos app; you only see their descriptions.",
            obj(
                json!({
                    "query": {"type": "string", "description": "What the photos show, in the member's words"},
                    "person": {"type": "string", "description": "A person's name, as named in Photos"},
                    "place": {"type": "string", "description": "A city or a country"},
                    "from": {"type": "string", "description": "YYYY-MM-DD, taken on or after"},
                    "to": {"type": "string", "description": "YYYY-MM-DD, taken on or before"},
                }),
                &[],
            ),
        ),
        spec(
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
        ),
    ]
}

#[derive(Deserialize)]
struct SearchInput {
    query: Option<String>,
    person: Option<String>,
    place: Option<String>,
    from: Option<chrono::NaiveDate>,
    to: Option<chrono::NaiveDate>,
}

async fn search(ctx: &ToolCtx<'_>, i: SearchInput) -> Result<Value> {
    let people = people::list(ctx.db, &ctx.viewer, false).await?;
    if i.query.is_none()
        && i.person.is_none()
        && i.place.is_none()
        && i.from.is_none()
        && i.to.is_none()
    {
        let places = explore::places(ctx.db, &ctx.viewer).await?;
        return Ok(json!({
            "people": people.iter().filter_map(|p| p.name.as_ref().map(|n| json!({"name": n, "photos": p.photos}))).collect::<Vec<_>>(),
            "unnamed_people": people.iter().filter(|p| p.name.is_none()).count(),
            "places": places.iter().take(30).map(|p| json!({"city": p.city, "country": p.country, "photos": p.photos})).collect::<Vec<_>>(),
        }));
    }
    let person = match i.person.as_deref().map(str::to_lowercase) {
        Some(q) => Some(
            people
                .iter()
                .find(|p| {
                    p.name
                        .as_ref()
                        .is_some_and(|n| n.to_lowercase().contains(&q))
                })
                .ok_or_else(|| Error::not_found("person"))?,
        ),
        None => None,
    };
    let start = |d: chrono::NaiveDate| {
        d.and_hms_opt(0, 0, 0)
            .and_then(|t| t.and_local_timezone(ctx.tz).earliest())
            .map(|t| t.with_timezone(&chrono::Utc))
    };
    let page = explore::search(
        ctx.db,
        ctx.ai,
        ctx.models,
        &ctx.viewer,
        explore::SearchQuery {
            q: i.query,
            person_id: person.map(|p| p.id),
            place: i.place,
            from: i.from.and_then(start),
            to: i.to.and_then(|d| d.succ_opt()).and_then(start),
            limit: Some(20),
            ..Default::default()
        },
    )
    .await?;
    Ok(json!({
        "total": page.total,
        "photos": page.items.iter().map(|p| {
            let taken = p.when().with_timezone(&ctx.tz).format("%Y-%m-%d %H:%M").to_string();
            let place = p.place_city.as_ref().map(|c| format!("{c}, {}", p.place_country.as_deref().unwrap_or("")));
            json!({
                "id": p.id,
                "label": p.caption.clone().or_else(|| place.clone()).unwrap_or_else(|| taken.clone()),
                "taken": taken,
                "place": place,
                "caption": p.caption,
                "kind": p.kind,
            })
        }).collect::<Vec<_>>(),
    }))
}

#[derive(Deserialize)]
struct FindInput {
    month: Option<String>,
    album: Option<String>,
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "search_photos" => search(ctx, parse(input)?).await,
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
                        "private": !ctx.viewer.is_family(a.space_id),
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
                    "private": !ctx.viewer.is_family(p.space_id),
                })).collect::<Vec<_>>(),
            }))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}
