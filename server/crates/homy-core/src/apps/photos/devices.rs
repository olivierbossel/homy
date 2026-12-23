//! Phone backup. A member's phone registers as a device, says where each of its folders goes (an
//! album or the timeline, a space, a pattern such as `%year/%month`), asks which of its photos
//! Homy already has, and sends the others through resumable uploads. Homy keeps which phone
//! assets it holds, so the phone can free up space only for photos that are safely stored.
//!
//! Devices are private to their member: nobody else sees them, not even the owner.

use super::{FilePhotos, NewPhoto, albums};
use crate::error::{Error, Result};
use crate::inbox::{self, Incoming};
use crate::spaces::{self, Space, Viewer};
use crate::storage::Stores;
use crate::{new_id, uploads};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::{FromRow, PgPool};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// The most assets one check can ask about.
pub const MAX_CHECK: usize = 1000;
/// The album screenshots go to when smart sorting is on.
const SCREENSHOTS: &str = "Screenshots";

/// Which version of an edited photo the phone sends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum EditedVersions {
    /// The photo as taken.
    Original,
    /// The photo as edited (the original when it wasn't edited).
    #[default]
    Edited,
    /// Both, when it was edited.
    Both,
}

/// How a device backs up. Unset fields take their default.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct DeviceSettings {
    /// Back up only on Wi-Fi (or another unmetered network).
    pub wifi_only: bool,
    /// Back up only while charging.
    pub charging_only: bool,
    pub edited: EditedVersions,
    /// Keep screenshots in a Screenshots album and send photos of documents and receipts to
    /// the Inbox.
    pub smart_sort: bool,
    /// Back up videos too.
    pub videos: bool,
}

impl Default for DeviceSettings {
    fn default() -> Self {
        Self {
            wifi_only: true,
            charging_only: false,
            edited: EditedVersions::Edited,
            smart_sort: true,
            videos: true,
        }
    }
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Device {
    pub id: Uuid,
    pub name: String,
    /// `ios`, `android` or `other`.
    pub platform: String,
    pub app_version: String,
    #[schema(value_type = DeviceSettings)]
    pub settings: Json<DeviceSettings>,
    /// Assets the phone last said were waiting to go.
    pub pending: i32,
    /// Assets the phone last said it couldn't send.
    pub failed: i32,
    /// Assets of this phone stored on Homy, and their size.
    pub backed_up: i64,
    pub backed_up_bytes: i64,
    pub last_seen: DateTime<Utc>,
    /// When a backup last finished.
    pub last_sync: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewDevice {
    pub name: String,
    pub platform: String,
    #[serde(default)]
    pub app_version: String,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateDevice {
    pub name: Option<String>,
    pub app_version: Option<String>,
    pub settings: Option<DeviceSettings>,
    pub pending: Option<i32>,
    pub failed: Option<i32>,
    /// A backup just finished.
    #[serde(default)]
    pub synced: bool,
}

/// A folder on the phone (an album on iOS, a bucket on Android) and where its photos go.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct DeviceFolder {
    /// The phone's stable id for the folder.
    pub folder_id: String,
    pub name: String,
    /// Back up this folder.
    pub enabled: bool,
    /// The album its photos go to; `None` for the timeline only.
    pub album_id: Option<Uuid>,
    /// The space its photos go to.
    #[schema(value_type = Space)]
    #[sqlx(try_from = "String")]
    pub space: SpaceName,
    /// With an album: sub-albums by date, such as `%year/%month`.
    pub pattern: Option<String>,
    /// How many photos the folder holds on the phone.
    pub item_count: Option<i32>,
}

/// A [`Space`] read from its text column.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct SpaceName(pub Space);

impl TryFrom<String> for SpaceName {
    type Error = String;
    fn try_from(s: String) -> std::result::Result<Self, String> {
        match s.as_str() {
            "family" => Ok(Self(Space::Family)),
            _ => Ok(Self(Space::Mine)),
        }
    }
}

impl SpaceName {
    fn as_str(self) -> &'static str {
        match self.0 {
            Space::Mine | Space::Id(_) => "mine",
            Space::Family => "family",
        }
    }
}

/// One phone asset (one version of it) to look up.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AssetRef {
    pub local_id: String,
    /// `original`, `edited` or `motion` (a Live Photo's video).
    #[serde(default = "original")]
    pub version: String,
    pub sha256: String,
}

