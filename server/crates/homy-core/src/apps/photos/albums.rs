//! Albums: named sets of photos, which can hold sub-albums (`Trips › 2026 › 12`). A photo can be
//! in many albums; the one it is filed in is its home, which is its folder on connected storages.
//!
//! Like document folders, each album has its own space: a member's private sub-album can sit in a
//! Family album. Filing can sort photos into sub-albums by date with a pattern such as
//! `%year/%month`; for a photo still being processed, that waits until its EXIF date is read.

use crate::error::{Error, Result};
use crate::invoices::double_option;
use crate::new_id;
use crate::spaces::{self, Space, Viewer};
use crate::storage::place;
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

/// How deep albums can nest.
pub const MAX_DEPTH: usize = 16;
/// How many sub-album levels a pattern can make.
const MAX_PATTERN_LEVELS: usize = 4;

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Album {
    pub id: Uuid,
    /// The album it is in; `None` at the top.
    pub parent_id: Option<Uuid>,
    pub space_id: Uuid,
    pub name: String,
    /// Photos directly in it that the member can see.
    pub photo_count: i64,
    /// Sub-albums the member can see.
    pub album_count: i64,
    /// The newest photo in it or in its sub-albums, shown as the cover.
    pub cover_id: Option<Uuid>,
    /// The cover's blur, to show until it is loaded (see `Photo.thumbhash`).
    pub cover_thumbhash: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewAlbum {
    pub name: String,
    /// The album to create it in; at the top when unset.
    pub parent_id: Option<Uuid>,
    /// Defaults to the parent album's space; at the top, to where the member's new items go.
    pub space: Option<Space>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateAlbum {
    pub name: Option<String>,
    pub space: Option<Space>,
    /// Move it into another album, or to the top with `null`.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<Uuid>)]
    pub parent_id: Option<Option<Uuid>>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AlbumPhotos {
    pub photo_ids: Vec<Uuid>,
}

/// File photos in an album: it becomes their home, which is their folder on connected storages.
#[derive(Debug, Deserialize, ToSchema)]
pub struct FilePhotos {
    pub photo_ids: Vec<Uuid>,
    /// The album; `null` takes them out of their album, back to the timeline only.
    pub album_id: Option<Uuid>,
    /// Sort them into sub-albums by date: `%year`, `%month` (01–12), `%month_name`, `%day`,
    /// with `/` between levels, such as `%year/%month`.
    pub pattern: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Filed {
    /// How many photos were filed (photos the member can't see are skipped).
    pub filed: i64,
}

// ---------------------------------------------------------------- reading

/// Albums with the count and cover of the photos the viewer can see (`$n` binds the viewer).
fn album_select(n: usize) -> String {
    let photo = Viewer::sql("p.space_id", n);
    let child = Viewer::sql("c.space_id", n);
    format!(
        "SELECT a.id, a.parent_id, a.space_id, a.name, a.created_at,
           (SELECT count(*) FROM album_photos ap JOIN photos p ON p.id = ap.photo_id
             WHERE ap.album_id = a.id AND {photo}) AS photo_count,
           (SELECT count(*) FROM albums c WHERE c.parent_id = a.id AND {child}) AS album_count,
           cover.id AS cover_id, cover.thumbhash AS cover_thumbhash
         FROM albums a LEFT JOIN LATERAL (
            WITH RECURSIVE sub AS (
                SELECT a.id AS id, 0 AS depth
                UNION ALL
                SELECT c.id, sub.depth + 1 FROM albums c JOIN sub ON c.parent_id = sub.id
                WHERE sub.depth < {MAX_DEPTH}
            )
            SELECT p.id, p.thumbhash FROM album_photos ap JOIN photos p ON p.id = ap.photo_id
             WHERE ap.album_id IN (SELECT id FROM sub) AND {photo}
             ORDER BY coalesce(p.taken_at, p.created_at) DESC LIMIT 1
         ) cover ON true"
    )
}

/// Albums the member can see, at every level: the Family's first, then by name.
pub async fn albums(db: &PgPool, v: &Viewer) -> Result<Vec<Album>> {
    Ok(sqlx::query_as(&format!(
        "{} WHERE a.household_id = $1 AND {}
         ORDER BY space_kind(a.space_id) <> 'family', lower(a.name)",
        album_select(2),
        Viewer::sql("a.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind_list())
    .fetch_all(db)
    .await?)
}

pub async fn album(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Album> {
    sqlx::query_as(&format!(
        "{} WHERE a.id = $1 AND a.household_id = $2 AND {}",
        album_select(3),
        Viewer::sql("a.space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("album"))
}

/// SQL for the ids of album `$n` and every album below it.
pub(super) fn subtree(n: usize) -> String {
    format!(
        "WITH RECURSIVE sub AS (
             SELECT id, 0 AS depth FROM albums WHERE id = ${n}
             UNION ALL
             SELECT a.id, sub.depth + 1 FROM albums a JOIN sub ON a.parent_id = sub.id
             WHERE sub.depth < {MAX_DEPTH}
         ) SELECT id FROM sub"
    )
}

// ---------------------------------------------------------------- changing

pub(crate) fn album_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(Error::validation(
            "an album needs a name of up to 80 characters",
        ));
    }
    Ok(name.to_string())
}

/// How many levels an album is below the top (0 at the top).
async fn depth(db: &PgPool, id: Uuid) -> Result<usize> {
    let d: i32 = sqlx::query_scalar(&format!(
        "WITH RECURSIVE up AS (
             SELECT parent_id, 0 AS depth FROM albums WHERE id = $1
             UNION ALL
             SELECT a.parent_id, up.depth + 1 FROM albums a JOIN up ON a.id = up.parent_id
             WHERE up.depth < {MAX_DEPTH}
         ) SELECT max(depth) FROM up"
    ))
    .bind(id)
    .fetch_one(db)
    .await?;
    Ok(d as usize)
}

/// How many levels sit below an album (0 without sub-albums).
async fn height(db: &PgPool, id: Uuid) -> Result<usize> {
    let h: i32 = sqlx::query_scalar(&format!(
        "WITH RECURSIVE sub AS (
             SELECT id, 0 AS depth FROM albums WHERE id = $1
             UNION ALL
             SELECT a.id, sub.depth + 1 FROM albums a JOIN sub ON a.parent_id = sub.id
             WHERE sub.depth < {MAX_DEPTH}
         ) SELECT max(depth) FROM sub"
    ))
    .bind(id)
    .fetch_one(db)
    .await?;
    Ok(h as usize)
}

fn too_deep() -> Error {
    Error::validation(format!("albums nest at most {MAX_DEPTH} levels deep"))
}

pub async fn create_album(db: &PgPool, v: &Viewer, input: NewAlbum) -> Result<Album> {
    let name = album_name(&input.name)?;
    let owner = match (input.space, input.parent_id) {
        (Some(space), _) => v.resolve(db, space).await?,
        (None, Some(parent)) => spaces::visible_space(db, v, "albums", parent).await?,
        (None, None) => v.resolve_new(db, None).await?,
    };
    v.require_edit(owner)?;
    if let Some(parent) = input.parent_id {
        spaces::visible_space(db, v, "albums", parent).await?;
        if depth(db, parent).await? + 1 >= MAX_DEPTH {
            return Err(too_deep());
        }
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO albums (id, household_id, parent_id, space_id, name, created_by)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(input.parent_id)
    .bind(owner)
    .bind(&name)
    .bind(v.user_id)
    .execute(db)
    .await?;
    album(db, v, id).await
}

pub async fn update_album(db: &PgPool, v: &Viewer, id: Uuid, input: UpdateAlbum) -> Result<Album> {
    spaces::editable_space(db, v, "albums", id).await?;
    let name = input.name.as_deref().map(album_name).transpose()?;
    if let Some(Some(parent)) = input.parent_id {
        spaces::editable_space(db, v, "albums", parent).await?;
        // The new parent must not be the album itself or one of its sub-albums.
        let inside: bool = sqlx::query_scalar(&format!("SELECT $2 IN ({})", subtree(1)))
            .bind(id)
            .bind(parent)
            .fetch_one(db)
            .await?;
        if inside {
            return Err(Error::validation("an album cannot move inside itself"));
        }
        if depth(db, parent).await? + 1 + height(db, id).await? >= MAX_DEPTH {
            return Err(too_deep());
        }
    }
    let moved = name.is_some() || input.parent_id.is_some();
    sqlx::query(
        "UPDATE albums SET name = coalesce($3, name),
                parent_id = CASE WHEN $4 THEN $5 ELSE parent_id END
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(name)
    .bind(input.parent_id.is_some())
    .bind(input.parent_id.flatten())
    .execute(db)
    .await?;
    if let Some(space) = input.space {
        spaces::move_item(db, v, "albums", id, space).await?;
    }
    if moved || input.space.is_some() {
        place::relayout_album(db, v.household_id, id).await?;
    }
    album(db, v, id).await
}

/// Delete an album. Its photos stay in the timeline; its sub-albums, and the photos filed in it,
/// move up to its parent album.
pub async fn delete_album(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    spaces::editable_space(db, v, "albums", id).await?;
    let parent: Option<Uuid> = sqlx::query_scalar("SELECT parent_id FROM albums WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await?;
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE albums SET parent_id = $2 WHERE parent_id = $1")
        .bind(id)
        .bind(parent)
        .execute(&mut *tx)
        .await?;
    if let Some(parent) = parent {
        sqlx::query(
            "INSERT INTO album_photos (album_id, photo_id)
             SELECT $2, id FROM photos WHERE home_album_id = $1
             ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(parent)
        .execute(&mut *tx)
        .await?;
    }
    let homed: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE photos SET home_album_id = $2 WHERE home_album_id = $1 RETURNING id",
    )
    .bind(id)
    .bind(parent)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM albums WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    place::relayout_photos(db, v.household_id, &homed).await?;
    Ok(())
}

/// Add photos the member can see to an album (already there is fine).
pub async fn add_to_album(db: &PgPool, v: &Viewer, id: Uuid, input: AlbumPhotos) -> Result<Album> {
    spaces::editable_space(db, v, "albums", id).await?;
    sqlx::query(&format!(
        "INSERT INTO album_photos (album_id, photo_id)
         SELECT $1, p.id FROM photos p
          WHERE p.id = ANY($2) AND p.household_id = $3 AND {}
         ON CONFLICT DO NOTHING",
        Viewer::sql("p.space_id", 4)
    ))
    .bind(id)
    .bind(&input.photo_ids)
    .bind(v.household_id)
    .bind(v.bind())
    .execute(db)
    .await?;
    album(db, v, id).await
}

/// Take a photo out of an album. If the album was its home, it goes back to the timeline's
/// folders on storages.
pub async fn remove_from_album(db: &PgPool, v: &Viewer, id: Uuid, photo_id: Uuid) -> Result<Album> {
    spaces::editable_space(db, v, "albums", id).await?;
    spaces::visible_space(db, v, "photos", photo_id).await?;
    sqlx::query("DELETE FROM album_photos WHERE album_id = $1 AND photo_id = $2")
        .bind(id)
        .bind(photo_id)
        .execute(db)
        .await?;
    let unhomed = sqlx::query(
        "UPDATE photos SET home_album_id = NULL, home_pattern = NULL
         WHERE id = $1 AND home_album_id = $2",
    )
    .bind(photo_id)
    .bind(id)
    .execute(db)
    .await?;
    if unhomed.rows_affected() > 0 {
        place::relayout_photos(db, v.household_id, &[photo_id]).await?;
    }
    album(db, v, id).await
}

// ---------------------------------------------------------------- filing

/// File photos the member can see in an album (or take them out of their album with no album).
/// A photo leaves the album it was filed in before; with a pattern, it goes into sub-albums by
/// its date, made as needed, once that date is known.
pub async fn file_photos(db: &PgPool, v: &Viewer, input: FilePhotos) -> Result<Filed> {
    let pattern = input
        .pattern
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string);
    if let Some(p) = &pattern {
        check_pattern(p)?;
        if input.album_id.is_none() {
            return Err(Error::validation("a pattern needs an album"));
        }
    }
    if let Some(album) = input.album_id {
        spaces::editable_space(db, v, "albums", album).await?;
        if pattern.is_some() && depth(db, album).await? + MAX_PATTERN_LEVELS >= MAX_DEPTH {
            return Err(too_deep());
        }
    }
    let photos: Vec<(Uuid, Option<Uuid>, String)> = sqlx::query_as(&format!(
        "SELECT p.id, p.home_album_id, p.status FROM photos p
         WHERE p.id = ANY($1) AND p.household_id = $2 AND {}",
        Viewer::sql("p.space_id", 3)
    ))
    .bind(&input.photo_ids)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let mut ready = Vec::new();
    for (id, home, status) in &photos {
        let mut tx = db.begin().await?;
        if let Some(old) = home.filter(|h| Some(*h) != input.album_id || pattern.is_some()) {
            sqlx::query("DELETE FROM album_photos WHERE album_id = $1 AND photo_id = $2")
                .bind(old)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("UPDATE photos SET home_album_id = $2, home_pattern = $3 WHERE id = $1")
            .bind(id)
            .bind(input.album_id)
            .bind(&pattern)
            .execute(&mut *tx)
            .await?;
        if let (Some(album), None) = (input.album_id, &pattern) {
            sqlx::query(
                "INSERT INTO album_photos (album_id, photo_id) VALUES ($1, $2)
                 ON CONFLICT DO NOTHING",
            )
            .bind(album)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        if pattern.is_some() && status != "pending" {
            apply_pattern(db, *id).await?;
        } else {
            ready.push(*id);
        }
    }
    place::relayout_photos(db, v.household_id, &ready).await?;
    Ok(Filed {
        filed: photos.len() as i64,
    })
}

/// Household, home album, pattern, date and uploader of a photo to file.
type PatternRow = (
    Uuid,
    Option<Uuid>,
    Option<String>,
    DateTime<Utc>,
    Option<Uuid>,
);

/// File a photo with a pattern still to apply into its sub-album, now that its date is known.
pub(crate) async fn apply_pattern(db: &PgPool, photo: Uuid) -> Result<()> {
    let row: Option<PatternRow> = sqlx::query_as(
        "SELECT household_id, home_album_id, home_pattern, coalesce(taken_at, created_at),
                    created_by
             FROM photos WHERE id = $1",
    )
    .bind(photo)
    .fetch_optional(db)
    .await?;
    let Some((household, Some(home), Some(pattern), at, by)) = row else {
        return Ok(());
    };
    let prefs = match by {
        Some(u) => Some(crate::members::preferences(db, u).await?),
        None => None,
    };
    let tz: chrono_tz::Tz = prefs
        .as_ref()
        .and_then(|p| p.time_zone.as_deref())
        .and_then(|t| t.parse().ok())
        .unwrap_or(chrono_tz::UTC);
    let lang = prefs
        .as_ref()
        .and_then(|p| p.language.clone())
        .unwrap_or_default();
    // Patterns are checked when filing; one that no longer reads leaves it in the album.
    let names =
        expand_pattern(&pattern, at.with_timezone(&tz).date_naive(), &lang).unwrap_or_default();
    let owner: Uuid = sqlx::query_scalar("SELECT space_id FROM albums WHERE id = $1")
        .bind(home)
        .fetch_one(db)
        .await?;
    let mut tx = db.begin().await?;
    let mut leaf = home;
    for name in names {
        leaf = child_album(&mut tx, household, leaf, &name, owner, by).await?;
    }
    sqlx::query(
        "INSERT INTO album_photos (album_id, photo_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(leaf)
    .bind(photo)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE photos SET home_album_id = $2, home_pattern = NULL WHERE id = $1")
        .bind(photo)
        .bind(leaf)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    place::relayout_photos(db, household, &[photo]).await
}

/// The sub-album with this name (ignoring case) in `parent`'s space, made if missing.
async fn child_album(
    tx: &mut PgConnection,
    household: Uuid,
    parent: Uuid,
    name: &str,
    owner: Uuid,
    by: Option<Uuid>,
) -> Result<Uuid> {
    // Two photos filed at once must not make the same sub-album twice.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("album:{parent}:{}", name.to_lowercase()))
        .execute(&mut *tx)
        .await?;
    let found: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM albums
         WHERE household_id = $1 AND parent_id = $2 AND lower(name) = lower($3)
           AND space_id = $4
         ORDER BY created_at LIMIT 1",
    )
    .bind(household)
    .bind(parent)
    .bind(name)
    .bind(owner)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(id) = found {
        return Ok(id);
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO albums (id, household_id, parent_id, space_id, name, created_by)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(household)
    .bind(parent)
    .bind(owner)
    .bind(name)
    .bind(by)
    .execute(&mut *tx)
    .await?;
    Ok(id)
}

// ---------------------------------------------------------------- patterns

const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const MONTHS_FR: [&str; 12] = [
    "Janvier",
    "Février",
    "Mars",
    "Avril",
    "Mai",
    "Juin",
    "Juillet",
    "Août",
    "Septembre",
    "Octobre",
    "Novembre",
    "Décembre",
];

/// The sub-album names a pattern gives for a date: `%year/%month` → `["2026", "12"]`.
pub fn expand_pattern(pattern: &str, date: NaiveDate, lang: &str) -> Result<Vec<String>> {
    let months = if lang == "fr" { MONTHS_FR } else { MONTHS_EN };
    let mut out = Vec::new();
    for level in pattern.split('/') {
        let mut name = String::new();
        let mut rest = level;
        while let Some(i) = rest.find('%') {
            name.push_str(&rest[..i]);
            rest = &rest[i + 1..];
            let (len, value) = if rest.starts_with("month_name") {
                (10, months[date.month0() as usize].to_string())
            } else if rest.starts_with("month") {
                (5, format!("{:02}", date.month()))
            } else if rest.starts_with("year") {
                (4, date.year().to_string())
            } else if rest.starts_with("day") {
                (3, format!("{:02}", date.day()))
            } else {
                return Err(Error::validation(
                    "a pattern takes %year, %month, %month_name and %day",
                ));
            };
            name.push_str(&value);
            rest = &rest[len..];
        }
        name.push_str(rest);
        if name.trim().is_empty() {
            continue;
        }
        out.push(album_name(&name)?);
    }
    if out.is_empty() || out.len() > MAX_PATTERN_LEVELS {
        return Err(Error::validation(format!(
            "a pattern makes 1 to {MAX_PATTERN_LEVELS} levels of sub-albums"
        )));
    }
    Ok(out)
}

pub fn check_pattern(pattern: &str) -> Result<()> {
    expand_pattern(
        pattern,
        NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
        "en",
    )
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn patterns() {
        let d = day(2026, 3, 7);
        assert_eq!(
            expand_pattern("%year/%month", d, "en").unwrap(),
            ["2026", "03"]
        );
        assert_eq!(expand_pattern("%year", d, "en").unwrap(), ["2026"]);
        assert_eq!(
            expand_pattern("%year/%month %month_name/%day", d, "fr").unwrap(),
            ["2026", "03 Mars", "07"]
        );
        assert_eq!(
            expand_pattern(" Trip %year / ", d, "en").unwrap(),
            ["Trip 2026"]
        );
        assert!(expand_pattern("%week", d, "en").is_err());
        assert!(expand_pattern("/", d, "en").is_err());
        assert!(expand_pattern("%year/%year/%year/%year/%year", d, "en").is_err());
        assert!(check_pattern("%year/%month_name").is_ok());
    }
}
