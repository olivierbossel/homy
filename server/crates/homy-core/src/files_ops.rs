//! Changes made through Files: new folders, renames, moves and copies, uploads, the Trash, and
//! ZIP archives.
//!
//! Every operation names things by their Files path (see [`crate::files_view`]) and does what
//! the folder it lands in stands for: a file put in an album becomes a photo, in Documents a
//! document, in the Files area a plain file. Within an app, moves are the app's own (a document
//! changes folder, a photo its album). A copy is an independent item sharing the stored bytes.
//!
//! Deleting puts things in the Trash: Files-area items are marked, photos and documents become
//! trashed Files-area items that remember what they were, so Restore brings them back where they
//! were. The Trash is purged after [`TRASH_DAYS`] days.

use crate::apps::AppSet;
use crate::files_view::{self, Entry, FileKind, Folder, Index, Place};
use crate::spaces::{self, Space, Viewer};
use crate::storage::place;
use crate::{Error, Result, Stores, documents, files, files_edit, new_id, photos};
use bytes::Bytes;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashSet;
use std::time::Duration;
use utoipa::ToSchema;
use uuid::Uuid;

/// Days an item stays in the Trash.
pub const TRASH_DAYS: i64 = 30;
/// The most a ZIP may hold once extracted, and the most Files packs into one.
pub const ZIP_MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// What the operations need.
pub struct Ctx<'a> {
    pub db: &'a PgPool,
    pub storage: &'a Stores,
    pub viewer: &'a Viewer,
    pub apps: AppSet,
}

/// What to do when a name is already taken in the target folder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Conflict {
    /// Do nothing and list the clashes, so the member chooses.
    #[default]
    Ask,
    /// Keep both: the new one gets ` (2)`.
    KeepBoth,
    /// Put the one already there in the Trash.
    Replace,
    /// Leave that item out.
    Skip,
}

/// One thing an operation did, so the client can show it and undo it.
#[derive(Debug, Clone, Default, Serialize, ToSchema)]
pub struct Done {
    /// Where it was (`null` for something new).
    pub from: Option<String>,
    /// Where it is now (`null` once in the Trash).
    pub to: Option<String>,
    /// The Trash items it became, for Restore.
    pub trash_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Default, Serialize, ToSchema)]
pub struct Outcome {
    pub done: Vec<Done>,
    /// Names already taken in the target folder; nothing was done (with `conflict: ask`).
    pub conflicts: Vec<String>,
    /// Paths left out (`conflict: skip`, or already there).
    pub skipped: Vec<String>,
}

/// Something made or moved, found again by path once everything is done.
#[derive(Debug, Clone, Copy)]
enum Made {
    File(FileKind, Uuid),
    Folder(Place),
}

/// What a path names.
enum Item<'a> {
    File(&'a Entry),
    Folder(&'a Folder),
}

impl Item<'_> {
    fn path(&self) -> String {
        match self {
            Item::File(e) => e.path_string(),
            Item::Folder(f) => f.path_string(),
        }
    }
    fn name(&self) -> &str {
        match self {
            Item::File(e) => e.name(),
            Item::Folder(f) => f.name(),
        }
    }
}

fn find<'a>(idx: &'a Index, path: &str) -> Result<Item<'a>> {
    let p = files_view::split_path(path)?;
    if p.is_empty() {
        return Err(Error::validation("That's the top of Files."));
    }
    if let Some(e) = idx.file(&p) {
        return Ok(Item::File(e));
    }
    idx.folder(&p)
        .map(Item::Folder)
        .ok_or_else(|| Error::not_found("file or folder"))
}

fn target<'a>(idx: &'a Index, path: &str) -> Result<&'a Folder> {
    let p = files_view::split_path(path)?;
    let f = idx.folder(&p).ok_or_else(|| Error::not_found("folder"))?;
    if !f.place.holds_files() {
        return Err(Error::validation(match f.place {
            Place::Inbox(_) => "The Inbox only receives files.",
            _ => "Open Photos, Documents or Files first: a space holds only those.",
        }));
    }
    if !f.can_edit {
        return Err(read_only());
    }
    Ok(f)
}

fn read_only() -> Error {
    Error::Forbidden("you can only read this space".into())
}

/// A name for a file or folder: one path segment.
pub fn check_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() || n == "." || n == ".." || n.contains('/') || n.contains('\\') {
        return Err(Error::validation("That name can't be used."));
    }
    if n.chars().count() > 200 {
        return Err(Error::validation("That name is too long."));
    }
    Ok(n.to_string())
}

/// Names right inside a folder, lower-cased.
fn names_in(idx: &Index, folder: &[String]) -> HashSet<String> {
    let mut out: HashSet<String> = idx
        .children(folder)
        .into_iter()
        .map(|f| f.name().to_lowercase())
        .collect();
    out.extend(
        idx.entries
            .iter()
            .filter(|e| e.folder() == folder)
            .map(|e| e.name().to_lowercase()),
    );
    out
}

/// `name`, or `name (2)`, `name (3)`… until it is free.
fn free_name(taken: &HashSet<String>, name: &str) -> String {
    let mut n = 1;
    loop {
        let c = crate::storage::layout::with_suffix(name, n);
        if !taken.contains(&c.to_lowercase()) {
            return c;
        }
        n += 1;
    }
}

/// The space a Files-area item may go to: one the member edits, and not one a guardian must
/// share things to for them.
async fn drive_space(c: &Ctx<'_>, space: Uuid) -> Result<()> {
    c.viewer.require_edit(space)?;
    let (_, awaiting) = spaces::place(c.db, c.viewer, Space::Id(space)).await?;
    if awaiting.is_some() {
        return Err(Error::Forbidden(
            "A guardian puts your files in this space for you.".into(),
        ));
    }
    Ok(())
}

async fn index(c: &Ctx<'_>) -> Result<Index> {
    files_view::index(c.db, c.viewer, c.apps).await
}

async fn resolve(
    c: &Ctx<'_>,
    made: Vec<(Option<String>, Option<Made>, Vec<Uuid>)>,
) -> Result<Vec<Done>> {
    let idx = index(c).await?;
    Ok(made
        .into_iter()
        .map(|(from, m, trash_ids)| Done {
            from,
            to: m.and_then(|m| match m {
                Made::File(k, id) => idx.path_of_item(k, id).map(Entry::path_string),
                Made::Folder(p) => idx.path_of(p).map(Folder::path_string),
            }),
            trash_ids,
        })
        .collect())
}

// ---------------------------------------------------------------- new folders and renames

/// A new folder in `parent`: a Files folder, a Documents folder or an album.
pub async fn mkdir(c: &Ctx<'_>, parent: &str, name: &str) -> Result<Outcome> {
    let idx = index(c).await?;
    let t = target(&idx, parent)?;
    let name = check_name(name)?;
    if names_in(&idx, &t.path).contains(&name.to_lowercase()) {
        return Err(Error::Conflict(
            "Something with that name is already there.".into(),
        ));
    }
    let place = make_folder(c, t.place, &name).await?;
    Ok(Outcome {
        done: resolve(c, vec![(None, Some(Made::Folder(place)), vec![])]).await?,
        ..Default::default()
    })
}

