//! Share links: a file or a folder of Files that anyone holding the link can see, without an
//! account. A link may expire, ask for a password and forbid downloads; its creator (or a
//! household manager) revokes it. A child's link waits for a guardian.
//!
//! A link shows its item through its creator's eyes: it stops working when the item is in the
//! Trash, when the creator can't see it any more, or when they leave the household. Paths inside
//! a shared folder are looked up in that index, so nothing outside the folder can be reached.
//!
//! A link to an album shows its photos, not its folder: see [`crate::photos::shared`].

use crate::apps::AppId;
use crate::auth::{self, AuthContext};
use crate::files_find::{kind_of, kind_str};
use crate::files_view::{self, Entry, Index, Place};
use crate::households::Role;
use crate::invoices::double_option;
use crate::photos::{self, shared::AlbumLink};
use crate::secret::ServerKey;
use crate::spaces::Viewer;
use crate::{Error, Result, members, new_id, spaces};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use utoipa::ToSchema;
use uuid::Uuid;

const TOKEN_PREFIX: &str = "hs_";
const MIN_PASSWORD: usize = 4;
/// The longest name a member gives a link, in characters.
const MAX_LABEL: usize = 80;
/// How many wrong passwords a link takes in a while.
const MAX_GUESSES: usize = 10;
const GUESSES_FOR: Duration = Duration::from_secs(5 * 60);

/// A new link to a file, a folder or an album.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NewShare {
    /// The file or folder, like `shared/Files/Plans`; or `album_id`.
    #[serde(default)]
    pub path: String,
    /// An album of Photos, instead of `path`.
    pub album_id: Option<Uuid>,
    /// What the member calls the link, to tell it from the others. Visitors don't see it.
    pub label: Option<String>,
    /// When the link stops working; none: until revoked.
    pub expires_at: Option<DateTime<Utc>>,
    /// Asked before anything is shown.
    pub password: Option<String>,
    /// Visitors may download (files, and folders as ZIP). Default: yes.
    pub allow_download: Option<bool>,
    /// Albums: visitors may add photos, which wait to be accepted. Default: no.
    pub allow_uploads: Option<bool>,
    /// Albums: leave out where photos and videos were taken. Default: no.
    pub strip_location: Option<bool>,
}

/// A change to a link: what is left out stays as it is.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateShare {
    /// `null` or empty: no name.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub label: Option<Option<String>>,
    /// `null`: until revoked.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<DateTime<Utc>>)]
    pub expires_at: Option<Option<DateTime<Utc>>>,
    /// `null` takes the password away. Visitors give a new one again.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub password: Option<Option<String>>,
    pub allow_download: Option<bool>,
    pub allow_uploads: Option<bool>,
    pub strip_location: Option<bool>,
}

/// A link, as its creator and the household's managers see it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ShareLink {
    pub id: Uuid,
    /// The item's name.
    pub name: String,
    /// What the member calls the link; visitors don't see it.
    pub label: Option<String>,
    /// Where the item is now, when the member sees it.
    pub path: Option<String>,
    pub folder: bool,
    /// The album it shows, for a link to an album.
    pub album_id: Option<Uuid>,
    /// The secret part of the link: `/s/{token}`.
    pub token: String,
    /// The whole link on the public address, when remote access has one.
    pub url: Option<String>,
    /// `active`, `pending` (waiting for a guardian), `refused`, `revoked`, `expired` or `gone`
    /// (the item is in the Trash or its creator can't see it any more).
    pub status: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub has_password: bool,
    pub allow_download: bool,
    /// Visitors may add photos (albums).
    pub allow_uploads: bool,
    /// Where photos were taken is left out (albums).
    pub strip_location: bool,
    pub views: i32,
    pub last_viewed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub created_by: Uuid,
    pub created_by_name: String,
    /// The member made it.
    pub mine: bool,
}

