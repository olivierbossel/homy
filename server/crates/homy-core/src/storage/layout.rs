//! Readable paths for files on connected storages: what a member would name them by hand.
//!
//! - `<space>/Photos/<album>/<sub-album…>/<file name>` for a photo filed in an album
//! - `<space>/Photos/<year>/<month>/<file name>` for other photos
//! - `<space>/Documents/<folders…>/<title>.<ext>`
//! - `<space>/Inbox/<file name>`
//! - a Live Photo's motion next to its still, under its own file name
//! - `.homy/thumbs/<photo id>[-preview|-video].<ext>` for thumbnails, previews, video posters and
//!   copies of videos browsers play
//! - `.homy/versions/<version id>.<ext>` for the earlier versions of edited files
//! - `shared/Other/<file name>` for anything else
//!
//! `<space>` is `shared` for the Family space, or the member's name.

use super::Target;
use crate::Result;
use chrono::{DateTime, Datelike, Utc};
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

/// Characters SMB and Windows refuse in names.
const FORBIDDEN: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];
const MAX_NAME: usize = 120;

/// One path segment that every storage accepts.
pub fn clean_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| {
            if FORBIDDEN.contains(&c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    s = s.trim().trim_end_matches(['.', ' ']).to_string();
    if s.chars().count() > MAX_NAME {
        let (stem, ext) = split_ext(&s);
        let keep = MAX_NAME.saturating_sub(ext.chars().count());
        s = format!(
            "{}{ext}",
            stem.chars().take(keep).collect::<String>().trim_end()
        );
    }
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        s = format!("_{s}");
    }
    if s.is_empty() || s.chars().all(|c| c == '.') {
        "file".into()
    } else {
        s
    }
}

/// `("photo", ".jpg")`; no extension for dotfiles or names without one.
fn split_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 && name.len() - i <= 10 => (&name[..i], &name[i..]),
        _ => (name, ""),
    }
}

/// The path with ` (n)` before its extension, for `n > 1`.
pub fn with_suffix(path: &str, n: u32) -> String {
    if n <= 1 {
        return path.into();
    }
    let (dir, file) = match path.rfind('/') {
        Some(i) => (&path[..=i], &path[i + 1..]),
        None => ("", path),
    };
    let (stem, ext) = split_ext(file);
    format!("{dir}{stem} ({n}){ext}")
}

/// Whether `current` is `wanted`, maybe with a ` (n)` suffix.
pub fn same_place(current: &str, wanted: &str) -> bool {
    if current == wanted {
        return true;
    }
    let (wstem, wext) = split_ext(wanted);
    let Some(rest) = current
        .strip_prefix(wstem)
        .and_then(|r| r.strip_suffix(wext))
    else {
        return false;
    };
    rest.strip_prefix(" (")
        .and_then(|r| r.strip_suffix(')'))
        .is_some_and(|n| n.parse::<u32>().is_ok_and(|n| n > 1))
}

/// The key that makes paths unique on a storage (most NAS ignore case).
pub fn path_key(path: &str) -> String {
    path.to_lowercase()
}

fn ext_of(filename: &str) -> String {
    let (_, ext) = split_ext(filename);
    ext.to_ascii_lowercase()
}

/// A document's file name: its title plus the file's extension.
fn titled(title: &str, filename: &str) -> String {
    let ext = ext_of(filename);
    if ext.is_empty() || title.to_ascii_lowercase().ends_with(&ext) {
        clean_name(title)
    } else {
        clean_name(&format!("{}{ext}", title.trim()))
    }
}

/// What a file is for, and where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub target: Target,
    pub path: String,
}

/// The folder of the Family space.
pub const SHARED: &str = "shared";
/// The folder holding shared spaces, one folder each.
pub const SPACES: &str = "spaces";

/// A member's folder name: their name, never the Family space's.
pub fn member_folder(name: &str) -> String {
    let name = clean_name(name);
    if name.eq_ignore_ascii_case(SHARED) || name.eq_ignore_ascii_case(SPACES) {
        format!("{name} (member)")
    } else {
        name
    }
}