async fn make_folder(c: &Ctx<'_>, parent: Place, name: &str) -> Result<Place> {
    match parent {
        Place::Files(space) | Place::Drive(_, space) => {
            drive_space(c, space).await?;
            let parent_id = match parent {
                Place::Drive(id, _) => Some(id),
                _ => None,
            };
            let id = new_id();
            sqlx::query(
                "INSERT INTO drive_folders (id, household_id, space_id, parent_id, name, created_by)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(id)
            .bind(c.viewer.household_id)
            .bind(space)
            .bind(parent_id)
            .bind(name)
            .bind(c.viewer.user_id)
            .execute(c.db)
            .await?;
            Ok(Place::Drive(id, space))
        }
        Place::Documents(space) | Place::DocFolder(_, space) => {
            let parent_id = match parent {
                Place::DocFolder(id, _) => Some(id),
                _ => None,
            };
            let f = documents::create_folder(
                c.db,
                c.viewer,
                documents::NewFolder {
                    name: name.into(),
                    parent_id,
                    space: Some(Space::Id(space)),
                },
            )
            .await?;
            Ok(Place::DocFolder(f.id, space))
        }
        Place::Photos(space) | Place::Date(space) | Place::Album(_, space) => {
            let parent_id = match parent {
                Place::Album(id, _) => Some(id),
                _ => None,
            };
            let a = photos::create_album(
                c.db,
                c.viewer,
                photos::NewAlbum {
                    name: name.into(),
                    parent_id,
                    space: Some(Space::Id(space)),
                },
            )
            .await?;
            Ok(Place::Album(a.id, space))
        }
        _ => Err(Error::validation("A folder can't be made here.")),
    }
}

/// Rename a file or folder. Photos and Inbox files keep the name they came with.
pub async fn rename(c: &Ctx<'_>, path: &str, name: &str) -> Result<Outcome> {
    let idx = index(c).await?;
    let item = find(&idx, path)?;
    let name = check_name(name)?;
    let from = item.path();
    let parent: Vec<String> = files_view::split_path(&from)?
        .split_last()
        .map(|(_, p)| p.to_vec())
        .unwrap_or_default();
    let mut taken = names_in(&idx, &parent);
    taken.remove(&item.name().to_lowercase());
    if taken.contains(&name.to_lowercase()) {
        return Err(Error::Conflict(
            "Something with that name is already there.".into(),
        ));
    }
    let made = match item {
        Item::File(e) => {
            if !e.can_edit {
                return Err(read_only());
            }
            match e.kind {
                FileKind::File => {
                    sqlx::query("UPDATE drive_files SET name = $2 WHERE id = $1")
                        .bind(e.item_id)
                        .bind(&name)
                        .execute(c.db)
                        .await?;
                    place::queue(c.db, c.viewer.household_id, &[e.file_id], Duration::ZERO).await?;
                }
                FileKind::Document => {
                    documents::update(
                        c.db,
                        c.viewer,
                        e.item_id,
                        documents::UpdateDocument {
                            title: Some(title_of(&name, e.name())),
                            ..Default::default()
                        },
                    )
                    .await?;
                }
                FileKind::Photo | FileKind::Inbox => {
                    return Err(Error::validation(
                        "Photos and Inbox files keep the name they came with.",
                    ));
                }
            }
            Made::File(e.kind, e.item_id)
        }
        Item::Folder(f) => {
            if !f.can_edit {
                return Err(read_only());
            }
            match f.place {
                Place::Drive(id, _) => {
                    sqlx::query("UPDATE drive_folders SET name = $2 WHERE id = $1")
                        .bind(id)
                        .bind(&name)
                        .execute(c.db)
                        .await?;
                    requeue_drive(c, id).await?;
                }
                Place::DocFolder(id, _) => {
                    documents::update_folder(
                        c.db,
                        c.viewer,
                        id,
                        documents::UpdateFolder {
                            name: Some(name.clone()),
                            parent_id: None,
                        },
                    )
                    .await?;
                }
                Place::Album(id, _) => {
                    photos::update_album(
                        c.db,
                        c.viewer,
                        id,
                        photos::UpdateAlbum {
                            name: Some(name.clone()),
                            space: None,
                            parent_id: None,
                        },
                    )
                    .await?;
                }
                _ => return Err(Error::validation("This folder keeps its name.")),
            }
            Made::Folder(f.place)
        }
    };
    Ok(Outcome {
        done: resolve(c, vec![(Some(from), Some(made), vec![])]).await?,
        ..Default::default()
    })
}

/// A document's title from a file name: without the extension it already has.
fn title_of(name: &str, old: &str) -> String {
    let ext = files_view::extension(old);
    if !ext.is_empty() && name.to_lowercase().ends_with(&ext) && name.len() > ext.len() {
        name[..name.len() - ext.len()].to_string()
    } else {
        name.to_string()
    }
}

/// Place every file of a Files folder (and its sub-folders) again on connected storages.
async fn requeue_drive(c: &Ctx<'_>, folder: Uuid) -> Result<()> {
    let ids: Vec<Uuid> = sqlx::query_scalar(&format!(
        "{SUBTREE} SELECT d.file_id FROM drive_files d JOIN sub ON d.folder_id = sub.id"
    ))
    .bind(folder)
    .fetch_all(c.db)
    .await?;
    place::queue(c.db, c.viewer.household_id, &ids, Duration::ZERO).await
}

/// A Files folder and every folder in it (`$1`), as `sub(id)`.
const SUBTREE: &str = "WITH RECURSIVE sub AS (
        SELECT id FROM drive_folders WHERE id = $1
        UNION ALL SELECT f.id FROM drive_folders f JOIN sub ON f.parent_id = sub.id
    )";

// ---------------------------------------------------------------- moves and copies

/// Move or copy `sources` into the folder at `target`.
pub async fn transfer(
    c: &Ctx<'_>,
    sources: &[String],
    target_path: &str,
    copy: bool,
    conflict: Conflict,
) -> Result<Outcome> {
    if sources.is_empty() {
        return Err(Error::validation("Nothing to move."));
    }
    let idx = index(c).await?;
    let t = target(&idx, target_path)?;
    let taken = names_in(&idx, &t.path);
    let mut out = Outcome::default();
    let mut plan: Vec<(Item, String, bool)> = Vec::new();
    let mut names = taken.clone();
    for src in sources {
        let item = find(&idx, src)?;
        let path = files_view::split_path(&item.path())?;
        let here = path[..path.len() - 1] == t.path[..];
        if !copy && here {
            out.skipped.push(item.path());
            continue;
        }
        if let Item::Folder(f) = &item
            && t.path.len() >= f.path.len()
            && t.path[..f.path.len()] == f.path[..]
        {
            return Err(Error::validation("A folder can't go inside itself."));
        }
        let name = item.name().to_string();
        let clash = names.contains(&name.to_lowercase());
        let mut replace = false;
        if clash {
            match conflict {
                Conflict::Ask if !here => {
                    out.conflicts.push(name);
                    continue;
                }
                Conflict::Skip if !here => {
                    out.skipped.push(item.path());
                    continue;
                }
                Conflict::Replace if !here => replace = true,
                _ => {}
            }
        }
        let name = if clash && !replace {
            free_name(&names, &name)
        } else {
            name
        };
        names.insert(name.to_lowercase());
        plan.push((item, name, replace));
    }
    if !out.conflicts.is_empty() {
        return Ok(Outcome {
            conflicts: out.conflicts,
            ..Default::default()
        });
    }
    let mut made = Vec::new();
    for (item, name, replace) in plan {
        if replace {
            let mut there = t.path.clone();
            there.push(name.clone());
            let old = idx
                .file(&there)
                .map(Entry::path_string)
                .or_else(|| {
                    // Names ignore case: find the one it clashes with.
                    names_in_exact(&idx, &t.path, &name)
                })
                .unwrap_or_else(|| there.join("/"));
            let trashed = delete_one(c, &idx, &old).await?;
            made.push((Some(old), None, trashed));
        }
        let from = item.path();
        let m = match item {
            Item::File(e) => put_file(c, e, t.place, &name, copy).await?,
            Item::Folder(f) => put_folder(c, &idx, f, t.place, &name, copy).await?,
        };
        made.push((if copy { None } else { Some(from) }, Some(m), vec![]));
    }
    out.done = resolve(c, made).await?;
    Ok(out)
}

fn names_in_exact(idx: &Index, folder: &[String], name: &str) -> Option<String> {
    let lower = name.to_lowercase();
    idx.entries
        .iter()
        .find(|e| e.folder() == folder && e.name().to_lowercase() == lower)
        .map(Entry::path_string)
        .or_else(|| {
            idx.children(folder)
                .into_iter()
                .find(|f| f.name().to_lowercase() == lower)
                .map(Folder::path_string)
        })
}

/// An item moved to another space is shared with who sees it there.
async fn tell(c: &Ctx<'_>, item: (&str, Uuid), from: Uuid, to: Uuid) {
    if let Some(by) = c.viewer.user_id {
        crate::inbox::notices::shared(c.db, c.viewer.household_id, by, &[], item, from, to).await;
    }
}

/// A file's bytes.
async fn bytes_of(c: &Ctx<'_>, e: &Entry) -> Result<(Bytes, String)> {
    let f = files::content(c.db, c.storage, c.viewer.household_id, e.file_id).await?;
    Ok((f.bytes, f.mime))
}