#[derive(Debug, Clone, FromRow)]
struct Row {
    id: Uuid,
    household_id: Uuid,
    created_by: Uuid,
    item_kind: String,
    item_id: Uuid,
    name: String,
    label: Option<String>,
    token_hash: Vec<u8>,
    token_sealed: Vec<u8>,
    expires_at: Option<DateTime<Utc>>,
    password_hash: Option<String>,
    allow_download: bool,
    allow_uploads: bool,
    strip_location: bool,
    status: String,
    revoked_at: Option<DateTime<Utc>>,
    views: i32,
    last_viewed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

const COLUMNS: &str = "id, household_id, created_by, item_kind, item_id, name, label, token_hash, \
     token_sealed, expires_at, password_hash, allow_download, allow_uploads, strip_location, status, \
     revoked_at, views, last_viewed_at, created_at";

fn is_manager(ctx: &AuthContext) -> bool {
    ctx.role >= Role::Admin
}

/// Where a link's item is in `idx`: a file, or a folder.
enum Target<'a> {
    File(&'a Entry),
    Folder(&'a files_view::Folder),
}

impl Target<'_> {
    fn path(&self) -> &[String] {
        match self {
            Target::File(e) => &e.path,
            Target::Folder(f) => &f.path,
        }
    }
}

fn locate<'a>(idx: &'a Index, kind: &str, item: Uuid) -> Option<Target<'a>> {
    match kind {
        "album" | "docfolder" | "drive" => idx.folder_by_id(item).map(Target::Folder),
        k => kind_of(k)
            .and_then(|k| idx.path_of_item(k, item))
            .map(Target::File),
    }
}