/// An album as the layout needs it: its parent, name and space (`None` for Family).
pub type AlbumNode = (Option<Uuid>, String, Option<Uuid>);

/// A photo's folders below `Photos`: the albums from the top down to its home album, if every
/// one of them is in the Family space or the photo owner's own, so a storage never shows another
/// member's album names. `None` when the photo goes by date.
pub fn album_dirs(
    albums: &HashMap<Uuid, AlbumNode>,
    home: Option<Uuid>,
    owner: Option<Uuid>,
) -> Option<Vec<String>> {
    let mut names = Vec::new();
    let mut next = home;
    while let Some(id) = next {
        let (parent, name, album_owner) = albums.get(&id)?;
        if album_owner.is_some() && *album_owner != owner {
            return None;
        }
        names.push(clean_name(name));
        next = *parent;
        if names.len() > 32 {
            return None;
        }
    }
    names.reverse();
    (!names.is_empty()).then_some(names)
}

/// The albums from `album` up to the top.
async fn album_chain(db: &PgPool, album: Uuid) -> Result<HashMap<Uuid, AlbumNode>> {
    let rows: Vec<(Uuid, Option<Uuid>, String, Option<Uuid>)> = sqlx::query_as(
        "WITH RECURSIVE up AS (
             SELECT id, parent_id, name, private_space(space_id) AS space_id, 0 AS depth FROM albums WHERE id = $1
             UNION ALL
             SELECT a.id, a.parent_id, a.name, private_space(a.space_id), up.depth + 1
             FROM albums a JOIN up ON a.id = up.parent_id WHERE up.depth < 32
         ) SELECT id, parent_id, name, space_id FROM up",
    )
    .bind(album)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, p, n, o)| (id, (p, n, o)))
        .collect())
}

/// The top folder of a space (`None` for Family): `shared`, the member's name for a personal
/// space, `spaces/<name>` for a shared space.
async fn space(db: &PgPool, space: Option<Uuid>) -> Result<String> {
    let Some(space) = space else {
        return Ok(SHARED.into());
    };
    let row: Option<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT s.kind, s.name, u.name FROM spaces s LEFT JOIN users u ON u.id = s.owner_user_id
         WHERE s.id = $1",
    )
    .bind(space)
    .fetch_optional(db)
    .await?;
    Ok(match row {
        Some((kind, Some(name), _)) if kind == "shared" => {
            format!("{SPACES}/{}", clean_name(&name))
        }
        Some((_, _, member)) => member_folder(&member.unwrap_or_else(|| "Member".into())),
        None => SHARED.into(),
    })
}