fn original() -> String {
    "original".into()
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AssetCheck {
    pub assets: Vec<AssetRef>,
}

/// What Homy knows of a phone asset.
#[derive(Debug, Serialize, ToSchema)]
pub struct AssetState {
    pub local_id: String,
    pub version: String,
    /// - `backed_up`: Homy has it.
    /// - `duplicate`: Homy had the same photo from elsewhere; it now counts as backed up.
    /// - `changed`: Homy has an older version of it; send it again.
    /// - `deleted`: it was deleted on Homy; don't send it again, and don't free it.
    /// - `new`: send it.
    pub status: String,
    pub photo_id: Option<Uuid>,
    pub inbox_item_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AssetStates {
    pub items: Vec<AssetState>,
}

/// What the phone thinks a photo is, for smart sorting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum AssetSort {
    #[default]
    Photo,
    Screenshot,
    /// A photo of a document or a receipt.
    Document,
}

/// A phone asset sent through a complete upload.
#[derive(Debug, Deserialize, ToSchema)]
pub struct NewAsset {
    pub upload_id: Uuid,
    pub local_id: String,
    #[serde(default = "original")]
    pub version: String,
    /// The phone folder it is in: its rule says where it goes.
    pub folder_id: Option<String>,
    /// When it was taken, by the phone's library.
    pub taken_at: Option<DateTime<Utc>>,
    /// For a Live Photo's video (`version` = `motion`): the local id of its still.
    pub motion_of: Option<String>,
    #[serde(default)]
    pub sort: AssetSort,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct BackedUpQuery {
    /// Only assets taken before this time.
    pub before: Option<DateTime<Utc>>,
    pub limit: Option<i64>,
}

/// A phone asset whose every sent version is stored on Homy.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct BackedUpAsset {
    pub local_id: String,
    pub size_bytes: i64,
    pub taken_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BackedUp {
    pub items: Vec<BackedUpAsset>,
    /// Assets that can be freed, and their size on Homy.
    pub total: i64,
    pub total_bytes: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ForgetAssets {
    /// Assets the phone no longer has (it freed them).
    pub local_ids: Vec<String>,
}

const SELECT: &str = "SELECT d.id, d.name, d.platform, d.app_version, d.settings, d.pending, \
     d.failed, coalesce(a.n, 0) AS backed_up, coalesce(a.bytes, 0)::bigint AS backed_up_bytes, \
     d.last_seen, d.last_sync, d.created_at FROM devices d \
     LEFT JOIN LATERAL (SELECT count(*) AS n, sum(size_bytes) AS bytes FROM device_assets \
       WHERE device_id = d.id AND file_id IS NOT NULL) a ON true";

fn me(v: &Viewer) -> Result<Uuid> {
    v.user_id
        .ok_or_else(|| Error::Forbidden("only members have devices".into()))
}

fn clean_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(Error::validation("a device name is 1 to 120 characters"));
    }
    Ok(name.to_string())
}

fn check_version(version: &str) -> Result<()> {
    if ["original", "edited", "motion"].contains(&version) {
        Ok(())
    } else {
        Err(Error::validation(
            "version must be original, edited or motion",
        ))
    }
}

fn check_local_id(id: &str) -> Result<()> {
    if id.is_empty() || id.len() > 512 {
        return Err(Error::validation("a local id is 1 to 512 bytes"));
    }
    Ok(())
}

// ---------------------------------------------------------------- devices

pub async fn register(db: &PgPool, v: &Viewer, input: NewDevice) -> Result<Device> {
    let user = me(v)?;
    let platform = input.platform.trim().to_ascii_lowercase();
    if !["ios", "android", "other"].contains(&platform.as_str()) {
        return Err(Error::validation("platform must be ios, android or other"));
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO devices (id, household_id, user_id, name, platform, app_version, settings)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(user)
    .bind(clean_name(&input.name)?)
    .bind(&platform)
    .bind(input.app_version.trim())
    .bind(Json(DeviceSettings::default()))
    .execute(db)
    .await?;
    get(db, v, id).await
}

/// The member's devices, the one seen last first.
pub async fn list(db: &PgPool, v: &Viewer) -> Result<Vec<Device>> {
    Ok(sqlx::query_as::<_, Device>(&format!(
        "{SELECT} WHERE d.household_id = $1 AND d.user_id = $2 ORDER BY d.last_seen DESC"
    ))
    .bind(v.household_id)
    .bind(me(v)?)
    .fetch_all(db)
    .await?)
}

pub async fn get(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Device> {
    sqlx::query_as::<_, Device>(&format!(
        "{SELECT} WHERE d.id = $1 AND d.household_id = $2 AND d.user_id = $3"
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(me(v)?)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("device"))
}

/// Change a device, or record that the phone checked in (and finished a backup).
pub async fn update(db: &PgPool, v: &Viewer, id: Uuid, input: UpdateDevice) -> Result<Device> {
    get(db, v, id).await?;
    let name = input.name.as_deref().map(clean_name).transpose()?;
    if input.pending.is_some_and(|n| n < 0) || input.failed.is_some_and(|n| n < 0) {
        return Err(Error::validation("counts can't be negative"));
    }
    sqlx::query(
        "UPDATE devices SET name = coalesce($2, name), app_version = coalesce($3, app_version),
                settings = coalesce($4, settings), pending = coalesce($5, pending),
                failed = coalesce($6, failed), last_seen = now(),
                last_sync = CASE WHEN $7 THEN now() ELSE last_sync END
         WHERE id = $1",
    )
    .bind(id)
    .bind(name)
    .bind(input.app_version.as_deref().map(str::trim))
    .bind(input.settings.map(Json))
    .bind(input.pending)
    .bind(input.failed)
    .bind(input.synced)
    .execute(db)
    .await?;
    get(db, v, id).await
}

/// Forget a device. Its photos stay on Homy.
pub async fn delete(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    get(db, v, id).await?;
    sqlx::query("DELETE FROM devices WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

async fn seen(db: &PgPool, id: Uuid) -> Result<()> {
    sqlx::query("UPDATE devices SET last_seen = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------- folders

pub async fn folders(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Vec<DeviceFolder>> {
    get(db, v, id).await?;
    Ok(sqlx::query_as::<_, DeviceFolder>(
        "SELECT folder_id, name, enabled, album_id, space, pattern, item_count
         FROM device_folders WHERE device_id = $1 ORDER BY position, name",
    )
    .bind(id)
    .fetch_all(db)
    .await?)
}

/// Replace the device's folders and their rules with this list, in its order.
pub async fn set_folders(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: Vec<DeviceFolder>,
) -> Result<Vec<DeviceFolder>> {
    get(db, v, id).await?;
    let mut seen_ids = std::collections::HashSet::new();
    for f in &input {
        if f.folder_id.is_empty() || f.folder_id.len() > 512 {
            return Err(Error::validation("a folder id is 1 to 512 bytes"));
        }
        if !seen_ids.insert(f.folder_id.as_str()) {
            return Err(Error::validation("a folder is listed twice"));
        }
        if let Some(p) = f
            .pattern
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            albums::check_pattern(p)?;
            if f.album_id.is_none() {
                return Err(Error::validation("a pattern needs an album"));
            }
        }
        if let Some(album) = f.album_id {
            spaces::editable_space(db, v, "albums", album).await?;
        }
    }
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM device_folders WHERE device_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    for (i, f) in input.iter().enumerate() {
        let name = f.name.trim();
        sqlx::query(
            "INSERT INTO device_folders (device_id, folder_id, name, enabled, album_id, space,
                                         pattern, item_count, position)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(id)
        .bind(&f.folder_id)
        .bind(if name.is_empty() { &f.folder_id } else { name })
        .bind(f.enabled)
        .bind(f.album_id)
        .bind(f.space.as_str())
        .bind(
            f.pattern
                .as_deref()
                .map(str::trim)
                .filter(|p| !p.is_empty()),
        )
        .bind(f.item_count)
        .bind(i as i32)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    seen(db, id).await?;
    folders(db, v, id).await
}

// ---------------------------------------------------------------- assets

/// A photo the member can see that holds a file with this content, or held it before it was
/// compressed (its file, or a Live Photo's motion).
async fn find_content(db: &PgPool, v: &Viewer, sha256: &str) -> Result<Option<(Uuid, Uuid)>> {
    Ok(sqlx::query_as(&format!(
        "SELECT p.id, f.id FROM photos p JOIN files f ON f.id IN (p.file_id, p.motion_file_id)
         WHERE p.household_id = $1
           AND (f.sha256 = $2 OR (f.id = p.file_id AND p.original_sha256 = $2)
                OR (f.id = p.motion_file_id AND p.compression->>'motion_sha256' = $2)) AND {}
         ORDER BY p.created_at LIMIT 1",
        Viewer::sql("p.space_id", 3)
    ))
    .bind(v.household_id)
    .bind(sha256)
    .bind(v.bind())
    .fetch_optional(db)
    .await?)
}

#[allow(clippy::too_many_arguments)]
async fn record(
    db: &PgPool,
    device: Uuid,
    local_id: &str,
    version: &str,
    sha256: &str,
    file: Uuid,
    photo: Option<Uuid>,
    inbox_item: Option<Uuid>,
    taken_at: Option<DateTime<Utc>>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO device_assets (device_id, local_id, version, sha256, size_bytes, file_id,
                                    photo_id, inbox_item_id, taken_at)
         VALUES ($1, $2, $3, $4, (SELECT size_bytes FROM files WHERE id = $5), $5, $6, $7, $8)
         ON CONFLICT (device_id, local_id, version) DO UPDATE SET
           sha256 = EXCLUDED.sha256, size_bytes = EXCLUDED.size_bytes,
           file_id = EXCLUDED.file_id, photo_id = EXCLUDED.photo_id,
           inbox_item_id = EXCLUDED.inbox_item_id,
           taken_at = coalesce(EXCLUDED.taken_at, device_assets.taken_at), backed_up_at = now()",
    )
    .bind(device)
    .bind(local_id)
    .bind(version)
    .bind(sha256)
    .bind(file)
    .bind(photo)
    .bind(inbox_item)
    .bind(taken_at)
    .execute(db)
    .await?;
    Ok(())
}

/// Which of these phone assets Homy has. Content Homy already has from elsewhere (another phone,
/// an upload, a storage import) counts as backed up from now on.
pub async fn check(db: &PgPool, v: &Viewer, id: Uuid, input: AssetCheck) -> Result<AssetStates> {
    get(db, v, id).await?;
    if input.assets.len() > MAX_CHECK {
        return Err(Error::validation(format!(
            "check at most {MAX_CHECK} assets at a time"
        )));
    }
    type Known = (
        String,
        String,
        String,
        Option<Uuid>,
        Option<Uuid>,
        Option<Uuid>,
    );
    let ids: Vec<String> = input.assets.iter().map(|a| a.local_id.clone()).collect();
    let known: Vec<Known> = sqlx::query_as(
        "SELECT local_id, version, sha256, file_id, photo_id, inbox_item_id FROM device_assets
         WHERE device_id = $1 AND local_id = ANY($2)",
    )
    .bind(id)
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let mut items = Vec::with_capacity(input.assets.len());
    for a in input.assets {
        check_local_id(&a.local_id)?;
        check_version(&a.version)?;
        let sha = uploads::check_sha256(&a.sha256)?;
        let row = known.iter().find(|k| k.0 == a.local_id && k.1 == a.version);
        let (status, photo, inbox_item) = match row {
            Some(k) if k.2 != sha => ("changed", k.4, k.5),
            Some(k) if k.3.is_none() => ("deleted", None, None),
            Some(k) => ("backed_up", k.4, k.5),
            None => match find_content(db, v, &sha).await? {
                Some((photo, file)) => {
                    record(
                        db,
                        id,
                        &a.local_id,
                        &a.version,
                        &sha,
                        file,
                        Some(photo),
                        None,
                        None,
                    )
                    .await?;
                    ("duplicate", Some(photo), None)
                }
                None => ("new", None, None),
            },
        };
        items.push(AssetState {
            local_id: a.local_id,
            version: a.version,
            status: status.into(),
            photo_id: photo,
            inbox_item_id: inbox_item,
        });
    }
    seen(db, id).await?;
    Ok(AssetStates { items })
}

/// The member's private Screenshots album, made the first time.
async fn screenshots_album(db: &PgPool, v: &Viewer) -> Result<Uuid> {
    let user = me(v)?;
    let found: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM albums WHERE household_id = $1 AND space_id = $2 AND parent_id IS NULL
           AND name = $3 ORDER BY created_at LIMIT 1",
    )
    .bind(v.household_id)
    .bind(user)
    .bind(SCREENSHOTS)
    .fetch_optional(db)
    .await?;
    match found {
        Some(id) => Ok(id),
        None => Ok(albums::create_album(
            db,
            v,
            albums::NewAlbum {
                name: SCREENSHOTS.into(),
                parent_id: None,
                space: Some(Space::Mine),
            },
        )
        .await?
        .id),
    }
}

/// Take a complete upload as a phone asset: a photo or video filed by its folder's rule, a Live
/// Photo's video joined to its still, a screenshot in the Screenshots album, or a photo of a
/// document in the Inbox (with smart sorting on).
pub async fn add_asset(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    id: Uuid,
    input: NewAsset,
) -> Result<AssetState> {
    let device = get(db, v, id).await?;
    let user = me(v)?;
    check_local_id(&input.local_id)?;
    check_version(&input.version)?;
    let up = uploads::take(db, storage, v.household_id, user, input.upload_id).await?;
    let state = |status: &str, photo: Option<Uuid>, inbox_item: Option<Uuid>| AssetState {
        local_id: input.local_id.clone(),
        version: input.version.clone(),
        status: status.into(),
        photo_id: photo,
        inbox_item_id: inbox_item,
    };
    let rec = |file: Uuid, photo: Option<Uuid>, inbox_item: Option<Uuid>| {
        record(
            db,
            id,
            &input.local_id,
            &input.version,
            &up.sha256,
            file,
            photo,
            inbox_item,
            input.taken_at,
        )
    };
    let media = NewPhoto {
        filename: up.filename.clone(),
        mime: up.mime.clone(),
        bytes: up.bytes.clone(),
        space: None,
    };

    // A Live Photo's video joins the still sent before it.
    if input.version == "motion" {
        let still = input
            .motion_of
            .as_deref()
            .ok_or_else(|| Error::validation("a motion needs motion_of: its still's local id"))?;
        let photo: Option<Uuid> = sqlx::query_scalar(
            "SELECT photo_id FROM device_assets
             WHERE device_id = $1 AND local_id = $2 AND version <> 'motion'
               AND photo_id IS NOT NULL
             ORDER BY (version = 'edited') DESC LIMIT 1",
        )
        .bind(id)
        .bind(still)
        .fetch_optional(db)
        .await?;
        let photo = photo.ok_or_else(|| Error::Conflict("send the still first".into()))?;
        let current: Option<(Option<Uuid>, Option<String>)> = sqlx::query_as(
            "SELECT p.motion_file_id, f.sha256 FROM photos p
             LEFT JOIN files f ON f.id = p.motion_file_id WHERE p.id = $1",
        )
        .bind(photo)
        .fetch_optional(db)
        .await?;
        let file = match current {
            Some((Some(file), Some(sha))) if sha == up.sha256 => file,
            _ => {
                super::attach_motion(db, storage, v, photo, media).await?;
                let motion: Option<Uuid> =
                    sqlx::query_scalar("SELECT motion_file_id FROM photos WHERE id = $1")
                        .bind(photo)
                        .fetch_one(db)
                        .await?;
                motion.ok_or_else(|| Error::internal("motion not attached"))?
            }
        };
        rec(file, Some(photo), None).await?;
        return Ok(state("backed_up", Some(photo), None));
    }

    if let Some((photo, file)) = find_content(db, v, &up.sha256).await? {
        rec(file, Some(photo), None).await?;
        return Ok(state("duplicate", Some(photo), None));
    }

    let smart = device.settings.smart_sort;
    if smart
        && input.sort == AssetSort::Document
        && super::settings::get(db, v.household_id)
            .await?
            .documents_to_inbox
    {
        let item = inbox::receive(
            db,
            storage,
            v.household_id,
            user,
            Incoming {
                filename: up.filename,
                mime: up.mime,
                bytes: up.bytes,
                source: "app".into(),
                note: format!("From {}", device.name),
            },
        )
        .await?;
        let file: Uuid = sqlx::query_scalar("SELECT file_id FROM inbox_items WHERE id = $1")
            .bind(item.id)
            .fetch_one(db)
            .await?;
        rec(file, None, Some(item.id)).await?;
        return Ok(state("backed_up", None, Some(item.id)));
    }

    let rule: Option<DeviceFolder> = match &input.folder_id {
        Some(folder) => {
            sqlx::query_as(
                "SELECT folder_id, name, enabled, album_id, space, pattern, item_count
             FROM device_folders WHERE device_id = $1 AND folder_id = $2",
            )
            .bind(id)
            .bind(folder)
            .fetch_optional(db)
            .await?
        }
        None => None,
    };
    let (album, pattern) = if smart && input.sort == AssetSort::Screenshot {
        (Some(screenshots_album(db, v).await?), None)
    } else {
        (
            rule.as_ref().and_then(|r| r.album_id),
            rule.as_ref().and_then(|r| r.pattern.clone()),
        )
    };
    let space = match (&rule, input.sort) {
        (_, AssetSort::Screenshot) if smart => Some(Space::Mine),
        (Some(r), _) => Some(r.space.0),
        (None, _) => None,
    };
    let photo = super::upload(db, storage, v, NewPhoto { space, ..media }).await?;
    if album.is_some() {
        albums::file_photos(
            db,
            v,
            FilePhotos {
                photo_ids: vec![photo.id],
                album_id: album,
                pattern,
            },
        )
        .await?;
    }
    let file: Uuid = sqlx::query_scalar("SELECT file_id FROM photos WHERE id = $1")
        .bind(photo.id)
        .fetch_one(db)
        .await?;
    rec(file, Some(photo.id), None).await?;
    Ok(state("backed_up", Some(photo.id), None))
}

/// Phone assets the phone can free: every version it sent is stored on Homy.
pub async fn backed_up(db: &PgPool, v: &Viewer, id: Uuid, q: BackedUpQuery) -> Result<BackedUp> {
    get(db, v, id).await?;
    let groups = "SELECT local_id, sum(size_bytes)::bigint AS size_bytes, max(taken_at) AS taken_at
         FROM device_assets WHERE device_id = $1
         GROUP BY local_id
         HAVING bool_and(file_id IS NOT NULL)
            AND ($2::timestamptz IS NULL OR max(taken_at) < $2)";
    let items = sqlx::query_as::<_, BackedUpAsset>(&format!(
        "{groups} ORDER BY max(taken_at) NULLS FIRST, local_id LIMIT $3"
    ))
    .bind(id)
    .bind(q.before)
    .bind(q.limit.unwrap_or(500).clamp(1, 5000))
    .fetch_all(db)
    .await?;
    let (total, total_bytes): (i64, Option<i64>) = sqlx::query_as(&format!(
        "SELECT count(*), sum(size_bytes)::bigint FROM ({groups}) g"
    ))
    .bind(id)
    .bind(q.before)
    .fetch_one(db)
    .await?;
    Ok(BackedUp {
        items,
        total,
        total_bytes: total_bytes.unwrap_or(0),
    })
}

/// Forget phone assets the phone freed. Their photos stay on Homy.
pub async fn forget(db: &PgPool, v: &Viewer, id: Uuid, input: ForgetAssets) -> Result<()> {
    get(db, v, id).await?;
    sqlx::query("DELETE FROM device_assets WHERE device_id = $1 AND local_id = ANY($2)")
        .bind(id)
        .bind(&input.local_ids)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_unset_fields() {
        let s: DeviceSettings = serde_json::from_str(r#"{"charging_only": true}"#).unwrap();
        assert!(s.wifi_only && s.charging_only && s.smart_sort && s.videos);
        assert_eq!(s.edited, EditedVersions::Edited);
    }

    #[test]
    fn versions_are_checked() {
        assert!(check_version("edited").is_ok());
        assert!(check_version("raw").is_err());
    }
}
