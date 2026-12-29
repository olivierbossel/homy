//! What a member shares in Homy: the items they added that others see, because they are in Family or
//! a shared space, or that wait for a guardian to be there. What can be listed is what can be
//! shared ([`spaces::SHAREABLE`]) and the Files area, so a new kind of item is here by itself.
//!
//! Homy doesn't keep who moved an item to a space: "shared by the member" is "added by them".

use crate::apps::AppSet;
use crate::files_share::locate;
use crate::files_view;
use crate::spaces::{SHAREABLE, Shareable, Viewer};
use crate::{Error, Result};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

const PAGE: usize = 50;

/// Whether `folder` or one it is in is in the Trash.
macro_rules! trashed {
    ($folder:literal) => {
        concat!(
            "EXISTS (WITH RECURSIVE up AS (
                 SELECT f.parent_id, f.deleted_at FROM drive_folders f WHERE f.id = ",
            $folder,
            " UNION ALL
                 SELECT f.parent_id, f.deleted_at FROM drive_folders f JOIN up ON f.id = up.parent_id)
               SELECT 1 FROM up WHERE deleted_at IS NOT NULL)"
        )
    };
}

/// The Files area, whose items move by their path. What is in a folder of the member goes with it.
const FILES: &[Shareable] = &[
    Shareable {
        listed: Some(concat!(
            "x.deleted_at IS NULL AND NOT ",
            trashed!("x.folder_id"),
            " AND NOT EXISTS (SELECT 1 FROM drive_folders p
                WHERE p.id = x.folder_id AND p.created_by = x.created_by)"
        )),
        ..Shareable::new("file", "drive_files", None)
    },
    Shareable {
        listed: Some(concat!(
            "x.deleted_at IS NULL AND NOT ",
            trashed!("x.parent_id"),
            " AND NOT EXISTS (SELECT 1 FROM drive_folders p
                WHERE p.id = x.parent_id AND p.created_by = x.created_by)"
        )),
        ..Shareable::new("files_folder", "drive_folders", None)
    },
];

/// Something the member shares in Homy.
#[derive(Debug, Serialize, ToSchema)]
pub struct SharedItem {
    /// As `POST /spaces/share` names it, or `file` and `files_folder` for the Files area.
    pub kind: String,
    pub id: Uuid,
    pub name: String,
    /// Where it is.
    pub space_id: Uuid,
    /// Where it goes once a guardian agrees.
    pub waiting_for: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    /// The member may change who sees it.
    pub can_change: bool,
    /// The default calendar or address book of its space.
    pub is_default: bool,
    /// `file` and `files_folder`: where it is in Files.
    pub path: Option<String>,
}

/// How many items of a kind the member shares.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct SharedCount {
    pub kind: String,
    pub count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SharedItems {
    /// The latest added first.
    pub items: Vec<SharedItem>,
    /// For the next page.
    pub next_cursor: Option<String>,
    /// How many there are of each kind, whichever kind is asked for. On the first page only.
    pub counts: Vec<SharedCount>,
}

/// Which ones to list.
#[derive(Debug, Default)]
pub struct Asked<'a> {
    pub kind: Option<&'a str>,
    /// Only those in this space, or waiting for it.
    pub space: Option<Uuid>,
    /// Part of their name.
    pub q: Option<&'a str>,
    pub cursor: Option<&'a str>,
}

#[derive(Debug, FromRow)]
struct Row {
    kind: String,
    id: Uuid,
    name: String,
    space_id: Uuid,
    waiting_for: Option<Uuid>,
    created_at: DateTime<Utc>,
    is_default: bool,
    locked: bool,
}