/// Where the file belongs, from what uses it. `None` while nothing does yet, or, with `settle`,
/// while the photo or document using it is still being processed (its date or title may
/// change).
pub async fn placement(db: &PgPool, file_id: Uuid, settle: bool) -> Result<Option<Placement>> {
    let filename: Option<String> = sqlx::query_scalar("SELECT filename FROM files WHERE id = $1")
        .bind(file_id)
        .fetch_optional(db)
        .await?;
    let Some(filename) = filename else {
        return Ok(None);
    };

    // An earlier version of an edited file, out of the way of the current one.
    let version: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM file_versions WHERE file_id = $1")
            .bind(file_id)
            .fetch_optional(db)
            .await?;
    if let Some(id) = version {
        return Ok(Some(Placement {
            target: Target::Default,
            path: format!(".homy/versions/{id}{}", ext_of(&filename)),
        }));
    }

    // Owner, date, still settling, home album.
    type PhotoRow = (Option<Uuid>, DateTime<Utc>, bool, Option<Uuid>);
    let photo: Option<PhotoRow> = sqlx::query_as(
        "SELECT private_space(space_id), coalesce(taken_at, created_at),
                status = 'pending' OR home_pattern IS NOT NULL, home_album_id
         FROM photos WHERE file_id = $1 OR motion_file_id = $1 LIMIT 1",
    )
    .bind(file_id)
    .fetch_optional(db)
    .await?;
    if let Some((owner, at, pending, home)) = photo {
        if settle && pending {
            return Ok(None);
        }
        let albums = match home {
            Some(a) => album_chain(db, a).await?,
            None => HashMap::new(),
        };
        let dirs = album_dirs(&albums, home, owner)
            .unwrap_or_else(|| vec![at.year().to_string(), format!("{:02}", at.month())]);
        return Ok(Some(Placement {
            target: Target::Photos,
            path: format!(
                "{}/Photos/{}/{}",
                space(db, owner).await?,
                dirs.join("/"),
                clean_name(&filename)
            ),
        }));
    }

    let derived: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, CASE WHEN preview_file_id = $1 THEN '-preview'
                         WHEN video_file_id = $1 THEN '-video' ELSE '' END
         FROM photos
         WHERE thumb_file_id = $1 OR preview_file_id = $1 OR video_file_id = $1 LIMIT 1",
    )
    .bind(file_id)
    .fetch_optional(db)
    .await?;
    if let Some((photo, kind)) = derived {
        return Ok(Some(Placement {
            target: Target::Thumbnails,
            path: format!(".homy/thumbs/{photo}{kind}{}", ext_of(&filename)),
        }));
    }

    let doc: Option<(Option<Uuid>, String, Option<String>, bool)> = sqlx::query_as(
        "WITH RECURSIVE chain AS (
             SELECT f.id, f.parent_id, f.name, 0 AS depth
             FROM documents d JOIN folders f ON f.id = d.folder_id WHERE d.file_id = $1
             UNION ALL
             SELECT p.id, p.parent_id, p.name, c.depth + 1
             FROM folders p JOIN chain c ON p.id = c.parent_id WHERE c.depth < 32
         )
         SELECT private_space(d.space_id), d.title,
                (SELECT string_agg(name, E'\\x1f' ORDER BY depth DESC) FROM chain),
                d.status = 'pending'
         FROM documents d WHERE d.file_id = $1 ORDER BY d.created_at LIMIT 1",
    )
    .bind(file_id)
    .fetch_optional(db)
    .await?;
    if let Some((owner, title, folders, pending)) = doc {
        if settle && pending {
            return Ok(None);
        }
        let mut path = format!("{}/Documents", space(db, owner).await?);
        for f in folders.iter().flat_map(|f| f.split('\u{1f}')) {
            path.push('/');
            path.push_str(&clean_name(f));
        }
        path.push('/');
        path.push_str(&titled(&title, &filename));
        return Ok(Some(Placement {
            target: Target::Documents,
            path,
        }));
    }

    // A file of the Files area, under its folders; in the Trash, out of the way.
    type DriveRow = (Option<Uuid>, Uuid, String, Option<String>, bool);
    let drive: Option<DriveRow> = sqlx::query_as(
        "WITH RECURSIVE chain AS (
             SELECT f.id, f.parent_id, f.name, f.deleted_at, 0 AS depth
             FROM drive_files d JOIN drive_folders f ON f.id = d.folder_id WHERE d.file_id = $1
             UNION ALL
             SELECT p.id, p.parent_id, p.name, p.deleted_at, c.depth + 1
             FROM drive_folders p JOIN chain c ON p.id = c.parent_id WHERE c.depth < 64
         )
         SELECT private_space(d.space_id), d.id, d.name,
                (SELECT string_agg(name, E'\\x1f' ORDER BY depth DESC) FROM chain),
                d.deleted_at IS NOT NULL
                    OR EXISTS (SELECT 1 FROM chain WHERE deleted_at IS NOT NULL)
         FROM drive_files d WHERE d.file_id = $1 LIMIT 1",
    )
    .bind(file_id)
    .fetch_optional(db)
    .await?;
    if let Some((owner, id, name, folders, trashed)) = drive {
        if trashed {
            return Ok(Some(Placement {
                target: Target::Default,
                path: format!(".homy/trash/{id}{}", ext_of(&name)),
            }));
        }
        let mut path = format!("{}/Files", space(db, owner).await?);
        for f in folders.iter().flat_map(|f| f.split('\u{1f}')) {
            path.push('/');
            path.push_str(&clean_name(f));
        }
        path.push('/');
        path.push_str(&clean_name(&name));
        return Ok(Some(Placement {
            target: Target::Default,
            path,
        }));
    }

    let inbox: Option<(Option<Uuid>,)> = sqlx::query_as(
        "SELECT private_space(space_id) FROM inbox_items WHERE file_id = $1 LIMIT 1",
    )
    .bind(file_id)
    .fetch_optional(db)
    .await?;
    if let Some((owner,)) = inbox {
        return Ok(Some(Placement {
            target: Target::Inbox,
            path: format!(
                "{}/Inbox/{}",
                space(db, owner).await?,
                clean_name(&filename)
            ),
        }));
    }

    // A file of a task. The space is the file's own: a task that repeats hands its files on.
    let todo: Option<(Option<Uuid>,)> = sqlx::query_as(
        "SELECT private_space(f.space_id) FROM files f
         WHERE f.id = $1 AND EXISTS (SELECT 1 FROM todo_attachments a WHERE a.file_id = f.id)",
    )
    .bind(file_id)
    .fetch_optional(db)
    .await?;
    if let Some((owner,)) = todo {
        return Ok(Some(Placement {
            target: Target::Default,
            path: format!("{}/Todo/{}", space(db, owner).await?, clean_name(&filename)),
        }));
    }
    Ok(None)
}

