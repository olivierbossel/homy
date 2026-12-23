//! Scan sessions. A member photographs one page after another; each photo is stored upright in
//! `HOMY_DATA_DIR/scans/<scan>/<page>.jpg` with the page outline the server found in it. The
//! member can move the corners, turn the page, change its colour mode, reorder or drop pages,
//! then save: the pages become one PDF document, which is read and indexed like any upload. A
//! session is only its member's, and it is thrown away a day after its last change.

use super::{Document, NewDocument};
use crate::error::{Error, Result};
use crate::new_id;
use crate::scan::{self, Corners, Mode, Point};
use crate::spaces::{Space, Viewer};
use crate::storage::Stores;
use bytes::Bytes;
use chrono::{DateTime, Duration, Utc};
use image::DynamicImage;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::{FromRow, PgPool};
use std::path::PathBuf;
use utoipa::ToSchema;
use uuid::Uuid;

/// How long a session lasts after its last change.
pub const SCAN_HOURS: i64 = 24;
/// The most pages one scan may have.
pub const MAX_PAGES: i64 = 50;
/// JPEG quality of the stored photos and of the finished pages.
const PHOTO_QUALITY: u8 = 90;
const PAGE_QUALITY: u8 = 80;

#[derive(Debug, Serialize, ToSchema)]
pub struct Scan {
    pub id: Uuid,
    pub pages: Vec<ScanPage>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct ScanPage {
    pub id: Uuid,
    /// Position in the document, from 0.
    pub ord: i32,
    /// Size of the stored photo.
    pub width: i32,
    pub height: i32,
    /// The page's corners as fractions of the photo, clockwise from the top left.
    #[schema(value_type = Vec<Point>)]
    pub corners: Json<Vec<Point>>,
    /// Whether the page outline was found (otherwise the corners are the whole photo).
    pub detected: bool,
    /// Clockwise quarter turns applied after straightening: 0, 90, 180 or 270.
    pub rotation: i32,
    #[sqlx(try_from = "String")]
    #[schema(value_type = Mode)]
    pub mode: ModeColumn,
    /// Changes with every edit; previews are cached by it.
    pub version: i32,
}

/// `Mode` as stored in a TEXT column.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(transparent)]
pub struct ModeColumn(pub Mode);

impl TryFrom<String> for ModeColumn {
    type Error = String;
    fn try_from(s: String) -> std::result::Result<Self, String> {
        Mode::parse(&s).map(ModeColumn).ok_or(s)
    }
}

/// A change to a page; absent fields stay as they are.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateScanPage {
    pub corners: Option<Vec<Point>>,
    pub rotation: Option<i32>,
    pub mode: Option<Mode>,
    /// Move the page to this position (from 0).
    pub ord: Option<i32>,
}

/// Where the finished document goes.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct FinishScan {
    pub title: Option<String>,
    pub folder_id: Option<Uuid>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// `mine` or `family` (default: the member's preference).
    pub space: Option<Space>,
}

/// Which picture of a page.
#[derive(Debug, Clone, Copy, Default, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PageImage {
    /// The stored photo, upright, for moving the corners.
    Photo,
    /// The finished page, small.
    #[default]
    Preview,
}

const PAGE_COLUMNS: &str = "id, ord, width, height, corners, detected, rotation, mode, version";

fn dir(storage: &Stores, scan_id: Uuid) -> PathBuf {
    storage.data_dir().join("scans").join(scan_id.to_string())
}

fn photo_path(storage: &Stores, scan_id: Uuid, page_id: Uuid) -> PathBuf {
    dir(storage, scan_id).join(format!("{page_id}.jpg"))
}

fn member(v: &Viewer) -> Result<Uuid> {
    v.user_id.ok_or_else(|| Error::not_found("scan"))
}

