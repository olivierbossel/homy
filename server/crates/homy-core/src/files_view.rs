//! The Files view: the household's files as folders, the way connected storages lay them out.
//!
//! The tree is built from the database (photos, documents, inbox items), never by listing a
//! storage, so it is the same wherever the files are, and only shows what the member may see:
//! the Family space, their own space and the spaces of the children they supervise, in the apps
//! the household has turned on.
//!
//! - `<space>/Photos/<album>/<sub-album…>/<file name>`, or by date:
//!   `<space>/Photos/<year>/<month>/<file name>`
//! - `<space>/Documents/<folders…>/<title>.<ext>`
//! - `<space>/Inbox/<file name>` (items not filed yet)
//!
//! `<space>` is `shared` for the Family space, or the member's name.

use crate::apps::{AppId, AppSet};
use crate::spaces::Viewer;
use crate::storage::layout::{
    AlbumNode, SHARED, SPACES, album_dirs, clean_name, member_folder, with_suffix,
};
use crate::{Error, Result};
use chrono::{DateTime, Datelike, Utc};
use serde::Serialize;
use sqlx::PgPool;
use std::collections::{BTreeMap, HashMap, HashSet};
use utoipa::ToSchema;
use uuid::Uuid;

/// What a file is in Homy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Photo,
    Document,
    Inbox,
}

/// One file of the tree, with its place in it.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Folder segments, then the file name.
    pub path: Vec<String>,
    pub file_id: Uuid,
    pub size: i64,
    pub mime: String,
    pub encrypted: bool,
    pub storage: Option<String>,
    pub kind: FileKind,
    pub item_id: Uuid,
    /// The space it is in.
    pub space_id: Uuid,
    /// How many leading path segments name the space: 1 (`shared`, `Ana`) or 2
    /// (`spaces/Grandparents`).
    pub space_len: usize,
    pub created_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
    /// The viewer may change it (the space is one they can edit).
    pub can_edit: bool,
    /// `/files/{id}/thumbnail` has an image for it.
    pub has_thumb: bool,
}

impl Entry {
    fn folder(&self) -> &[String] {
        &self.path[..self.path.len() - 1]
    }
    fn name(&self) -> &str {
        self.path.last().map(String::as_str).unwrap_or("")
    }
}

