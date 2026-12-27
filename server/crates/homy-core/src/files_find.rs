//! Finding things in Files: search by name (and by the text of documents), each member's
//! favorites (pinned files and folders) and recents (files they opened or added lately).
//!
//! Everything is resolved through the viewer's [`Index`], so a member only ever finds what they
//! can see, at its current path.

use crate::ai::AiDefaults;
use crate::apps::AppId;
use crate::files_ops::Ctx;
use crate::files_view::{self, Entry, FileKind, Index, Place, TreeFile, TreeFolder};
use crate::{Error, Result, documents, new_id};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// How many recents a member keeps.
pub const RECENTS: i64 = 50;
const MAX_HITS: usize = 200;

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FilesSearchQuery {
    /// Words to find in names (and in the text of documents).
    pub q: String,
    /// Only under this folder (everywhere when unset).
    pub within: Option<String>,
    /// `folder`, `image`, `video`, `audio`, `pdf`, `text`, `spreadsheet`, `archive` or `other`.
    pub r#type: Option<String>,
}

#[derive(Debug, Default, Serialize, ToSchema)]
pub struct FilesSearchResults {
    pub folders: Vec<TreeFolder>,
    pub files: Vec<TreeFile>,
    /// Paths of the files found by their text rather than their name.
    pub by_content: Vec<String>,
}

/// Lower-case, without accents: `Été` → `ete`.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ÿ' => 'y',
            c => c,
        })
        .collect()
}

/// Whether every word is in the name.
fn matches(name: &str, words: &[String]) -> bool {
    let name = fold(name);
    words.iter().all(|w| name.contains(w.as_str()))
}

/// What a file is, as the client groups them (see `filesType` in `@homy/core`).
pub fn type_group(mime: &str, name: &str) -> &'static str {
    let ext = files_view::extension(name);
    let ext = ext.trim_start_matches('.');
    if mime.starts_with("image/") {
        "image"
    } else if mime.starts_with("video/") {
        "video"
    } else if mime.starts_with("audio/") {
        "audio"
    } else if mime == "application/pdf" || ext == "pdf" {
        "pdf"
    } else if matches!(ext, "xls" | "xlsx" | "ods" | "numbers")
        || mime.contains("spreadsheet")
        || mime.contains("excel")
    {
        "spreadsheet"
    } else if matches!(
        ext,
        "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "bz2" | "xz"
    ) || mime.contains("zip")
        || mime.contains("compressed")
    {
        "archive"
    } else if mime.starts_with("text/")
        || mime == "application/json"
        || matches!(
            ext,
            "txt" | "md" | "csv" | "tsv" | "json" | "xml" | "yaml" | "yml" | "toml" | "log"
        )
    {
        "text"
    } else {
        "other"
    }
}

/// Files and folders whose name holds every word of `q`, and documents whose text matches it, in
/// the spaces the member selected, or in the folder `within` whatever its space. Spaces
/// themselves are not results: their folder names are not the names members read.
/// Best first: names that start with the words, then the newest.
pub async fn search(
    c: &Ctx<'_>,
    ai: &AiDefaults,
    models: &crate::models::Models,
    q: FilesSearchQuery,
) -> Result<FilesSearchResults> {
    let words: Vec<String> = fold(&q.q).split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return Ok(FilesSearchResults::default());
    }
    let idx = files_view::index(c.db, c.viewer, c.apps).await?;
    let within = files_view::split_path(q.within.as_deref().unwrap_or(""))?;
    if !within.is_empty() && idx.folder(&within).is_none() {
        return Err(Error::not_found("folder"));
    }
    let inside = |p: &[String], space: Uuid| {
        p.len() > within.len()
            && p[..within.len()] == within[..]
            && (!within.is_empty() || c.viewer.shows(space))
    };
    let kind = q.r#type.as_deref().filter(|t| !t.is_empty());
    let first = &words[0];
    let starts = |name: &str| fold(name).starts_with(first.as_str());

    let mut folders: Vec<_> = if kind.is_none_or(|k| k == "folder") {
        idx.folders
            .values()
            .filter(|f| match f.place {
                Place::Spaces | Place::Space(_) => false,
                p => p.space().is_some_and(|s| inside(&f.path, s)) && matches(f.name(), &words),
            })
            .collect()
    } else {
        vec![]
    };
    folders.sort_by_key(|f| (!starts(f.name()), f.path.len(), fold(f.name())));

    let wanted = |e: &Entry| {
        !e.companion
            && inside(&e.path, e.space_id)
            && kind.is_none_or(|k| type_group(&e.mime, e.name()) == k)
    };
    let mut files: Vec<&Entry> = if kind != Some("folder") {
        idx.entries
            .iter()
            .filter(|e| wanted(e) && matches(e.name(), &words))
            .collect()
    } else {
        vec![]
    };
    files.sort_by_key(|e| (!starts(e.name()), std::cmp::Reverse(e.modified_at)));

    // Documents by their text, after the names.
    let mut by_content = Vec::new();
    if kind != Some("folder") && c.apps.contains(AppId::Documents) {
        let found = documents::list(
            c.db,
            c.viewer,
            documents::DocumentQuery {
                q: Some(q.q.clone()),
                limit: Some(50),
                ..Default::default()
            },
            ai,
            models,
        )
        .await;
        // Text search is a bonus: names are still found when it fails (no AI, say).
        if let Ok(page) = found {
            let seen: HashSet<Uuid> = files.iter().map(|e| e.item_id).collect();
            for d in page.items {
                if seen.contains(&d.id) {
                    continue;
                }
                if let Some(e) = idx.path_of_item(FileKind::Document, d.id)
                    && wanted(e)
                {
                    by_content.push(e.path_string());
                    files.push(e);
                }
            }
        }
    }
    Ok(FilesSearchResults {
        folders: folders
            .into_iter()
            .take(MAX_HITS)
            .map(|f| idx.tree_folder(f))
            .collect(),
        files: files
            .into_iter()
            .take(MAX_HITS)
            .map(Entry::tree_file)
            .collect(),
        by_content,
    })
}