/// Start a scan.
pub async fn create(db: &PgPool, storage: &Stores, v: &Viewer) -> Result<Scan> {
    let user_id = member(v)?;
    let id = new_id();
    tokio::fs::create_dir_all(dir(storage, id))
        .await
        .map_err(Error::internal)?;
    sqlx::query(
        "INSERT INTO scans (id, household_id, user_id, expires_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(user_id)
    .bind(Utc::now() + Duration::hours(SCAN_HOURS))
    .execute(db)
    .await?;
    get(db, v, id).await
}

/// Check the scan is the member's and still open; push its expiry back.
async fn touch(db: &PgPool, v: &Viewer, id: Uuid) -> Result<DateTime<Utc>> {
    let user_id = member(v)?;
    sqlx::query_scalar(
        "UPDATE scans SET expires_at = $4
         WHERE id = $1 AND household_id = $2 AND user_id = $3 AND expires_at > now()
         RETURNING expires_at",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(user_id)
    .bind(Utc::now() + Duration::hours(SCAN_HOURS))
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("scan"))
}

/// A scan of the member, with its pages in order.
pub async fn get(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Scan> {
    let user_id = member(v)?;
    let expires_at: DateTime<Utc> = sqlx::query_scalar(
        "SELECT expires_at FROM scans
         WHERE id = $1 AND household_id = $2 AND user_id = $3 AND expires_at > now()",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("scan"))?;
    let pages = sqlx::query_as::<_, ScanPage>(&format!(
        "SELECT {PAGE_COLUMNS} FROM scan_pages WHERE scan_id = $1 ORDER BY ord"
    ))
    .bind(id)
    .fetch_all(db)
    .await?;
    Ok(Scan {
        id,
        pages,
        expires_at,
    })
}

async fn page(db: &PgPool, scan_id: Uuid, page_id: Uuid) -> Result<ScanPage> {
    sqlx::query_as::<_, ScanPage>(&format!(
        "SELECT {PAGE_COLUMNS} FROM scan_pages WHERE id = $1 AND scan_id = $2"
    ))
    .bind(page_id)
    .bind(scan_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("page"))
}

/// Decode a photo upright and shrink it to what a page needs. Blocking.
pub fn load_photo(bytes: &[u8], mime: &str) -> std::result::Result<DynamicImage, String> {
    let exif = crate::photos::read_exif(bytes);
    let img = crate::photos::upright(bytes, mime, exif.as_ref())?;
    Ok(scan::fit(img, scan::MAX_ORIGINAL))
}

/// Add a photo as the last page; the page outline is looked for in it.
pub async fn add_page(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    scan_id: Uuid,
    bytes: Bytes,
    mime: Option<String>,
) -> Result<ScanPage> {
    touch(db, v, scan_id).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM scan_pages WHERE scan_id = $1")
        .bind(scan_id)
        .fetch_one(db)
        .await?;
    if count >= MAX_PAGES {
        return Err(Error::validation(format!(
            "a scan has at most {MAX_PAGES} pages"
        )));
    }
    let mime = mime.unwrap_or_default();
    let user_id = member(v)?;
    let prefs = super::settings::preferences(db, v.household_id, user_id).await?;
    let mode = match prefs.scan_mode {
        Some(m) => m,
        None => super::settings::get(db, v.household_id).await?.scan_mode,
    };
    let auto_crop = prefs.auto_crop;
    let (photo, corners, w, h) = tokio::task::spawn_blocking(move || {
        let img = load_photo(&bytes, &mime)?;
        let corners = if auto_crop { scan::detect(&img) } else { None };
        Ok::<_, String>((
            scan::jpeg(&img, PHOTO_QUALITY),
            corners,
            img.width(),
            img.height(),
        ))
    })
    .await
    .map_err(Error::internal)?
    .map_err(|_| Error::validation("the file isn't a photo the scanner can read"))?;
    let id = new_id();
    tokio::fs::create_dir_all(dir(storage, scan_id))
        .await
        .map_err(Error::internal)?;
    tokio::fs::write(photo_path(storage, scan_id, id), photo)
        .await
        .map_err(Error::internal)?;
    sqlx::query(
        "INSERT INTO scan_pages (id, scan_id, ord, width, height, corners, detected, mode)
         VALUES ($1, $2, (SELECT coalesce(max(ord) + 1, 0) FROM scan_pages WHERE scan_id = $2),
                 $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(scan_id)
    .bind(w as i32)
    .bind(h as i32)
    .bind(Json(corners.unwrap_or(scan::FULL).to_vec()))
    .bind(corners.is_some())
    .bind(mode.as_str())
    .execute(db)
    .await?;
    page(db, scan_id, id).await
}

/// Change a page's corners, turn, mode or position.
pub async fn update_page(
    db: &PgPool,
    v: &Viewer,
    scan_id: Uuid,
    page_id: Uuid,
    input: UpdateScanPage,
) -> Result<ScanPage> {
    touch(db, v, scan_id).await?;
    let current = page(db, scan_id, page_id).await?;
    let corners = match input.corners {
        Some(c) => scan::valid(&c).ok_or_else(|| {
            Error::validation("corners must be 4 points inside the photo, clockwise")
        })?,
        None => current
            .corners
            .0
            .as_slice()
            .try_into()
            .unwrap_or(scan::FULL),
    };
    let rotation = input.rotation.unwrap_or(current.rotation);
    if ![0, 90, 180, 270].contains(&rotation) {
        return Err(Error::validation("rotation must be 0, 90, 180 or 270"));
    }
    let mode = input.mode.unwrap_or(current.mode.0);
    let mut tx = db.begin().await?;
    sqlx::query(
        "UPDATE scan_pages SET corners = $2, rotation = $3, mode = $4, version = version + 1
         WHERE id = $1",
    )
    .bind(page_id)
    .bind(Json(corners.to_vec()))
    .bind(rotation)
    .bind(mode.as_str())
    .execute(&mut *tx)
    .await?;
    if let Some(to) = input.ord {
        let mut ids: Vec<Uuid> =
            sqlx::query_scalar("SELECT id FROM scan_pages WHERE scan_id = $1 ORDER BY ord")
                .bind(scan_id)
                .fetch_all(&mut *tx)
                .await?;
        ids.retain(|id| *id != page_id);
        ids.insert((to.max(0) as usize).min(ids.len()), page_id);
        sqlx::query(
            "UPDATE scan_pages p SET ord = o.ord - 1
             FROM unnest($1::uuid[]) WITH ORDINALITY AS o(id, ord) WHERE p.id = o.id",
        )
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    page(db, scan_id, page_id).await
}

/// Drop a page.
pub async fn delete_page(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    scan_id: Uuid,
    page_id: Uuid,
) -> Result<()> {
    touch(db, v, scan_id).await?;
    let gone = sqlx::query("DELETE FROM scan_pages WHERE id = $1 AND scan_id = $2")
        .bind(page_id)
        .bind(scan_id)
        .execute(db)
        .await?
        .rows_affected();
    if gone == 0 {
        return Err(Error::not_found("page"));
    }
    sqlx::query(
        "UPDATE scan_pages p SET ord = o.n - 1
         FROM (SELECT id, row_number() OVER (ORDER BY ord) AS n FROM scan_pages WHERE scan_id = $1) o
         WHERE p.id = o.id",
    )
    .bind(scan_id)
    .execute(db)
    .await?;
    remove_file(photo_path(storage, scan_id, page_id)).await
}

async fn remove_file(path: PathBuf) -> Result<()> {
    match tokio::fs::remove_file(path).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::internal(e)),
        _ => Ok(()),
    }
}

fn settings(p: &ScanPage) -> (Corners, i32, Mode) {
    (
        p.corners.0.as_slice().try_into().unwrap_or(scan::FULL),
        p.rotation,
        p.mode.0,
    )
}

/// A page's photo or its preview, as JPEG.
pub async fn image(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    scan_id: Uuid,
    page_id: Uuid,
    which: PageImage,
) -> Result<Vec<u8>> {
    get(db, v, scan_id).await?;
    let p = page(db, scan_id, page_id).await?;
    let photo = tokio::fs::read(photo_path(storage, scan_id, page_id))
        .await
        .map_err(Error::internal)?;
    match which {
        PageImage::Photo => Ok(photo),
        PageImage::Preview => {
            let (corners, rotation, mode) = settings(&p);
            tokio::task::spawn_blocking(move || {
                let img = image::load_from_memory(&photo).map_err(Error::internal)?;
                let page = scan::render(&img, &corners, rotation, mode, scan::MAX_PREVIEW);
                Ok(scan::jpeg(&page, PAGE_QUALITY))
            })
            .await
            .map_err(Error::internal)?
        }
    }
}

/// Render pages into a PDF. Blocking.
pub fn pdf(pages: Vec<(DynamicImage, Corners, i32, Mode)>) -> Vec<u8> {
    let pages: Vec<scan::pdf::Page> = pages
        .into_iter()
        .map(|(img, corners, rotation, mode)| {
            let page = scan::render(&img, &corners, rotation, mode, scan::MAX_PAGE);
            scan::pdf::Page {
                jpeg: scan::jpeg(&page, PAGE_QUALITY),
                width: page.width(),
                height: page.height(),
                gray: matches!(page, DynamicImage::ImageLuma8(_)),
                text: Vec::new(),
            }
        })
        .collect();
    scan::pdf::build(&pages)
}

/// Turn a photo of a page into a one-page scanned PDF, when a page outline is found in it.
/// `None` for anything else (a screenshot, a photo without a clear page). Blocking.
pub fn photo_to_pdf(bytes: &[u8], mime: &str, mode: Mode) -> Option<Vec<u8>> {
    photos_to_pdf(&[(bytes, mime)], mode)
}

/// Turn photos of pages into one scanned PDF, a page per photo, when a page outline is found in
/// every one of them. `None` otherwise: an album of holiday photos stays photos. Blocking.
pub fn photos_to_pdf(photos: &[(&[u8], &str)], mode: Mode) -> Option<Vec<u8>> {
    let pages = photos
        .iter()
        .map(|(bytes, mime)| {
            let img = load_photo(bytes, mime).ok()?;
            let corners = scan::detect(&img)?;
            Some((img, corners, 0, mode))
        })
        .collect::<Option<Vec<_>>>()?;
    (!pages.is_empty()).then(|| pdf(pages))
}

/// Save the pages as one PDF document and close the scan.
pub async fn finish(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    scan_id: Uuid,
    input: FinishScan,
) -> Result<Document> {
    let scan = get(db, v, scan_id).await?;
    if scan.pages.is_empty() {
        return Err(Error::validation("the scan has no pages"));
    }
    let mut pages = Vec::with_capacity(scan.pages.len());
    for p in &scan.pages {
        let photo = tokio::fs::read(photo_path(storage, scan_id, p.id))
            .await
            .map_err(Error::internal)?;
        let (corners, rotation, mode) = settings(p);
        pages.push((photo, corners, rotation, mode));
    }
    let bytes = tokio::task::spawn_blocking(move || {
        let pages = pages
            .into_iter()
            .map(|(photo, c, r, m)| {
                image::load_from_memory(&photo)
                    .map(|img| (img, c, r, m))
                    .map_err(Error::internal)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok::<_, Error>(pdf(pages))
    })
    .await
    .map_err(Error::internal)??;
    let filename = format!("Scan {}.pdf", Utc::now().format("%Y-%m-%d %H.%M"));
    let doc = super::upload(
        db,
        storage,
        v,
        NewDocument {
            filename,
            mime: Some("application/pdf".into()),
            bytes: Bytes::from(bytes),
            title: input.title,
            folder_id: input.folder_id,
            tags: input.tags,
            kind: None,
            space: input.space,
        },
    )
    .await?;
    remove(db, storage, scan_id).await?;
    Ok(doc)
}

/// Throw a scan away.
pub async fn delete(db: &PgPool, storage: &Stores, v: &Viewer, scan_id: Uuid) -> Result<()> {
    get(db, v, scan_id).await?;
    remove(db, storage, scan_id).await
}

async fn remove(db: &PgPool, storage: &Stores, scan_id: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM scans WHERE id = $1")
        .bind(scan_id)
        .execute(db)
        .await?;
    match tokio::fs::remove_dir_all(dir(storage, scan_id)).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::internal(e)),
        _ => Ok(()),
    }
}

/// Throw away expired scans; returns how many.
pub async fn purge_expired(db: &PgPool, storage: &Stores) -> Result<usize> {
    let ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM scans WHERE expires_at <= now()")
        .fetch_all(db)
        .await?;
    for id in &ids {
        remove(db, storage, *id).await?;
    }
    Ok(ids.len())
}