/// What a folder of the tree stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum FolderKind {
    /// `spaces`, which holds the shared spaces.
    Spaces,
    /// The Family space, a member's or a shared space.
    Space,
    /// Photos, Documents or Inbox in a space.
    App,
    /// A photo album (or sub-album).
    Album,
    /// A year or month of photos.
    Date,
    /// A Documents folder.
    Folder,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TreeFolder {
    pub name: String,
    pub path: String,
    pub kind: FolderKind,
    /// The viewer may change what is in it.
    pub can_edit: bool,
    /// The newest change to a file in it.
    pub modified_at: DateTime<Utc>,
    pub files: i64,
    pub bytes: i64,
    /// Every file in it is encrypted.
    pub encrypted: bool,
    /// Where its files are: storage names, `null` for the Homy server.
    pub storages: Vec<Option<String>>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TreeFile {
    pub id: Uuid,
    pub name: String,
    pub path: String,
    pub size: i64,
    pub mime: String,
    pub encrypted: bool,
    /// The storage it is on; `null` for the Homy server.
    pub storage: Option<String>,
    pub kind: FileKind,
    /// The photo, document or inbox item it belongs to.
    pub item_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
    /// `/files/{id}/thumbnail` has an image for it.
    pub has_thumb: bool,
    /// The viewer may change it.
    pub can_edit: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Tree {
    pub path: String,
    pub folders: Vec<TreeFolder>,
    pub files: Vec<TreeFile>,
    pub total_files: i64,
    pub total_bytes: i64,
}

/// `"a/b/"` → `["a", "b"]`; refuses `..` and empty segments in the middle.
pub fn split_path(path: &str) -> Result<Vec<String>> {
    let trimmed = path.trim().trim_matches('/');
    if trimmed.is_empty() {
        return Ok(vec![]);
    }
    trimmed
        .split('/')
        .map(|s| {
            if s.is_empty() || s == "." || s == ".." {
                Err(Error::Validation("That folder doesn't exist.".into()))
            } else {
                Ok(s.to_string())
            }
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct Row {
    item_id: Uuid,
    /// `None` for Family.
    space_id: Option<Uuid>,
    raw_space: Uuid,
    created_at: DateTime<Utc>,
    modified_at: DateTime<Utc>,
    file_id: Uuid,
    filename: String,
    mime: String,
    size_bytes: i64,
    encrypted: bool,
    storage: Option<String>,
    at: DateTime<Utc>,
    title: Option<String>,
    folder_id: Option<Uuid>,
    album_id: Option<Uuid>,
}

const FILE_COLS: &str = "x.space_id AS raw_space, x.created_at, f.id AS file_id, f.filename, f.mime, f.size_bytes, \
     f.identity_id IS NOT NULL AS encrypted, l.name AS storage";

/// Every file the viewer may see, with its path. Clashing names get ` (2)`, ` (3)`… in the order
/// the items were added.
pub async fn entries(db: &PgPool, viewer: &Viewer, apps: AppSet) -> Result<Vec<Entry>> {
    let visible = Viewer::sql("x.space_id", 2);
    let mut out: Vec<(Vec<String>, String, Row, FileKind)> = Vec::new();
    let mut owners: HashSet<Uuid> = HashSet::new();

    let photos: Vec<Row> = if apps.contains(AppId::Photos) {
        sqlx::query_as(&format!(
            "SELECT x.id AS item_id, private_space(x.space_id) AS space_id, {FILE_COLS}, coalesce(x.taken_at, x.created_at) AS at,
                    x.created_at AS modified_at,
                    NULL::text AS title, NULL::uuid AS folder_id, x.home_album_id AS album_id
             FROM photos x JOIN files f ON f.id IN (x.file_id, x.motion_file_id)
             LEFT JOIN storage_locations l ON l.id = f.location_id
             WHERE x.household_id = $1 AND {visible}
             ORDER BY x.created_at, x.id, f.id = x.motion_file_id"
        ))
        .bind(viewer.household_id)
        .bind(viewer.bind())
        .fetch_all(db)
        .await?
    } else {
        vec![]
    };
    let documents: Vec<Row> = if apps.contains(AppId::Documents) {
        sqlx::query_as(&format!(
            "SELECT x.id AS item_id, private_space(x.space_id) AS space_id, {FILE_COLS}, x.created_at AS at,
                    x.updated_at AS modified_at, x.title, x.folder_id, NULL::uuid AS album_id
             FROM documents x JOIN files f ON f.id = x.file_id
             LEFT JOIN storage_locations l ON l.id = f.location_id
             WHERE x.household_id = $1 AND {visible}
             ORDER BY x.created_at, x.id"
        ))
        .bind(viewer.household_id)
        .bind(viewer.bind())
        .fetch_all(db)
        .await?
    } else {
        vec![]
    };
    let inbox: Vec<Row> = sqlx::query_as(&format!(
        "SELECT x.id AS item_id, private_space(x.space_id) AS space_id, {FILE_COLS}, x.created_at AS at,
                x.updated_at AS modified_at, NULL::text AS title, NULL::uuid AS folder_id, NULL::uuid AS album_id
         FROM inbox_items x JOIN files f ON f.id = x.file_id
         LEFT JOIN storage_locations l ON l.id = f.location_id
         WHERE x.household_id = $1 AND {visible}
           AND x.status IN ('processing', 'review', 'failed')
         ORDER BY x.created_at, x.id"
    ))
    .bind(viewer.household_id)
    .bind(viewer.bind())
    .fetch_all(db)
    .await?;

    for r in photos.iter().chain(&documents).chain(&inbox) {
        owners.extend(r.space_id);
    }
    let spaces = space_names(db, &owners).await?;
    let space = |o: Option<Uuid>| match o {
        None => SHARED.to_string(),
        Some(u) => spaces.get(&u).cloned().unwrap_or_else(|| "Member".into()),
    };

    let folders = if documents.iter().any(|d| d.folder_id.is_some()) {
        folder_names(db, viewer.household_id).await?
    } else {
        HashMap::new()
    };

    let albums = if photos.iter().any(|p| p.album_id.is_some()) {
        album_nodes(db, viewer.household_id).await?
    } else {
        HashMap::new()
    };

    for r in photos {
        let mut dir = vec![space(r.space_id), "Photos".into()];
        dir.extend(
            album_dirs(&albums, r.album_id, r.space_id)
                .unwrap_or_else(|| vec![r.at.year().to_string(), format!("{:02}", r.at.month())]),
        );
        let name = clean_name(&r.filename);
        out.push((dir, name, r, FileKind::Photo));
    }
    for r in documents {
        let mut dir = vec![space(r.space_id), "Documents".to_string()];
        dir.extend(chain(&folders, r.folder_id));
        let name = titled(r.title.as_deref().unwrap_or(&r.filename), &r.filename);
        out.push((dir, name, r, FileKind::Document));
    }
    for r in inbox {
        let dir = vec![space(r.space_id), "Inbox".to_string()];
        let name = clean_name(&r.filename);
        out.push((dir, name, r, FileKind::Inbox));
    }

    // Names are unique per folder, as on a storage (ignoring case, like most NAS do).
    let mut taken: HashSet<String> = HashSet::new();
    let mut entries = Vec::with_capacity(out.len());
    for (dir, name, r, kind) in out {
        let prefix = dir.join("/");
        let mut n = 1;
        let file = loop {
            let candidate = with_suffix(&name, n);
            if taken.insert(format!("{prefix}/{candidate}").to_lowercase()) {
                break candidate;
            }
            n += 1;
        };
        let space_len = if r.space_id.is_some() && dir[0].starts_with(&format!("{SPACES}/")) {
            2
        } else {
            1
        };
        let has_thumb = kind == FileKind::Photo || thumbable(&r.mime, r.size_bytes);
        let can_edit = viewer.can_edit(r.raw_space);
        // A shared space's folder name is `spaces/<name>`: two segments.
        let mut path: Vec<String> = dir
            .iter()
            .flat_map(|d| d.split('/').map(String::from))
            .collect();
        path.push(file);
        entries.push(Entry {
            space_id: r.raw_space,
            space_len,
            created_at: r.created_at,
            modified_at: r.modified_at,
            can_edit,
            has_thumb,
            path,
            file_id: r.file_id,
            size: r.size_bytes,
            mime: r.mime,
            encrypted: r.encrypted,
            storage: r.storage,
            kind,
            item_id: r.item_id,
        });
    }
    Ok(entries)
}

/// Member names as folder names; two members with the same name get ` (2)`.
async fn space_names(db: &PgPool, owners: &HashSet<Uuid>) -> Result<HashMap<Uuid, String>> {
    if owners.is_empty() {
        return Ok(HashMap::new());
    }
    let ids: Vec<Uuid> = owners.iter().copied().collect();
    // Personal spaces by their member's name, shared spaces under `spaces/`.
    let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
        "SELECT s.id, s.kind, coalesce(s.name, u.name, 'Member') FROM spaces s
         LEFT JOIN users u ON u.id = s.owner_user_id
         WHERE s.id = ANY($1) ORDER BY s.kind, u.created_at, s.created_at, s.id",
    )
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let mut used: HashSet<String> = HashSet::from([SHARED.to_string(), SPACES.to_string()]);
    let mut out = HashMap::new();
    for (id, kind, name) in rows {
        let base = if kind == "shared" {
            format!("{SPACES}/{}", clean_name(&name))
        } else {
            member_folder(&name)
        };
        let mut n = 1;
        let name = loop {
            let c = if n == 1 {
                base.clone()
            } else {
                format!("{base} ({n})")
            };
            if used.insert(c.to_lowercase()) {
                break c;
            }
            n += 1;
        };
        out.insert(id, name);
    }
    Ok(out)
}

async fn folder_names(
    db: &PgPool,
    household: Uuid,
) -> Result<HashMap<Uuid, (Option<Uuid>, String)>> {
    let rows: Vec<(Uuid, Option<Uuid>, String)> =
        sqlx::query_as("SELECT id, parent_id, name FROM folders WHERE household_id = $1")
            .bind(household)
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().map(|(id, p, n)| (id, (p, n))).collect())
}

async fn album_nodes(db: &PgPool, household: Uuid) -> Result<HashMap<Uuid, AlbumNode>> {
    let rows: Vec<(Uuid, Option<Uuid>, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, parent_id, name, private_space(space_id) FROM albums WHERE household_id = $1",
    )
    .bind(household)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, p, n, o)| (id, (p, n, o)))
        .collect())
}

