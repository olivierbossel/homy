//! What a link to an album shows a visitor, and what visitors send to it.
//!
//! An album is seen through the eyes of the member who made the link: its photos and its
//! sub-albums, as they see them now. Every photo and album a visitor asks for is looked up in
//! there. What visitors send waits in `share_uploads` until someone who can edit the album accepts
//! it: only then is it a photo.

use super::{Rendition, albums, playable_file, process_image, video_ext};
use crate::apps::AppId;
use crate::auth::AuthContext;
use crate::error::{Error, Result};
use crate::files::{self, FileContent, FileRange};
use crate::spaces::{self, Viewer};
use crate::storage::{Stores, layout::clean_name};
use crate::{location, new_id};
use bytes::Bytes;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use utoipa::ToSchema;
use uuid::Uuid;

/// What may wait for an answer on one link, and be sent at once.
pub const MAX_WAITING: i64 = 500;
pub const MAX_WAITING_BYTES: i64 = 5 * 1024 * 1024 * 1024;
const MAX_AT_ONCE: usize = 3;
/// How long a video without its location is kept to be played.
const KEEP_CLEANED: Duration = Duration::from_secs(24 * 3600);

/// An album opened through a link.
#[derive(Debug, Clone)]
pub struct AlbumLink {
    pub share_id: Uuid,
    pub household_id: Uuid,
    /// The member who made the link, and what they see.
    pub viewer: Viewer,
    pub album_id: Uuid,
    pub strip_location: bool,
}

/// A photo as visitors see it: never who is in it, where it was taken or whose it is.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct SharedPhoto {
    pub id: Uuid,
    /// `photo`, `video` or `live`.
    pub kind: String,
    pub duration_ms: Option<i32>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub taken_at: DateTime<Utc>,
    /// Its blur, to show until it is loaded.
    pub thumbhash: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SharedSubAlbum {
    pub id: Uuid,
    pub name: String,
    pub photo_count: i64,
    pub album_count: i64,
    pub cover_id: Option<Uuid>,
    pub cover_thumbhash: Option<String>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct SharedStep {
    pub id: Uuid,
    pub name: String,
}

/// An album of a link.
#[derive(Debug, Serialize, ToSchema)]
pub struct SharedAlbum {
    pub id: Uuid,
    pub name: String,
    /// From the shared album down to this one.
    pub trail: Vec<SharedStep>,
    pub albums: Vec<SharedSubAlbum>,
    /// All its photos, newest first.
    pub photos: Vec<SharedPhoto>,
}

/// How much a link to an album shows.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct AlbumReach {
    pub photos: i64,
    pub albums: i64,
    /// Photos that only the member sees, in their own space.
    pub private: i64,
}

/// The albums under album `$1` of household `$2` that the viewer (`$3`) sees, down through albums
/// they see: `tree(id, parent_id, name, depth)`.
fn tree() -> String {
    let visible = Viewer::sql("a.space_id", 3);
    format!(
        "WITH RECURSIVE tree AS (
             SELECT a.id, a.parent_id, a.name, 0 AS depth FROM albums a
              WHERE a.id = $1 AND a.household_id = $2 AND {visible}
             UNION ALL
             SELECT a.id, a.parent_id, a.name, tree.depth + 1
              FROM albums a JOIN tree ON a.parent_id = tree.id
              WHERE tree.depth < {} AND {visible}
         ) ",
        albums::MAX_DEPTH
    )
}

/// How much a link this member makes to the album would show.
pub async fn reach(db: &PgPool, v: &Viewer, album_id: Uuid) -> Result<AlbumReach> {
    albums::album(db, v, album_id).await?;
    let personal = v.personal();
    Ok(sqlx::query_as(&format!(
        "{} SELECT count(DISTINCT p.id) AS photos, (SELECT count(*) - 1 FROM tree) AS albums,
                count(DISTINCT p.id) FILTER (WHERE p.space_id = $4) AS private
         FROM tree JOIN album_photos ap ON ap.album_id = tree.id
         JOIN photos p ON p.id = ap.photo_id AND {}",
        tree(),
        Viewer::sql("p.space_id", 3)
    ))
    .bind(album_id)
    .bind(v.household_id)
    .bind(v.bind())
    .bind(personal)
    .fetch_one(db)
    .await?)
}