/// Put a file in a folder; with `copy`, leave the original where it is.
async fn put_file(c: &Ctx<'_>, e: &Entry, to: Place, name: &str, copy: bool) -> Result<Made> {
    if !copy && !e.can_edit {
        return Err(read_only());
    }
    if !copy && e.companion {
        return Err(Error::validation(
            "The motion of a Live Photo goes wherever its photo goes.",
        ));
    }
    let space = to
        .space()
        .ok_or_else(|| Error::validation("Nothing can go here."))?;
    match (e.kind, to) {
        // Within the Files area.
        (FileKind::File, Place::Files(_) | Place::Drive(..)) if !copy => {
            drive_space(c, space).await?;
            let folder = drive_folder(to);
            sqlx::query(
                "UPDATE drive_files SET folder_id = $2, space_id = $3, name = $4 WHERE id = $1",
            )
            .bind(e.item_id)
            .bind(folder)
            .bind(space)
            .bind(name)
            .execute(c.db)
            .await?;
            sqlx::query("UPDATE files SET space_id = $2 WHERE id = $1")
                .bind(e.file_id)
                .bind(space)
                .execute(c.db)
                .await?;
            place::queue(c.db, c.viewer.household_id, &[e.file_id], Duration::ZERO).await?;
            tell(c, ("file", e.item_id), e.space_id, space).await;
            Ok(Made::File(FileKind::File, e.item_id))
        }
        // A photo, a document or an Inbox file moved to the Files area keeps its stored file.
        (_, Place::Files(_) | Place::Drive(..)) if !copy => {
            drive_space(c, space).await?;
            let file_id = adopt(c, e).await?;
            let id = insert_drive(c, space, drive_folder(to), file_id, name, None, false).await?;
            Ok(Made::File(FileKind::File, id))
        }
        (_, Place::Files(_) | Place::Drive(..)) => {
            drive_space(c, space).await?;
            let (bytes, mime) = bytes_of(c, e).await?;
            let id = store_drive(c, space, drive_folder(to), name, &mime, bytes).await?;
            Ok(Made::File(FileKind::File, id))
        }
        // Documents.
        (FileKind::Document, Place::Documents(_) | Place::DocFolder(..)) if !copy => {
            documents::update(
                c.db,
                c.viewer,
                e.item_id,
                documents::UpdateDocument {
                    title: (name != e.name()).then(|| title_of(name, e.name())),
                    folder_id: Some(doc_folder(to)),
                    space: (space != e.space_id).then_some(Space::Id(space)),
                    ..Default::default()
                },
            )
            .await?;
            tell(c, ("document", e.item_id), e.space_id, space).await;
            Ok(Made::File(FileKind::Document, e.item_id))
        }
        (_, Place::Documents(_) | Place::DocFolder(..)) => {
            let (bytes, mime) = bytes_of(c, e).await?;
            let doc = documents::upload(
                c.db,
                c.storage,
                c.viewer,
                documents::NewDocument {
                    filename: name.to_string(),
                    mime: Some(mime),
                    bytes,
                    title: Some(documents::title_from_filename(name)),
                    folder_id: doc_folder(to),
                    space: Some(Space::Id(space)),
                    ..Default::default()
                },
            )
            .await?;
            if !copy {
                files_edit::follow(c.db, e.file_id, files_edit::Target::Document(doc.id)).await?;
                remove(c, e).await?;
            }
            Ok(Made::File(FileKind::Document, doc.id))
        }
        // Photos.
        (FileKind::Photo, Place::Album(..) | Place::Photos(_) | Place::Date(_)) => {
            let album = match to {
                Place::Album(a, _) => Some(a),
                _ => None,
            };
            if copy {
                match album {
                    // A photo copied into an album is in that album too.
                    Some(a) => {
                        photos::add_to_album(
                            c.db,
                            c.viewer,
                            a,
                            photos::AlbumPhotos {
                                photo_ids: vec![e.item_id],
                            },
                        )
                        .await?;
                        return Ok(Made::File(FileKind::Photo, e.item_id));
                    }
                    None => {
                        let (bytes, mime) = bytes_of(c, e).await?;
                        let p = upload_photo(c, space, None, e.name(), mime, bytes).await?;
                        return Ok(Made::File(FileKind::Photo, p));
                    }
                }
            }
            if space != e.space_id {
                photos::update(
                    c.db,
                    c.viewer,
                    e.item_id,
                    photos::UpdatePhoto {
                        space: Some(Space::Id(space)),
                    },
                )
                .await?;
                tell(c, ("photo", e.item_id), e.space_id, space).await;
            }
            photos::file_photos(
                c.db,
                c.viewer,
                photos::FilePhotos {
                    photo_ids: vec![e.item_id],
                    album_id: album,
                    pattern: None,
                },
            )
            .await?;
            Ok(Made::File(FileKind::Photo, e.item_id))
        }
        (_, Place::Album(..) | Place::Photos(_) | Place::Date(_)) => {
            if !photos::accepts(&e.mime) {
                return Err(Error::validation(format!(
                    "{} isn't a photo or a video: put it in Documents or Files.",
                    e.name()
                )));
            }
            let album = match to {
                Place::Album(a, _) => Some(a),
                _ => None,
            };
            let (bytes, mime) = bytes_of(c, e).await?;
            let p = upload_photo(c, space, album, name, mime, bytes).await?;
            if !copy {
                files_edit::follow(c.db, e.file_id, files_edit::Target::Photo(p)).await?;
                remove(c, e).await?;
            }
            Ok(Made::File(FileKind::Photo, p))
        }
        _ => Err(Error::validation("Nothing can go here.")),
    }
}

fn drive_folder(p: Place) -> Option<Uuid> {
    match p {
        Place::Drive(id, _) => Some(id),
        _ => None,
    }
}

fn doc_folder(p: Place) -> Option<Uuid> {
    match p {
        Place::DocFolder(id, _) => Some(id),
        _ => None,
    }
}

async fn upload_photo(
    c: &Ctx<'_>,
    space: Uuid,
    album: Option<Uuid>,
    name: &str,
    mime: String,
    bytes: Bytes,
) -> Result<Uuid> {
    let p = photos::upload(
        c.db,
        c.storage,
        c.viewer,
        photos::NewPhoto {
            filename: name.to_string(),
            mime: Some(mime),
            bytes,
            space: Some(Space::Id(space)),
        },
    )
    .await?;
    if album.is_some() {
        photos::file_photos(
            c.db,
            c.viewer,
            photos::FilePhotos {
                photo_ids: vec![p.id],
                album_id: album,
                pattern: None,
            },
        )
        .await?;
    }
    Ok(p.id)
}

/// Store bytes as a Files-area file.
async fn store_drive(
    c: &Ctx<'_>,
    space: Uuid,
    folder: Option<Uuid>,
    name: &str,
    mime: &str,
    bytes: Bytes,
) -> Result<Uuid> {
    let file_id = files::store(
        c.db,
        c.storage,
        c.viewer.household_id,
        c.viewer.user_id,
        space,
        name,
        Some(mime),
        bytes,
    )
    .await?;
    insert_drive(c, space, folder, file_id, name, None, false).await
}

async fn insert_drive(
    c: &Ctx<'_>,
    space: Uuid,
    folder: Option<Uuid>,
    file_id: Uuid,
    name: &str,
    origin: Option<Value>,
    trashed: bool,
) -> Result<Uuid> {
    let id = new_id();
    sqlx::query(
        "INSERT INTO drive_files (id, household_id, space_id, folder_id, file_id, name, created_by,
                                  origin, deleted_at, deleted_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8,
                 CASE WHEN $9 THEN now() END, CASE WHEN $9 THEN $7 END)",
    )
    .bind(id)
    .bind(c.viewer.household_id)
    .bind(space)
    .bind(folder)
    .bind(file_id)
    .bind(name)
    .bind(c.viewer.user_id)
    .bind(origin)
    .bind(trashed)
    .execute(c.db)
    .await?;
    sqlx::query("UPDATE files SET space_id = $2 WHERE id = $1")
        .bind(file_id)
        .bind(space)
        .execute(c.db)
        .await?;
    place::queue(c.db, c.viewer.household_id, &[file_id], Duration::ZERO).await?;
    Ok(id)
}

/// Take a photo's, a document's or an Inbox item's stored file away from it, and remove the item
/// (its other files, such as thumbnails, go). Returns the file.
async fn adopt(c: &Ctx<'_>, e: &Entry) -> Result<Uuid> {
    let hid = c.viewer.household_id;
    match e.kind {
        FileKind::Photo => {
            spaces::editable_space(c.db, c.viewer, "photos", e.item_id).await?;
            type Row = (Uuid, Option<Uuid>, Option<Uuid>, Option<Uuid>, Option<Uuid>);
            let (file, thumb, preview, motion, video): Row = sqlx::query_as(
                "DELETE FROM photos WHERE id = $1 AND household_id = $2
                 RETURNING file_id, thumb_file_id, preview_file_id, motion_file_id, video_file_id",
            )
            .bind(e.item_id)
            .bind(hid)
            .fetch_optional(c.db)
            .await?
            .ok_or_else(|| Error::not_found("photo"))?;
            for derived in [thumb, preview, motion, video].into_iter().flatten() {
                files::release(c.db, c.storage, derived).await?;
            }
            Ok(file)
        }
        FileKind::Document => {
            spaces::editable_space(c.db, c.viewer, "documents", e.item_id).await?;
            sqlx::query_scalar(
                "DELETE FROM documents WHERE id = $1 AND household_id = $2 RETURNING file_id",
            )
            .bind(e.item_id)
            .bind(hid)
            .fetch_optional(c.db)
            .await?
            .ok_or_else(|| Error::not_found("document"))
        }
        FileKind::Inbox => {
            spaces::editable_space(c.db, c.viewer, "inbox_items", e.item_id).await?;
            sqlx::query_scalar(
                "DELETE FROM inbox_items WHERE id = $1 AND household_id = $2 RETURNING file_id",
            )
            .bind(e.item_id)
            .bind(hid)
            .fetch_optional(c.db)
            .await?
            .ok_or_else(|| Error::not_found("inbox item"))
        }
        FileKind::File => Ok(e.file_id),
    }
}