/// The creator's eyes and index, or `None` when they are no longer a member.
async fn creator_index(
    db: &PgPool,
    household: Uuid,
    user: Uuid,
) -> Result<Option<(Viewer, Index)>> {
    match members::context(db, household, user).await {
        Ok(ctx) => {
            let viewer = Viewer::of(&ctx);
            let idx = files_view::index(db, &viewer, ctx.apps).await?;
            Ok(Some((viewer, idx)))
        }
        Err(Error::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

fn link_url(public_url: Option<&str>, token: &str) -> Option<String> {
    public_url.map(|u| format!("{}/s/{token}", u.trim_end_matches('/')))
}

fn check_expiry(at: Option<DateTime<Utc>>) -> Result<()> {
    if at.is_some_and(|t| t <= Utc::now()) {
        return Err(Error::validation("Pick a date in the future."));
    }
    Ok(())
}

/// A link's name, `None` when it is empty.
fn clean_label(label: Option<&str>) -> Result<Option<String>> {
    let label = label.map(str::trim).filter(|l| !l.is_empty());
    if label.is_some_and(|l| l.chars().count() > MAX_LABEL) {
        return Err(Error::validation(format!(
            "Use at most {MAX_LABEL} characters for the link's name."
        )));
    }
    Ok(label.map(String::from))
}

/// The hash of a password, `None` when it is empty.
fn password_hash(password: Option<&str>) -> Result<Option<String>> {
    let password = password.map(str::trim).filter(|p| !p.is_empty());
    if password.is_some_and(|p| p.chars().count() < MIN_PASSWORD) {
        return Err(Error::validation(format!(
            "Use at least {MIN_PASSWORD} characters for the password."
        )));
    }
    password.map(auth::hash_password).transpose()
}

/// Make a link to a file, a folder or an album the member sees. Only items with an identity can be
/// shared: files, albums, Documents folders and Files folders (not a space, an app or a month).
pub async fn create(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    input: NewShare,
) -> Result<ShareLink> {
    let viewer = Viewer::of(ctx);
    let (kind, item, name) = if let Some(id) = input.album_id {
        ctx.apps.require(AppId::Photos)?;
        ("album", id, photos::album(db, &viewer, id).await?.name)
    } else {
        let idx = files_view::index(db, &viewer, ctx.apps).await?;
        let path = files_view::split_path(&input.path)?;
        if let Some(e) = idx.file(&path) {
            (kind_str(e.kind), e.item_id, e.name().to_string())
        } else if let Some(f) = idx.folder(&path) {
            let (kind, id) = match f.place {
                Place::Album(id, _) => ("album", id),
                Place::DocFolder(id, _) => ("docfolder", id),
                Place::Drive(id, _) => ("drive", id),
                _ => {
                    return Err(Error::validation(
                        "Share a file or one of your folders, not a whole space, app or month.",
                    ));
                }
            };
            (kind, id, f.name().to_string())
        } else {
            return Err(Error::not_found("file or folder"));
        }
    };
    let allow_uploads = input.allow_uploads.unwrap_or(false);
    let strip_location = input.strip_location.unwrap_or(false);
    check_album_options(db, &viewer, kind, item, allow_uploads, strip_location).await?;
    check_expiry(input.expires_at)?;
    let label = clean_label(input.label.as_deref())?;
    let password = password_hash(input.password.as_deref())?;
    let status = if spaces::needs_approval(db, ctx.household_id, ctx.user_id).await? {
        "pending"
    } else {
        "active"
    };
    let (token, hash) = auth::generate_token(TOKEN_PREFIX);
    let id = new_id();
    sqlx::query(
        "INSERT INTO file_shares (id, household_id, created_by, item_kind, item_id, name,
            token_hash, token_sealed, expires_at, password_hash, allow_download, status,
            allow_uploads, strip_location, label)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(kind)
    .bind(item)
    .bind(&name)
    .bind(hash)
    .bind(key.seal(token.as_bytes()))
    .bind(input.expires_at)
    .bind(password)
    .bind(input.allow_download.unwrap_or(true))
    .bind(status)
    .bind(allow_uploads)
    .bind(strip_location)
    .bind(label)
    .execute(db)
    .await?;
    one(db, key, ctx, public_url, id).await
}

/// Uploads and locations are for albums; only who can edit an album lets others add to it.
async fn check_album_options(
    db: &PgPool,
    viewer: &Viewer,
    kind: &str,
    item: Uuid,
    allow_uploads: bool,
    strip_location: bool,
) -> Result<()> {
    if !allow_uploads && !strip_location {
        return Ok(());
    }
    if kind != "album" {
        return Err(Error::validation(
            "Adding photos and leaving out the location are for links to albums.",
        ));
    }
    if allow_uploads {
        let space = photos::album(db, viewer, item).await?.space_id;
        viewer.require_edit(space)?;
    }
    Ok(())
}

/// Change a link (its creator, or a manager). A child who opens an approved link wider needs a
/// guardian's approval again.
pub async fn update(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    id: Uuid,
    input: UpdateShare,
) -> Result<ShareLink> {
    let old: Row = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM file_shares
         WHERE id = $1 AND household_id = $2 AND ($3 OR created_by = $4) AND revoked_at IS NULL"
    ))
    .bind(id)
    .bind(ctx.household_id)
    .bind(is_manager(ctx))
    .bind(ctx.user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("link"))?;
    let label = match &input.label {
        Some(l) => clean_label(l.as_deref())?,
        None => old.label.clone(),
    };
    let expires_at = match input.expires_at {
        Some(at) => {
            check_expiry(at)?;
            at
        }
        None => old.expires_at,
    };
    let password = match &input.password {
        Some(p) => password_hash(p.as_deref())?,
        None => old.password_hash.clone(),
    };
    let allow_download = input.allow_download.unwrap_or(old.allow_download);
    let allow_uploads = input.allow_uploads.unwrap_or(old.allow_uploads);
    let strip_location = input.strip_location.unwrap_or(old.strip_location);
    if (allow_uploads && !old.allow_uploads) || (strip_location && !old.strip_location) {
        // Seen by its creator: it works through their eyes, whoever changes it.
        let owner = members::context(db, ctx.household_id, old.created_by).await?;
        check_album_options(
            db,
            &Viewer::of(&owner),
            &old.item_kind,
            old.item_id,
            allow_uploads && !old.allow_uploads,
            strip_location,
        )
        .await?;
    }
    let longer = match (old.expires_at, expires_at) {
        (Some(_), None) => true,
        (Some(was), Some(is)) => is > was,
        (None, _) => false,
    };
    let wider = longer
        || (old.password_hash.is_some() && input.password.is_some())
        || (allow_download && !old.allow_download)
        || (allow_uploads && !old.allow_uploads)
        || (!strip_location && old.strip_location);
    let asks = wider
        && old.status == "active"
        && spaces::needs_approval(db, ctx.household_id, ctx.user_id).await?;
    sqlx::query(
        "UPDATE file_shares SET expires_at = $2, password_hash = $3, allow_download = $4,
                allow_uploads = $5, strip_location = $6, label = $8,
                status = CASE WHEN $7 THEN 'pending' ELSE status END
         WHERE id = $1",
    )
    .bind(id)
    .bind(expires_at)
    .bind(password)
    .bind(allow_download)
    .bind(allow_uploads)
    .bind(strip_location)
    .bind(asks)
    .bind(label)
    .execute(db)
    .await?;
    one(db, key, ctx, public_url, id).await
}

async fn member_name(db: &PgPool, user: Uuid) -> Result<String> {
    Ok(sqlx::query_scalar("SELECT name FROM users WHERE id = $1")
        .bind(user)
        .fetch_optional(db)
        .await?
        .unwrap_or_default())
}

/// The member's links, or every link of the household for a manager (`all`); only the links of
/// the item at `path` when given.
pub async fn list(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    path: Option<&str>,
    album: Option<Uuid>,
    all: bool,
) -> Result<Vec<ShareLink>> {
    let everyone = all && is_manager(ctx);
    let mine_idx = files_view::index(db, &Viewer::of(ctx), ctx.apps).await?;
    let item: Option<(String, Uuid)> = match (path.filter(|p| !p.trim().is_empty()), album) {
        (_, Some(id)) => Some(("album".into(), id)),
        (None, None) => None,
        (Some(p), None) => {
            let p = files_view::split_path(p)?;
            if let Some(e) = mine_idx.file(&p) {
                Some((kind_str(e.kind).into(), e.item_id))
            } else {
                let f = mine_idx
                    .folder(&p)
                    .ok_or_else(|| Error::not_found("file or folder"))?;
                match f.place {
                    Place::Album(id, _) => Some(("album".into(), id)),
                    Place::DocFolder(id, _) => Some(("docfolder".into(), id)),
                    Place::Drive(id, _) => Some(("drive".into(), id)),
                    // Spaces and apps have no links.
                    _ => return Ok(vec![]),
                }
            }
        }
    };
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM file_shares
         WHERE household_id = $1 AND ($2 OR created_by = $3)
           AND ($4::text IS NULL OR (item_kind = $4 AND item_id = $5))
         ORDER BY created_at DESC"
    ))
    .bind(ctx.household_id)
    .bind(everyone)
    .bind(ctx.user_id)
    .bind(item.as_ref().map(|(k, _)| k.clone()))
    .bind(item.as_ref().map(|(_, i)| *i))
    .fetch_all(db)
    .await?;
    links(db, key, ctx, public_url, &mine_idx, rows).await
}