/// Folder names from the top down to `folder`.
fn chain(folders: &HashMap<Uuid, (Option<Uuid>, String)>, folder: Option<Uuid>) -> Vec<String> {
    let mut names = Vec::new();
    let mut next = folder;
    while let Some(id) = next {
        let Some((parent, name)) = folders.get(&id) else {
            break;
        };
        names.push(clean_name(name));
        next = *parent;
        if names.len() > 32 {
            break;
        }
    }
    names.reverse();
    names
}

/// A document's file name: its title plus the file's extension.
fn titled(title: &str, filename: &str) -> String {
    let ext = match filename.rfind('.') {
        Some(i) if i > 0 && filename.len() - i <= 10 => filename[i..].to_ascii_lowercase(),
        _ => String::new(),
    };
    if ext.is_empty() || title.to_ascii_lowercase().ends_with(&ext) {
        clean_name(title)
    } else {
        clean_name(&format!("{}{ext}", title.trim()))
    }
}

/// Images the server can scale down on the fly for `/files/{id}/thumbnail`.
pub const THUMB_MAX_BYTES: i64 = 30 * 1024 * 1024;

/// Whether a file that is not a photo still gets a thumbnail: an image the server can decode.
pub fn thumbable(mime: &str, size: i64) -> bool {
    matches!(mime, "image/jpeg" | "image/png" | "image/webp") && size <= THUMB_MAX_BYTES
}