/// The shared album, or one below it.
pub async fn album(db: &PgPool, l: &AlbumLink, id: Option<Uuid>) -> Result<SharedAlbum> {
    let id = id.unwrap_or(l.album_id);
    let all: Vec<(Uuid, Option<Uuid>, String)> =
        sqlx::query_as(&format!("{} SELECT id, parent_id, name FROM tree", tree()))
            .bind(l.album_id)
            .bind(l.household_id)
            .bind(l.viewer.bind())
            .fetch_all(db)
            .await?;
    let find = |id: Uuid| all.iter().find(|a| a.0 == id);
    let mut trail = Vec::new();
    let mut at = find(id);
    while let Some((step, parent, name)) = at {
        trail.push(SharedStep {
            id: *step,
            name: name.clone(),
        });
        // What is above the shared album isn't shared.
        at = match parent {
            Some(p) if *step != l.album_id => find(*p),
            _ => None,
        };
    }
    trail.reverse();
    let name = trail
        .last()
        .ok_or_else(|| Error::not_found("album"))?
        .name
        .clone();
    let mut inside = Vec::new();
    for (child, ..) in all.iter().filter(|a| a.1 == Some(id) && a.0 != l.album_id) {
        let a = albums::album(db, &l.viewer, *child).await?;
        inside.push(SharedSubAlbum {
            id: a.id,
            name: a.name,
            photo_count: a.photo_count,
            album_count: a.album_count,
            cover_id: a.cover_id,
            cover_thumbhash: a.cover_thumbhash,
        });
    }
    inside.sort_by_key(|a| a.name.to_lowercase());
    let photos = sqlx::query_as(&format!(
        "SELECT p.id, p.kind, p.duration_ms, p.width, p.height,
                coalesce(p.taken_at, p.created_at) AS taken_at, p.thumbhash
         FROM album_photos ap JOIN photos p ON p.id = ap.photo_id
         WHERE ap.album_id = $1 AND {}
         ORDER BY coalesce(p.taken_at, p.created_at) DESC, p.id DESC",
        Viewer::sql("p.space_id", 2)
    ))
    .bind(id)
    .bind(l.viewer.bind())
    .fetch_all(db)
    .await?;
    Ok(SharedAlbum {
        id,
        name,
        trail,
        albums: inside,
        photos,
    })
}

/// Refuse a photo that isn't in the shared album.
async fn require(db: &PgPool, l: &AlbumLink, photo: Uuid) -> Result<()> {
    let there: bool = sqlx::query_scalar(&format!(
        "{} SELECT EXISTS (SELECT 1 FROM tree JOIN album_photos ap ON ap.album_id = tree.id
              JOIN photos p ON p.id = ap.photo_id
              WHERE p.id = $4 AND {})",
        tree(),
        Viewer::sql("p.space_id", 3)
    ))
    .bind(l.album_id)
    .bind(l.household_id)
    .bind(l.viewer.bind())
    .bind(photo)
    .fetch_one(db)
    .await?;
    there.then_some(()).ok_or_else(|| Error::not_found("photo"))
}

/// A picture of the album, and whether it is final (see [`super::content`]). Nothing leaves with
/// its location when the link says so.
pub async fn picture(
    db: &PgPool,
    storage: &Stores,
    l: &AlbumLink,
    photo: Uuid,
    rendition: Rendition,
) -> Result<(FileContent, bool)> {
    require(db, l, photo).await?;
    let (f, fixed) = super::content(db, storage, &l.viewer, photo, rendition).await?;
    if !l.strip_location {
        return Ok((f, fixed));
    }
    if crate::heif::is_heif(&f.mime) && rendition == Rendition::Original {
        // Its JPEG says nothing of where it was taken.
        let (mut jpeg, fixed) =
            super::content(db, storage, &l.viewer, photo, Rendition::View).await?;
        jpeg.filename = with_ext(&f.filename, "jpg");
        return Ok((without_location(jpeg).await?, fixed));
    }
    Ok((without_location(f).await?, fixed))
}

fn with_ext(name: &str, ext: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    format!("{stem}.{ext}")
}

fn cant_clean(e: String) -> Error {
    tracing::warn!("a shared file is kept back: {e}");
    Error::Unavailable("This file can't be sent without its location right now.".into())
}