/// Remove a file for good once it has been put elsewhere.
async fn remove(c: &Ctx<'_>, e: &Entry) -> Result<()> {
    match e.kind {
        FileKind::Photo => photos::delete(c.db, c.storage, c.viewer, e.item_id).await,
        FileKind::Document => documents::delete(c.db, c.storage, c.viewer, e.item_id).await,
        FileKind::Inbox => crate::inbox::delete(c.db, c.storage, c.viewer, e.item_id).await,
        FileKind::File => {
            c.viewer.require_edit(e.space_id)?;
            sqlx::query("DELETE FROM drive_files WHERE id = $1 AND household_id = $2")
                .bind(e.item_id)
                .bind(c.viewer.household_id)
                .execute(c.db)
                .await?;
            files::release(c.db, c.storage, e.file_id).await
        }
    }
}

/// Put a folder in another one.
async fn put_folder(
    c: &Ctx<'_>,
    idx: &Index,
    f: &Folder,
    to: Place,
    name: &str,
    copy: bool,
) -> Result<Made> {
    if !copy && !f.can_edit {
        return Err(read_only());
    }
    let space = to
        .space()
        .ok_or_else(|| Error::validation("Nothing can go here."))?;
    // Moves the app makes itself.
    if !copy {
        match (f.place, to) {
            (Place::Drive(id, from_space), Place::Files(_) | Place::Drive(..)) => {
                drive_space(c, space).await?;
                sqlx::query(
                    "UPDATE drive_folders SET parent_id = $2, name = $3, space_id = $4 WHERE id = $1",
                )
                .bind(id)
                .bind(drive_folder(to))
                .bind(name)
                .bind(space)
                .execute(c.db)
                .await?;
                if from_space != space {
                    sqlx::query(&format!(
                        "{SUBTREE} UPDATE drive_folders SET space_id = $2 WHERE id IN (SELECT id FROM sub)"
                    ))
                    .bind(id)
                    .bind(space)
                    .execute(c.db)
                    .await?;
                    sqlx::query(&format!(
                        "{SUBTREE}, moved AS (
                             UPDATE drive_files SET space_id = $2
                             WHERE folder_id IN (SELECT id FROM sub) RETURNING file_id
                         ) UPDATE files SET space_id = $2 WHERE id IN (SELECT file_id FROM moved)"
                    ))
                    .bind(id)
                    .bind(space)
                    .execute(c.db)
                    .await?;
                }
                requeue_drive(c, id).await?;
                tell(c, ("files_folder", id), from_space, space).await;
                return Ok(Made::Folder(Place::Drive(id, space)));
            }
            (Place::DocFolder(id, s), Place::Documents(_) | Place::DocFolder(..)) if s == space => {
                documents::update_folder(
                    c.db,
                    c.viewer,
                    id,
                    documents::UpdateFolder {
                        name: (name != f.name()).then(|| name.to_string()),
                        parent_id: Some(doc_folder(to)),
                    },
                )
                .await?;
                return Ok(Made::Folder(f.place));
            }
            (Place::Album(id, s), Place::Photos(_) | Place::Date(_) | Place::Album(..))
                if s == space =>
            {
                photos::update_album(
                    c.db,
                    c.viewer,
                    id,
                    photos::UpdateAlbum {
                        name: (name != f.name()).then(|| name.to_string()),
                        space: None,
                        parent_id: Some(match to {
                            Place::Album(a, _) => Some(a),
                            _ => None,
                        }),
                    },
                )
                .await?;
                return Ok(Made::Folder(f.place));
            }
            (Place::Album(..) | Place::Date(_), _) => {
                return Err(Error::validation(
                    "Albums and months stay in Photos: copy them instead.",
                ));
            }
            (Place::Drive(..) | Place::DocFolder(..), _) => {}
            _ => {
                return Err(Error::validation(
                    "Spaces and app folders stay where they are: copy what they hold instead.",
                ));
            }
        }
    }
    // Make the folder there, then put everything in it.
    let made = make_folder(c, to, name).await?;
    copy_into(c, idx, &f.path, made, copy).await?;
    if !copy {
        match f.place {
            Place::Drive(id, _) => {
                sqlx::query("DELETE FROM drive_folders WHERE id = $1")
                    .bind(id)
                    .execute(c.db)
                    .await?;
            }
            Place::DocFolder(id, _) => documents::delete_folder(c.db, c.viewer, id).await?,
            _ => {}
        }
    }
    Ok(Made::Folder(made))
}

/// Put what the folder at `from` holds in `to`, sub-folders included.
fn copy_into<'a>(
    c: &'a Ctx<'_>,
    idx: &'a Index,
    from: &'a [String],
    to: Place,
    copy: bool,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
    Box::pin(async move {
        for e in idx
            .entries
            .iter()
            .filter(|e| e.folder() == from && !e.companion)
        {
            put_file(c, e, to, e.name(), copy).await?;
        }
        for sub in idx.children(from) {
            let made = make_folder(c, to, sub.name()).await?;
            copy_into(c, idx, &sub.path, made, copy).await?;
            if !copy {
                match sub.place {
                    Place::Drive(id, _) => {
                        sqlx::query("DELETE FROM drive_folders WHERE id = $1")
                            .bind(id)
                            .execute(c.db)
                            .await?;
                    }
                    Place::DocFolder(id, _) => documents::delete_folder(c.db, c.viewer, id).await?,
                    _ => {}
                }
            }
        }
        Ok(())
    })
}

// ---------------------------------------------------------------- uploads

/// Upload a file into the folder at `parent`, under `relative` (`a/b/name.txt` makes the folders
/// `a` and `b` when they aren't there). `None` when skipped.
pub async fn upload(
    c: &Ctx<'_>,
    parent: &str,
    relative: &str,
    mime: Option<&str>,
    bytes: Bytes,
    conflict: Conflict,
) -> Result<Option<Done>> {
    let idx = index(c).await?;
    let t = target(&idx, parent)?;
    let parts = files_view::split_path(relative)?;
    let Some((name, dirs)) = parts.split_last() else {
        return Err(Error::validation("The file needs a name."));
    };
    let name = check_name(name)?;
    let mut place = t.place;
    let mut path = t.path.clone();
    for d in dirs {
        let d = check_name(d)?;
        path.push(d.clone());
        place = match idx.folder(&path) {
            Some(f) => f.place,
            None => match existing_folder(c, place, &d).await? {
                Some(p) => p,
                None => make_folder(c, place, &d).await?,
            },
        };
    }
    let mime = files::guess_mime(&name, mime);
    let space = place
        .space()
        .ok_or_else(|| Error::validation("Nothing can go here."))?;
    let made = match place {
        Place::Files(_) | Place::Drive(..) => {
            drive_space(c, space).await?;
            let folder = drive_folder(place);
            let siblings: Vec<(Uuid, String)> = sqlx::query_as(
                "SELECT id, name FROM drive_files
                 WHERE household_id = $1 AND space_id = $2 AND folder_id IS NOT DISTINCT FROM $3
                   AND deleted_at IS NULL",
            )
            .bind(c.viewer.household_id)
            .bind(space)
            .bind(folder)
            .fetch_all(c.db)
            .await?;
            let taken: HashSet<String> = siblings.iter().map(|(_, n)| n.to_lowercase()).collect();
            let mut final_name = name.clone();
            if taken.contains(&name.to_lowercase()) {
                match conflict {
                    Conflict::Ask => {
                        return Err(Error::Conflict(format!("{name} is already there.")));
                    }
                    Conflict::Skip => return Ok(None),
                    Conflict::KeepBoth => final_name = free_name(&taken, &name),
                    Conflict::Replace => {
                        for (id, n) in &siblings {
                            if n.to_lowercase() == name.to_lowercase() {
                                trash_drive_file(c, *id).await?;
                            }
                        }
                    }
                }
            }
            Made::File(
                FileKind::File,
                store_drive(c, space, folder, &final_name, &mime, bytes).await?,
            )
        }
        Place::Documents(_) | Place::DocFolder(..) => {
            let doc = documents::upload(
                c.db,
                c.storage,
                c.viewer,
                documents::NewDocument {
                    filename: name.clone(),
                    mime: Some(mime),
                    bytes,
                    folder_id: doc_folder(place),
                    space: Some(Space::Id(space)),
                    ..Default::default()
                },
            )
            .await?;
            Made::File(FileKind::Document, doc.id)
        }
        Place::Photos(_) | Place::Album(..) | Place::Date(_) => {
            let album = match place {
                Place::Album(a, _) => Some(a),
                _ => None,
            };
            Made::File(
                FileKind::Photo,
                upload_photo(c, space, album, &name, mime, bytes).await?,
            )
        }
        _ => return Err(Error::validation("Nothing can go here.")),
    };
    if let Made::File(kind, id) = made {
        crate::files_find::touch_item(c, kind, id).await?;
    }
    Ok(resolve(c, vec![(None, Some(made), vec![])]).await?.pop())
}

