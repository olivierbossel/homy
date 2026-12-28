//! The Files view: the household's files as folders, the way connected storages lay them out.
//!
//! The tree is built from the database (photos, documents, inbox items, the Files area), never
//! by listing a storage, so it is the same wherever the files are, and only shows what the
//! member may see: the spaces they reach, in the apps the household has turned on.
//!
//! - `<space>/Photos/<album>/<sub-album…>/<file name>`, or by date:
//!   `<space>/Photos/<year>/<month>/<file name>`
//! - `<space>/Documents/<folders…>/<title>.<ext>`
//! - `<space>/Files/<folders…>/<name>` (the Files area: any file, plain folders)
//! - `<space>/Inbox/<file name>` (items not filed yet)
//!
//! `<space>` is `shared` for the Family space, the member's name for a personal space, and
//! `spaces/<name>` for a shared space. Those are folder names, for storages and mounted drives: the
//! app shows the spaces under their own names, and only the selected ones ([`Index::home`]). Every
//! folder knows what it stands for ([`Place`]), so the operations of [`crate::files_ops`] can act
//! on a path.
//!
//! The Files page shows the Files area alone: photos, documents and the Inbox have their own apps.
//! The rest of the tree is for mounted drives and share links.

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

/// The folder of the Files area in each space.
pub const FILES: &str = "Files";

/// What a file is in Homy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Photo,
    Document,
    Inbox,
    /// A file of the Files area.
    File,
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
    /// The photo, document, inbox item or Files-area file it belongs to.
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
    /// The second file of a Live Photo (its motion): it goes wherever the photo goes.
    pub companion: bool,
}

impl Entry {
    pub fn folder(&self) -> &[String] {
        &self.path[..self.path.len() - 1]
    }
    pub fn name(&self) -> &str {
        self.path.last().map(String::as_str).unwrap_or("")
    }
    pub fn path_string(&self) -> String {
        self.path.join("/")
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
    /// Photos, Documents, Files or Inbox in a space.
    App,
    /// A photo album (or sub-album).
    Album,
    /// A year or month of photos.
    Date,
    /// A Documents folder or a folder of the Files area.
    Folder,
}

/// What a folder is, with the ids an operation on it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Spaces,
    Space(Uuid),
    /// The top of Photos in a space.
    Photos(Uuid),
    /// An album (album, space).
    Album(Uuid, Uuid),
    /// A year or a month of photos (not an album).
    Date(Uuid),
    Documents(Uuid),
    /// A Documents folder (folder, space).
    DocFolder(Uuid, Uuid),
    Inbox(Uuid),
    /// The top of the Files area in a space.
    Files(Uuid),
    /// A folder of the Files area (folder, space).
    Drive(Uuid, Uuid),
}

impl Place {
    pub fn space(&self) -> Option<Uuid> {
        match *self {
            Place::Spaces => None,
            Place::Space(s)
            | Place::Photos(s)
            | Place::Date(s)
            | Place::Documents(s)
            | Place::Inbox(s)
            | Place::Files(s)
            | Place::Album(_, s)
            | Place::DocFolder(_, s)
            | Place::Drive(_, s) => Some(s),
        }
    }

    /// Whether it is in the Files area, which is what the Files page shows.
    pub fn in_files(&self) -> bool {
        matches!(self, Place::Files(_) | Place::Drive(..))
    }

    pub fn kind(&self) -> FolderKind {
        match self {
            Place::Spaces => FolderKind::Spaces,
            Place::Space(_) => FolderKind::Space,
            Place::Photos(_) | Place::Documents(_) | Place::Inbox(_) | Place::Files(_) => {
                FolderKind::App
            }
            Place::Album(..) => FolderKind::Album,
            Place::Date(_) => FolderKind::Date,
            Place::DocFolder(..) | Place::Drive(..) => FolderKind::Folder,
        }
    }