/// A photo or a video without where it was taken; an error, never the file as it is, when that
/// can't be done.
pub async fn without_location(f: FileContent) -> Result<FileContent> {
    let FileContent {
        bytes,
        mime,
        filename,
    } = f;
    let video = crate::video::is_video(&mime);
    let ext = video_ext(&filename);
    let clean = homy_jobs::blocking(move || {
        if !video {
            return location::image(&bytes);
        }
        let out = crate::video::Temp::new(&ext);
        location::video(&bytes, &ext, &out.0)?;
        std::fs::read(&out.0).map_err(|e| e.to_string())
    })
    .await
    .map_err(Error::internal)?
    .map_err(cant_clean)?;
    Ok(FileContent {
        bytes: Bytes::from(clean),
        mime,
        filename,
    })
}

fn cleaned_dir(storage: &Stores) -> PathBuf {
    // Backups leave out what starts with `.homy-`.
    storage.data_dir().join(".homy-shared-videos")
}

/// Part of a video of the album, or of a Live Photo's motion.
pub async fn video(
    db: &PgPool,
    storage: &Stores,
    l: &AlbumLink,
    photo: Uuid,
    start: u64,
    end: Option<u64>,
    max: u64,
) -> Result<FileRange> {
    require(db, l, photo).await?;
    let file = playable_file(db, l.household_id, photo).await?;
    if !l.strip_location {
        return files::content_range(db, storage, l.household_id, file, start, end, max).await;
    }
    // A player asks for a video in many parts: kept without its location for a while, unless the
    // household encrypts it.
    let (mime, encrypted): (String, bool) =
        sqlx::query_as("SELECT mime, identity_id IS NOT NULL FROM files WHERE id = $1")
            .bind(file)
            .fetch_one(db)
            .await?;
    let path = cleaned_dir(storage).join(file.to_string());
    let kept = match encrypted {
        true => None,
        false => tokio::fs::read(&path).await.ok(),
    };
    let bytes = match kept {
        Some(b) => Bytes::from(b),
        None => {
            let f = files::content(db, storage, l.household_id, file).await?;
            let clean = without_location(f).await?.bytes;
            if !encrypted {
                let part = path.with_extension(new_id().to_string());
                tokio::fs::create_dir_all(cleaned_dir(storage))
                    .await
                    .map_err(Error::internal)?;
                tokio::fs::write(&part, &clean)
                    .await
                    .map_err(Error::internal)?;
                tokio::fs::rename(&part, &path)
                    .await
                    .map_err(Error::internal)?;
            }
            clean
        }
    };
    let total = bytes.len() as u64;
    let last = end
        .unwrap_or(u64::MAX)
        .min(total.saturating_sub(1))
        .min(start.saturating_add(max - 1));
    if start >= total || last < start {
        return Err(Error::RangeNotSatisfiable(total));
    }
    Ok(FileRange {
        bytes: bytes.slice(start as usize..last as usize + 1),
        start,
        total,
        mime,
    })
}