/// Replace the content of the Files-area file at `path` in place (a desktop app saving over it).
/// `false` when nothing is there; refused for photos, documents and Inbox files, which change in
/// their app.
pub async fn overwrite(c: &Ctx<'_>, path: &str, mime: Option<&str>, bytes: Bytes) -> Result<bool> {
    let idx = index(c).await?;
    let p = files_view::split_path(path)?;
    let Some(e) = idx.file(&p) else {
        return Ok(false);
    };
    if !e.can_edit {
        return Err(read_only());
    }
    if e.kind != FileKind::File {
        return Err(Error::Forbidden(
            "Photos and documents can't be replaced here: change them in their app.".into(),
        ));
    }
    let name = e.name().to_string();
    let mime = files::guess_mime(&name, mime);
    files_edit::save(
        c.db,
        c.storage,
        c.viewer,
        files_edit::Target::File(e.item_id),
        files_edit::Save {
            base: None,
            filename: name,
            mime,
            bytes,
            autosave: true,
        },
    )
    .await?;
    crate::files_find::touch_item(c, FileKind::File, e.item_id).await?;
    Ok(true)
}

/// A folder named `name` right in `parent` that the index doesn't show yet (made by an earlier
/// file of the same upload).
async fn existing_folder(c: &Ctx<'_>, parent: Place, name: &str) -> Result<Option<Place>> {
    let hid = c.viewer.household_id;
    Ok(match parent {
        Place::Files(s) | Place::Drive(_, s) => sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM drive_folders WHERE household_id = $1 AND space_id = $2
               AND parent_id IS NOT DISTINCT FROM $3 AND lower(name) = lower($4)
               AND deleted_at IS NULL LIMIT 1",
        )
        .bind(hid)
        .bind(s)
        .bind(drive_folder(parent))
        .bind(name)
        .fetch_optional(c.db)
        .await?
        .map(|id| Place::Drive(id, s)),
        Place::Documents(s) | Place::DocFolder(_, s) => sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM folders WHERE household_id = $1 AND space_id = $2
               AND parent_id IS NOT DISTINCT FROM $3 AND lower(name) = lower($4) LIMIT 1",
        )
        .bind(hid)
        .bind(s)
        .bind(doc_folder(parent))
        .bind(name)
        .fetch_optional(c.db)
        .await?
        .map(|id| Place::DocFolder(id, s)),
        Place::Photos(s) | Place::Date(s) | Place::Album(_, s) => sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM albums WHERE household_id = $1 AND space_id = $2
                   AND parent_id IS NOT DISTINCT FROM $3 AND lower(name) = lower($4) LIMIT 1",
        )
        .bind(hid)
        .bind(s)
        .bind(match parent {
            Place::Album(a, _) => Some(a),
            _ => None,
        })
        .bind(name)
        .fetch_optional(c.db)
        .await?
        .map(|id| Place::Album(id, s)),
        _ => None,
    })
}

// ---------------------------------------------------------------- the Trash

/// Put files and folders in the Trash.
pub async fn delete(c: &Ctx<'_>, paths: &[String]) -> Result<Outcome> {
    if paths.is_empty() {
        return Err(Error::validation("Nothing to delete."));
    }
    let idx = index(c).await?;
    // Check them all first, so nothing happens when one can't go.
    for p in paths {
        match find(&idx, p)? {
            Item::File(e) if !e.can_edit => return Err(read_only()),
            Item::File(e) if e.kind == FileKind::Inbox => {
                return Err(Error::validation(
                    "Inbox files are dismissed or filed from the Inbox.",
                ));
            }
            Item::File(e) if e.companion => {
                return Err(Error::validation(
                    "The motion of a Live Photo goes with its photo.",
                ));
            }
            Item::Folder(f) if !f.can_edit => return Err(read_only()),
            Item::Folder(f)
                if !matches!(
                    f.place,
                    Place::Drive(..) | Place::DocFolder(..) | Place::Album(..) | Place::Date(_)
                ) =>
            {
                return Err(Error::validation(
                    "Spaces and app folders can't be deleted.",
                ));
            }
            _ => {}
        }
    }
    let mut made = Vec::new();
    for p in paths {
        let from = find(&idx, p)?.path();
        let ids = delete_one(c, &idx, &from).await?;
        made.push((Some(from), None, ids));
    }
    Ok(Outcome {
        done: resolve(c, made).await?,
        ..Default::default()
    })
}

fn delete_one<'a>(
    c: &'a Ctx<'_>,
    idx: &'a Index,
    path: &'a str,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Vec<Uuid>>> + Send + 'a>> {
    Box::pin(async move {
        Ok(match find(idx, path)? {
            Item::File(e) => vec![trash_file(c, e, None).await?],
            Item::Folder(f) => match f.place {
                Place::Drive(id, _) => {
                    c.viewer.require_edit(f.place.space().unwrap_or_default())?;
                    sqlx::query(
                        "UPDATE drive_folders SET deleted_at = now(), deleted_by = $2 WHERE id = $1",
                    )
                    .bind(id)
                    .bind(c.viewer.user_id)
                    .execute(c.db)
                    .await?;
                    requeue_drive(c, id).await?;
                    vec![id]
                }
                Place::DocFolder(..) | Place::Album(..) => {
                    vec![trash_app_folder(c, idx, f, None).await?]
                }
                Place::Date(_) => {
                    let mut ids = Vec::new();
                    for e in files_view::under(&idx.entries, &f.path) {
                        if !e.companion {
                            ids.push(trash_file(c, e, None).await?);
                        }
                    }
                    ids
                }
                _ => {
                    return Err(Error::validation(
                        "Spaces and app folders can't be deleted.",
                    ));
                }
            },
        })
    })
}

/// Put a file in the Trash, inside `folder` (a trashed folder's copy) when given.
async fn trash_file(c: &Ctx<'_>, e: &Entry, folder: Option<Uuid>) -> Result<Uuid> {
    if e.kind == FileKind::File && folder.is_none() {
        trash_drive_file(c, e.item_id).await?;
        return Ok(e.item_id);
    }
    let origin = match e.kind {
        FileKind::Photo => {
            let row: Option<(Option<Uuid>, Option<Uuid>)> =
                sqlx::query_as("SELECT home_album_id, created_by FROM photos WHERE id = $1")
                    .bind(e.item_id)
                    .fetch_optional(c.db)
                    .await?;
            // Who added it stays the only one to edit it, whoever brings it back.
            row.map(|(album, by)| json!({ "kind": "photo", "album_id": album, "created_by": by }))
        }
        FileKind::Document => {
            type Doc = (Option<Uuid>, String, String, Vec<String>, Option<String>);
            let row: Option<Doc> = sqlx::query_as(
                "SELECT folder_id, title, kind, tags, notes FROM documents WHERE id = $1",
            )
            .bind(e.item_id)
            .fetch_optional(c.db)
            .await?;
            row.map(|(folder_id, title, kind, tags, notes)| {
                json!({ "kind": "document", "folder_id": folder_id, "title": title,
                        "doc_kind": kind, "tags": tags, "notes": notes })
            })
        }
        _ => None,
    };
    let file_id = adopt(c, e).await?;
    if e.kind == FileKind::File {
        // A Files-area file going into a trashed folder's copy: move it there.
        sqlx::query("UPDATE drive_files SET folder_id = $2 WHERE id = $1")
            .bind(e.item_id)
            .bind(folder)
            .execute(c.db)
            .await?;
        return Ok(e.item_id);
    }
    insert_drive(
        c,
        e.space_id,
        folder,
        file_id,
        e.name(),
        origin,
        folder.is_none(),
    )
    .await
}

async fn trash_drive_file(c: &Ctx<'_>, id: Uuid) -> Result<()> {
    let file: Option<Uuid> = sqlx::query_scalar(
        "UPDATE drive_files SET deleted_at = now(), deleted_by = $3
         WHERE id = $1 AND household_id = $2 RETURNING file_id",
    )
    .bind(id)
    .bind(c.viewer.household_id)
    .bind(c.viewer.user_id)
    .fetch_optional(c.db)
    .await?;
    let file = file.ok_or_else(|| Error::not_found("file"))?;
    place::queue(c.db, c.viewer.household_id, &[file], Duration::ZERO).await
}

