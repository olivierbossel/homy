//! Personal and shared spaces.
//!
//! Documents, folders, events, shopping lists, inbox items and files carry an `owner_id`: NULL
//! puts them in the shared Family space, a member's id in that member's own space. A member sees
//! the Family space, their own space, and the spaces of the children they supervise (owner and
//! admins). Everything else answers as if it did not exist.

use crate::auth::AuthContext;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

/// Whose items a request may see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viewer {
    pub household_id: Uuid,
    /// The member, or `None` for the system (jobs), which sees everything.
    pub user_id: Option<Uuid>,
    /// The member's own id plus the children they supervise.
    owners: Vec<Uuid>,
}

impl Viewer {
    pub fn of(ctx: &AuthContext) -> Self {
        let mut owners = vec![ctx.user_id];
        owners.extend(ctx.supervised.iter().copied());
        Viewer {
            household_id: ctx.household_id,
            user_id: Some(ctx.user_id),
            owners,
        }
    }

    /// Background work for the household: sees every space.
    pub fn system(household_id: Uuid) -> Self {
        Viewer {
            household_id,
            user_id: None,
            owners: vec![],
        }
    }

    /// SQL that is true when `col` (an `owner_id` column) is visible; binds one parameter, `$n`,
    /// with [`Viewer::bind`].
    pub fn sql(col: &str, n: usize) -> String {
        format!("({col} IS NULL OR ${n}::uuid[] IS NULL OR {col} = ANY(${n}::uuid[]))")
    }

    /// The value for the parameter of [`Viewer::sql`]: `None` sees everything.
    pub fn bind(&self) -> Option<Vec<Uuid>> {
        self.user_id.map(|_| self.owners.clone())
    }

    /// What a list shows for `filter`: All is everything visible, Mine the member's own space,
    /// Family the shared space.
    pub fn scope(&self, filter: Option<SpaceFilter>) -> Scope {
        match (filter.unwrap_or_default(), self.user_id) {
            (SpaceFilter::All, _) => Scope {
                family: true,
                owners: self.bind(),
            },
            (SpaceFilter::Mine, Some(u)) => Scope {
                family: false,
                owners: Some(vec![u]),
            },
            (SpaceFilter::Mine, None) => Scope {
                family: false,
                owners: None,
            },
            (SpaceFilter::Family, _) => Scope {
                family: true,
                owners: Some(vec![]),
            },
        }
    }

    pub fn can_see(&self, owner: Option<Uuid>) -> bool {
        match (owner, self.user_id) {
            (None, _) | (_, None) => true,
            (Some(o), Some(_)) => self.owners.contains(&o),
        }
    }

    /// The owner of a new item in `space`: the member for Mine, `None` for Family.
    pub fn owner_for(&self, space: Space) -> Option<Uuid> {
        match space {
            Space::Mine => self.user_id,
            Space::Family => None,
        }
    }
}

/// The rows a list shows: the Family space or not, and which members' spaces (`None` = all).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub family: bool,
    pub owners: Option<Vec<Uuid>>,
}

impl Scope {
    /// SQL true for rows of `col` (an `owner_id`) in scope; binds `$n` ([`Scope::family`]) and
    /// `$n+1` ([`Scope::owners`]).
    pub fn sql(col: &str, n: usize) -> String {
        let m = n + 1;
        format!(
            "(({col} IS NULL AND ${n}::bool) OR ({col} IS NOT NULL AND (${m}::uuid[] IS NULL OR {col} = ANY(${m}::uuid[]))))"
        )
    }
}

/// Where an item lives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Space {
    /// Only the member (and, for a child, the owner and admins).
    Mine,
    /// Everyone in the household.
    #[default]
    Family,
}

impl Space {
    pub fn of(owner: Option<Uuid>) -> Self {
        if owner.is_some() {
            Space::Mine
        } else {
            Space::Family
        }
    }
}

/// Filter of list endpoints: everything visible, my own space, or the Family space.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum SpaceFilter {
    #[default]
    All,
    Mine,
    Family,
}

impl SpaceFilter {
    /// Extra SQL for the filter on `col`, binding `$n` to the member id (always bound).
    pub fn sql(self, col: &str, n: usize) -> String {
        match self {
            SpaceFilter::All => "TRUE".into(),
            SpaceFilter::Mine => format!("{col} IS NOT DISTINCT FROM ${n}::uuid"),
            SpaceFilter::Family => format!("{col} IS NULL"),
        }
    }
}

/// The member's default space for new items, from their preferences (Family when unset).
pub async fn default_space(db: &PgPool, user_id: Option<Uuid>) -> Result<Space> {
    let Some(user_id) = user_id else {
        return Ok(Space::Family);
    };
    let p = crate::members::preferences(db, user_id).await?;
    Ok(match p.default_space.as_deref() {
        Some("mine") => Space::Mine,
        _ => Space::Family,
    })
}

