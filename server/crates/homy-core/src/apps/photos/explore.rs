//! Finding photos: one search over descriptions (the image embedding), tags, captions, places
//! and people's names, with filters; and the views built from analysis: places, events (photos
//! close in time) and near-duplicates. Everything is limited to what the member can see.

use super::analysis::{self, PhotoTask};
use super::{COLUMNS, Photo, PhotoPage, SELECT, vocabulary};
use crate::ai::{self, AiDefaults, Capability, Choice};
use crate::error::{Error, Result};
use crate::files_find::fold_sql;
use crate::models::Models;
use crate::spaces::{Scope, SpaceFilter, Viewer};
use chrono::{DateTime, Utc};
use homy_models::vision;
use pgvector::Vector;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// A photo matches a description at least this well…
const MIN_SIMILARITY: f64 = 0.2;
/// …and not much worse than the best match.
const SIMILARITY_SPREAD: f64 = 0.06;
/// Photos whose hashes differ in this many bits or fewer look the same.
pub const DUPLICATE_BITS: u32 = 4;
/// Two shots taken one after the other within this many seconds…
const SHOT_SECONDS: i64 = 60;
/// …that a local model finds this similar are almost the same. With the default model, a shot moved
/// or zoomed a little scores more in 19 cases out of 20, and different photos at most 0.78.
const SHOT_SIMILARITY: f64 = 0.92;
/// Photos less sharp than this are blurry (see [`vision::sharpness`]). Measured on 1020 photos
/// with something sharp in them, none is under it; nine in ten clearly blurred ones are.
const BLURRY: f32 = 0.13;
/// Blurry photos shown at once.
const MAX_BLURRY: i64 = 200;

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchQuery {
    /// Words to look for: a tag, a caption, a place, a person's name or a file name, and what the
    /// photo shows when photo search uses a model. Refused when photo search is off.
    pub q: Option<String>,
    pub person_id: Option<Uuid>,
    /// A city or a country.
    pub place: Option<String>,
    /// Taken at or after.
    pub from: Option<DateTime<Utc>>,
    /// Taken before.
    pub to: Option<DateTime<Utc>>,
    /// `photo`, `video` or `live`.
    pub kind: Option<String>,
    pub album_id: Option<Uuid>,
    /// Only photos of documents, receipts and screenshots (`true`), or none of them (`false`).
    pub documents: Option<bool>,
    #[param(inline)]
    pub space: Option<SpaceFilter>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(FromRow)]
struct Found {
    #[sqlx(flatten)]
    photo: Photo,
    total: i64,
}

fn like(q: &str) -> String {
    format!(
        "%{}%",
        q.replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    )
}

/// A search as a local model understands it.
struct Described {
    model: String,
    vector: Vec<f32>,
    /// Photos less similar than this don't match.
    min: f64,
}

/// The embedding of a description, when the household searches photos with a local model.
async fn describe(
    db: &PgPool,
    d: &AiDefaults,
    m: &Models,
    household_id: Uuid,
    q: &str,
) -> Result<Option<Described>> {
    let Choice::Local(model) =
        analysis::choice(db, household_id, d, m, PhotoTask::PhotoSearch).await?
    else {
        return Ok(None);
    };
    let Some(spec) = m.ready(&model) else {
        return Ok(None);
    };
    match m.runtime.clip_text(spec, q).await {
        Ok(vector) => Ok(Some(Described {
            min: spec.search_min.unwrap_or(MIN_SIMILARITY),
            model,
            vector,
        })),
        Err(e) => {
            tracing::warn!("photo search model: {e}");
            Ok(None)
        }
    }
}