/// A link as this member sees it.
async fn one(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    id: Uuid,
) -> Result<ShareLink> {
    let idx = files_view::index(db, &Viewer::of(ctx), ctx.apps).await?;
    let row = sqlx::query_as(&format!("SELECT {COLUMNS} FROM file_shares WHERE id = $1"))
        .bind(id)
        .fetch_all(db)
        .await?;
    links(db, key, ctx, public_url, &idx, row)
        .await?
        .pop()
        .ok_or_else(|| Error::not_found("link"))
}

async fn links(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    mine_idx: &Index,
    rows: Vec<Row>,
) -> Result<Vec<ShareLink>> {
    // Each creator's index says whether a link still shows its item.
    let mut indexes: HashMap<Uuid, Option<(Viewer, Index)>> = HashMap::new();
    let mut names: HashMap<Uuid, String> = HashMap::new();
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        if let std::collections::hash_map::Entry::Vacant(slot) = indexes.entry(r.created_by) {
            slot.insert(creator_index(db, r.household_id, r.created_by).await?);
            names.insert(r.created_by, member_name(db, r.created_by).await?);
        }
        let alive = indexes
            .get(&r.created_by)
            .and_then(Option::as_ref)
            .and_then(|(_, idx)| locate(idx, &r.item_kind, r.item_id))
            .is_some();
        let here = locate(mine_idx, &r.item_kind, r.item_id);
        let token = String::from_utf8(key.open(&r.token_sealed)?).map_err(Error::internal)?;
        out.push(ShareLink {
            id: r.id,
            status: status_of(&r, alive).into(),
            path: here.as_ref().map(|t| t.path().join("/")),
            folder: matches!(r.item_kind.as_str(), "album" | "docfolder" | "drive"),
            album_id: (r.item_kind == "album").then_some(r.item_id),
            url: link_url(public_url, &token),
            token,
            name: here
                .as_ref()
                .and_then(|t| t.path().last().cloned())
                .unwrap_or(r.name),
            label: r.label,
            expires_at: r.expires_at,
            has_password: r.password_hash.is_some(),
            allow_download: r.allow_download,
            allow_uploads: r.allow_uploads,
            strip_location: r.strip_location,
            views: r.views,
            last_viewed_at: r.last_viewed_at,
            created_at: r.created_at,
            created_by: r.created_by,
            created_by_name: names.get(&r.created_by).cloned().unwrap_or_default(),
            mine: r.created_by == ctx.user_id,
        });
    }
    Ok(out)
}