/// A JPEG thumbnail of an image that is not a photo (blocking: decodes the image).
pub fn scale_down(bytes: &[u8], mime: &str) -> Option<Vec<u8>> {
    crate::photos::process_image(bytes, mime, chrono_tz::UTC)
        .ok()
        .map(|p| p.thumb)
}

/// What the folder `name`, the `depth`th segment of `e`'s path (counted from 0), stands for.
fn folder_kind(e: &Entry, depth: usize) -> FolderKind {
    if depth + 1 < e.space_len {
        return FolderKind::Spaces;
    }
    if depth + 1 == e.space_len {
        return FolderKind::Space;
    }
    if depth == e.space_len {
        return FolderKind::App;
    }
    match e.kind {
        FileKind::Photo => {
            // Years and months, at the top of Photos or under an album filed by date.
            let seg = &e.path[depth];
            if seg.len() <= 4 && seg.chars().all(|c| c.is_ascii_digit()) {
                FolderKind::Date
            } else {
                FolderKind::Album
            }
        }
        _ => FolderKind::Folder,
    }
}

/// The entries in the folder at `path` and below.
pub fn under<'a>(entries: &'a [Entry], path: &[String]) -> Vec<&'a Entry> {
    entries
        .iter()
        .filter(|e| e.folder().len() >= path.len() && e.folder()[..path.len()] == *path)
        .collect()
}

