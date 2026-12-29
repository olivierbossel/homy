//! Share links: a file or a folder of Files that anyone holding the link can see, without an
//! account. A link may expire, ask for a password and forbid downloads; its creator (or a
//! household manager) revokes it. A child's link waits for a guardian.
//!
//! A link shows its item through its creator's eyes: it stops working when the item is in the
//! Trash, when the creator can't see it any more, or when they leave the household. Paths inside
//! a shared folder are looked up in that index, so nothing outside the folder can be reached.
//!
//! A link to an album shows its photos, not its folder: see [`crate::photos::shared`].
//!
//! A link shows and nothing more, unless its creator lets visitors change its files. They then edit
//! them, and in a shared folder add, rename and delete some, as long as the creator could do it
//! themselves. A change keeps the earlier version, and what is deleted goes to the Trash.
//!
//! The rules every kind of link follows are in [`crate::share_links`].

use crate::apps::{AppId, AppSet};
use crate::auth::{self, AuthContext};
use crate::files_edit::{self, Saved};
use crate::files_find::{kind_of, kind_str};
use crate::files_ops;
use crate::files_view::{self, Entry, FileKind, Index, Place};
use crate::households::Role;
use crate::invoices::double_option;
use crate::photos::{self, shared::AlbumLink};
use crate::secret::ServerKey;
use crate::share_links::{self, gone, locked as needs_password};
use crate::spaces::Viewer;
use crate::{Error, Result, Stores, members, new_id, spaces};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

const TOKEN_PREFIX: &str = "hs_";
/// Visitors can't fill a shared folder beyond this many files.
const MAX_FILES: usize = 5000;

/// A new link to a file, a folder or an album.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NewShare {
    /// The file or folder, like `shared/Files/Plans`; or one of the ids below.
    #[serde(default)]
    pub path: String,
    /// An album of Photos, instead of `path`.
    pub album_id: Option<Uuid>,
    /// A document, instead of `path`.
    pub document_id: Option<Uuid>,
    /// A folder of Documents, instead of `path`.
    pub folder_id: Option<Uuid>,
    /// What visitors and the lists of links call it. Default: the item's name.
    pub name: Option<String>,
    /// When the link stops working; none: until revoked.
    pub expires_at: Option<DateTime<Utc>>,
    /// Asked before anything is shown.
    pub password: Option<String>,
    /// Visitors may download (files, and folders as ZIP). Default: yes.
    pub allow_download: Option<bool>,
    /// Files and folders: visitors may change them, and add, rename and delete files in a folder.
    /// Default: no.
    pub allow_edit: Option<bool>,
    /// Albums: visitors may add photos, which wait to be accepted. Default: no.
    pub allow_uploads: Option<bool>,
    /// Albums: leave out where photos and videos were taken. Default: no.
    pub strip_location: Option<bool>,
}

/// A change to a link: what is left out stays as it is.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateShare {
    /// `null` or empty: the item's name.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub name: Option<Option<String>>,
    /// `null`: until revoked.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<DateTime<Utc>>)]
    pub expires_at: Option<Option<DateTime<Utc>>>,
    /// `null` takes the password away. Visitors give a new one again.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub password: Option<Option<String>>,
    pub allow_download: Option<bool>,
    pub allow_edit: Option<bool>,
    pub allow_uploads: Option<bool>,
    pub strip_location: Option<bool>,
}

/// A link, as its creator and the household's managers see it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ShareLink {
    pub id: Uuid,
    /// The name its creator gave it, else the item's.
    pub name: String,
    pub item_name: String,
    /// Where the item is now, when the member sees it.
    pub path: Option<String>,
    pub folder: bool,
    /// The album it shows, for a link to an album.
    pub album_id: Option<Uuid>,
    /// The document it shows, for a link to a document.
    pub document_id: Option<Uuid>,
    /// The folder of Documents it shows, for a link to one.
    pub folder_id: Option<Uuid>,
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
    /// Visitors may change the files.
    pub allow_edit: bool,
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
    /// Its creator can change what it opens, so they may let visitors do it (for an album, add
    /// photos).
    pub editable: bool,
}