/// `$1` household, `$2` member, `$3` spaces, `$4` one space, `$5` part of the name.
fn select(s: &Shareable) -> String {
    let (kind, table, title) = (s.kind, s.table, s.title);
    let waiting = if s.waits {
        "x.requested_space_id"
    } else {
        "NULL::uuid"
    };
    let default = if s.has_default {
        "x.is_default"
    } else {
        "false"
    };
    let locked = s.locked.unwrap_or("false");
    let listed = s.listed.unwrap_or("true");
    format!(
        "SELECT '{kind}' AS kind, x.id, {title} AS name, x.space_id, {waiting} AS waiting_for,
                x.created_at, {default} AS is_default, {locked} AS locked
         FROM {table} x
         WHERE x.household_id = $1 AND x.created_by = $2
           AND (x.space_id = ANY($3) OR {waiting} = ANY($3))
           AND ($4::uuid IS NULL OR coalesce({waiting}, x.space_id) = $4)
           AND ($5::text IS NULL OR {title} ILIKE $5)
           AND {listed}"
    )
}

/// These items (`kind`, `id`) as the member sees them now; those they don't see, that are gone or
/// whose app is off are left out.
pub async fn named(
    db: &PgPool,
    v: &Viewer,
    apps: AppSet,
    asked: &[(&str, Uuid)],
) -> Result<Vec<SharedItem>> {
    let mut rows: Vec<Row> = Vec::new();
    for s in SHAREABLE.iter().chain(FILES) {
        let ids: Vec<Uuid> = asked
            .iter()
            .filter(|(k, _)| *k == s.kind)
            .map(|(_, id)| *id)
            .collect();
        if ids.is_empty() || !s.app.is_none_or(|a| apps.contains(a)) {
            continue;
        }
        let gone = match in_files(s.kind) {
            true => "x.deleted_at IS NULL",
            false => "true",
        };
        rows.extend(
            sqlx::query_as::<_, Row>(&format!(
                "SELECT '{}' AS kind, x.id, {} AS name, x.space_id, NULL::uuid AS waiting_for,
                        x.created_at, false AS is_default, false AS locked
                 FROM {} x WHERE x.household_id = $1 AND x.id = ANY($2) AND {gone} AND {}",
                s.kind,
                s.title,
                s.table,
                Viewer::sql("x.space_id", 3)
            ))
            .bind(v.household_id)
            .bind(&ids)
            .bind(v.bind())
            .fetch_all(db)
            .await?,
        );
    }
    let index = index_for(db, v, apps, &rows).await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let path = path_of(index.as_ref(), &r);
            SharedItem {
                can_change: v.can_edit(r.space_id),
                kind: r.kind,
                id: r.id,
                name: r.name,
                space_id: r.space_id,
                waiting_for: None,
                created_at: r.created_at,
                is_default: false,
                path,
            }
        })
        .collect())
}

fn in_files(kind: &str) -> bool {
    FILES.iter().any(|f| f.kind == kind)
}

/// Files are named by their path, which only the index of Files knows.
async fn index_for(
    db: &PgPool,
    v: &Viewer,
    apps: AppSet,
    rows: &[Row],
) -> Result<Option<files_view::Index>> {
    Ok(match rows.iter().any(|r| in_files(&r.kind)) {
        true => Some(files_view::index(db, v, apps).await?),
        false => None,
    })
}

fn path_of(index: Option<&files_view::Index>, r: &Row) -> Option<String> {
    let index = index.filter(|_| in_files(&r.kind))?;
    let kind = if r.kind == "file" { "file" } else { "drive" };
    locate(index, kind, r.id).map(|t| t.path().join("/"))
}

/// `%q%` for ILIKE, with wildcards escaped.
fn like(q: &str) -> Option<String> {
    let q = q.trim();
    if q.is_empty() {
        return None;
    }
    let q = q
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    Some(format!("%{q}%"))
}

fn parse_cursor(c: &str) -> Result<(DateTime<Utc>, Uuid)> {
    c.split_once('_')
        .and_then(|(at, id)| {
            let at = DateTime::from_timestamp_micros(at.parse().ok()?)?;
            Some((at, id.parse().ok()?))
        })
        .ok_or_else(|| Error::validation("unknown cursor"))
}