/// The folder at `path`: its sub-folders and its files. 404 when nothing is in it (the root
/// always exists).
pub fn tree(entries: &[Entry], path: &[String]) -> Result<Tree> {
    let inside = under(entries, path);
    if inside.is_empty() && !path.is_empty() {
        return Err(Error::not_found("folder"));
    }
    let prefix = path.join("/");
    let join = |name: &str| {
        if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}/{name}")
        }
    };

    struct Acc {
        files: i64,
        bytes: i64,
        encrypted: bool,
        storages: Vec<Option<String>>,
        kind: FolderKind,
        can_edit: bool,
        modified_at: DateTime<Utc>,
    }
    let mut folders: BTreeMap<String, Acc> = BTreeMap::new();
    let mut files = Vec::new();
    for e in &inside {
        if e.folder().len() == path.len() {
            files.push(TreeFile {
                id: e.file_id,
                name: e.name().to_string(),
                path: join(e.name()),
                size: e.size,
                mime: e.mime.clone(),
                encrypted: e.encrypted,
                storage: e.storage.clone(),
                kind: e.kind,
                item_id: e.item_id,
                created_at: e.created_at,
                modified_at: e.modified_at,
                has_thumb: e.has_thumb,
                can_edit: e.can_edit,
            });
        } else {
            let kind = folder_kind(e, path.len());
            let a = folders.entry(e.path[path.len()].clone()).or_insert(Acc {
                files: 0,
                bytes: 0,
                encrypted: true,
                storages: vec![],
                kind,
                can_edit: kind != FolderKind::Spaces && e.can_edit,
                modified_at: e.modified_at,
            });
            a.modified_at = a.modified_at.max(e.modified_at);
            a.files += 1;
            a.bytes += e.size;
            a.encrypted &= e.encrypted;
            if !a.storages.contains(&e.storage) {
                a.storages.push(e.storage.clone());
            }
        }
    }
    files.sort_by_key(|f| f.name.to_lowercase());
    let mut folders: Vec<TreeFolder> = folders
        .into_iter()
        .map(|(name, a)| TreeFolder {
            path: join(&name),
            name,
            kind: a.kind,
            can_edit: a.can_edit,
            modified_at: a.modified_at,
            files: a.files,
            bytes: a.bytes,
            encrypted: a.encrypted,
            storages: a.storages,
        })
        .collect();
    // Spaces: shared first, then members by name; apps in app order; in Photos, years and months
    // newest first, then albums by name; other folders by name.
    // `spaces` (the shared spaces) comes after the members.
    let in_photos = folders
        .iter()
        .any(|f| matches!(f.kind, FolderKind::Album | FolderKind::Date));
    if path.is_empty() {
        folders.sort_by_key(|f| {
            (
                f.name != SHARED,
                f.kind == FolderKind::Spaces,
                f.name.to_lowercase(),
            )
        });
    } else if folders.iter().all(|f| f.kind == FolderKind::App) {
        let rank = |n: &str| {
            ["Photos", "Documents", "Inbox"]
                .iter()
                .position(|x| *x == n)
        };
        folders.sort_by_key(|f| rank(&f.name));
    } else if in_photos {
        let number = |f: &TreeFolder| f.name.parse::<u32>().ok();
        folders.sort_by(|a, b| match (number(a), number(b)) {
            (Some(x), Some(y)) => y.cmp(&x),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        });
    } else {
        folders.sort_by_key(|f| f.name.to_lowercase());
    }
    Ok(Tree {
        path: prefix,
        total_files: inside.len() as i64,
        total_bytes: inside.iter().map(|e| e.size).sum(),
        folders,
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(path: &str, size: i64, encrypted: bool) -> Entry {
        let path: Vec<String> = path.split('/').map(String::from).collect();
        let space_len = if path[0] == SPACES { 2 } else { 1 };
        let kind = match path[space_len].as_str() {
            "Photos" => FileKind::Photo,
            "Inbox" => FileKind::Inbox,
            _ => FileKind::Document,
        };
        Entry {
            path,
            file_id: Uuid::nil(),
            size,
            mime: "image/jpeg".into(),
            encrypted,
            storage: None,
            kind,
            item_id: Uuid::nil(),
            space_id: Uuid::nil(),
            space_len,
            created_at: DateTime::<Utc>::MIN_UTC,
            modified_at: DateTime::<Utc>::MIN_UTC,
            can_edit: space_len == 1,
            has_thumb: true,
        }
    }

    #[test]
    fn folders_say_what_they_are() {
        let all = vec![
            e("shared/Photos/2025/01/a.jpg", 1, false),
            e("shared/Photos/Trips/2025/b.jpg", 1, false),
            e("shared/Documents/Taxes/c.pdf", 1, false),
            e("spaces/Grandparents/Photos/d.jpg", 1, false),
        ];
        let kinds = |p: &str| {
            tree(&all, &split_path(p).unwrap())
                .unwrap()
                .folders
                .into_iter()
                .map(|f| (f.name, f.kind, f.can_edit))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            kinds(""),
            vec![
                ("shared".into(), FolderKind::Space, true),
                ("spaces".into(), FolderKind::Spaces, false),
            ]
        );
        assert_eq!(
            kinds("spaces"),
            vec![("Grandparents".into(), FolderKind::Space, false)]
        );
        assert_eq!(
            kinds("shared"),
            vec![
                ("Photos".into(), FolderKind::App, true),
                ("Documents".into(), FolderKind::App, true),
            ]
        );
        assert_eq!(
            kinds("shared/Photos"),
            vec![
                ("2025".into(), FolderKind::Date, true),
                ("Trips".into(), FolderKind::Album, true),
            ]
        );
        assert_eq!(
            kinds("shared/Photos/Trips"),
            vec![("2025".into(), FolderKind::Date, true)]
        );
        assert_eq!(
            kinds("shared/Documents"),
            vec![("Taxes".into(), FolderKind::Folder, true)]
        );
    }

    #[test]
    fn paths_are_split_safely() {
        assert_eq!(
            split_path("/shared/Photos/").unwrap(),
            vec!["shared", "Photos"]
        );
        assert!(split_path("").unwrap().is_empty());
        assert!(split_path("Photos/../x").is_err());
        assert!(split_path("a//b").is_err());
    }

    #[test]
    fn tree_groups_folders_and_files() {
        let all = vec![
            e("shared/Photos/2025/01/a.jpg", 10, true),
            e("shared/Photos/2026/02/b.jpg", 20, true),
            e("shared/Photos/2026/02/c.jpg", 5, false),
            e("Ana/Documents/Taxes/d.pdf", 7, false),
            e("Ana/Documents/e.pdf", 1, false),
        ];
        let root = tree(&all, &[]).unwrap();
        assert_eq!(root.total_files, 5);
        assert_eq!(
            root.folders
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>(),
            vec!["shared", "Ana"]
        );
        let years = tree(&all, &split_path("shared/Photos").unwrap()).unwrap();
        assert_eq!(
            years
                .folders
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>(),
            vec!["2026", "2025"]
        );
        assert!(years.folders[1].encrypted);
        assert!(!years.folders[0].encrypted);
        assert_eq!(years.folders[0].bytes, 25);
        let docs = tree(&all, &split_path("Ana/Documents").unwrap()).unwrap();
        assert_eq!(docs.folders.len(), 1);
        assert_eq!(docs.files.len(), 1);
        assert_eq!(docs.files[0].path, "Ana/Documents/e.pdf");
        assert!(tree(&all, &split_path("Nobody/Photos").unwrap()).is_err());
    }
}