fn status_of(r: &Row, alive: bool) -> &'static str {
    if r.revoked_at.is_some() {
        "revoked"
    } else if r.status == "pending" {
        "pending"
    } else if r.status == "refused" {
        "refused"
    } else if r.expires_at.is_some_and(|t| t <= Utc::now()) {
        "expired"
    } else if !alive {
        "gone"
    } else {
        "active"
    }
}

/// Stop a link (its creator, or a manager).
pub async fn revoke(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    let done = sqlx::query(
        "UPDATE file_shares SET revoked_at = coalesce(revoked_at, now())
         WHERE id = $1 AND household_id = $2 AND ($3 OR created_by = $4)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(is_manager(ctx))
    .bind(ctx.user_id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::not_found("link"));
    }
    Ok(())
}

/// A guardian lets a child's link work, or refuses it.
pub async fn decide(db: &PgPool, ctx: &AuthContext, id: Uuid, approve: bool) -> Result<()> {
    ctx.require(Role::Admin)?;
    let done = sqlx::query(
        "UPDATE file_shares SET status = $4
         WHERE id = $1 AND household_id = $2 AND status = 'pending' AND created_by = ANY($3)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(&ctx.supervised)
    .bind(if approve { "active" } else { "refused" })
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::not_found("link"));
    }
    Ok(())
}

// ---------------------------------------------------------------- the visitor's side

/// A link opened by a visitor: what it shows, through its creator's eyes.
pub struct Opened {
    pub id: Uuid,
    pub household_id: Uuid,
    /// The item's name.
    pub name: String,
    pub folder: bool,
    pub allow_download: bool,
    pub expires_at: Option<DateTime<Utc>>,
    /// A password is needed and the visitor hasn't given it.
    pub locked: bool,
    /// The item's path in `index`.
    pub root: Vec<String>,
    /// The creator's eyes, and what they see.
    pub viewer: Viewer,
    pub index: Index,
}

/// What proves the password was given: it changes with the link and its password, and only the
/// server can make it.
fn grant_of(r: &Row) -> Option<String> {
    let pw = r.password_hash.as_deref()?;
    let mut h = Sha256::new();
    h.update(&r.token_hash);
    h.update(b":");
    h.update(pw.as_bytes());
    Some(hex::encode(h.finalize()))
}

fn gone() -> Error {
    Error::NotFound("This link doesn't work any more.".into())
}

async fn row_of(db: &PgPool, token: &str) -> Result<Row> {
    let r: Option<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM file_shares WHERE token_hash = $1"
    ))
    .bind(auth::hash_token(token))
    .fetch_optional(db)
    .await?;
    let r = r.ok_or_else(gone)?;
    if r.revoked_at.is_some()
        || r.status != "active"
        || r.expires_at.is_some_and(|t| t <= Utc::now())
    {
        return Err(gone());
    }
    Ok(r)
}