/// The files of the shared album (or one below it) for a ZIP, under its sub-albums' names. A photo
/// in two of them is in both.
pub async fn zip_entries(
    db: &PgPool,
    l: &AlbumLink,
    id: Option<Uuid>,
) -> Result<(String, Vec<(Uuid, String)>)> {
    let top = album(db, l, id).await?;
    #[derive(FromRow)]
    struct Row {
        album_id: Uuid,
        file_id: Uuid,
        filename: String,
        mime: String,
        preview_file_id: Option<Uuid>,
        kind: String,
        motion: Option<Uuid>,
        motion_name: Option<String>,
    }
    let visible: Vec<(Uuid, Option<Uuid>, String)> = sqlx::query_as(&format!(
        "{} SELECT id, parent_id, name FROM tree ORDER BY depth, lower(name), id",
        tree()
    ))
    .bind(top.id)
    .bind(l.household_id)
    .bind(l.viewer.bind())
    .fetch_all(db)
    .await?;
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "{} SELECT tree.id AS album_id, p.file_id, f.filename, f.mime, p.preview_file_id, p.kind,
                m.id AS motion, m.filename AS motion_name
         FROM tree JOIN album_photos ap ON ap.album_id = tree.id
         JOIN photos p ON p.id = ap.photo_id AND {}
         JOIN files f ON f.id = p.file_id
         LEFT JOIN files m ON m.id = p.motion_file_id
         ORDER BY tree.depth, coalesce(p.taken_at, p.created_at), p.id",
        tree(),
        Viewer::sql("p.space_id", 3)
    ))
    .bind(top.id)
    .bind(l.household_id)
    .bind(l.viewer.bind())
    .fetch_all(db)
    .await?;
    let mut taken = HashSet::new();
    let mut free = |dir: &str, name: &str| {
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) => (s.to_string(), format!(".{e}")),
            None => (name.to_string(), String::new()),
        };
        (1..)
            .map(|n| match n {
                1 => format!("{dir}/{stem}{ext}"),
                n => format!("{dir}/{stem} ({n}){ext}"),
            })
            .find(|p| taken.insert(p.to_lowercase()))
            .unwrap_or_default()
    };
    let mut dirs: HashMap<Uuid, String> = HashMap::new();
    for (id, parent, name) in &visible {
        let name = clean_name(name);
        let dir = match parent.and_then(|p| dirs.get(&p)) {
            Some(above) => free(above, &name),
            None => name,
        };
        dirs.insert(*id, dir);
    }
    let mut out = Vec::new();
    for r in rows {
        let Some(dir) = dirs.get(&r.album_id) else {
            continue;
        };
        let name = clean_name(&r.filename);
        match r.preview_file_id {
            // A HEIC photo leaves its location behind as a JPEG.
            Some(jpeg)
                if l.strip_location && crate::heif::is_heif(&r.mime) && r.kind != "video" =>
            {
                out.push((jpeg, free(dir, &with_ext(&name, "jpg"))));
            }
            _ => out.push((r.file_id, free(dir, &name))),
        }
        if let (Some(m), Some(n)) = (r.motion, r.motion_name) {
            out.push((m, free(dir, &clean_name(&n))));
        }
    }
    Ok((top.name, out))
}

// ---------------------------------------------------------------- what visitors send

/// A visitor's upload under way; the place is given back when it ends.
#[derive(Debug)]
pub struct Sending(Uuid);

static SENDING: LazyLock<Mutex<HashMap<Uuid, usize>>> = LazyLock::new(Default::default);

impl Drop for Sending {
    fn drop(&mut self) {
        let mut all = SENDING.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = all.get_mut(&self.0) {
            *n -= 1;
            if *n == 0 {
                all.remove(&self.0);
            }
        }
    }
}

/// Take a place to send a file to a link, before its bytes are read.
pub fn sending(share_id: Uuid) -> Result<Sending> {
    let mut all = SENDING.lock().unwrap_or_else(|e| e.into_inner());
    let n = all.entry(share_id).or_insert(0);
    if *n >= MAX_AT_ONCE {
        return Err(Error::TooMany(
            "Others are sending photos right now. Try again in a moment.".into(),
        ));
    }
    *n += 1;
    Ok(Sending(share_id))
}

/// Refuse more than a link may have waiting.
pub async fn room(db: &PgPool, share_id: Uuid, size: i64) -> Result<()> {
    let (count, bytes): (i64, i64) = sqlx::query_as(
        "SELECT count(*), coalesce(sum(f.size_bytes), 0)::bigint
         FROM share_uploads u JOIN files f ON f.id = u.file_id WHERE u.share_id = $1",
    )
    .bind(share_id)
    .fetch_one(db)
    .await?;
    if count >= MAX_WAITING || bytes + size > MAX_WAITING_BYTES {
        return Err(Error::Conflict(
            "This album has many photos waiting to be accepted. Try again later.".into(),
        ));
    }
    Ok(())
}

pub struct VisitorFile {
    pub visitor_name: Option<String>,
    pub filename: String,
    pub mime: Option<String>,
    pub bytes: Bytes,
}