/// The `owner_id` of a row, if the row exists in this household and the viewer can see it.
/// `table` is a constant from the caller, never user input.
/// Where an item `actor` puts in `space` goes: `(owner, awaiting approval)`. A member whose uploads
/// need approval keeps a Family item in their own space until a guardian shares it.
pub async fn place(
    db: &PgPool,
    household_id: Uuid,
    actor: Option<Uuid>,
    space: Space,
) -> Result<(Option<Uuid>, bool)> {
    let Some(actor) = actor else {
        return Ok((None, false));
    };
    if space == Space::Mine {
        return Ok((Some(actor), false));
    }
    let wait: Option<bool> = sqlx::query_scalar(
        "SELECT uploads_need_approval FROM household_members WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(actor)
    .fetch_optional(db)
    .await?;
    Ok(if wait == Some(true) {
        (Some(actor), true)
    } else {
        (None, false)
    })
}

/// Mark an uploaded document or photo as waiting for a guardian (or not).
pub(crate) async fn set_awaiting(db: &PgPool, table: &str, id: Uuid, wait: bool) -> Result<()> {
    debug_assert!(matches!(table, "documents" | "photos"));
    sqlx::query(&format!(
        "UPDATE {table} SET family_requested_at = CASE WHEN $2 THEN now() END WHERE id = $1"
    ))
    .bind(id)
    .bind(wait)
    .execute(db)
    .await?;
    Ok(())
}

pub(crate) async fn visible_owner(
    db: &PgPool,
    viewer: &Viewer,
    table: &str,
    id: Uuid,
) -> Result<Option<Uuid>> {
    let row: Option<(Option<Uuid>,)> = sqlx::query_as(&format!(
        "SELECT owner_id FROM {table} WHERE id = $1 AND household_id = $2"
    ))
    .bind(id)
    .bind(viewer.household_id)
    .fetch_optional(db)
    .await?;
    match row {
        Some((owner,)) if viewer.can_see(owner) => Ok(owner),
        _ => Err(Error::not_found(match table {
            "documents" => "document",
            "folders" => "folder",
            "events" => "event",
            "shopping_lists" => "list",
            "inbox_items" => "inbox item",
            "photos" => "photo",
            "albums" => "album",
            "accounts" => "account",
            _ => "item",
        })),
    }
}

/// Move an item (and the file behind it, if any) to another space. The viewer must see it; a
/// supervisor can move a child's items.
pub(crate) async fn move_owner(
    db: &PgPool,
    viewer: &Viewer,
    table: &str,
    id: Uuid,
    space: Space,
) -> Result<()> {
    let current = visible_owner(db, viewer, table, id).await?;
    // Moving keeps a child's item theirs when a supervisor files it as "Mine".
    let mut owner = match (space, current) {
        (Space::Family, _) => None,
        (Space::Mine, Some(o)) => Some(o),
        (Space::Mine, None) => viewer.user_id,
    };
    if matches!(table, "documents" | "photos") {
        // A member who needs approval asks for it instead of sharing.
        let wait = space == Space::Family
            && current.is_some()
            && place(db, viewer.household_id, viewer.user_id, space)
                .await?
                .1;
        if wait {
            owner = current;
        }
        set_awaiting(db, table, id, wait).await?;
    }
    sqlx::query(&format!(
        "UPDATE {table} SET owner_id = $3 WHERE id = $1 AND household_id = $2"
    ))
    .bind(id)
    .bind(viewer.household_id)
    .bind(owner)
    .execute(db)
    .await?;
    if table == "photos" {
        sqlx::query(
            "UPDATE files f SET owner_id = $3 FROM photos p
             WHERE p.id = $1 AND p.household_id = $2 AND f.id IN (p.file_id, p.thumb_file_id, p.preview_file_id, p.motion_file_id, p.video_file_id)",
        )
        .bind(id)
        .bind(viewer.household_id)
        .bind(owner)
        .execute(db)
        .await?;
    }
    if matches!(table, "documents" | "inbox_items") {
        sqlx::query(&format!(
            "UPDATE files f SET owner_id = $3 FROM {table} t
             WHERE t.id = $1 AND t.household_id = $2 AND f.id = t.file_id"
        ))
        .bind(id)
        .bind(viewer.household_id)
        .bind(owner)
        .execute(db)
        .await?;
    }
    // Files on a connected storage follow into the other space's folder.
    crate::storage::place::relayout_item(db, viewer.household_id, table, id).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visibility() {
        let me = Uuid::now_v7();
        let kid = Uuid::now_v7();
        let other = Uuid::now_v7();
        let v = Viewer {
            household_id: Uuid::nil(),
            user_id: Some(me),
            owners: vec![me, kid],
        };
        assert!(v.can_see(None) && v.can_see(Some(me)) && v.can_see(Some(kid)));
        assert!(!v.can_see(Some(other)));
        assert!(Viewer::system(Uuid::nil()).can_see(Some(other)));
        assert_eq!(v.owner_for(Space::Mine), Some(me));
        assert_eq!(v.owner_for(Space::Family), None);
        assert_eq!(Viewer::system(Uuid::nil()).bind(), None);
        let mine = v.scope(Some(SpaceFilter::Mine));
        assert!(!mine.family && mine.owners == Some(vec![me]));
        let fam = v.scope(Some(SpaceFilter::Family));
        assert!(fam.family && fam.owners == Some(vec![]));
    }
}