/// Photos matching a search, best first (then newest).
pub async fn search(
    db: &PgPool,
    d: &AiDefaults,
    m: &Models,
    v: &Viewer,
    q: SearchQuery,
) -> Result<PhotoPage> {
    if let Some(album) = q.album_id {
        crate::spaces::visible_space(db, v, "albums", album).await?;
    }
    if let Some(k) = &q.kind
        && !["photo", "video", "live"].contains(&k.as_str())
    {
        return Err(Error::validation("kind must be photo, video or live"));
    }
    let text =
        q.q.as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(|t| t.chars().take(200).collect::<String>());
    if text.is_some()
        && matches!(
            analysis::choice(db, v.household_id, d, m, PhotoTask::PhotoSearch).await?,
            Choice::Off
        )
    {
        return Err(Error::validation(
            "photo search is off in Household settings → AI",
        ));
    }
    let semantic = match &text {
        Some(t) => describe(db, d, m, v.household_id, t).await?,
        None => None,
    };
    let labels: Vec<String> = text
        .as_deref()
        .map(vocabulary::labels_for)
        .unwrap_or_default()
        .into_iter()
        .map(String::from)
        .collect();
    let Scope { family, owners } = v.scope(q.space);
    let min = semantic.as_ref().map_or(MIN_SIMILARITY, |s| s.min);
    let (model, vector) = match semantic {
        Some(s) => (Some(s.model), Some(Vector::from(s.vector))),
        None => (None, None),
    };
    let words = fold_sql("concat_ws(E'\\n', f.filename, p.caption, p.place_city, p.place_country)");
    let (name, asked) = (fold_sql("pe.name"), fold_sql("$5"));
    let sql = format!(
        // Rank in steps: a window function can't filter the query that computes it.
        "SELECT *, count(*) OVER () AS total FROM (
          SELECT *, max(sim) OVER () AS best FROM (
            SELECT {COLUMNS}, coalesce(p.taken_at, p.created_at) AS sort_at,
                   ($4::text IS NOT NULL AND (
                       {words} LIKE {asked}
                       OR EXISTS (SELECT 1 FROM photo_tags t
                                  WHERE t.photo_id = p.id AND t.label = ANY($6))
                       OR EXISTS (SELECT 1 FROM photo_faces fa JOIN people pe ON pe.id = fa.person_id
                                  WHERE fa.photo_id = p.id AND NOT fa.hidden AND {name} LIKE {asked})
                   )) AS hit,
                   CASE WHEN $7::vector IS NOT NULL AND p.embed_model = $8
                        THEN 1 - (p.embedding <=> $7::vector) END AS sim
            FROM photos p JOIN files f ON f.id = p.file_id
            WHERE p.household_id = $1 AND {scope}
              AND ($9::uuid IS NULL OR EXISTS (
                    SELECT 1 FROM photo_faces fa WHERE fa.photo_id = p.id
                      AND fa.person_id = $9 AND NOT fa.hidden))
              AND ($10::text IS NULL OR p.place_city ILIKE $10 OR p.place_country ILIKE $10)
              AND ($11::timestamptz IS NULL OR coalesce(p.taken_at, p.created_at) >= $11)
              AND ($12::timestamptz IS NULL OR coalesce(p.taken_at, p.created_at) < $12)
              AND ($13::text IS NULL OR p.kind = $13)
              AND ($14::uuid IS NULL OR EXISTS (
                    SELECT 1 FROM album_photos ap WHERE ap.photo_id = p.id AND ap.album_id = $14))
              AND ($15::bool IS NULL OR (p.document_kind IS NOT NULL) = $15)
          ) s0
         ) s
         WHERE $4::text IS NULL OR hit OR sim >= greatest({min}, best - {SIMILARITY_SPREAD})
         ORDER BY hit DESC, sim DESC NULLS LAST, sort_at DESC, id DESC
         LIMIT $16 OFFSET $17",
        scope = Scope::sql("p.space_id", 2),
    );
    let rows: Vec<Found> = sqlx::query_as(&sql)
        .bind(v.household_id)
        .bind(family)
        .bind(&owners)
        .bind(&text)
        .bind(text.as_deref().map(like))
        .bind(&labels)
        .bind(vector)
        .bind(model)
        .bind(q.person_id)
        .bind(q.place.as_deref().map(str::trim).filter(|p| !p.is_empty()))
        .bind(q.from)
        .bind(q.to)
        .bind(&q.kind)
        .bind(q.album_id)
        .bind(q.documents)
        .bind(q.limit.unwrap_or(120).clamp(1, 500))
        .bind(q.offset.unwrap_or(0).max(0))
        .fetch_all(db)
        .await?;
    let total = rows.first().map(|r| r.total).unwrap_or(0);
    Ok(PhotoPage {
        items: rows.into_iter().map(|r| r.photo).collect(),
        total,
    })
}