/// Put a Documents folder or an album in the Trash: it becomes a trashed Files folder holding
/// its files and sub-folders, and remembers what it was.
fn trash_app_folder<'a>(
    c: &'a Ctx<'_>,
    idx: &'a Index,
    f: &'a Folder,
    parent: Option<Uuid>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Uuid>> + Send + 'a>> {
    Box::pin(async move {
        let space = f.place.space().unwrap_or_default();
        c.viewer.require_edit(space)?;
        let (kind, item_parent) = match f.place {
            Place::DocFolder(id, _) => (
                "documents",
                sqlx::query_scalar::<_, Option<Uuid>>(
                    "SELECT parent_id FROM folders WHERE id = $1",
                )
                .bind(id)
                .fetch_one(c.db)
                .await?,
            ),
            Place::Album(id, _) => (
                "album",
                sqlx::query_scalar::<_, Option<Uuid>>("SELECT parent_id FROM albums WHERE id = $1")
                    .bind(id)
                    .fetch_one(c.db)
                    .await?,
            ),
            _ => return Err(Error::validation("That folder can't be deleted.")),
        };
        let id = new_id();
        sqlx::query(
            "INSERT INTO drive_folders (id, household_id, space_id, parent_id, name, created_by,
                                        deleted_at, deleted_by, origin)
             VALUES ($1, $2, $3, $4, $5, $6, CASE WHEN $4 IS NULL THEN now() END,
                     CASE WHEN $4 IS NULL THEN $6 END, $7)",
        )
        .bind(id)
        .bind(c.viewer.household_id)
        .bind(space)
        .bind(parent)
        .bind(f.name())
        .bind(c.viewer.user_id)
        .bind(json!({ "kind": kind, "parent_id": item_parent }))
        .execute(c.db)
        .await?;
        for e in idx
            .entries
            .iter()
            .filter(|e| e.folder() == f.path && !e.companion)
        {
            trash_file(c, e, Some(id)).await?;
        }
        for sub in idx.children(&f.path) {
            trash_app_folder(c, idx, sub, Some(id)).await?;
        }
        match f.place {
            Place::DocFolder(fid, _) => documents::delete_folder(c.db, c.viewer, fid).await?,
            Place::Album(aid, _) => photos::delete_album(c.db, c.viewer, aid).await?,
            _ => {}
        }
        Ok(id)
    })
}

/// An item in the Trash.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TrashItem {
    pub id: Uuid,
    pub name: String,
    /// `file` or `folder`.
    pub kind: String,
    /// What it was: `file`, `photo`, `document`, `documents` (a Documents folder), `album`.
    pub was: String,
    pub size: i64,
    pub mime: Option<String>,
    pub space_id: Uuid,
    /// The folder it was in, as a Files path, when it is still there.
    pub from: Option<String>,
    pub deleted_at: DateTime<Utc>,
    pub deleted_by: Option<String>,
    /// When it goes for good.
    pub purge_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct TrashRow {
    id: Uuid,
    name: String,
    kind: String,
    size: i64,
    mime: Option<String>,
    space_id: Uuid,
    parent: Option<Uuid>,
    origin: Option<Value>,
    deleted_at: DateTime<Utc>,
    deleted_by: Option<String>,
}

/// The member's Trash: items in the spaces they selected and may edit.
pub async fn trash(c: &Ctx<'_>) -> Result<Vec<TrashItem>> {
    let rows: Vec<TrashRow> = sqlx::query_as(&format!(
        "SELECT d.id, d.name, 'file' AS kind, f.size_bytes AS size, f.mime, d.space_id,
                d.folder_id AS parent, d.origin, d.deleted_at, u.name AS deleted_by
         FROM drive_files d JOIN files f ON f.id = d.file_id
         LEFT JOIN users u ON u.id = d.deleted_by
         WHERE d.household_id = $1 AND d.deleted_at IS NOT NULL AND {vis}
         UNION ALL
         SELECT d.id, d.name, 'folder', coalesce((
                    WITH RECURSIVE sub AS (
                        SELECT d.id AS id UNION ALL
                        SELECT x.id FROM drive_folders x JOIN sub ON x.parent_id = sub.id)
                    SELECT sum(f.size_bytes) FROM drive_files df JOIN files f ON f.id = df.file_id
                    WHERE df.folder_id IN (SELECT id FROM sub)), 0)::bigint,
                NULL, d.space_id, d.parent_id, d.origin, d.deleted_at, u.name
         FROM drive_folders d LEFT JOIN users u ON u.id = d.deleted_by
         WHERE d.household_id = $1 AND d.deleted_at IS NOT NULL AND {vis}
         ORDER BY deleted_at DESC",
        vis = Viewer::sql("d.space_id", 2)
    ))
    .bind(c.viewer.household_id)
    .bind(c.viewer.bind_list())
    .fetch_all(c.db)
    .await?;
    let idx = index(c).await?;
    Ok(rows
        .into_iter()
        .filter(|r| c.viewer.can_edit(r.space_id))
        .map(|r| {
            let origin_kind = r
                .origin
                .as_ref()
                .and_then(|o| o["kind"].as_str())
                .map(String::from);
            let place = match origin_kind.as_deref() {
                Some("photo") => Some(
                    uuid_of(&r.origin, "album_id")
                        .map(|a| Place::Album(a, r.space_id))
                        .unwrap_or(Place::Photos(r.space_id)),
                ),
                Some("document") => Some(
                    uuid_of(&r.origin, "folder_id")
                        .map(|f| Place::DocFolder(f, r.space_id))
                        .unwrap_or(Place::Documents(r.space_id)),
                ),
                Some("documents") => Some(
                    uuid_of(&r.origin, "parent_id")
                        .map(|f| Place::DocFolder(f, r.space_id))
                        .unwrap_or(Place::Documents(r.space_id)),
                ),
                Some("album") => Some(
                    uuid_of(&r.origin, "parent_id")
                        .map(|a| Place::Album(a, r.space_id))
                        .unwrap_or(Place::Photos(r.space_id)),
                ),
                _ => Some(
                    r.parent
                        .map(|p| Place::Drive(p, r.space_id))
                        .unwrap_or(Place::Files(r.space_id)),
                ),
            };
            TrashItem {
                from: place.and_then(|p| idx.path_of(p)).map(Folder::path_string),
                was: origin_kind.unwrap_or_else(|| r.kind.clone()),
                purge_at: r.deleted_at + chrono::Duration::days(TRASH_DAYS),
                id: r.id,
                name: r.name,
                kind: r.kind,
                size: r.size,
                mime: r.mime,
                space_id: r.space_id,
                deleted_at: r.deleted_at,
                deleted_by: r.deleted_by,
            }
        })
        .collect())
}