/// What the member shares, in every space they see: one they didn't select hides nothing here.
pub async fn list(
    db: &PgPool,
    v: &Viewer,
    apps: AppSet,
    manager: bool,
    asked: Asked<'_>,
) -> Result<SharedItems> {
    let after = asked.cursor.map(parse_cursor).transpose()?;
    // Personal spaces are nobody's to share with: neither the member's nor a child's.
    let shared: Vec<Uuid> = sqlx::query_scalar(&format!(
        "SELECT id FROM spaces WHERE household_id = $1 AND kind <> 'personal'
           AND archived_at IS NULL AND {}",
        Viewer::sql("id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let kinds: Vec<&Shareable> = SHAREABLE
        .iter()
        .chain(FILES)
        .filter(|s| s.app.is_none_or(|a| apps.contains(a)))
        .collect();
    if asked
        .kind
        .is_some_and(|k| !kinds.iter().any(|s| s.kind == k))
    {
        return Err(Error::validation("unknown kind"));
    }
    let q = asked.q.and_then(like);
    let union = |of: &[&Shareable]| {
        let all: Vec<String> = of.iter().map(|s| select(s)).collect();
        all.join("\n UNION ALL ")
    };
    let counts: Vec<SharedCount> = if after.is_some() {
        vec![]
    } else {
        sqlx::query_as(&format!(
            "SELECT kind, count(*) AS count FROM ({}) i GROUP BY kind ORDER BY kind",
            union(&kinds)
        ))
        .bind(v.household_id)
        .bind(v.user_id)
        .bind(&shared)
        .bind(asked.space)
        .bind(&q)
        .fetch_all(db)
        .await?
    };
    let picked: Vec<&Shareable> = kinds
        .into_iter()
        .filter(|s| asked.kind.is_none_or(|k| s.kind == k))
        .collect();
    let mut rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT * FROM ({}) i
         WHERE $6::timestamptz IS NULL OR (created_at, id) < ($6, $7)
         ORDER BY created_at DESC, id DESC LIMIT {}",
        union(&picked),
        PAGE + 1
    ))
    .bind(v.household_id)
    .bind(v.user_id)
    .bind(&shared)
    .bind(asked.space)
    .bind(&q)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .fetch_all(db)
    .await?;
    let more = rows.len() > PAGE;
    rows.truncate(PAGE);
    let next_cursor = rows
        .last()
        .filter(|_| more)
        .map(|r| format!("{}_{}", r.created_at.timestamp_micros(), r.id));

    let index = index_for(db, v, apps, &rows).await?;
    let items = rows
        .into_iter()
        .map(|r| {
            let path = path_of(index.as_ref(), &r);
            SharedItem {
                can_change: !r.locked
                    && match r.kind.as_str() {
                        // The Family's are the managers' (`calendars::update`, `books::update`).
                        "calendar" | "address_book" if v.is_family(r.space_id) => manager,
                        "calendar" | "address_book" | "event" | "contact" => v.can_edit(r.space_id),
                        k if in_files(k) => path.is_some() && v.can_edit(r.space_id),
                        // Who added it may always take it back (`spaces::move_item`).
                        _ => true,
                    },
                kind: r.kind,
                id: r.id,
                name: r.name,
                space_id: r.space_id,
                waiting_for: r.waiting_for,
                created_at: r.created_at,
                is_default: r.is_default,
                path,
            }
        })
        .collect();
    Ok(SharedItems {
        items,
        next_cursor,
        counts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursors() {
        let id = Uuid::new_v4();
        let (at, back) = parse_cursor(&format!("1700000000123456_{id}")).unwrap();
        assert_eq!((at.timestamp_micros(), back), (1_700_000_000_123_456, id));
        assert!(parse_cursor("x_y").is_err());
        assert!(parse_cursor("").is_err());
    }

    #[test]
    fn wildcards_are_plain_text() {
        assert_eq!(like(" "), None);
        assert_eq!(like("50%_a").as_deref(), Some("%50\\%\\_a%"));
    }
}