#[derive(Debug, Clone, FromRow)]
struct Row {
    id: Uuid,
    household_id: Uuid,
    created_by: Uuid,
    item_kind: String,
    item_id: Uuid,
    name: String,
    title: Option<String>,
    label: Option<String>,
    token_hash: Vec<u8>,
    token_sealed: Vec<u8>,
    expires_at: Option<DateTime<Utc>>,
    password_hash: Option<String>,
    allow_download: bool,
    allow_edit: bool,
    allow_uploads: bool,
    strip_location: bool,
    status: String,
    revoked_at: Option<DateTime<Utc>>,
    views: i32,
    last_viewed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

const COLUMNS: &str = "id, household_id, created_by, item_kind, item_id, name, title, label, token_hash, \
     token_sealed, expires_at, password_hash, allow_download, allow_edit, allow_uploads, strip_location, \
     status, revoked_at, views, last_viewed_at, created_at";

fn is_manager(ctx: &AuthContext) -> bool {
    ctx.role >= Role::Admin
}

/// Where a link's item is in `idx`: a file, or a folder.
pub(crate) enum Target<'a> {
    File(&'a Entry),
    Folder(&'a files_view::Folder),
}

impl Target<'_> {
    pub(crate) fn path(&self) -> &[String] {
        match self {
            Target::File(e) => &e.path,
            Target::Folder(f) => &f.path,
        }
    }

    /// Whether who sees it may change it. Photos have their album's own options.
    fn can_edit(&self) -> bool {
        match self {
            Target::File(e) => e.can_edit && edited_as(e).is_some(),
            Target::Folder(f) => {
                f.can_edit && matches!(f.place, Place::DocFolder(..) | Place::Drive(..))
            }
        }
    }
}

/// What saves a file: documents and files of the Files area can change through a link.
fn edited_as(e: &Entry) -> Option<files_edit::Target> {
    match e.kind {
        FileKind::Document => Some(files_edit::Target::Document(e.item_id)),
        FileKind::File => Some(files_edit::Target::File(e.item_id)),
        FileKind::Photo | FileKind::Inbox => None,
    }
}

/// Where an item is in Files, for who `idx` was made for.
pub(crate) fn locate<'a>(idx: &'a Index, kind: &str, item: Uuid) -> Option<Target<'a>> {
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
) -> Result<Option<(Viewer, AppSet, Index)>> {
    match members::context(db, household, user).await {
        Ok(ctx) => {
            let viewer = Viewer::of(&ctx);
            let idx = files_view::index(db, &viewer, ctx.apps).await?;
            Ok(Some((viewer, ctx.apps, idx)))
        }
        Err(Error::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

fn link_url(public_url: Option<&str>, token: &str) -> Option<String> {
    public_url.map(|u| format!("{}/s/{token}", u.trim_end_matches('/')))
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
    } else if let Some((kind, id)) = in_documents(input.document_id, input.folder_id) {
        let idx = files_view::index(db, &viewer, ctx.apps).await?;
        let t = locate(&idx, kind, id).ok_or_else(|| Error::not_found("document or folder"))?;
        (kind, id, t.path().last().cloned().unwrap_or_default())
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
    let allow_edit = input.allow_edit.unwrap_or(false);
    if allow_edit {
        check_editable(db, &viewer, ctx.apps, kind, item).await?;
    }
    share_links::check_expiry(input.expires_at)?;
    let title = share_links::name(input.name.as_deref())?;
    let password = share_links::password_hash(input.password.as_deref())?;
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
            allow_uploads, strip_location, title, allow_edit)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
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
    .bind(title)
    .bind(allow_edit)
    .execute(db)
    .await?;
    one(db, key, ctx, public_url, id).await
}

/// The kind of link and the item of a request that names something of Documents.
fn in_documents(document: Option<Uuid>, folder: Option<Uuid>) -> Option<(&'static str, Uuid)> {
    document
        .map(|id| ("document", id))
        .or(folder.map(|id| ("docfolder", id)))
}

/// Only who can change something lets others change it.
async fn check_editable(
    db: &PgPool,
    viewer: &Viewer,
    apps: AppSet,
    kind: &str,
    item: Uuid,
) -> Result<()> {
    let idx = files_view::index(db, viewer, apps).await?;
    if locate(&idx, kind, item).is_some_and(|t| t.can_edit()) {
        return Ok(());
    }
    Err(Error::validation(
        "You can't change this yourself, so a link can't either.",
    ))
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
    // A name given now is one visitors see; what was written as private goes with it.
    let (title, label) = match &input.name {
        Some(n) => (share_links::name(n.as_deref())?, None),
        None => (old.title.clone(), old.label.clone()),
    };
    let expires_at = match input.expires_at {
        Some(at) => {
            share_links::check_expiry(at)?;
            at
        }
        None => old.expires_at,
    };
    let password = match &input.password {
        Some(p) => share_links::password_hash(p.as_deref())?,
        None => old.password_hash.clone(),
    };
    let allow_download = input.allow_download.unwrap_or(old.allow_download);
    let allow_edit = input.allow_edit.unwrap_or(old.allow_edit);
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
    if allow_edit && !old.allow_edit {
        let owner = members::context(db, ctx.household_id, old.created_by).await?;
        let eyes = Viewer::of(&owner);
        check_editable(db, &eyes, owner.apps, &old.item_kind, old.item_id).await?;
    }
    let wider = share_links::wider(
        (old.expires_at, expires_at),
        old.password_hash.is_some() && input.password.is_some(),
        &[
            (old.allow_download, allow_download),
            (old.allow_edit, allow_edit),
            (old.allow_uploads, allow_uploads),
            (!old.strip_location, !strip_location),
        ],
    );
    let asks = wider
        && old.status == "active"
        && spaces::needs_approval(db, ctx.household_id, ctx.user_id).await?;
    sqlx::query(
        "UPDATE file_shares SET expires_at = $2, password_hash = $3, allow_download = $4,
                allow_uploads = $5, strip_location = $6, title = $8,
                allow_edit = $9, label = $10,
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
    .bind(title)
    .bind(allow_edit)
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

/// Whose links to list: those of one item, or all of them.
#[derive(Debug, Default, Clone, Copy)]
pub struct LinksOf<'a> {
    pub path: Option<&'a str>,
    pub album: Option<Uuid>,
    pub document: Option<Uuid>,
    pub folder: Option<Uuid>,
}

/// The member's links, or every link of the household for a manager (`all`); only the links of
/// one item when `of` names it.
pub async fn list(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    of: LinksOf<'_>,
    all: bool,
) -> Result<Vec<ShareLink>> {
    let everyone = all && is_manager(ctx);
    let mine_idx = files_view::index(db, &Viewer::of(ctx), ctx.apps).await?;
    let item: Option<(String, Uuid)> = match (
        of.path.filter(|p| !p.trim().is_empty()),
        of.album
            .map(|id| ("album", id))
            .or(in_documents(of.document, of.folder)),
    ) {
        (_, Some((kind, id))) => Some((kind.into(), id)),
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
    let mut indexes: HashMap<Uuid, Option<(Viewer, AppSet, Index)>> = HashMap::new();
    let mut names: HashMap<Uuid, String> = HashMap::new();
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        if let std::collections::hash_map::Entry::Vacant(slot) = indexes.entry(r.created_by) {
            slot.insert(creator_index(db, r.household_id, r.created_by).await?);
            names.insert(r.created_by, member_name(db, r.created_by).await?);
        }
        let theirs = indexes
            .get(&r.created_by)
            .and_then(Option::as_ref)
            .and_then(|(_, _, idx)| locate(idx, &r.item_kind, r.item_id));
        let alive = theirs.is_some();
        let editable = theirs.is_some_and(|t| match &t {
            Target::Folder(f) if r.item_kind == "album" => f.can_edit,
            t => t.can_edit(),
        });
        let here = locate(mine_idx, &r.item_kind, r.item_id);
        let token = String::from_utf8(key.open(&r.token_sealed)?).map_err(Error::internal)?;
        let item_name = here
            .as_ref()
            .and_then(|t| t.path().last().cloned())
            .unwrap_or_else(|| r.name.clone());
        out.push(ShareLink {
            id: r.id,
            status: status_of(&r, alive).into(),
            path: here.as_ref().map(|t| t.path().join("/")),
            folder: matches!(r.item_kind.as_str(), "album" | "docfolder" | "drive"),
            album_id: (r.item_kind == "album").then_some(r.item_id),
            document_id: (r.item_kind == "document").then_some(r.item_id),
            folder_id: (r.item_kind == "docfolder").then_some(r.item_id),
            url: link_url(public_url, &token),
            token,
            name: r.title.or(r.label).unwrap_or_else(|| item_name.clone()),
            item_name,
            expires_at: r.expires_at,
            has_password: r.password_hash.is_some(),
            allow_download: r.allow_download,
            allow_edit: r.allow_edit,
            allow_uploads: r.allow_uploads,
            strip_location: r.strip_location,
            views: r.views,
            last_viewed_at: r.last_viewed_at,
            created_at: r.created_at,
            created_by: r.created_by,
            created_by_name: names.get(&r.created_by).cloned().unwrap_or_default(),
            mine: r.created_by == ctx.user_id,
            editable,
        });
    }
    Ok(out)
}

fn status_of(r: &Row, alive: bool) -> &'static str {
    share_links::status(&r.status, r.revoked_at, r.expires_at, alive)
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

/// Delete a link that doesn't work any more (its creator, or a manager). Photos its visitors sent
/// still wait in their album.
pub async fn forget(db: &PgPool, key: &ServerKey, ctx: &AuthContext, id: Uuid) -> Result<()> {
    let links = list(db, key, ctx, None, LinksOf::default(), true).await?;
    let link = links
        .iter()
        .find(|l| l.id == id)
        .ok_or_else(|| Error::not_found("link"))?;
    share_links::check_over(&link.status)?;
    sqlx::query("DELETE FROM file_shares WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(ctx.household_id)
        .execute(db)
        .await?;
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
    /// The link's name, else the item's; empty while locked.
    pub name: String,
    pub folder: bool,
    pub allow_download: bool,
    /// Visitors may change the files: the link says so, and its creator still can.
    pub allow_edit: bool,
    pub expires_at: Option<DateTime<Utc>>,
    /// A password is needed and the visitor hasn't given it.
    pub locked: bool,
    /// The item's path in `index`.
    pub root: Vec<String>,
    /// The creator's eyes, and what they see.
    pub viewer: Viewer,
    apps: AppSet,
    pub index: Index,
}

async fn row_of(db: &PgPool, token: &str) -> Result<Row> {
    let r: Option<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM file_shares WHERE token_hash = $1"
    ))
    .bind(auth::hash_token(token))
    .fetch_optional(db)
    .await?;
    r.filter(|r| status_of(r, true) == "active")
        .ok_or_else(gone)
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
    share_links::grant(&r.token_hash, r.password_hash.as_deref())
        .is_some_and(|want| grant != Some(want.as_str()))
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
    let locked = is_locked(&r, grant);
    let viewer = Viewer::of(&ctx);
    let a = match photos::album(db, &viewer, r.item_id).await {
        Ok(a) => a,
        Err(Error::NotFound(_)) => return Err(gone()),
        Err(e) => return Err(e),
    };
    Ok(Visit::Album(Box::new(OpenedAlbum {
        name: shown_name(&r, a.name, locked),
        allow_download: r.allow_download,
        allow_uploads: r.allow_uploads && viewer.can_edit(a.space_id),
        expires_at: r.expires_at,
        locked,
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

/// What visitors call the link. While it is locked it says nothing, not even that. A `label` was
/// written as private, so it never shows.
fn shown_name(r: &Row, item: String, locked: bool) -> String {
    if locked {
        String::new()
    } else {
        r.title.clone().unwrap_or(item)
    }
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
    let (viewer, apps, index) = creator_index(db, r.household_id, r.created_by)
        .await?
        .ok_or_else(gone)?;
    let target = locate(&index, &r.item_kind, r.item_id).ok_or_else(gone)?;
    let allow_edit = r.allow_edit && target.can_edit();
    let root = target.path().to_vec();
    let locked = is_locked(&r, grant);
    let item = root.last().cloned().unwrap_or_else(|| r.name.clone());
    Ok(Opened {
        id: r.id,
        household_id: r.household_id,
        name: shown_name(&r, item, locked),
        folder: matches!(r.item_kind.as_str(), "docfolder" | "drive"),
        allow_download: r.allow_download,
        allow_edit,
        expires_at: r.expires_at,
        locked,
        root,
        viewer,
        apps,
        index,
    })
}

/// Check a link's password; the answer is the grant to send with every request.
pub async fn unlock(db: &PgPool, token: &str, password: &str) -> Result<String> {
    let r = row_of(db, token).await?;
    share_links::unlock(r.id, &r.token_hash, r.password_hash.as_deref(), password)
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

    fn require_edit(&self) -> Result<()> {
        self.require_unlocked()?;
        if self.allow_edit {
            Ok(())
        } else {
            Err(Error::Forbidden(
                "This link doesn't let you change files.".into(),
            ))
        }
    }

    /// What saves the file at `rel`, for visitors who may change it.
    pub fn editable(&self, rel: &str) -> Result<files_edit::Target> {
        self.require_edit()?;
        edited_as(self.file(rel)?).ok_or_else(|| Error::not_found("file"))
    }

    /// A file inside the shared folder, which visitors may rename or delete. A link to one file
    /// lets them edit it, never take it away.
    fn inside(&self, rel: &str) -> Result<String> {
        self.editable(rel)?;
        if !self.folder {
            return Err(Error::Forbidden(
                "This link only lets you change what is in the file.".into(),
            ));
        }
        Ok(self.file(rel)?.path_string())
    }

    /// The folder at `rel` that takes a visitor's file, before its bytes are read.
    pub fn takes_files(&self, rel: &str) -> Result<String> {
        self.require_edit()?;
        let full = self.resolve(rel)?;
        if !self.folder || self.index.folder(&full).is_none() {
            return Err(Error::not_found("folder"));
        }
        if files_view::under(&self.index.entries, &self.root).len() >= MAX_FILES {
            return Err(Error::validation("This folder is full."));
        }
        Ok(full.join("/"))
    }

    fn ops<'a>(&'a self, db: &'a PgPool, storage: &'a Stores) -> files_ops::Ctx<'a> {
        files_ops::Ctx {
            db,
            storage,
            viewer: &self.viewer,
            apps: self.apps,
        }
    }

    /// Add a file to the folder at `rel`; a name already there gets a number. Answers its path
    /// inside the link.
    pub async fn add(
        &self,
        db: &PgPool,
        storage: &Stores,
        rel: &str,
        filename: &str,
        mime: Option<&str>,
        bytes: bytes::Bytes,
    ) -> Result<String> {
        let folder = self.takes_files(rel)?;
        // One name: a path would make folders.
        let name = files_ops::check_name(filename)?;
        let conflict = files_ops::Conflict::KeepBoth;
        let c = self.ops(db, storage);
        let to = files_ops::upload(&c, &folder, &name, mime, bytes, conflict)
            .await?
            .and_then(|d| d.to)
            .ok_or_else(|| Error::not_found("file"))?;
        self.log("added");
        Ok(self.relative(&files_view::split_path(&to)?))
    }

    /// Rename a file of the shared folder.
    pub async fn rename(&self, db: &PgPool, storage: &Stores, rel: &str, name: &str) -> Result<()> {
        let path = self.inside(rel)?;
        files_ops::rename(&self.ops(db, storage), &path, name).await?;
        self.log("renamed");
        Ok(())
    }

    /// Put a file of the shared folder in the Trash of its space.
    pub async fn remove(&self, db: &PgPool, storage: &Stores, rel: &str) -> Result<()> {
        let path = self.inside(rel)?;
        files_ops::delete(&self.ops(db, storage), &[path]).await?;
        self.log("deleted");
        Ok(())
    }

    /// The content of the file at `rel` was replaced.
    pub fn saved(&self, saved: Saved) -> Saved {
        self.log("changed");
        saved
    }

    /// Keep that a visitor changed something: which link and what they did, never the content.
    fn log(&self, what: &str) {
        homy_logs::Entry::new(
            homy_logs::Level::Info,
            "files.link_changed",
            format!("a visitor {what} a file"),
        )
        .with("link", self.id.to_string())
        .record();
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
            title: None,
            label: None,
            token_hash: vec![1, 2, 3],
            token_sealed: vec![],
            expires_at: None,
            password_hash: password.map(String::from),
            allow_download: true,
            allow_edit: false,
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
    fn a_private_name_never_shows() {
        let mut r = row(None);
        r.label = Some("Private".into());
        assert_eq!(shown_name(&r, "Plans".into(), false), "Plans");
        r.title = Some("For the architect".into());
        assert_eq!(shown_name(&r, "Plans".into(), false), "For the architect");
        assert_eq!(shown_name(&r, "Plans".into(), true), "");
    }
}