/// What analysis found in one photo.
#[derive(Debug, Serialize, ToSchema)]
pub struct PhotoDetails {
    /// Tag labels (see the vocabulary), most likely first.
    pub tags: Vec<String>,
    pub faces: Vec<super::people::Face>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    /// Describe it from what is known (place, date, people): descriptions are the simple ones.
    pub simple_description: bool,
    /// It looks like a document: the member can send it to the Inbox, or keep it.
    pub suggest_document: bool,
    /// Members can say who is in it.
    pub people_by_hand: bool,
}

pub async fn details(
    db: &PgPool,
    d: &AiDefaults,
    m: &Models,
    v: &Viewer,
    id: Uuid,
) -> Result<PhotoDetails> {
    let faces = super::people::photo_faces(db, v, id).await?;
    let tags: Vec<String> = sqlx::query_scalar(
        "SELECT label FROM photo_tags WHERE photo_id = $1 ORDER BY confidence DESC, label",
    )
    .bind(id)
    .fetch_all(db)
    .await?;
    let (lat, lon): (Option<f64>, Option<f64>) =
        sqlx::query_as("SELECT lat, lon FROM photos WHERE id = $1")
            .bind(id)
            .fetch_one(db)
            .await?;
    let simple_description = super::settings::get(db, v.household_id)
        .await?
        .allows(PhotoTask::PhotoCaptions)
        && matches!(
            analysis::choice(db, v.household_id, d, m, PhotoTask::PhotoCaptions).await?,
            Choice::Simple
        );
    let suggest_document = super::documents::suggested(db, d, m, v.household_id, id).await?;
    let people_by_hand = super::people::by_hand_on(db, d, m, v.household_id).await?;
    Ok(PhotoDetails {
        tags,
        faces,
        lat,
        lon,
        simple_description,
        suggest_document,
        people_by_hand,
    })
}

// ---------------------------------------------------------------- places

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct PlaceCount {
    pub city: String,
    pub country: String,
    pub photos: i64,
    /// Where on the map: the middle of its photos.
    pub lat: f64,
    pub lon: f64,
    pub cover_photo_id: Uuid,
    /// The cover's blur, to show until it is loaded.
    pub cover_thumbhash: Option<String>,
    pub first_at: DateTime<Utc>,
    pub last_at: DateTime<Utc>,
}