/// Keep what a visitor sent, once it is known to be a picture or a video.
pub async fn receive(
    db: &PgPool,
    storage: &Stores,
    l: &AlbumLink,
    _place: &Sending,
    input: VisitorFile,
) -> Result<()> {
    let filename = files::clean_filename(&input.filename);
    let mime = files::guess_mime(&filename, input.mime.as_deref());
    if !super::accepts(&mime) {
        return Err(Error::validation(
            "Only photos (JPEG, PNG, WebP, HEIC) and videos (MP4, MOV, WebM) can be added.",
        ));
    }
    room(db, l.share_id, input.bytes.len() as i64).await?;
    let video = crate::video::is_video(&mime);
    let (bytes, kind, ext) = (input.bytes.clone(), mime.clone(), video_ext(&filename));
    let thumb = homy_jobs::blocking(move || {
        if !video {
            return process_image(&bytes, &kind, chrono_tz::UTC).map(|p| Some(p.thumb));
        }
        if !crate::video::available() {
            // MP4 and QuickTime name their type after the first length; WebM starts as Matroska.
            let known = bytes.get(4..8) == Some(b"ftyp".as_slice())
                || bytes.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]);
            return known.then_some(None).ok_or("not a video".to_string());
        }
        let v = crate::video::process(&bytes, &ext, false)?;
        process_image(&v.poster, "image/jpeg", chrono_tz::UTC).map(|p| Some(p.thumb))
    })
    .await
    .map_err(Error::internal)?
    .map_err(|_| Error::validation("This file isn't a photo or a video that can be read."))?;

    let space: Uuid = sqlx::query_scalar("SELECT space_id FROM albums WHERE id = $1")
        .bind(l.album_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("album"))?;
    let file = files::store(
        db,
        storage,
        l.household_id,
        l.viewer.user_id,
        space,
        &filename,
        Some(&mime),
        input.bytes,
    )
    .await
    .map_err(|e| match e {
        // How full the household's storage is isn't the visitor's business.
        Error::Conflict(_) => Error::Conflict("There is no room left for more photos.".into()),
        e => e,
    })?;
    let thumb = match thumb {
        Some(t) => Some(
            files::store_derived(
                db,
                storage,
                l.household_id,
                space,
                &format!("visitor-{file}.jpg"),
                "image/jpeg",
                Bytes::from(t),
            )
            .await?,
        ),
        None => None,
    };
    let name: Option<String> = input
        .visitor_name
        .map(|n| n.trim().chars().take(80).collect::<String>())
        .filter(|n| !n.is_empty());
    sqlx::query(
        "INSERT INTO share_uploads (id, household_id, share_id, album_id, file_id, thumb_file_id,
                                    kind, visitor_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(new_id())
    .bind(l.household_id)
    .bind(l.share_id)
    .bind(l.album_id)
    .bind(file)
    .bind(thumb)
    .bind(if video { "video" } else { "photo" })
    .bind(name)
    .execute(db)
    .await?;
    Ok(())
}