fn uuid_of(origin: &Option<Value>, key: &str) -> Option<Uuid> {
    origin
        .as_ref()
        .and_then(|o| o[key].as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
}

/// A trashed item the member may act on: (is a folder, space).
async fn trashed_item(c: &Ctx<'_>, id: Uuid) -> Result<(bool, Uuid)> {
    let row: Option<(bool, Uuid)> = sqlx::query_as(
        "SELECT false, space_id FROM drive_files
         WHERE id = $1 AND household_id = $2 AND deleted_at IS NOT NULL
         UNION ALL
         SELECT true, space_id FROM drive_folders
         WHERE id = $1 AND household_id = $2 AND deleted_at IS NOT NULL",
    )
    .bind(id)
    .bind(c.viewer.household_id)
    .fetch_optional(c.db)
    .await?;
    match row {
        Some((folder, space)) if c.viewer.can_see(space) => {
            c.viewer.require_edit(space)?;
            Ok((folder, space))
        }
        _ => Err(Error::not_found("item in the Trash")),
    }
}

/// Bring items back from the Trash, where they were (or to the top of their app when that
/// folder is gone).
pub async fn restore(c: &Ctx<'_>, ids: &[Uuid]) -> Result<Outcome> {
    let mut made = Vec::new();
    for &id in ids {
        let (folder, space) = trashed_item(c, id).await?;
        let m = if folder {
            restore_folder(c, id, space, None, true).await?
        } else {
            restore_file(c, id, space, None, true).await?
        };
        made.push((None, Some(m), vec![]));
    }
    Ok(Outcome {
        done: resolve(c, made).await?,
        ..Default::default()
    })
}

/// The place an item goes back to. `into` is the folder made again for its trashed parent.
async fn restore_file(
    c: &Ctx<'_>,
    id: Uuid,
    space: Uuid,
    into: Option<Place>,
    top: bool,
) -> Result<Made> {
    let (file_id, name, folder, origin): (Uuid, String, Option<Uuid>, Option<Value>) =
        sqlx::query_as("SELECT file_id, name, folder_id, origin FROM drive_files WHERE id = $1")
            .bind(id)
            .fetch_one(c.db)
            .await?;
    let kind = origin
        .as_ref()
        .and_then(|o| o["kind"].as_str())
        .unwrap_or("file")
        .to_string();
    match kind.as_str() {
        "photo" => {
            if !c.apps.contains(crate::apps::AppId::Photos) {
                return Err(Error::validation("Turn Photos on to restore photos."));
            }
            let album = match into {
                Some(Place::Album(a, _)) => Some(a),
                Some(_) => None,
                None => match uuid_of(&origin, "album_id") {
                    Some(a) if exists(c, "albums", a, space).await? => Some(a),
                    _ => None,
                },
            };
            let by: Option<Uuid> = match uuid_of(&origin, "created_by") {
                Some(u) => {
                    sqlx::query_scalar("SELECT id FROM users WHERE id = $1")
                        .bind(u)
                        .fetch_optional(c.db)
                        .await?
                }
                // Trashed before this was kept.
                None => c.viewer.user_id,
            };
            let mut tx = c.db.begin().await?;
            sqlx::query("DELETE FROM drive_files WHERE id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            let photo = photos::insert(&mut tx, c.viewer.household_id, file_id, space, by).await?;
            tx.commit().await?;
            if album.is_some() {
                photos::file_photos(
                    c.db,
                    c.viewer,
                    photos::FilePhotos {
                        photo_ids: vec![photo],
                        album_id: album,
                        pattern: None,
                    },
                )
                .await?;
            } else {
                place::queue(c.db, c.viewer.household_id, &[file_id], Duration::ZERO).await?;
            }
            Ok(Made::File(FileKind::Photo, photo))
        }
        "document" => {
            if !c.apps.contains(crate::apps::AppId::Documents) {
                return Err(Error::validation("Turn Documents on to restore documents."));
            }
            let folder_id = match into {
                Some(Place::DocFolder(f, _)) => Some(f),
                Some(_) => None,
                None => match uuid_of(&origin, "folder_id") {
                    Some(f) if exists(c, "folders", f, space).await? => Some(f),
                    _ => None,
                },
            };
            let o = origin.clone().unwrap_or_default();
            let content = files::content(c.db, c.storage, c.viewer.household_id, file_id).await?;
            let doc = documents::upload(
                c.db,
                c.storage,
                c.viewer,
                documents::NewDocument {
                    filename: content.filename.clone(),
                    mime: Some(content.mime),
                    bytes: content.bytes,
                    title: o["title"].as_str().map(String::from),
                    folder_id,
                    tags: o["tags"]
                        .as_array()
                        .map(|t| {
                            t.iter()
                                .filter_map(|x| x.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default(),
                    kind: o["doc_kind"].as_str().map(String::from),
                    space: Some(Space::Id(space)),
                },
            )
            .await?;
            if let Some(notes) = o["notes"].as_str().filter(|n| !n.is_empty()) {
                documents::update(
                    c.db,
                    c.viewer,
                    doc.id,
                    documents::UpdateDocument {
                        notes: Some(notes.to_string()),
                        ..Default::default()
                    },
                )
                .await?;
            }
            sqlx::query("DELETE FROM drive_files WHERE id = $1")
                .bind(id)
                .execute(c.db)
                .await?;
            files_edit::follow(c.db, file_id, files_edit::Target::Document(doc.id)).await?;
            files::release(c.db, c.storage, file_id).await?;
            Ok(Made::File(FileKind::Document, doc.id))
        }
        _ => {
            let folder = match into {
                Some(Place::Drive(f, _)) => Some(f),
                Some(_) => None,
                None if top => match folder {
                    Some(f) if live_drive_folder(c, f).await? => Some(f),
                    _ => None,
                },
                None => folder,
            };
            let taken: HashSet<String> = sqlx::query_scalar::<_, String>(
                "SELECT lower(name) FROM drive_files WHERE space_id = $1
                   AND folder_id IS NOT DISTINCT FROM $2 AND deleted_at IS NULL AND id <> $3
                 UNION ALL SELECT lower(name) FROM drive_folders WHERE space_id = $1
                   AND parent_id IS NOT DISTINCT FROM $2 AND deleted_at IS NULL",
            )
            .bind(space)
            .bind(folder)
            .bind(id)
            .fetch_all(c.db)
            .await?
            .into_iter()
            .collect();
            sqlx::query(
                "UPDATE drive_files SET deleted_at = NULL, deleted_by = NULL, folder_id = $2,
                        name = $3 WHERE id = $1",
            )
            .bind(id)
            .bind(folder)
            .bind(free_name(&taken, &name))
            .execute(c.db)
            .await?;
            place::queue(c.db, c.viewer.household_id, &[file_id], Duration::ZERO).await?;
            Ok(Made::File(FileKind::File, id))
        }
    }
}

fn restore_folder<'a>(
    c: &'a Ctx<'_>,
    id: Uuid,
    space: Uuid,
    into: Option<Place>,
    top: bool,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Made>> + Send + 'a>> {
    Box::pin(async move {
        let (name, parent, origin): (String, Option<Uuid>, Option<Value>) =
            sqlx::query_as("SELECT name, parent_id, origin FROM drive_folders WHERE id = $1")
                .bind(id)
                .fetch_one(c.db)
                .await?;
        let kind = origin
            .as_ref()
            .and_then(|o| o["kind"].as_str())
            .unwrap_or("folder")
            .to_string();
        if kind == "folder" {
            let parent = match into {
                Some(Place::Drive(f, _)) => Some(f),
                Some(_) => None,
                None if top => match parent {
                    Some(p) if live_drive_folder(c, p).await? => Some(p),
                    _ => None,
                },
                None => parent,
            };
            let taken: HashSet<String> = sqlx::query_scalar::<_, String>(
                "SELECT lower(name) FROM drive_folders WHERE space_id = $1
                   AND parent_id IS NOT DISTINCT FROM $2 AND deleted_at IS NULL AND id <> $3
                 UNION ALL SELECT lower(name) FROM drive_files WHERE space_id = $1
                   AND folder_id IS NOT DISTINCT FROM $2 AND deleted_at IS NULL",
            )
            .bind(space)
            .bind(parent)
            .bind(id)
            .fetch_all(c.db)
            .await?
            .into_iter()
            .collect();
            sqlx::query(
                "UPDATE drive_folders SET deleted_at = NULL, deleted_by = NULL, parent_id = $2,
                        name = $3 WHERE id = $1",
            )
            .bind(id)
            .bind(parent)
            .bind(free_name(&taken, &name))
            .execute(c.db)
            .await?;
            requeue_drive(c, id).await?;
            return Ok(Made::Folder(Place::Drive(id, space)));
        }
        // A Documents folder or an album: make it again, then put back what it held.
        let parent_place = match (into, kind.as_str()) {
            (Some(p), _) => p,
            (None, "documents") => match uuid_of(&origin, "parent_id") {
                Some(f) if exists(c, "folders", f, space).await? => Place::DocFolder(f, space),
                _ => Place::Documents(space),
            },
            (None, _) => match uuid_of(&origin, "parent_id") {
                Some(a) if exists(c, "albums", a, space).await? => Place::Album(a, space),
                _ => Place::Photos(space),
            },
        };
        let made = match existing_folder(c, parent_place, &name).await? {
            Some(p) => p,
            None => make_folder(c, parent_place, &name).await?,
        };
        let files: Vec<Uuid> =
            sqlx::query_scalar("SELECT id FROM drive_files WHERE folder_id = $1")
                .bind(id)
                .fetch_all(c.db)
                .await?;
        for f in files {
            restore_file(c, f, space, Some(made), false).await?;
        }
        let subs: Vec<Uuid> =
            sqlx::query_scalar("SELECT id FROM drive_folders WHERE parent_id = $1")
                .bind(id)
                .fetch_all(c.db)
                .await?;
        for s in subs {
            restore_folder(c, s, space, Some(made), false).await?;
        }
        sqlx::query("DELETE FROM drive_folders WHERE id = $1")
            .bind(id)
            .execute(c.db)
            .await?;
        Ok(Made::Folder(made))
    })
}

async fn exists(c: &Ctx<'_>, table: &str, id: Uuid, space: Uuid) -> Result<bool> {
    debug_assert!(matches!(table, "albums" | "folders"));
    Ok(sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM {table} WHERE id = $1 AND space_id = $2)"
    ))
    .bind(id)
    .bind(space)
    .fetch_one(c.db)
    .await?)
}

/// A Files folder that is there and not in the Trash (nor in a folder that is).
async fn live_drive_folder(c: &Ctx<'_>, id: Uuid) -> Result<bool> {
    let folders = files_view::drive_folders(c.db, c.viewer.household_id).await?;
    Ok(folders.contains_key(&id) && !files_view::trashed(&folders, Some(id)))
}

/// Delete items in the Trash for good.
pub async fn purge(c: &Ctx<'_>, ids: &[Uuid]) -> Result<u64> {
    let mut n = 0;
    for &id in ids {
        let (folder, _) = trashed_item(c, id).await?;
        purge_one(c.db, c.storage, id, folder).await?;
        n += 1;
    }
    Ok(n)
}

/// Empty the member's Trash: exactly what [`trash`] lists, so nothing of a space they didn't
/// select goes for good unseen.
pub async fn empty_trash(c: &Ctx<'_>) -> Result<u64> {
    let items = trash(c).await?;
    let mut n = 0;
    for i in items {
        purge_one(c.db, c.storage, i.id, i.kind == "folder").await?;
        n += 1;
    }
    Ok(n)
}

async fn purge_one(db: &PgPool, storage: &Stores, id: Uuid, folder: bool) -> Result<()> {
    let files: Vec<Uuid> = if folder {
        sqlx::query_scalar(&format!(
            "{SUBTREE}, gone AS (
                 DELETE FROM drive_files WHERE folder_id IN (SELECT id FROM sub) RETURNING file_id
             ) SELECT file_id FROM gone"
        ))
        .bind(id)
        .fetch_all(db)
        .await?
    } else {
        sqlx::query_scalar("DELETE FROM drive_files WHERE id = $1 RETURNING file_id")
            .bind(id)
            .fetch_all(db)
            .await?
    };
    if folder {
        sqlx::query("DELETE FROM drive_folders WHERE id = $1")
            .bind(id)
            .execute(db)
            .await?;
    }
    for f in files {
        files::release(db, storage, f).await?;
    }
    Ok(())
}