/// What a link is to: its files, or an album.
pub enum Visit {
    Files(Box<Opened>),
    Album(Box<OpenedAlbum>),
}

/// A link to an album opened by a visitor.
pub struct OpenedAlbum {
    pub album: AlbumLink,
    pub name: String,
    pub allow_download: bool,
    /// Visitors may add photos: the link says so, and its creator can still edit the album.
    pub allow_uploads: bool,
    pub expires_at: Option<DateTime<Utc>>,
    /// A password is needed and the visitor hasn't given it.
    pub locked: bool,
}

fn is_locked(r: &Row, grant: Option<&str>) -> bool {
    grant_of(r).is_some_and(|want| grant != Some(want.as_str()))
}

/// Open a link, whatever it is to.
pub async fn visit(db: &PgPool, token: &str, grant: Option<&str>) -> Result<Visit> {
    let r = row_of(db, token).await?;
    if r.item_kind != "album" {
        return Ok(Visit::Files(Box::new(open_files(db, r, grant).await?)));
    }
    let ctx = match members::context(db, r.household_id, r.created_by).await {
        Ok(ctx) if ctx.apps.contains(AppId::Photos) => ctx,
        Ok(_) | Err(Error::NotFound(_)) => return Err(gone()),
        Err(e) => return Err(e),
    };
    let viewer = Viewer::of(&ctx);
    let a = match photos::album(db, &viewer, r.item_id).await {
        Ok(a) => a,
        Err(Error::NotFound(_)) => return Err(gone()),
        Err(e) => return Err(e),
    };
    Ok(Visit::Album(Box::new(OpenedAlbum {
        name: a.name,
        allow_download: r.allow_download,
        allow_uploads: r.allow_uploads && viewer.can_edit(a.space_id),
        expires_at: r.expires_at,
        locked: is_locked(&r, grant),
        album: AlbumLink {
            share_id: r.id,
            household_id: r.household_id,
            viewer,
            album_id: r.item_id,
            strip_location: r.strip_location,
        },
    })))
}

/// Open a link to an album; locked or to something else, it is refused.
pub async fn open_album(db: &PgPool, token: &str, grant: Option<&str>) -> Result<OpenedAlbum> {
    match visit(db, token, grant).await? {
        Visit::Album(a) if a.locked => Err(needs_password()),
        Visit::Album(a) => Ok(*a),
        Visit::Files(_) => Err(Error::not_found("album")),
    }
}

fn needs_password() -> Error {
    Error::Unauthorized("This link needs its password.".into())
}

/// Open a link: 404 when it doesn't work (unknown, revoked, expired, waiting, or its item is
/// gone), or when it is to an album, whose photos don't go by their paths. `grant` is what
/// [`unlock`] gave for a link with a password.
pub async fn open(db: &PgPool, token: &str, grant: Option<&str>) -> Result<Opened> {
    match visit(db, token, grant).await? {
        Visit::Files(o) => Ok(*o),
        Visit::Album(_) => Err(Error::not_found("file or folder")),
    }
}

async fn open_files(db: &PgPool, r: Row, grant: Option<&str>) -> Result<Opened> {
    let (viewer, index) = creator_index(db, r.household_id, r.created_by)
        .await?
        .ok_or_else(gone)?;
    let root = locate(&index, &r.item_kind, r.item_id)
        .ok_or_else(gone)?
        .path()
        .to_vec();
    let locked = is_locked(&r, grant);
    Ok(Opened {
        id: r.id,
        household_id: r.household_id,
        name: root.last().cloned().unwrap_or(r.name),
        folder: matches!(r.item_kind.as_str(), "album" | "docfolder" | "drive"),
        allow_download: r.allow_download,
        expires_at: r.expires_at,
        locked,
        root,
        viewer,
        index,
    })
}