    /// Whether files can be put in it (a space's top and `spaces` hold only folders; the Inbox
    /// only receives).
    pub fn holds_files(&self) -> bool {
        !matches!(self, Place::Spaces | Place::Space(_) | Place::Inbox(_))
    }
}

/// A folder of the index.
#[derive(Debug, Clone)]
pub struct Folder {
    pub path: Vec<String>,
    pub place: Place,
    /// The viewer may put things in it and change it.
    pub can_edit: bool,
    /// When it changed itself (a folder's own date; `None` for spaces and apps).
    pub modified_at: Option<DateTime<Utc>>,
}

impl Folder {
    pub fn name(&self) -> &str {
        self.path.last().map(String::as_str).unwrap_or("")
    }
    pub fn path_string(&self) -> String {
        self.path.join("/")
    }
}

/// Everything the viewer sees in Files: the files, and every folder (empty ones too).
#[derive(Debug, Clone, Default)]
pub struct Index {
    pub entries: Vec<Entry>,
    pub folders: BTreeMap<Vec<String>, Folder>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TreeFolder {
    pub name: String,
    pub path: String,
    pub kind: FolderKind,
    /// The space it is or is in; `null` for the folder that holds the shared spaces.
    pub space_id: Option<Uuid>,
    /// The viewer may put things in it, rename, move or delete it.
    pub can_edit: bool,
    /// The newest change to it or a file in it; `null` for an empty space or app folder.
    pub modified_at: Option<DateTime<Utc>>,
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
    /// The photo, document, inbox item or Files-area file it belongs to.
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
    /// What the folder itself is (`null` for the top).
    pub kind: Option<FolderKind>,
    /// The space the folder is or is in (`null` for the top).
    pub space_id: Option<Uuid>,
    /// The viewer may put things in this folder.
    pub can_edit: bool,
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
    companion: bool,
}

const FILE_COLS: &str = "x.space_id AS raw_space, x.created_at, f.id AS file_id, f.filename, f.mime, \
     f.size_bytes, f.identity_id IS NOT NULL AS encrypted, l.name AS storage";

/// The spaces the viewer reaches, with their folder names, and how many segments they take.
struct Spaces {
    names: HashMap<Uuid, String>,
    family: Option<Uuid>,
}

impl Spaces {
    fn path(&self, space: Uuid) -> Vec<String> {
        let name = self
            .names
            .get(&space)
            .cloned()
            .unwrap_or_else(|| "Member".into());
        name.split('/').map(String::from).collect()
    }
}

/// Every file and folder the viewer may see, with their paths. Clashing file names get ` (2)`,
/// ` (3)`… in the order the items were added.
pub async fn index(db: &PgPool, viewer: &Viewer, apps: AppSet) -> Result<Index> {
    let visible = Viewer::sql("x.space_id", 2);
    let hid = viewer.household_id;
    let spaces = load_spaces(db, viewer).await?;
    let mut folders: BTreeMap<Vec<String>, Folder> = BTreeMap::new();
    let add = |folders: &mut BTreeMap<Vec<String>, Folder>,
               path: Vec<String>,
               place: Place,
               modified_at: Option<DateTime<Utc>>| {
        let can_edit = match place {
            Place::Spaces | Place::Space(_) | Place::Inbox(_) => false,
            p => p.space().is_some_and(|s| viewer.can_edit(s)),
        };
        folders.entry(path.clone()).or_insert(Folder {
            path,
            place,
            can_edit,
            modified_at,
        });
    };

    // Spaces and their apps, even empty: something can be put there.
    for &space in spaces.names.keys() {
        let path = spaces.path(space);
        if path.len() > 1 {
            add(&mut folders, vec![SPACES.into()], Place::Spaces, None);
        }
        add(&mut folders, path.clone(), Place::Space(space), None);
        let app = |name: &str| {
            let mut p = path.clone();
            p.push(name.into());
            p
        };
        if apps.contains(AppId::Photos) {
            add(&mut folders, app("Photos"), Place::Photos(space), None);
        }
        if apps.contains(AppId::Documents) {
            add(
                &mut folders,
                app("Documents"),
                Place::Documents(space),
                None,
            );
        }
        add(&mut folders, app(FILES), Place::Files(space), None);
    }

    // Albums, Documents folders and Files folders, empty ones too.
    let albums = if apps.contains(AppId::Photos) {
        album_nodes(db, hid).await?
    } else {
        HashMap::new()
    };
    if apps.contains(AppId::Photos) {
        let rows: Vec<(Uuid, Uuid, DateTime<Utc>)> = sqlx::query_as(&format!(
            "SELECT x.id, x.space_id, x.created_at FROM albums x
             WHERE x.household_id = $1 AND {visible}"
        ))
        .bind(hid)
        .bind(viewer.bind())
        .fetch_all(db)
        .await?;
        for (id, space, at) in rows {
            let owner = (Some(space) != spaces.family).then_some(space);
            if let Some(dirs) = album_dirs(&albums, Some(id), owner) {
                let mut path = spaces.path(space);
                path.push("Photos".into());
                path.extend(dirs);
                add(&mut folders, path, Place::Album(id, space), Some(at));
            }
        }
    }
    let doc_folders = if apps.contains(AppId::Documents) {
        folder_names(db, hid).await?
    } else {
        HashMap::new()
    };
    if apps.contains(AppId::Documents) {
        let rows: Vec<(Uuid, Uuid, DateTime<Utc>)> = sqlx::query_as(&format!(
            "SELECT x.id, x.space_id, x.updated_at FROM folders x
             WHERE x.household_id = $1 AND {visible}"
        ))
        .bind(hid)
        .bind(viewer.bind())
        .fetch_all(db)
        .await?;
        for (id, space, at) in rows {
            let mut path = spaces.path(space);
            path.push("Documents".into());
            path.extend(chain(&doc_folders, Some(id)));
            add(&mut folders, path, Place::DocFolder(id, space), Some(at));
        }
    }
    let drive = drive_folders(db, hid).await?;
    for (id, f) in &drive {
        if !spaces.names.contains_key(&f.space) || trashed(&drive, Some(*id)) {
            continue;
        }
        let mut path = spaces.path(f.space);
        path.push(FILES.into());
        path.extend(drive_chain(&drive, Some(*id)));
        add(
            &mut folders,
            path,
            Place::Drive(*id, f.space),
            Some(f.updated_at),
        );
    }

    // Files.
    let photos: Vec<Row> = if apps.contains(AppId::Photos) {
        sqlx::query_as(&format!(
            "SELECT x.id AS item_id, {FILE_COLS}, coalesce(x.taken_at, x.created_at) AS at,
                    x.created_at AS modified_at, NULL::text AS title, NULL::uuid AS folder_id,
                    x.home_album_id AS album_id, coalesce(f.id = x.motion_file_id, false) AS companion
             FROM photos x JOIN files f ON f.id IN (x.file_id, x.motion_file_id)
             LEFT JOIN storage_locations l ON l.id = f.location_id
             WHERE x.household_id = $1 AND {visible}
             ORDER BY x.created_at, x.id, f.id = x.motion_file_id"
        ))
        .bind(hid)
        .bind(viewer.bind())
        .fetch_all(db)
        .await?
    } else {
        vec![]
    };
    let documents: Vec<Row> = if apps.contains(AppId::Documents) {
        sqlx::query_as(&format!(
            "SELECT x.id AS item_id, {FILE_COLS}, x.created_at AS at,
                    x.updated_at AS modified_at, x.title, x.folder_id, NULL::uuid AS album_id,
                    false AS companion
             FROM documents x JOIN files f ON f.id = x.file_id
             LEFT JOIN storage_locations l ON l.id = f.location_id
             WHERE x.household_id = $1 AND {visible}
             ORDER BY x.created_at, x.id"
        ))
        .bind(hid)
        .bind(viewer.bind())
        .fetch_all(db)
        .await?
    } else {
        vec![]
    };
    let inbox: Vec<Row> = sqlx::query_as(&format!(
        "SELECT x.id AS item_id, {FILE_COLS}, x.created_at AS at,
                x.updated_at AS modified_at, NULL::text AS title, NULL::uuid AS folder_id,
                NULL::uuid AS album_id, false AS companion
         FROM inbox_items x JOIN files f ON f.id = x.file_id
         LEFT JOIN storage_locations l ON l.id = f.location_id
         WHERE x.household_id = $1 AND {visible}
           AND x.status IN ('processing', 'review', 'failed')
         ORDER BY x.created_at, x.id"
    ))
    .bind(hid)
    .bind(viewer.bind())
    .fetch_all(db)
    .await?;
    let drive_files: Vec<Row> = sqlx::query_as(&format!(
        "SELECT x.id AS item_id, {FILE_COLS}, x.created_at AS at,
                x.updated_at AS modified_at, x.name AS title, x.folder_id,
                NULL::uuid AS album_id, false AS companion
         FROM drive_files x JOIN files f ON f.id = x.file_id
         LEFT JOIN storage_locations l ON l.id = f.location_id
         WHERE x.household_id = $1 AND {visible} AND x.deleted_at IS NULL
         ORDER BY x.created_at, x.id"
    ))
    .bind(hid)
    .bind(viewer.bind())
    .fetch_all(db)
    .await?;

    let mut out: Vec<(Vec<String>, String, Row, FileKind)> = Vec::new();
    for r in photos {
        let owner = (Some(r.raw_space) != spaces.family).then_some(r.raw_space);
        let mut dir = spaces.path(r.raw_space);
        dir.push("Photos".into());
        dir.extend(
            album_dirs(&albums, r.album_id, owner)
                .unwrap_or_else(|| vec![r.at.year().to_string(), format!("{:02}", r.at.month())]),
        );
        let name = clean_name(&r.filename);
        out.push((dir, name, r, FileKind::Photo));
    }
    for r in documents {
        let mut dir = spaces.path(r.raw_space);
        dir.push("Documents".into());
        dir.extend(chain(&doc_folders, r.folder_id));
        let name = titled(r.title.as_deref().unwrap_or(&r.filename), &r.filename);
        out.push((dir, name, r, FileKind::Document));
    }
    for r in inbox {
        let mut dir = spaces.path(r.raw_space);
        dir.push("Inbox".into());
        let name = clean_name(&r.filename);
        out.push((dir, name, r, FileKind::Inbox));
    }
    for r in drive_files {
        if trashed(&drive, r.folder_id) {
            continue;
        }
        let mut dir = spaces.path(r.raw_space);
        dir.push(FILES.into());
        dir.extend(drive_chain(&drive, r.folder_id));
        let name = clean_name(r.title.as_deref().unwrap_or(&r.filename));
        out.push((dir, name, r, FileKind::File));
    }

    // Names are unique per folder, as on a storage (ignoring case, like most NAS do); a
    // folder's name is taken too.
    let mut taken: HashSet<String> = folders.keys().map(|p| p.join("/").to_lowercase()).collect();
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
        let space_len = spaces.path(r.raw_space).len();
        // Folders on the way that aren't albums, Documents or Files folders: years and months
        // of photos, and the Inbox.
        for depth in space_len + 1..dir.len() + 1 {
            let p = dir[..depth].to_vec();
            if folders.contains_key(&p) {
                continue;
            }
            let place = match kind {
                FileKind::Photo => Place::Date(r.raw_space),
                FileKind::Inbox => Place::Inbox(r.raw_space),
                FileKind::Document => Place::Documents(r.raw_space),
                FileKind::File => Place::Files(r.raw_space),
            };
            add(&mut folders, p, place, None);
        }
        let has_thumb = kind == FileKind::Photo || thumbable(&r.mime, r.size_bytes);
        let can_edit = viewer.can_edit(r.raw_space);
        let mut path = dir;
        path.push(file);
        entries.push(Entry {
            space_id: r.raw_space,
            space_len,
            created_at: r.created_at,
            modified_at: r.modified_at,
            can_edit,
            has_thumb,
            companion: r.companion,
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
    Ok(Index { entries, folders })
}

/// Every file the viewer may see, with its path.
pub async fn entries(db: &PgPool, viewer: &Viewer, apps: AppSet) -> Result<Vec<Entry>> {
    Ok(index(db, viewer, apps).await?.entries)
}

/// The spaces the viewer reaches and their folder names: `shared` for Family, the member's
/// name, `spaces/<name>` for a shared space; two with the same name get ` (2)`.
async fn load_spaces(db: &PgPool, viewer: &Viewer) -> Result<Spaces> {
    let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
        "SELECT s.id, s.kind, coalesce(s.name, u.name, 'Member') FROM spaces s
         LEFT JOIN users u ON u.id = s.owner_user_id
         WHERE s.household_id = $1 AND s.archived_at IS NULL
           AND ($2::uuid[] IS NULL OR s.id = ANY($2))
         ORDER BY s.kind, u.created_at, s.created_at, s.id",
    )
    .bind(viewer.household_id)
    .bind(viewer.bind())
    .fetch_all(db)
    .await?;
    let mut used: HashSet<String> = HashSet::from([SHARED.to_string(), SPACES.to_string()]);
    let mut names = HashMap::new();
    let mut family = None;
    for (id, kind, name) in rows {
        if kind == "family" {
            family = Some(id);
            names.insert(id, SHARED.to_string());
            continue;
        }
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
        names.insert(id, name);
    }
    Ok(Spaces { names, family })
}

/// The folder of each space the viewer reaches, as in Files paths.
pub async fn space_folders(db: &PgPool, viewer: &Viewer) -> Result<HashMap<Uuid, String>> {
    Ok(load_spaces(db, viewer).await?.names)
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

/// A folder of the Files area, as the index needs it.
#[derive(Debug, Clone)]
pub struct DriveFolder {
    pub parent: Option<Uuid>,
    pub name: String,
    pub space: Uuid,
    pub deleted: bool,
    pub updated_at: DateTime<Utc>,
}

/// Every Files-area folder of the household, those in the Trash too.
pub async fn drive_folders(db: &PgPool, household: Uuid) -> Result<HashMap<Uuid, DriveFolder>> {
    type Row = (Uuid, Option<Uuid>, String, Uuid, bool, DateTime<Utc>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, parent_id, name, space_id, deleted_at IS NOT NULL, updated_at
         FROM drive_folders WHERE household_id = $1",
    )
    .bind(household)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, parent, name, space, deleted, updated_at)| {
            (
                id,
                DriveFolder {
                    parent,
                    name,
                    space,
                    deleted,
                    updated_at,
                },
            )
        })
        .collect())
}

