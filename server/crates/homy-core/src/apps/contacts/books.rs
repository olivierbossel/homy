//! Address books: named, colored collections of contacts, in the Family space or a member's own.
//!
//! Each space has a default book (made on first use) that contacts go to when they only name a
//! space. `contacts.space_id` always equals its book's `space_id`, so the space rules of
//! [`crate::spaces`] apply to contacts unchanged.
//!
//! Every member sees the Family books and adds contacts to them, but only the owner and admins
//! (`manager`) create, change or delete Family books; members manage their own.

pub use crate::calendar::calendars::AgentAccess;
use crate::error::{Error, Result};
use crate::new_id;
use crate::palette::check_color;
use crate::spaces::{Space, Viewer};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct AddressBook {
    pub id: Uuid,
    pub name: String,
    /// One of `violet`, `blue`, `teal`, `green`, `amber`, `orange`, `red`, `pink`.
    pub color: String,
    /// The space it is in; its contacts follow it.
    pub space_id: Uuid,
    /// `local`, or where an external book comes from (`carddav`, `google`, `microsoft`).
    pub source: String,
    /// `none`, `read` or `write`.
    pub agent_access: String,
    /// The book contacts of its space go to when no book is named. It can't be deleted.
    pub is_default: bool,
    pub position: i32,
    /// Hidden from the requesting member's view.
    pub hidden: bool,
    /// The external account it comes from (`None` for a book on Homy).
    pub account_id: Option<Uuid>,
    /// Nobody can change its contacts in Homy.
    pub read_only: bool,
    pub synced_at: Option<DateTime<Utc>>,
    pub sync_error: Option<String>,
    /// How many contacts it holds.
    pub count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl AddressBook {
    pub fn access(&self) -> AgentAccess {
        AgentAccess::parse(&self.agent_access)
    }

    pub fn space(&self) -> Space {
        Space::Id(self.space_id)
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewAddressBook {
    pub name: String,
    /// Defaults to `blue`.
    pub color: Option<String>,
    /// Defaults to where the member's new items go: their own space unless they chose Family.
    pub space: Option<Space>,
    /// Defaults to `write`.
    pub agent_access: Option<AgentAccess>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateAddressBook {
    pub name: Option<String>,
    pub color: Option<String>,
    pub agent_access: Option<AgentAccess>,
    /// Move it, with its contacts, to the member's own space or to the Family's.
    pub space: Option<Space>,
    /// Hide it from (or show it in) the requesting member's view.
    pub hidden: Option<bool>,
    pub position: Option<i32>,
}

fn require_manager(manager: bool) -> Result<()> {
    if manager {
        Ok(())
    } else {
        Err(Error::Forbidden(
            "only the owner and admins manage Family address books".into(),
        ))
    }
}

fn clean_name(n: &str) -> Result<String> {
    let n = n.trim();
    if n.is_empty() {
        return Err(Error::validation("name is required"));
    }
    Ok(n.chars().take(100).collect())
}

const COLUMNS: &str = "b.id, b.name, b.color, b.space_id, b.source, b.agent_access, b.is_default, \
                       b.position, (h.user_id IS NOT NULL) AS hidden, b.account_id, b.read_only, \
                       b.synced_at, b.sync_error, \
                       (SELECT count(*) FROM contacts c WHERE c.address_book_id = b.id) AS count, \
                       b.created_at, b.updated_at";

/// The default book of a space, made if missing.
pub async fn ensure_default(db: &PgPool, household_id: Uuid, owner: Uuid) -> Result<Uuid> {
    let find = || {
        sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM address_books
             WHERE household_id = $1 AND space_id = $2 AND is_default",
        )
        .bind(household_id)
        .bind(owner)
    };
    if let Some(id) = find().fetch_optional(db).await? {
        return Ok(id);
    }
    let color = crate::palette::default_color_sql("address_books");
    sqlx::query(&format!(
        "INSERT INTO address_books (id, household_id, space_id, name, color, is_default)
         SELECT $1, $2, s.id,
                CASE s.kind WHEN 'family' THEN 'Family' WHEN 'personal' THEN 'Personal' ELSE s.name END,
                {color}, true
         FROM spaces s WHERE s.id = $3 AND s.household_id = $2
         ON CONFLICT (space_id) WHERE is_default DO NOTHING",
    ))
    .bind(new_id())
    .bind(household_id)
    .bind(owner)
    .execute(db)
    .await?;
    Ok(find().fetch_one(db).await?)
}

/// The books the viewer can see, Family first. Makes the Family default and the member's own.
pub async fn list(db: &PgPool, v: &Viewer) -> Result<Vec<AddressBook>> {
    ensure_default(db, v.household_id, v.family(db).await?).await?;
    if let Some(p) = v.personal() {
        ensure_default(db, v.household_id, p).await?;
    }
    Ok(sqlx::query_as::<_, AddressBook>(&format!(
        "SELECT {COLUMNS} FROM address_books b
         LEFT JOIN address_book_hidden h ON h.address_book_id = b.id AND h.user_id = $2
         WHERE b.household_id = $1 AND {}
         ORDER BY space_kind(b.space_id) <> 'family', b.space_id, NOT b.is_default, b.position, b.name",
        Viewer::sql("b.space_id", 3)
    ))
    .bind(v.household_id)
    .bind(v.user_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?)
}

pub async fn get(db: &PgPool, v: &Viewer, id: Uuid) -> Result<AddressBook> {
    sqlx::query_as::<_, AddressBook>(&format!(
        "SELECT {COLUMNS} FROM address_books b
         LEFT JOIN address_book_hidden h ON h.address_book_id = b.id AND h.user_id = $3
         WHERE b.id = $1 AND b.household_id = $2 AND {}",
        Viewer::sql("b.space_id", 4)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.user_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("address book"))
}

/// The book a new or moved contact goes to: the one named, else the default of `space`. It must
/// be writable.
pub async fn for_contact(
    db: &PgPool,
    v: &Viewer,
    book_id: Option<Uuid>,
    space: Option<Space>,
) -> Result<AddressBook> {
    let id = match book_id {
        Some(id) => id,
        None => {
            let owner = v.resolve_new(db, space).await?;
            ensure_default(db, v.household_id, owner).await?
        }
    };
    let book = get(db, v, id).await?;
    writable(&book)?;
    v.require_edit(book.space_id)?;
    Ok(book)
}

/// Refuses books whose contacts can't change in Homy.
pub fn writable(book: &AddressBook) -> Result<()> {
    if book.read_only {
        return Err(Error::validation("this address book is read-only"));
    }
    Ok(())
}

/// Create a book; a Family one needs a `manager` (the owner or an admin).
pub async fn create(
    db: &PgPool,
    v: &Viewer,
    manager: bool,
    input: NewAddressBook,
) -> Result<AddressBook> {
    create_with_id(db, v, manager, new_id(), input).await
}

/// Create a book with an id the client chose (CardDAV MKCOL names its URL).
pub async fn create_with_id(
    db: &PgPool,
    v: &Viewer,
    manager: bool,
    id: Uuid,
    input: NewAddressBook,
) -> Result<AddressBook> {
    let name = clean_name(&input.name)?;
    let color = check_color(input.color.as_deref().unwrap_or("blue"))?;
    let owner = v.resolve_new(db, input.space).await?;
    if v.is_family(owner) {
        require_manager(manager)?;
    }
    sqlx::query(
        "INSERT INTO address_books (id, household_id, space_id, name, color, agent_access,
                                    position, created_by)
         VALUES ($1, $2, $3, $4, $5, $6,
                 (SELECT coalesce(max(position), 0) + 1 FROM address_books
                  WHERE household_id = $2 AND space_id = $3), $7)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(owner)
    .bind(&name)
    .bind(color)
    .bind(input.agent_access.unwrap_or_default().as_str())
    .bind(v.user_id)
    .execute(db)
    .await?;
    get(db, v, id).await
}

/// Change a book. Any member may hide or show it; changing a Family book, or moving one into or
/// out of the Family space, needs a `manager`.
pub async fn update(
    db: &PgPool,
    v: &Viewer,
    manager: bool,
    id: Uuid,
    input: UpdateAddressBook,
) -> Result<AddressBook> {
    let cur = get(db, v, id).await?;
    let changes = input.name.is_some()
        || input.color.is_some()
        || input.agent_access.is_some()
        || input.position.is_some()
        || input.space.is_some_and(|s| s != cur.space());
    let target = match input.space {
        Some(s) => Some(v.resolve(db, s).await?),
        None => None,
    };
    if changes && (v.is_family(cur.space_id) || target.is_some_and(|t| v.is_family(t))) {
        require_manager(manager)?;
    }
    if changes {
        v.require_edit(cur.space_id)?;
    }
    let name = input.name.as_deref().map(clean_name).transpose()?;
    let color = input.color.as_deref().map(check_color).transpose()?;
    let mut tx = db.begin().await?;
    if let Some(owner) = target.filter(|t| *t != cur.space_id) {
        // A default is the default of its new space, unless that one has its own.
        sqlx::query(
            "UPDATE address_books SET space_id = $2, is_default = is_default AND NOT EXISTS (
                 SELECT 1 FROM address_books o WHERE o.space_id = $2 AND o.is_default)
             WHERE id = $1",
        )
        .bind(id)
        .bind(owner)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE contacts SET space_id = $2 WHERE address_book_id = $1")
            .bind(id)
            .bind(owner)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "UPDATE address_books SET name = coalesce($2, name), color = coalesce($3, color),
                agent_access = coalesce($4, agent_access), position = coalesce($5, position)
         WHERE id = $1",
    )
    .bind(id)
    .bind(name)
    .bind(color)
    .bind(input.agent_access.map(AgentAccess::as_str))
    .bind(input.position)
    .execute(&mut *tx)
    .await?;
    if let (Some(hidden), Some(user)) = (input.hidden, v.user_id) {
        let sql = if hidden {
            "INSERT INTO address_book_hidden (address_book_id, user_id) VALUES ($1, $2)
             ON CONFLICT DO NOTHING"
        } else {
            "DELETE FROM address_book_hidden WHERE address_book_id = $1 AND user_id = $2"
        };
        sqlx::query(sql)
            .bind(id)
            .bind(user)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    // The space it left gets a new, empty default.
    if cur.is_default && target.is_some_and(|t| t != cur.space_id) {
        ensure_default(db, v.household_id, cur.space_id).await?;
    }
    get(db, v, id).await
}

/// Delete a book and its contacts; a Family one needs a `manager`.
pub async fn delete(db: &PgPool, v: &Viewer, manager: bool, id: Uuid) -> Result<()> {
    let book = get(db, v, id).await?;
    if v.is_family(book.space_id) {
        require_manager(manager)?;
    }
    v.require_edit(book.space_id)?;
    if book.is_default {
        return Err(Error::validation("a default address book can't be deleted"));
    }
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM address_books WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(v.household_id)
        .execute(&mut *tx)
        .await?;
    // Its contacts logged their removal on the way out.
    sqlx::query("DELETE FROM address_book_changes WHERE address_book_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks() {
        assert!(clean_name("  ").is_err());
        assert_eq!(clean_name(" Work ").unwrap(), "Work");
    }
}