// ---------------------------------------------------------------- favorites

/// A pinned file or folder, where it is now.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Favorite {
    pub id: Uuid,
    pub name: String,
    pub path: String,
    pub folder: bool,
    /// What it is: a folder's kind, or a file's type (`image`, `pdf`…).
    pub kind: String,
}

pub(crate) fn kind_str(k: FileKind) -> &'static str {
    match k {
        FileKind::Photo => "photo",
        FileKind::Document => "document",
        FileKind::Inbox => "inbox",
        FileKind::File => "file",
    }
}

pub(crate) fn kind_of(s: &str) -> Option<FileKind> {
    Some(match s {
        "photo" => FileKind::Photo,
        "document" => FileKind::Document,
        "inbox" => FileKind::Inbox,
        "file" => FileKind::File,
        _ => return None,
    })
}

fn member(c: &Ctx<'_>) -> Result<Uuid> {
    c.viewer
        .user_id
        .ok_or_else(|| Error::validation("only members have favorites"))
}

/// What a favorite or a recent points to, by item when it is one.
fn reference(idx: &Index, path: &str) -> Result<(Option<String>, Option<Uuid>, String)> {
    let p = files_view::split_path(path)?;
    if p.is_empty() {
        return Err(Error::validation("That's the top of Files."));
    }
    if let Some(e) = idx.file(&p) {
        return Ok((
            Some(kind_str(e.kind).into()),
            Some(e.item_id),
            e.path_string(),
        ));
    }
    let f = idx
        .folder(&p)
        .ok_or_else(|| Error::not_found("file or folder"))?;
    let (kind, id) = match f.place {
        Place::Album(id, _) => (Some("album"), Some(id)),
        Place::DocFolder(id, _) => (Some("docfolder"), Some(id)),
        Place::Drive(id, _) => (Some("drive"), Some(id)),
        _ => (None, None),
    };
    Ok((kind.map(String::from), id, f.path_string()))
}

/// The member's favorites that are still there, in the spaces they selected.
pub async fn favorites(c: &Ctx<'_>) -> Result<Vec<Favorite>> {
    let user = member(c)?;
    let rows: Vec<(Uuid, Option<String>, Option<Uuid>, String)> = sqlx::query_as(
        "SELECT id, item_kind, item_id, path FROM files_favorites
         WHERE household_id = $1 AND user_id = $2 ORDER BY created_at",
    )
    .bind(c.viewer.household_id)
    .bind(user)
    .fetch_all(c.db)
    .await?;
    let idx = files_view::index(c.db, c.viewer, c.apps).await?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, kind, item, path)| {
            let file = match (kind.as_deref().and_then(kind_of), item) {
                (Some(k), Some(item)) => idx.path_of_item(k, item),
                _ => None,
            };
            if let Some(e) = file {
                if !c.viewer.shows(e.space_id) {
                    return None;
                }
                return Some(Favorite {
                    id,
                    name: e.name().into(),
                    path: e.path_string(),
                    folder: false,
                    kind: type_group(&e.mime, e.name()).into(),
                });
            }
            let folder = match item {
                Some(item) if kind.is_some() => idx.folder_by_id(item),
                _ => files_view::split_path(&path)
                    .ok()
                    .and_then(|p| idx.folder(&p)),
            }?;
            if folder.place.space().is_some_and(|s| !c.viewer.shows(s)) {
                return None;
            }
            Some(Favorite {
                id,
                name: folder.name().into(),
                path: folder.path_string(),
                folder: true,
                kind: serde_json::to_value(folder.place.kind())
                    .ok()
                    .and_then(|v| v.as_str().map(String::from))
                    .unwrap_or_default(),
            })
        })
        .collect())
}