/// Purge what has been in the Trash for longer than [`TRASH_DAYS`], in every household.
pub async fn sweep(db: &PgPool, storage: &Stores) -> Result<usize> {
    let rows: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT id, false FROM drive_files
         WHERE deleted_at < now() - make_interval(days => $1::int)
         UNION ALL
         SELECT id, true FROM drive_folders
         WHERE deleted_at < now() - make_interval(days => $1::int)",
    )
    .bind(TRASH_DAYS as i32)
    .fetch_all(db)
    .await?;
    for (id, folder) in &rows {
        purge_one(db, storage, *id, *folder).await?;
    }
    Ok(rows.len())
}

// ---------------------------------------------------------------- ZIP archives

/// Pack `paths` into `<name>.zip` in the Files folder at `target`.
pub async fn compress(
    c: &Ctx<'_>,
    paths: &[String],
    target_path: &str,
    name: &str,
) -> Result<Outcome> {
    use async_zip::{Compression, ZipEntryBuilder, tokio::write::ZipFileWriter};
    let idx = index(c).await?;
    let t = target(&idx, target_path)?;
    let space = t.place.space().unwrap_or_default();
    if !matches!(t.place, Place::Files(_) | Place::Drive(..)) {
        return Err(Error::validation("ZIP files are made in the Files area."));
    }
    drive_space(c, space).await?;
    let stem = check_name(name.trim_end_matches(".zip"))?;
    let mut files: Vec<(&Entry, String)> = Vec::new();
    for p in paths {
        let item = find(&idx, p)?;
        let path = files_view::split_path(&item.path())?;
        let base = path.len() - 1;
        match item {
            Item::File(e) => files.push((e, e.name().to_string())),
            Item::Folder(f) => {
                for e in files_view::under(&idx.entries, &f.path) {
                    files.push((e, e.path[base..].join("/")));
                }
            }
        }
    }
    if files.is_empty() {
        return Err(Error::validation("There is nothing to pack."));
    }
    let total: i64 = files.iter().map(|(e, _)| e.size).sum();
    if total as u64 > ZIP_MAX_BYTES {
        return Err(Error::validation("That's too much for one ZIP file."));
    }
    let mut buf: Vec<u8> = Vec::new();
    {
        let mut zip = ZipFileWriter::with_tokio(&mut buf);
        for (e, name) in files {
            let (bytes, _) = bytes_of(c, e).await?;
            let entry = ZipEntryBuilder::new(name.into(), Compression::Deflate);
            zip.write_entry_whole(entry, &bytes)
                .await
                .map_err(Error::internal)?;
        }
        zip.close().await.map_err(Error::internal)?;
    }
    let taken = names_in(&idx, &t.path);
    let zip_name = free_name(&taken, &format!("{stem}.zip"));
    let id = store_drive(
        c,
        space,
        drive_folder(t.place),
        &zip_name,
        "application/zip",
        Bytes::from(buf),
    )
    .await?;
    Ok(Outcome {
        done: resolve(
            c,
            vec![(None, Some(Made::File(FileKind::File, id)), vec![])],
        )
        .await?,
        ..Default::default()
    })
}

/// Unpack a ZIP file of the Files area into a new folder next to it.
pub async fn extract(c: &Ctx<'_>, path: &str) -> Result<Outcome> {
    use async_zip::base::read::mem::ZipFileReader;
    use futures::AsyncReadExt;
    let idx = index(c).await?;
    let Item::File(e) = find(&idx, path)? else {
        return Err(Error::validation("That's a folder."));
    };
    let parent = &e.path[..e.path.len() - 1];
    let t = target(&idx, &parent.join("/"))?;
    if !matches!(t.place, Place::Files(_) | Place::Drive(..)) {
        return Err(Error::validation(
            "ZIP files are unpacked in the Files area.",
        ));
    }
    let (bytes, _) = bytes_of(c, e).await?;
    let zip = ZipFileReader::new(bytes.to_vec())
        .await
        .map_err(|_| Error::validation("That isn't a ZIP file Homy can read."))?;
    let entries = zip.file().entries();
    let total: u64 = entries.iter().map(|z| z.uncompressed_size()).sum();
    if total > ZIP_MAX_BYTES {
        return Err(Error::validation("That ZIP file is too big to unpack."));
    }
    let taken = names_in(&idx, &t.path);
    let stem = match e.name().rsplit_once('.') {
        Some((s, _)) if !s.is_empty() => s.to_string(),
        _ => e.name().to_string(),
    };
    let folder_name = free_name(&taken, &stem);
    let root = make_folder(c, t.place, &folder_name).await?;
    let space = root.space().unwrap_or_default();
    // Folders made so far, by their path inside the ZIP.
    let mut made: std::collections::HashMap<String, Place> = std::collections::HashMap::new();
    for i in 0..entries.len() {
        let entry = &zip.file().entries()[i];
        let raw = entry.filename().as_str().unwrap_or("").replace('\\', "/");
        if entry.dir().unwrap_or(false) || raw.ends_with('/') {
            continue;
        }
        // Skip what isn't a plain relative path, and macOS's resource forks.
        let parts: Vec<&str> = raw.split('/').filter(|s| !s.is_empty()).collect();
        if parts.is_empty()
            || parts.iter().any(|p| *p == ".." || *p == ".")
            || parts[0] == "__MACOSX"
            || parts.last().is_some_and(|n| *n == ".DS_Store")
        {
            continue;
        }
        let mut place = root;
        let mut key = String::new();
        for d in &parts[..parts.len() - 1] {
            let d = check_name(d)?;
            key = format!("{key}/{d}");
            place = match made.get(&key) {
                Some(p) => *p,
                None => {
                    let p = make_folder(c, place, &d).await?;
                    made.insert(key.clone(), p);
                    p
                }
            };
        }
        let name = check_name(parts[parts.len() - 1])?;
        let mut reader = zip.reader_with_entry(i).await.map_err(Error::internal)?;
        let mut data = Vec::new();
        reader
            .read_to_end(&mut data)
            .await
            .map_err(|_| Error::validation("That ZIP file is damaged."))?;
        if data.is_empty() {
            continue;
        }
        let mime = files::guess_mime(&name, None);
        store_drive(
            c,
            space,
            drive_folder(place),
            &name,
            &mime,
            Bytes::from(data),
        )
        .await?;
    }
    Ok(Outcome {
        done: resolve(c, vec![(None, Some(Made::Folder(root)), vec![])]).await?,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_one_segment() {
        assert_eq!(check_name("  Taxes ").unwrap(), "Taxes");
        assert!(check_name("a/b").is_err());
        assert!(check_name("..").is_err());
        assert!(check_name(" ").is_err());
    }

    #[test]
    fn free_names_count_up() {
        let taken: HashSet<String> = ["a.txt", "a (2).txt"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(free_name(&taken, "a.txt"), "a (3).txt");
        assert_eq!(free_name(&taken, "b.txt"), "b.txt");
    }

    #[test]
    fn titles_drop_the_extension_they_had() {
        assert_eq!(title_of("Lease 2026.pdf", "Lease.pdf"), "Lease 2026");
        assert_eq!(title_of("Lease 2026", "Lease.pdf"), "Lease 2026");
    }
}