/// Whether `folder` or a folder above it is in the Trash.
pub fn trashed(folders: &HashMap<Uuid, DriveFolder>, folder: Option<Uuid>) -> bool {
    let mut next = folder;
    let mut depth = 0;
    while let Some(id) = next {
        let Some(f) = folders.get(&id) else {
            return false;
        };
        if f.deleted {
            return true;
        }
        next = f.parent;
        depth += 1;
        if depth > 64 {
            return false;
        }
    }
    false
}

/// Files-area folder names from the top down to `folder`.
fn drive_chain(folders: &HashMap<Uuid, DriveFolder>, folder: Option<Uuid>) -> Vec<String> {
    let mut names = Vec::new();
    let mut next = folder;
    while let Some(id) = next {
        let Some(f) = folders.get(&id) else {
            break;
        };
        names.push(clean_name(&f.name));
        next = f.parent;
        if names.len() > 64 {
            break;
        }
    }
    names.reverse();
    names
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
pub fn titled(title: &str, filename: &str) -> String {
    let ext = extension(filename);
    if ext.is_empty() || title.to_ascii_lowercase().ends_with(&ext) {
        clean_name(title)
    } else {
        clean_name(&format!("{}{ext}", title.trim()))
    }
}

/// `.pdf` of `lease.PDF`; empty without one (or a very long one).
pub fn extension(filename: &str) -> String {
    match filename.rfind('.') {
        Some(i) if i > 0 && filename.len() - i <= 10 => filename[i..].to_ascii_lowercase(),
        _ => String::new(),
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

/// The entries in the folder at `path` and below.
pub fn under<'a>(entries: &'a [Entry], path: &[String]) -> Vec<&'a Entry> {
    entries
        .iter()
        .filter(|e| e.folder().len() >= path.len() && e.folder()[..path.len()] == *path)
        .collect()
}

impl Entry {
    /// The file as the tree lists it.
    pub fn tree_file(&self) -> TreeFile {
        TreeFile {
            id: self.file_id,
            name: self.name().to_string(),
            path: self.path_string(),
            size: self.size,
            mime: self.mime.clone(),
            encrypted: self.encrypted,
            storage: self.storage.clone(),
            kind: self.kind,
            item_id: self.item_id,
            created_at: self.created_at,
            modified_at: self.modified_at,
            has_thumb: self.has_thumb,
            can_edit: self.can_edit,
        }
    }
}

impl Index {
    /// A folder as the tree lists it, with what is in it.
    pub fn tree_folder(&self, f: &Folder) -> TreeFolder {
        let inside = under(&self.entries, &f.path);
        let mut storages: Vec<Option<String>> = Vec::new();
        for e in &inside {
            if !storages.contains(&e.storage) {
                storages.push(e.storage.clone());
            }
        }
        TreeFolder {
            name: f.name().to_string(),
            path: f.path_string(),
            kind: f.place.kind(),
            space_id: f.place.space(),
            can_edit: f.can_edit,
            modified_at: inside
                .iter()
                .map(|e| e.modified_at)
                .max()
                .max(f.modified_at),
            files: inside.len() as i64,
            bytes: inside.iter().map(|e| e.size).sum(),
            encrypted: !inside.is_empty() && inside.iter().all(|e| e.encrypted),
            storages,
        }
    }

    /// A folder that is an item (an album, a Documents or a Files folder), by its id.
    pub fn folder_by_id(&self, id: Uuid) -> Option<&Folder> {
        self.folders.values().find(|f| {
            matches!(f.place, Place::Album(a, _) | Place::DocFolder(a, _) | Place::Drive(a, _) if a == id)
        })
    }

    pub fn folder(&self, path: &[String]) -> Option<&Folder> {
        self.folders.get(path)
    }

    pub fn file(&self, path: &[String]) -> Option<&Entry> {
        self.entries.iter().find(|e| e.path == path)
    }

    /// The path of a folder by what it is.
    pub fn path_of(&self, place: Place) -> Option<&Folder> {
        self.folders.values().find(|f| f.place == place)
    }

    /// The path of a file by its item.
    pub fn path_of_item(&self, kind: FileKind, item: Uuid) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|e| e.kind == kind && e.item_id == item && !e.companion)
    }

    /// The folders right inside `path`.
    pub fn children(&self, path: &[String]) -> Vec<&Folder> {
        self.folders
            .values()
            .filter(|f| f.path.len() == path.len() + 1 && f.path[..path.len()] == *path)
            .collect()
    }

    /// The top of Files in the app: one folder per space the member selected, which opens its
    /// Files area (`shared/Files`) and counts only what is there. Their own first, then Family,
    /// the shared spaces, and children's.
    pub fn home(&self, viewer: &Viewer) -> Tree {
        let mut spaces: Vec<(u8, String, &Folder)> = self
            .folders
            .values()
            .filter_map(|f| match f.place {
                Place::Files(id) if viewer.shows(id) => {
                    let space = &f.path[..f.path.len() - 1];
                    let rank = if viewer.personal() == Some(id) {
                        0
                    } else if space == [SHARED] {
                        1
                    } else if space.len() > 1 {
                        2
                    } else {
                        3
                    };
                    Some((rank, space.last()?.clone(), f))
                }
                _ => None,
            })
            .collect();
        spaces.sort_by_key(|(rank, name, _)| (*rank, name.to_lowercase()));
        let folders: Vec<TreeFolder> = spaces
            .into_iter()
            .map(|(_, name, f)| TreeFolder {
                name,
                kind: FolderKind::Space,
                ..self.tree_folder(f)
            })
            .collect();
        Tree {
            path: String::new(),
            kind: None,
            space_id: None,
            can_edit: false,
            total_files: folders.iter().map(|f| f.files).sum(),
            total_bytes: folders.iter().map(|f| f.bytes).sum(),
            folders,
            files: vec![],
        }
    }

    /// The folder at `path`: its sub-folders and its files. 404 when there is no such folder
    /// (the root always exists).
    pub fn tree(&self, path: &[String]) -> Result<Tree> {
        let here = self.folder(path);
        if here.is_none() && !path.is_empty() {
            return Err(Error::not_found("folder"));
        }
        let inside = under(&self.entries, path);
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
            modified_at: Option<DateTime<Utc>>,
        }
        let mut acc: BTreeMap<String, Acc> = BTreeMap::new();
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
                let a = acc.entry(e.path[path.len()].clone()).or_insert(Acc {
                    files: 0,
                    bytes: 0,
                    encrypted: true,
                    storages: vec![],
                    modified_at: None,
                });
                a.files += 1;
                a.bytes += e.size;
                a.encrypted &= e.encrypted;
                a.modified_at = a.modified_at.max(Some(e.modified_at));
                if !a.storages.contains(&e.storage) {
                    a.storages.push(e.storage.clone());
                }
            }
        }
        files.sort_by_key(|f| f.name.to_lowercase());
        let mut folders: Vec<TreeFolder> = self
            .children(path)
            .into_iter()
            .map(|f| {
                let name = f.name().to_string();
                let a = acc.get(&name);
                TreeFolder {
                    path: join(&name),
                    kind: f.place.kind(),
                    space_id: f.place.space(),
                    can_edit: f.can_edit,
                    modified_at: a.and_then(|a| a.modified_at).max(f.modified_at),
                    files: a.map_or(0, |a| a.files),
                    bytes: a.map_or(0, |a| a.bytes),
                    encrypted: a.is_some_and(|a| a.encrypted),
                    storages: a.map(|a| a.storages.clone()).unwrap_or_default(),
                    name,
                }
            })
            .collect();
        // Spaces: shared first, then members by name, then the shared spaces; apps in app
        // order; in Photos, years and months newest first, then albums by name; other folders
        // by name.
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
                ["Photos", "Documents", FILES, "Inbox"]
                    .iter()
                    .position(|x| *x == n)
            };
            folders.sort_by_key(|f| rank(&f.name));
        } else if in_photos {
            // Years and months, and albums named like them (filed by date), newest first.
            let number = |f: &TreeFolder| {
                matches!(f.kind, FolderKind::Date | FolderKind::Album)
                    .then(|| f.name.parse::<u32>().ok())
                    .flatten()
            };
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
            kind: here.map(|f| f.place.kind()),
            space_id: here.and_then(|f| f.place.space()),
            can_edit: here.is_some_and(|f| f.can_edit && f.place.holds_files()),
            total_files: inside.len() as i64,
            total_bytes: inside.iter().map(|e| e.size).sum(),
            folders,
            files,
        })
    }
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
            FILES => FileKind::File,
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
            companion: false,
        }
    }

    /// An index of these files, with the folders `index()` would add for them.
    fn idx(entries: Vec<Entry>, extra: &[(&str, Place)]) -> Index {
        let s = Uuid::nil();
        let mut folders = BTreeMap::new();
        let mut put = |p: &str, place: Place| {
            let path: Vec<String> = p.split('/').map(String::from).collect();
            let can_edit = !matches!(place, Place::Spaces | Place::Space(_) | Place::Inbox(_))
                && path[0] != SPACES;
            folders.entry(path.clone()).or_insert(Folder {
                path,
                place,
                can_edit,
                modified_at: None,
            });
        };
        for (p, place) in extra {
            put(p, *place);
        }
        for e in &entries {
            for depth in 1..e.path.len() {
                let p = e.path[..depth].join("/");
                let place = if depth < e.space_len {
                    Place::Spaces
                } else if depth == e.space_len {
                    Place::Space(s)
                } else if depth == e.space_len + 1 {
                    match e.kind {
                        FileKind::Photo => Place::Photos(s),
                        FileKind::Document => Place::Documents(s),
                        FileKind::File => Place::Files(s),
                        FileKind::Inbox => Place::Inbox(s),
                    }
                } else {
                    Place::Date(s)
                };
                put(&p, place);
            }
        }
        Index { entries, folders }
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
        let s = Uuid::nil();
        let all = idx(
            vec![
                e("shared/Photos/2025/01/a.jpg", 10, true),
                e("shared/Photos/2026/02/b.jpg", 20, true),
                e("shared/Photos/2026/02/c.jpg", 5, false),
                e("Ana/Documents/Taxes/d.pdf", 7, false),
                e("Ana/Documents/e.pdf", 1, false),
            ],
            &[("Ana/Documents/Taxes", Place::DocFolder(s, s))],
        );
        let root = all.tree(&[]).unwrap();
        assert_eq!(root.total_files, 5);
        assert_eq!(
            root.folders
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>(),
            vec!["shared", "Ana"]
        );
        let years = all.tree(&split_path("shared/Photos").unwrap()).unwrap();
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
        let docs = all.tree(&split_path("Ana/Documents").unwrap()).unwrap();
        assert_eq!(docs.folders.len(), 1);
        assert_eq!(docs.files.len(), 1);
        assert_eq!(docs.files[0].path, "Ana/Documents/e.pdf");
        assert!(all.tree(&split_path("Nobody/Photos").unwrap()).is_err());
    }

    #[test]
    fn folders_say_what_they_are() {
        let s = Uuid::nil();
        let all = idx(
            vec![
                e("shared/Photos/2025/01/a.jpg", 1, false),
                e("shared/Photos/Trips/2025/b.jpg", 1, false),
                e("shared/Documents/Taxes/c.pdf", 1, false),
                e("spaces/Grandparents/Photos/d.jpg", 1, false),
            ],
            &[
                ("shared/Photos/Trips", Place::Album(s, s)),
                ("shared/Documents/Taxes", Place::DocFolder(s, s)),
                ("shared/Files", Place::Files(s)),
                ("shared/Files/Empty", Place::Drive(s, s)),
            ],
        );
        let kinds = |p: &str| {
            all.tree(&split_path(p).unwrap())
                .unwrap()
                .folders
                .into_iter()
                .map(|f| (f.name, f.kind, f.can_edit))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            kinds(""),
            vec![
                ("shared".into(), FolderKind::Space, false),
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
                ("Files".into(), FolderKind::App, true),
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
            kinds("shared/Documents"),
            vec![("Taxes".into(), FolderKind::Folder, true)]
        );
        // An empty folder is still there.
        let files = all.tree(&split_path("shared/Files").unwrap()).unwrap();
        assert_eq!(files.folders[0].name, "Empty");
        assert_eq!(files.folders[0].files, 0);
        assert!(files.can_edit);
        assert!(all.tree(&split_path("shared/Files/Empty").unwrap()).is_ok());
        assert!(!all.tree(&split_path("shared").unwrap()).unwrap().can_edit);
    }
}