/// A visitor's photo waiting for an answer.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct VisitorPhoto {
    pub id: Uuid,
    pub album_id: Uuid,
    pub album_name: String,
    /// What the visitor calls themselves, if they said.
    pub visitor_name: Option<String>,
    pub filename: String,
    /// `photo` or `video`.
    pub kind: String,
    pub size_bytes: i64,
    pub has_thumb: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VisitorDecision {
    pub ids: Vec<Uuid>,
    /// `true` adds them to the album; `false` deletes them.
    pub accept: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VisitorDecided {
    pub count: i64,
}

/// The spaces whose albums this member answers for: those they edit. A child whose uploads need
/// approval only answers for their own.
async fn answers_for(db: &PgPool, ctx: &AuthContext) -> Result<Vec<Uuid>> {
    ctx.apps.require(AppId::Photos)?;
    let v = Viewer::of(ctx);
    let supervised = spaces::needs_approval(db, ctx.household_id, ctx.user_id).await?;
    let all: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM spaces WHERE household_id = $1")
        .bind(ctx.household_id)
        .fetch_all(db)
        .await?;
    Ok(all
        .into_iter()
        .filter(|s| v.can_see(*s) && v.can_edit(*s))
        .filter(|s| !supervised || v.personal() == Some(*s))
        .collect())
}

/// What waits for this member's answer, oldest first; in one album when given.
pub async fn waiting(
    db: &PgPool,
    ctx: &AuthContext,
    album: Option<Uuid>,
) -> Result<Vec<VisitorPhoto>> {
    let spaces = answers_for(db, ctx).await?;
    Ok(sqlx::query_as(
        "SELECT u.id, a.id AS album_id, a.name AS album_name, u.visitor_name, f.filename, u.kind,
                f.size_bytes, u.thumb_file_id IS NOT NULL AS has_thumb, u.created_at
         FROM share_uploads u JOIN albums a ON a.id = u.album_id JOIN files f ON f.id = u.file_id
         WHERE u.household_id = $1 AND a.space_id = ANY($2) AND ($3::uuid IS NULL OR a.id = $3)
         ORDER BY u.created_at, u.id",
    )
    .bind(ctx.household_id)
    .bind(&spaces)
    .bind(album)
    .fetch_all(db)
    .await?)
}

pub async fn waiting_thumbnail(
    db: &PgPool,
    storage: &Stores,
    ctx: &AuthContext,
    id: Uuid,
) -> Result<FileContent> {
    let spaces = answers_for(db, ctx).await?;
    let file: Option<Uuid> = sqlx::query_scalar(
        "SELECT u.thumb_file_id FROM share_uploads u JOIN albums a ON a.id = u.album_id
         WHERE u.id = $1 AND u.household_id = $2 AND a.space_id = ANY($3)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(&spaces)
    .fetch_optional(db)
    .await?
    .flatten();
    let file = file.ok_or_else(|| Error::not_found("photo"))?;
    files::content(db, storage, ctx.household_id, file).await
}

/// Add visitors' photos to their album, or delete them. What someone else answered meanwhile is
/// skipped.
pub async fn decide(
    db: &PgPool,
    storage: &Stores,
    ctx: &AuthContext,
    input: VisitorDecision,
) -> Result<VisitorDecided> {
    let spaces = answers_for(db, ctx).await?;
    let mut count = 0;
    for id in input.ids {
        let mut tx = db.begin().await?;
        let row: Option<(Uuid, Option<Uuid>, Uuid, Uuid)> = sqlx::query_as(
            "DELETE FROM share_uploads u USING albums a
             WHERE u.id = $1 AND u.household_id = $2 AND a.id = u.album_id AND a.space_id = ANY($3)
             RETURNING u.file_id, u.thumb_file_id, a.id, a.space_id",
        )
        .bind(id)
        .bind(ctx.household_id)
        .bind(&spaces)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((file, thumb, album, space)) = row else {
            continue;
        };
        let photo = match input.accept {
            true => {
                let photo =
                    super::insert(&mut tx, ctx.household_id, file, space, Some(ctx.user_id))
                        .await?;
                sqlx::query("INSERT INTO album_photos (album_id, photo_id) VALUES ($1, $2)")
                    .bind(album)
                    .bind(photo)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("UPDATE photos SET home_album_id = $2 WHERE id = $1")
                    .bind(photo)
                    .bind(album)
                    .execute(&mut *tx)
                    .await?;
                Some(photo)
            }
            false => None,
        };
        tx.commit().await?;
        match photo {
            // Its file too, when the album changed space since it was sent.
            Some(p) => spaces::set_space(db, ctx.household_id, "photos", p, space).await?,
            None => files::release(db, storage, file).await?,
        }
        if let Some(t) = thumb {
            files::release(db, storage, t).await?;
        }
        count += 1;
    }
    Ok(VisitorDecided { count })
}

/// Delete what was sent to albums that are gone, and videos kept without their location for a day.
pub async fn sweep(db: &PgPool, storage: &Stores) -> Result<()> {
    let gone: Vec<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "DELETE FROM share_uploads WHERE album_id IS NULL RETURNING file_id, thumb_file_id",
    )
    .fetch_all(db)
    .await?;
    for (file, thumb) in gone {
        files::release(db, storage, file).await?;
        if let Some(t) = thumb {
            files::release(db, storage, t).await?;
        }
    }
    let Ok(mut dir) = tokio::fs::read_dir(cleaned_dir(storage)).await else {
        return Ok(());
    };
    while let Ok(Some(e)) = dir.next_entry().await {
        let old = match e.metadata().await.and_then(|m| m.modified()) {
            Ok(at) => at.elapsed().is_ok_and(|age| age > KEEP_CLEANED),
            Err(_) => false,
        };
        if old && let Err(err) = tokio::fs::remove_file(e.path()).await {
            tracing::warn!("could not delete a shared video's copy: {err}");
        }
    }
    Ok(())
}