/// Count a guess of a link's password, or take back a right one. Too many wrong ones, and the link
/// takes no more for a while.
fn guess(link: Uuid, right: bool) -> bool {
    static SEEN: LazyLock<Mutex<HashMap<Uuid, (Instant, usize)>>> = LazyLock::new(Default::default);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    seen.retain(|_, (since, _)| since.elapsed() < GUESSES_FOR);
    let (_, n) = seen.entry(link).or_insert((Instant::now(), 0));
    if right {
        *n = n.saturating_sub(1);
        return true;
    }
    *n += 1;
    *n <= MAX_GUESSES
}

/// Check a link's password; the answer is the grant to send with every request.
pub async fn unlock(db: &PgPool, token: &str, password: &str) -> Result<String> {
    let r = row_of(db, token).await?;
    let Some(hash) = r.password_hash.as_deref() else {
        return Ok(String::new());
    };
    // Counted first, so that many at once are no way around it.
    if !guess(r.id, false) {
        return Err(Error::TooMany(
            "Too many wrong passwords. Try again in a few minutes.".into(),
        ));
    }
    if !auth::verify_password(password.trim(), hash) {
        return Err(Error::Unauthorized("That's not the password.".into()));
    }
    guess(r.id, true);
    Ok(grant_of(&r).unwrap_or_default())
}

/// Count a visit.
pub async fn viewed(db: &PgPool, id: Uuid) -> Result<()> {
    sqlx::query("UPDATE file_shares SET views = views + 1, last_viewed_at = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

impl Opened {
    /// Refuse anything but the password prompt while locked.
    pub fn require_unlocked(&self) -> Result<()> {
        if self.locked {
            Err(needs_password())
        } else {
            Ok(())
        }
    }

    /// The full path of `rel` (a path inside the shared folder; empty for the item itself).
    pub fn resolve(&self, rel: &str) -> Result<Vec<String>> {
        let rel = files_view::split_path(rel)?;
        if !self.folder && !rel.is_empty() {
            return Err(Error::not_found("file"));
        }
        Ok(self.root.iter().cloned().chain(rel).collect())
    }

    /// `full` as the visitor sees it: from the shared item's parent (`Plans/a.txt`).
    pub fn relative(&self, full: &[String]) -> String {
        full[self.root.len()..].join("/")
    }

    /// A file of the link: the shared file itself, or one in the shared folder.
    pub fn file(&self, rel: &str) -> Result<&Entry> {
        let full = self.resolve(rel)?;
        self.index
            .file(&full)
            .filter(|e| !e.companion)
            .ok_or_else(|| Error::not_found("file"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(password: Option<&str>) -> Row {
        Row {
            id: Uuid::nil(),
            household_id: Uuid::nil(),
            created_by: Uuid::nil(),
            item_kind: "file".into(),
            item_id: Uuid::nil(),
            name: "a".into(),
            label: None,
            token_hash: vec![1, 2, 3],
            token_sealed: vec![],
            expires_at: None,
            password_hash: password.map(String::from),
            allow_download: true,
            allow_uploads: false,
            strip_location: false,
            status: "active".into(),
            revoked_at: None,
            views: 0,
            last_viewed_at: None,
            created_at: Utc::now(),
        }
    }

    #[test]
    fn grants_follow_the_password() {
        assert_eq!(grant_of(&row(None)), None);
        let a = grant_of(&row(Some("$argon2id$a"))).unwrap();
        let b = grant_of(&row(Some("$argon2id$b"))).unwrap();
        assert_ne!(a, b);
        assert_eq!(a.len(), 64);
    }

    #[test]
    fn statuses() {
        let mut r = row(None);
        assert_eq!(status_of(&r, true), "active");
        assert_eq!(status_of(&r, false), "gone");
        r.expires_at = Some(Utc::now() - chrono::Duration::hours(1));
        assert_eq!(status_of(&r, true), "expired");
        r.status = "pending".into();
        assert_eq!(status_of(&r, true), "pending");
        r.revoked_at = Some(Utc::now());
        assert_eq!(status_of(&r, true), "revoked");
    }
}