/// Pin a file or folder (already pinned is fine).
pub async fn add_favorite(c: &Ctx<'_>, path: &str) -> Result<Vec<Favorite>> {
    let user = member(c)?;
    let idx = files_view::index(c.db, c.viewer, c.apps).await?;
    let (kind, item, path) = reference(&idx, path)?;
    sqlx::query(
        "INSERT INTO files_favorites (id, household_id, user_id, item_kind, item_id, path)
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING",
    )
    .bind(new_id())
    .bind(c.viewer.household_id)
    .bind(user)
    .bind(kind)
    .bind(item)
    .bind(path)
    .execute(c.db)
    .await?;
    favorites(c).await
}

/// Unpin a favorite.
pub async fn remove_favorite(c: &Ctx<'_>, id: Uuid) -> Result<Vec<Favorite>> {
    let user = member(c)?;
    sqlx::query("DELETE FROM files_favorites WHERE id = $1 AND household_id = $2 AND user_id = $3")
        .bind(id)
        .bind(c.viewer.household_id)
        .bind(user)
        .execute(c.db)
        .await?;
    favorites(c).await
}

// ---------------------------------------------------------------- recents

/// Remember that the member opened or added a file (at `path`, which they must see).
pub async fn touch(c: &Ctx<'_>, path: &str) -> Result<()> {
    let idx = files_view::index(c.db, c.viewer, c.apps).await?;
    let p = files_view::split_path(path)?;
    let e = idx.file(&p).ok_or_else(|| Error::not_found("file"))?;
    touch_item(c, e.kind, e.item_id).await
}

/// [`touch`] for an item already known.
pub async fn touch_item(c: &Ctx<'_>, kind: FileKind, item: Uuid) -> Result<()> {
    let Some(user) = c.viewer.user_id else {
        return Ok(());
    };
    sqlx::query(
        "INSERT INTO files_recent (household_id, user_id, item_kind, item_id) VALUES ($1, $2, $3, $4)
         ON CONFLICT (household_id, user_id, item_kind, item_id) DO UPDATE SET at = now()",
    )
    .bind(c.viewer.household_id)
    .bind(user)
    .bind(kind_str(kind))
    .bind(item)
    .execute(c.db)
    .await?;
    sqlx::query(
        "DELETE FROM files_recent r WHERE r.household_id = $1 AND r.user_id = $2
           AND r.at < (SELECT at FROM files_recent WHERE household_id = $1 AND user_id = $2
                       ORDER BY at DESC OFFSET $3 LIMIT 1)",
    )
    .bind(c.viewer.household_id)
    .bind(user)
    .bind(RECENTS - 1)
    .execute(c.db)
    .await?;
    Ok(())
}

/// The files the member opened or added lately in the spaces they selected, newest first, where
/// they are now.
pub async fn recents(c: &Ctx<'_>) -> Result<Vec<TreeFile>> {
    let user = member(c)?;
    let rows: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT item_kind, item_id FROM files_recent
         WHERE household_id = $1 AND user_id = $2 ORDER BY at DESC LIMIT $3",
    )
    .bind(c.viewer.household_id)
    .bind(user)
    .bind(RECENTS)
    .fetch_all(c.db)
    .await?;
    let idx = files_view::index(c.db, c.viewer, c.apps).await?;
    Ok(rows
        .into_iter()
        .filter_map(|(k, id)| idx.path_of_item(kind_of(&k)?, id))
        .filter(|e| c.viewer.shows(e.space_id))
        .map(Entry::tree_file)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_match_without_case_or_accents() {
        let w = |q: &str| {
            fold(q)
                .split_whitespace()
                .map(String::from)
                .collect::<Vec<_>>()
        };
        assert!(matches("Été à Lisbonne.jpg", &w("ete lisb")));
        assert!(!matches("Été à Lisbonne.jpg", &w("ete porto")));
    }

    #[test]
    fn types_group_like_the_client() {
        assert_eq!(type_group("text/csv", "a.csv"), "text");
        assert_eq!(
            type_group("application/octet-stream", "b.xlsx"),
            "spreadsheet"
        );
        assert_eq!(type_group("application/zip", "c.zip"), "archive");
        assert_eq!(type_group("application/pdf", "d.pdf"), "pdf");
    }
}