/// For a file nothing uses.
pub fn other(filename: &str) -> Placement {
    Placement {
        target: Target::Default,
        path: format!("{SHARED}/Other/{}", clean_name(filename)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn members_never_take_the_shared_folder() {
        assert_eq!(member_folder("Ana Keller"), "Ana Keller");
        assert_eq!(member_folder("Shared"), "Shared (member)");
        assert_eq!(other("a.pdf").path, "shared/Other/a.pdf");
    }

    #[test]
    fn photos_follow_their_album() {
        let (me, other) = (Uuid::now_v7(), Uuid::now_v7());
        let (trips, y, secret) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        let albums = HashMap::from([
            (trips, (None, "Trips".to_string(), None)),
            (y, (Some(trips), "2026/12".to_string(), Some(me))),
            (secret, (Some(trips), "Secret".to_string(), Some(other))),
        ]);
        assert_eq!(album_dirs(&albums, None, None), None);
        assert_eq!(album_dirs(&albums, Some(trips), None).unwrap(), ["Trips"]);
        // My private sub-album holds my photos, never the Family's.
        assert_eq!(
            album_dirs(&albums, Some(y), Some(me)).unwrap(),
            ["Trips", "2026_12"]
        );
        assert_eq!(album_dirs(&albums, Some(y), None), None);
        assert_eq!(album_dirs(&albums, Some(secret), Some(me)), None);
        // A missing album: by date.
        assert_eq!(album_dirs(&albums, Some(Uuid::now_v7()), None), None);
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("a/b:c?.pdf"), "a_b_c_.pdf");
        assert_eq!(clean_name("  report. "), "report");
        assert_eq!(clean_name("CON.txt"), "_CON.txt");
        assert_eq!(clean_name(""), "file");
        let long = format!("{}.jpg", "x".repeat(300));
        let c = clean_name(&long);
        assert_eq!(c.chars().count(), MAX_NAME);
        assert!(c.ends_with(".jpg"));
    }

    #[test]
    fn suffixes() {
        assert_eq!(with_suffix("Photos/a.jpg", 1), "Photos/a.jpg");
        assert_eq!(with_suffix("Photos/a.jpg", 2), "Photos/a (2).jpg");
        assert_eq!(with_suffix("Other/README", 3), "Other/README (3)");
        assert!(same_place("Photos/a (2).jpg", "Photos/a.jpg"));
        // A rename that only changes case still renames.
        assert!(!same_place("Photos/a.jpg", "Photos/A.jpg"));
        assert!(!same_place("Photos/a (x).jpg", "Photos/a.jpg"));
        assert!(!same_place("Photos/b.jpg", "Photos/a.jpg"));
    }

    #[test]
    fn titles_keep_the_extension() {
        assert_eq!(titled("Lease", "scan.PDF"), "Lease.pdf");
        assert_eq!(titled("Lease.pdf", "scan.pdf"), "Lease.pdf");
        assert_eq!(titled("Notes", "notes"), "Notes");
    }
}