/// The places the member's photos were taken, most photographed first.
pub async fn places(db: &PgPool, v: &Viewer) -> Result<Vec<PlaceCount>> {
    let Scope { family, owners } = v.scope(None);
    Ok(sqlx::query_as(&format!(
        "SELECT p.place_city AS city, p.place_country AS country, count(*) AS photos,
                avg(p.lat) AS lat, avg(p.lon) AS lon,
                (array_agg(p.id ORDER BY coalesce(p.taken_at, p.created_at) DESC))[1]
                    AS cover_photo_id,
                (array_agg(p.thumbhash ORDER BY coalesce(p.taken_at, p.created_at) DESC))[1]
                    AS cover_thumbhash,
                min(coalesce(p.taken_at, p.created_at)) AS first_at,
                max(coalesce(p.taken_at, p.created_at)) AS last_at
         FROM photos p
         WHERE p.household_id = $1 AND p.status = 'ready' AND p.place_city IS NOT NULL
           AND p.lat IS NOT NULL AND {}
         GROUP BY 1, 2 ORDER BY count(*) DESC, 1 LIMIT 500",
        Scope::sql("p.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(family)
    .bind(&owners)
    .fetch_all(db)
    .await?)
}

// ---------------------------------------------------------------- events

#[derive(Debug, Serialize, ToSchema)]
#[schema(as = PhotoEvent)]
pub struct Event {
    /// The first photo's time: with `end`, what to search to open the event.
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub photos: i64,
    /// Where most of its photos were taken.
    pub city: Option<String>,
    pub country: Option<String>,
    /// Up to four photos spread over the event.
    pub cover_photo_ids: Vec<Uuid>,
    /// Their blurs, in the same order.
    pub cover_thumbhashes: Vec<Option<String>>,
}

#[derive(FromRow)]
struct Moment {
    id: Uuid,
    at: DateTime<Utc>,
    city: Option<String>,
    country: Option<String>,
    /// Shows someone the member hid: not a cover.
    hidden: bool,
    thumbhash: Option<String>,
}

/// Group photos (oldest first) into events: runs without a gap longer than `gap_hours`, of at
/// least `min` photos. Newest event first.
fn group(moments: &[Moment], min: usize, gap_hours: i64) -> Vec<Event> {
    let gap = chrono::Duration::hours(gap_hours);
    let mut events = Vec::new();
    let mut start = 0;
    for i in 1..=moments.len() {
        if i < moments.len() && moments[i].at - moments[i - 1].at <= gap {
            continue;
        }
        let run = &moments[start..i];
        start = i;
        if run.len() < min {
            continue;
        }
        let mut places: HashMap<(&str, &str), usize> = HashMap::new();
        for m in run {
            if let (Some(c), Some(k)) = (&m.city, &m.country) {
                *places.entry((c.as_str(), k.as_str())).or_default() += 1;
            }
        }
        let place = places
            .into_iter()
            .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
            .map(|(p, _)| p);
        let shown: Vec<&Moment> = run.iter().filter(|m| !m.hidden).collect();
        let n = shown.len().min(4);
        let covers = (0..n).map(|k| shown[k * (shown.len() - 1) / (n - 1).max(1)]);
        events.push(Event {
            start: run[0].at,
            end: run[run.len() - 1].at,
            photos: run.len() as i64,
            city: place.map(|p| p.0.to_string()),
            country: place.map(|p| p.1.to_string()),
            cover_photo_ids: covers.clone().map(|m| m.id).collect(),
            cover_thumbhashes: covers.map(|m| m.thumbhash.clone()).collect(),
        });
    }
    events.reverse();
    events
}

/// The member's events, newest first.
pub async fn events(db: &PgPool, v: &Viewer, limit: Option<i64>) -> Result<Vec<Event>> {
    let settings = super::settings::get(db, v.household_id).await?.events;
    if !settings.on {
        return Ok(Vec::new());
    }
    let hidden = super::preferences::get(db, v).await?.hidden_people;
    let Scope { family, owners } = v.scope(None);
    let moments: Vec<Moment> = sqlx::query_as(&format!(
        "SELECT p.id, coalesce(p.taken_at, p.created_at) AS at, p.place_city AS city,
                p.place_country AS country,
                EXISTS (SELECT 1 FROM photo_faces hf WHERE hf.photo_id = p.id
                        AND NOT hf.hidden AND hf.person_id = ANY($4)) AS hidden,
                p.thumbhash
         FROM photos p
         WHERE p.household_id = $1 AND p.status = 'ready' AND p.document_kind IS NULL AND {}
         ORDER BY 2, 1",
        Scope::sql("p.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(family)
    .bind(&owners)
    .bind(&hidden)
    .fetch_all(db)
    .await?;
    let mut events = group(
        &moments,
        settings.min_photos as usize,
        settings.max_gap_hours as i64,
    );
    events.truncate(limit.unwrap_or(100).clamp(1, 1000) as usize);
    Ok(events)
}

// ---------------------------------------------------------------- duplicates

#[derive(Debug, Serialize, ToSchema)]
pub struct DuplicateGroup {
    /// Best first: the largest image, then the sharpest, then the largest file.
    pub photos: Vec<Photo>,
}

#[derive(FromRow)]
struct Hashed {
    id: Uuid,
    phash: i64,
}

/// Groups of hashes within [`DUPLICATE_BITS`] of each other (by index), or linked by `pairs`. Two such hashes share
/// at least one of five 13-bit chunks, so only hashes sharing a chunk are compared.
fn near_groups(hashes: &[u64], pairs: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut parent: Vec<usize> = (0..hashes.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    for &(a, b) in pairs {
        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
        parent[ra] = rb;
    }
    for chunk in 0..5 {
        let mut buckets: HashMap<u64, Vec<usize>> = HashMap::new();
        for (i, h) in hashes.iter().enumerate() {
            buckets
                .entry((h >> (chunk * 13)) & 0x1fff)
                .or_default()
                .push(i);
        }
        for ids in buckets.values() {
            for (k, &a) in ids.iter().enumerate() {
                for &b in &ids[k + 1..] {
                    if vision::hamming(hashes[a], hashes[b]) <= DUPLICATE_BITS {
                        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                        if ra != rb {
                            parent[ra] = rb;
                        }
                    }
                }
            }
        }
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..hashes.len() {
        let r = root(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    let mut out: Vec<Vec<usize>> = groups.into_values().filter(|g| g.len() > 1).collect();
    out.sort();
    out
}

/// Shots that are almost the same, although their hashes differ: each photo with the one taken
/// just before it, when a local model finds them alike.
async fn alike_shots(db: &PgPool, v: &Viewer) -> Result<Vec<(Uuid, Uuid)>> {
    let Scope { family, owners } = v.scope(None);
    Ok(sqlx::query_as(&format!(
        "SELECT id, before FROM (
            SELECT p.id, lag(p.id) OVER shots AS before,
                   p.taken_at - lag(p.taken_at) OVER shots AS gap,
                   1 - (p.embedding <=> lag(p.embedding) OVER shots) AS sim
            FROM photos p
            WHERE p.household_id = $1 AND p.status = 'ready' AND p.kind <> 'video'
              AND p.phash IS NOT NULL AND p.taken_at IS NOT NULL AND p.embedding IS NOT NULL
              AND {}
            WINDOW shots AS (PARTITION BY p.embed_model ORDER BY p.taken_at, p.id)
         ) s
         WHERE before IS NOT NULL AND gap <= make_interval(secs => $4) AND sim >= $5",
        Scope::sql("p.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(family)
    .bind(&owners)
    .bind(SHOT_SECONDS as f64)
    .bind(SHOT_SIMILARITY)
    .fetch_all(db)
    .await?)
}

/// Photos that look the same, newest groups first. With a local model, also shots taken together
/// that are almost the same.
pub async fn duplicates(
    db: &PgPool,
    d: &AiDefaults,
    m: &Models,
    v: &Viewer,
) -> Result<Vec<DuplicateGroup>> {
    if !super::settings::get(db, v.household_id).await?.duplicates {
        return Ok(Vec::new());
    }
    let Scope { family, owners } = v.scope(None);
    let hashed: Vec<Hashed> = sqlx::query_as(&format!(
        "SELECT p.id, p.phash FROM photos p
         WHERE p.household_id = $1 AND p.status = 'ready' AND p.phash IS NOT NULL AND {}
         ORDER BY coalesce(p.taken_at, p.created_at) DESC, p.id",
        Scope::sql("p.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(family)
    .bind(&owners)
    .fetch_all(db)
    .await?;
    let hashes: Vec<u64> = hashed.iter().map(|h| h.phash as u64).collect();
    let quality = ai::choice(db, v.household_id, d, m, Capability::PhotoQuality).await?;
    let pairs: Vec<(usize, usize)> = if matches!(quality, Choice::Local(_)) {
        let at: HashMap<Uuid, usize> = hashed.iter().enumerate().map(|(i, h)| (h.id, i)).collect();
        alike_shots(db, v)
            .await?
            .iter()
            .filter_map(|(a, b)| Some((*at.get(a)?, *at.get(b)?)))
            .collect()
    } else {
        Vec::new()
    };
    let groups: Vec<Vec<Uuid>> = near_groups(&hashes, &pairs)
        .into_iter()
        .take(200)
        .map(|g| g.into_iter().map(|i| hashed[i].id).collect())
        .collect();
    let ids: Vec<Uuid> = groups.iter().flatten().copied().collect();
    let photos: Vec<Photo> = sqlx::query_as(&format!(
        "{SELECT} WHERE p.id = ANY($1)
         ORDER BY coalesce(p.width, 0)::bigint * coalesce(p.height, 0) DESC,
                  round(p.sharpness::numeric, 1) DESC NULLS LAST, f.size_bytes DESC, p.id"
    ))
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let mut out: Vec<(DateTime<Utc>, DuplicateGroup)> = groups
        .into_iter()
        .map(|g| {
            let photos: Vec<Photo> = photos
                .iter()
                .filter(|p| g.contains(&p.id))
                .cloned()
                .collect();
            let newest = photos.iter().map(Photo::when).max().unwrap_or_default();
            (newest, DuplicateGroup { photos })
        })
        .filter(|(_, g)| g.photos.len() > 1)
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.0));
    Ok(out.into_iter().map(|(_, g)| g).collect())
}

/// Photos where nothing is sharp, blurriest first, except those a member keeps.
pub async fn blurry(db: &PgPool, v: &Viewer) -> Result<Vec<Photo>> {
    if !super::settings::get(db, v.household_id).await?.duplicates {
        return Ok(Vec::new());
    }
    let Scope { family, owners } = v.scope(None);
    Ok(sqlx::query_as(&format!(
        "{SELECT} WHERE p.household_id = $1 AND p.status = 'ready' AND p.sharpness < $4
           AND NOT p.sharpness_kept AND p.document_kind IS DISTINCT FROM 'screenshot' AND {}
         ORDER BY p.sharpness, p.id LIMIT $5",
        Scope::sql("p.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(family)
    .bind(&owners)
    .bind(BLURRY)
    .bind(MAX_BLURRY)
    .fetch_all(db)
    .await?)
}

/// A member keeps a blurry photo: it is not suggested again.
pub async fn keep_blurry(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    crate::spaces::editable_space(db, v, "photos", id).await?;
    sqlx::query("UPDATE photos SET sharpness_kept = true WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(v.household_id)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    // The defaults of the Photos settings.
    const EVENT_GAP_HOURS: i64 = 8;
    const EVENT_MIN: usize = 3;
    use chrono::TimeZone;

    fn at(h: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 5, 12, 0, 0, 0).unwrap() + chrono::Duration::hours(h)
    }

    fn moment(h: i64, city: Option<&str>) -> Moment {
        Moment {
            id: Uuid::new_v4(),
            at: at(h),
            city: city.map(String::from),
            country: city.map(|_| "Portugal".to_string()),
            hidden: false,
            thumbhash: None,
        }
    }

    #[test]
    fn covers_leave_out_hidden_people() {
        let mut m: Vec<Moment> = (0..4).map(|h| moment(h, None)).collect();
        m[0].hidden = true;
        m[2].hidden = true;
        let e = group(&m, 3, 8);
        assert_eq!(e[0].photos, 4);
        assert_eq!(e[0].cover_photo_ids, vec![m[1].id, m[3].id]);
    }

    #[test]
    fn events_follow_the_households_minimum_and_gap() {
        let m = vec![
            moment(0, Some("Lisbon")),
            moment(5, Some("Lisbon")),
            moment(30, Some("Porto")),
            moment(31, Some("Porto")),
        ];
        assert!(group(&m, 3, 8).is_empty());
        assert_eq!(group(&m, 2, 8).len(), 2);
        assert_eq!(
            group(&m, 2, 4).len(),
            1,
            "a 5-hour gap splits Lisbon in two"
        );
        assert_eq!(group(&m, 4, 48).len(), 1);
    }

    #[test]
    fn events_split_on_long_gaps() {
        let m = vec![
            moment(0, Some("Lisbon")),
            moment(2, Some("Lisbon")),
            moment(5, Some("Sintra")),
            moment(9, Some("Lisbon")),
            // 30 hours later: a new run, too short to be an event.
            moment(39, None),
            moment(40, None),
            // Then another event.
            moment(100, None),
            moment(101, None),
            moment(102, None),
            moment(103, None),
            moment(104, None),
        ];
        let e = group(&m, EVENT_MIN, EVENT_GAP_HOURS);
        assert_eq!(e.len(), 2);
        assert_eq!((e[0].start, e[0].end, e[0].photos), (at(100), at(104), 5));
        assert_eq!(e[0].city, None);
        assert_eq!(e[0].cover_photo_ids.len(), 4);
        assert_eq!((e[1].start, e[1].end, e[1].photos), (at(0), at(9), 4));
        assert_eq!(e[1].city.as_deref(), Some("Lisbon"));
        assert_eq!(e[1].cover_photo_ids.len(), 4);
        assert!(group(&m[..2], EVENT_MIN, EVENT_GAP_HOURS).is_empty());
    }

    #[test]
    fn near_duplicates_group_together() {
        let a = 0xF0F0_1234_5678_9ABCu64;
        let hashes = vec![
            a,
            a ^ 0b1011,                // 3 bits off a
            !a,                        // far from everything
            a ^ (0b11 << 60) ^ 0b1011, // 2 bits off the second
            0x0123_4567_89AB_CDEF,
            0x0123_4567_89AB_CDEF ^ (1 << 40),
        ];
        let g = near_groups(&hashes, &[]);
        assert_eq!(g, vec![vec![0, 1, 3], vec![4, 5]]);
        // Shots a model finds alike join them.
        let g = near_groups(&hashes, &[(2, 5)]);
        assert_eq!(g, vec![vec![0, 1, 3], vec![2, 4, 5]]);
    }

    #[test]
    fn like_escapes() {
        assert_eq!(like("50%_off"), "%50\\%\\_off%");
    }
}
