//! Links to address books: one or several books that anyone holding the link can see, without an
//! account. A link may expire, ask for a password and forbid saving the contacts; its creator (or
//! a household manager) stops it. A child's link waits for a guardian.
//!
//! As the links of [`crate::files_share`], a link shows its books through its creator's eyes, as
//! they are now: a book leaves it once deleted or no longer visible to the creator, and it stops
//! working when none is left, when the creator leaves the household or can't use Contacts.
//! Visitors get what describes a contact, never the household's own data about it (favorite,
//! groups, linked member), and its notes only when the creator chose to include them.
//!
//! A link shows and nothing more, unless its creator lets visitors change the contacts too. They
//! then add, change and delete in the books the creator can change themselves; what visitors
//! don't see of a contact stays as it is.

use super::{
    Contact, ContactDate, ContactProfile, Labeled, NewContact, PostalAddress, Related,
    UpdateContact, vcard,
};
use crate::apps::AppId;
use crate::auth::{self, AuthContext};
use crate::households::Role;
use crate::invoices::double_option;
use crate::members::Profile;
use crate::secret::ServerKey;
use crate::share_links::{self, gone};
use crate::spaces::{self, Viewer};
use crate::{Error, Result, members, new_id};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

const TOKEN_PREFIX: &str = "hc_";
/// Visitors can't fill a book beyond this many contacts.
const MAX_BOOK: i64 = 5000;

/// A new link to address books.
#[derive(Debug, Deserialize, ToSchema)]
pub struct NewContactShare {
    /// The address books it shows, at least one.
    pub address_book_ids: Vec<Uuid>,
    /// What visitors and the lists of links call it. Default: the names of its books.
    pub name: Option<String>,
    /// When the link stops working; none: until stopped.
    pub expires_at: Option<DateTime<Utc>>,
    /// Asked before anything is shown.
    pub password: Option<String>,
    /// Visitors may save the contacts as vCard files. Default: yes.
    pub allow_download: Option<bool>,
    /// Visitors see the contacts' notes. Default: no.
    pub include_notes: Option<bool>,
    /// Visitors may add, change and delete contacts. Default: no.
    pub allow_edit: Option<bool>,
}

/// A change to a link to address books: what is left out stays as it is.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateContactShare {
    /// The address books it shows, at least one. Those the caller doesn't see stay.
    pub address_book_ids: Option<Vec<Uuid>>,
    /// `null` or empty: the names of its address books.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub name: Option<Option<String>>,
    /// `null`: until stopped.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<DateTime<Utc>>)]
    pub expires_at: Option<Option<DateTime<Utc>>>,
    /// `null` takes the password away. Visitors give a new one again.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub password: Option<Option<String>>,
    pub allow_download: Option<bool>,
    pub include_notes: Option<bool>,
    pub allow_edit: Option<bool>,
}

/// A link to address books, as its creator and the household's managers see it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ContactShareLink {
    pub id: Uuid,
    /// The name its creator gave it, else the names of its books.
    pub name: String,
    /// The names of its books.
    pub lists: String,
    /// Its books that still exist and that the requesting member sees.
    pub address_book_ids: Vec<Uuid>,
    /// The secret part of the link: `/c/{token}`.
    pub token: String,
    /// The whole link on the public address, when remote access has one.
    pub url: Option<String>,
    /// `active`, `pending` (waiting for a guardian), `refused`, `revoked`, `expired` or `gone`
    /// (its books are deleted, or its creator can't see them any more).
    pub status: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub has_password: bool,
    pub allow_download: bool,
    pub include_notes: bool,
    /// Visitors may add, change and delete contacts.
    pub allow_edit: bool,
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
    created_by_name: String,
    name: String,
    title: Option<String>,
    token_hash: Vec<u8>,
    token_sealed: Vec<u8>,
    expires_at: Option<DateTime<Utc>>,
    password_hash: Option<String>,
    allow_download: bool,
    include_notes: bool,
    allow_edit: bool,
    status: String,
    revoked_at: Option<DateTime<Utc>>,
    views: i32,
    last_viewed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    book_ids: Vec<Uuid>,
}

const SELECT: &str = "SELECT s.id, s.household_id, s.created_by, u.name AS created_by_name, s.name, s.title, \
     s.token_hash, s.token_sealed, s.expires_at, s.password_hash, s.allow_download, \
     s.include_notes, s.allow_edit, s.status, s.revoked_at, s.views, s.last_viewed_at, s.created_at, \
     ARRAY(SELECT b.address_book_id FROM contact_share_books b WHERE b.share_id = s.id) AS book_ids \
     FROM contact_shares s JOIN users u ON u.id = s.created_by";

fn is_manager(ctx: &AuthContext) -> bool {
    ctx.role >= Role::Admin
}

#[derive(Debug, Clone, FromRow)]
struct Book {
    id: Uuid,
    name: String,
    space_id: Uuid,
    read_only: bool,
}

impl Book {
    /// Whether the viewer can change its contacts.
    fn editable(&self, v: &Viewer) -> bool {
        !self.read_only && v.can_edit(self.space_id)
    }
}

/// Those of `ids` that the viewer sees, the Family's first.
async fn visible(db: &PgPool, v: &Viewer, ids: &[Uuid]) -> Result<Vec<Book>> {
    Ok(sqlx::query_as(&format!(
        "SELECT b.id, b.name, b.space_id, b.read_only FROM address_books b
         WHERE b.household_id = $1 AND b.id = ANY($2) AND {}
         ORDER BY space_kind(b.space_id) <> 'family', b.space_id, NOT b.is_default, b.position,
                  b.name",
        Viewer::sql("b.space_id", 3)
    ))
    .bind(v.household_id)
    .bind(ids)
    .bind(v.bind())
    .fetch_all(db)
    .await?)
}

/// The creator's eyes, or `None` when they left the household or can't use Contacts.
async fn creator(db: &PgPool, household: Uuid, user: Uuid) -> Result<Option<Viewer>> {
    match members::context(db, household, user).await {
        Ok(ctx) if ctx.apps.contains(AppId::Contacts) => Ok(Some(Viewer::of(&ctx))),
        Ok(_) | Err(Error::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

fn title(books: &[Book]) -> String {
    let names: Vec<&str> = books.iter().map(|b| b.name.as_str()).collect();
    names.join(", ")
}

/// Make a link to address books the member sees. Guests don't share the household's contacts.
pub async fn create(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    input: NewContactShare,
) -> Result<ContactShareLink> {
    if ctx.policy.profile == Profile::Guest {
        return Err(Error::Forbidden(
            "guests can't share address books by link".into(),
        ));
    }
    let mut ids = input.address_book_ids;
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return Err(Error::validation("Pick at least one address book."));
    }
    let me = Viewer::of(ctx);
    let shared = visible(db, &me, &ids).await?;
    if shared.len() != ids.len() {
        return Err(Error::not_found("address book"));
    }
    let allow_edit = input.allow_edit.unwrap_or(false);
    if allow_edit && !shared.iter().any(|b| b.editable(&me)) {
        return Err(Error::validation(
            "You can't change the contacts of these address books, so a link can't either.",
        ));
    }
    share_links::check_expiry(input.expires_at)?;
    let name = share_links::name(input.name.as_deref())?;
    let password_hash = share_links::password_hash(input.password.as_deref())?;
    let status = if spaces::needs_approval(db, ctx.household_id, ctx.user_id).await? {
        "pending"
    } else {
        "active"
    };
    let (token, hash) = auth::generate_token(TOKEN_PREFIX);
    let id = new_id();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO contact_shares (id, household_id, created_by, name, token_hash, token_sealed,
            expires_at, password_hash, allow_download, include_notes, allow_edit, status,
            title)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(title(&shared))
    .bind(hash)
    .bind(key.seal(token.as_bytes()))
    .bind(input.expires_at)
    .bind(password_hash)
    .bind(input.allow_download.unwrap_or(true))
    .bind(input.include_notes.unwrap_or(false))
    .bind(allow_edit)
    .bind(status)
    .bind(name)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO contact_share_books (share_id, address_book_id) SELECT $1, unnest($2::uuid[])",
    )
    .bind(id)
    .bind(&ids)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let row: Row = sqlx::query_as(&format!("{SELECT} WHERE s.id = $1"))
        .bind(id)
        .fetch_one(db)
        .await?;
    link(key, ctx, public_url, row, true, &shared)
}

/// Change a link (its creator, or a manager); its address stays the same. It works through its
/// creator's eyes, whoever changes it. A child who opens an approved link wider asks again.
pub async fn update(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    id: Uuid,
    input: UpdateContactShare,
) -> Result<ContactShareLink> {
    let old: Row = sqlx::query_as(&format!(
        "{SELECT} WHERE s.id = $1 AND s.household_id = $2 AND ($3 OR s.created_by = $4)
           AND s.revoked_at IS NULL"
    ))
    .bind(id)
    .bind(ctx.household_id)
    .bind(is_manager(ctx))
    .bind(ctx.user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("link"))?;
    let me = Viewer::of(ctx);
    let eyes = creator(db, ctx.household_id, old.created_by)
        .await?
        .ok_or_else(|| Error::not_found("link"))?;
    let mut ids = old.book_ids.clone();
    if let Some(mut picked) = input.address_book_ids {
        picked.sort();
        picked.dedup();
        if picked.is_empty() {
            return Err(Error::validation("Pick at least one address book."));
        }
        let seen: Vec<Uuid> = visible(db, &me, &ids).await?.iter().map(|b| b.id).collect();
        let added: Vec<Uuid> = picked
            .iter()
            .copied()
            .filter(|i| !ids.contains(i))
            .collect();
        if visible(db, &me, &added).await?.len() != added.len()
            || visible(db, &eyes, &added).await?.len() != added.len()
        {
            return Err(Error::not_found("address book"));
        }
        ids.retain(|i| picked.contains(i) || !seen.contains(i));
        ids.extend(added);
    }
    let more = ids.iter().any(|i| !old.book_ids.contains(i));
    let shared = visible(db, &eyes, &ids).await?;
    let title_now = match &input.name {
        Some(n) => share_links::name(n.as_deref())?,
        None => old.title.clone(),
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
    let include_notes = input.include_notes.unwrap_or(old.include_notes);
    let mut allow_edit = input.allow_edit.unwrap_or(old.allow_edit);
    if allow_edit && !shared.iter().any(|b| b.editable(&eyes)) {
        if !old.allow_edit {
            return Err(Error::validation(
                "You can't change the contacts of these address books, so a link can't either.",
            ));
        }
        allow_edit = false;
    }
    let wider = share_links::wider(
        (old.expires_at, expires_at),
        old.password_hash.is_some() && input.password.is_some(),
        &[
            (old.allow_download, allow_download),
            (old.include_notes, include_notes),
            (old.allow_edit, allow_edit),
            (false, more),
        ],
    );
    let asks = wider
        && old.status == "active"
        && spaces::needs_approval(db, ctx.household_id, ctx.user_id).await?;
    let names = if ids == old.book_ids {
        old.name.clone()
    } else {
        title(&shared)
    };
    let mut tx = db.begin().await?;
    sqlx::query(
        "UPDATE contact_shares SET name = $2, title = $3, expires_at = $4, password_hash = $5,
                allow_download = $6, include_notes = $7, allow_edit = $8,
                status = CASE WHEN $9 THEN 'pending' ELSE status END
         WHERE id = $1",
    )
    .bind(id)
    .bind(names)
    .bind(title_now)
    .bind(expires_at)
    .bind(password)
    .bind(allow_download)
    .bind(include_notes)
    .bind(allow_edit)
    .bind(asks)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM contact_share_books WHERE share_id = $1 AND address_book_id <> ALL($2)",
    )
    .bind(id)
    .bind(&ids)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO contact_share_books (share_id, address_book_id)
         SELECT $1, unnest($2::uuid[]) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(&ids)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let row: Row = sqlx::query_as(&format!("{SELECT} WHERE s.id = $1"))
        .bind(id)
        .fetch_one(db)
        .await?;
    let here = visible(db, &me, &ids).await?;
    link(key, ctx, public_url, row, !shared.is_empty(), &here)
}

/// A row as a member sees it. `alive`: its creator still sees one of its books; `here`: those of
/// them the requesting member sees.
fn link(
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    r: Row,
    alive: bool,
    here: &[Book],
) -> Result<ContactShareLink> {
    let token = String::from_utf8(key.open(&r.token_sealed)?).map_err(Error::internal)?;
    // The names as they are now, unless some of the books are gone or not the member's to see.
    let lists = if !here.is_empty() && here.len() == r.book_ids.len() {
        title(here)
    } else {
        r.name.clone()
    };
    Ok(ContactShareLink {
        id: r.id,
        name: r.title.clone().unwrap_or_else(|| lists.clone()),
        lists,
        address_book_ids: here.iter().map(|b| b.id).collect(),
        url: public_url.map(|u| format!("{}/c/{token}", u.trim_end_matches('/'))),
        token,
        status: status_of(&r, alive).into(),
        expires_at: r.expires_at,
        has_password: r.password_hash.is_some(),
        allow_download: r.allow_download,
        include_notes: r.include_notes,
        allow_edit: r.allow_edit,
        views: r.views,
        last_viewed_at: r.last_viewed_at,
        created_at: r.created_at,
        created_by: r.created_by,
        created_by_name: r.created_by_name,
        mine: r.created_by == ctx.user_id,
    })
}

/// The member's links, or every link of the household for a manager (`all`), newest first.
pub async fn list(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    all: bool,
) -> Result<Vec<ContactShareLink>> {
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "{SELECT} WHERE s.household_id = $1 AND ($2 OR s.created_by = $3)
         ORDER BY s.created_at DESC"
    ))
    .bind(ctx.household_id)
    .bind(all && is_manager(ctx))
    .bind(ctx.user_id)
    .fetch_all(db)
    .await?;
    let me = Viewer::of(ctx);
    let mut creators: HashMap<Uuid, Option<Viewer>> = HashMap::new();
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        if let std::collections::hash_map::Entry::Vacant(slot) = creators.entry(r.created_by) {
            slot.insert(creator(db, r.household_id, r.created_by).await?);
        }
        let alive = match creators.get(&r.created_by).and_then(Option::as_ref) {
            Some(v) => !visible(db, v, &r.book_ids).await?.is_empty(),
            None => false,
        };
        let here = visible(db, &me, &r.book_ids).await?;
        out.push(link(key, ctx, public_url, r, alive, &here)?);
    }
    Ok(out)
}

fn status_of(r: &Row, alive: bool) -> &'static str {
    share_links::status(&r.status, r.revoked_at, r.expires_at, alive)
}

/// Stop a link (its creator, or a manager).
pub async fn revoke(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    let done = sqlx::query(
        "UPDATE contact_shares SET revoked_at = coalesce(revoked_at, now())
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

/// Delete a link that doesn't work any more (its creator, or a manager).
pub async fn forget(db: &PgPool, key: &ServerKey, ctx: &AuthContext, id: Uuid) -> Result<()> {
    let links = list(db, key, ctx, None, true).await?;
    let link = links
        .iter()
        .find(|l| l.id == id)
        .ok_or_else(|| Error::not_found("link"))?;
    share_links::check_over(&link.status)?;
    sqlx::query("DELETE FROM contact_shares WHERE id = $1 AND household_id = $2")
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
        "UPDATE contact_shares SET status = $4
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

/// An address book seen through a link.
#[derive(Debug, Serialize, ToSchema)]
pub struct SharedBook {
    pub id: Uuid,
    pub name: String,
    /// Visitors may add, change and delete its contacts.
    pub can_edit: bool,
}

/// A contact seen through a link.
#[derive(Debug, Serialize, ToSchema)]
pub struct SharedContact {
    pub id: Uuid,
    pub address_book_id: Uuid,
    /// `person` or `organization`.
    pub kind: String,
    pub name: String,
    pub prefix: String,
    pub given_name: String,
    pub middle_name: String,
    pub family_name: String,
    pub suffix: String,
    pub nickname: String,
    pub phonetic_given: String,
    pub phonetic_family: String,
    pub organization: String,
    pub department: String,
    pub job_title: String,
    pub emails: Vec<Labeled>,
    pub phones: Vec<Labeled>,
    pub urls: Vec<Labeled>,
    pub addresses: Vec<PostalAddress>,
    pub profiles: Vec<ContactProfile>,
    pub related: Vec<Related>,
    pub dates: Vec<ContactDate>,
    /// Year 1604 means the year is unknown.
    pub birthday: Option<NaiveDate>,
    /// Empty unless the link includes notes.
    pub notes: String,
    /// Changes when the photo does; `None` without a photo.
    pub photo_etag: Option<String>,
}

impl From<Contact> for SharedContact {
    fn from(c: Contact) -> Self {
        SharedContact {
            id: c.id,
            address_book_id: c.address_book_id,
            kind: c.kind,
            name: c.name,
            prefix: c.prefix,
            given_name: c.given_name,
            middle_name: c.middle_name,
            family_name: c.family_name,
            suffix: c.suffix,
            nickname: c.nickname,
            phonetic_given: c.phonetic_given,
            phonetic_family: c.phonetic_family,
            organization: c.organization,
            department: c.department,
            job_title: c.job_title,
            emails: c.emails.0,
            phones: c.phones.0,
            urls: c.urls.0,
            addresses: c.addresses.0,
            profiles: c.profiles.0,
            related: c.related.0,
            dates: c.dates.0,
            birthday: c.birthday,
            notes: c.notes,
            photo_etag: c.photo_etag,
        }
    }
}

/// What a visitor writes of a contact. A field left out stays as it is; lists replace the whole
/// list, and `birthday: null` clears it.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct SharedContactInput {
    /// The book a new contact goes to: one of the link's. A contact keeps its book afterwards.
    pub address_book_id: Option<Uuid>,
    /// Built from the other names when empty.
    pub name: Option<String>,
    pub kind: Option<String>,
    pub prefix: Option<String>,
    pub given_name: Option<String>,
    pub middle_name: Option<String>,
    pub family_name: Option<String>,
    pub suffix: Option<String>,
    pub nickname: Option<String>,
    pub phonetic_given: Option<String>,
    pub phonetic_family: Option<String>,
    pub organization: Option<String>,
    pub department: Option<String>,
    pub job_title: Option<String>,
    pub emails: Option<Vec<Labeled>>,
    pub phones: Option<Vec<Labeled>>,
    pub urls: Option<Vec<Labeled>>,
    pub addresses: Option<Vec<PostalAddress>>,
    pub profiles: Option<Vec<ContactProfile>>,
    pub related: Option<Vec<Related>>,
    pub dates: Option<Vec<ContactDate>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<NaiveDate>)]
    pub birthday: Option<Option<NaiveDate>>,
    /// Left out by the server unless the link includes notes.
    pub notes: Option<String>,
}

impl SharedContactInput {
    /// As a change of `cur`. What the visitor doesn't see is kept: groups, favorite, the linked
    /// member, the notes of a link without them, and which contact a related person is.
    fn change(self, cur: &Contact, notes: bool) -> UpdateContact {
        let related = self.related.map(|list| {
            list.into_iter()
                .map(|r| Related {
                    contact_id: (cur.related.0.iter())
                        .find(|k| k.contact_id.is_some() && k.name.trim() == r.name.trim())
                        .and_then(|k| k.contact_id),
                    ..r
                })
                .collect()
        });
        UpdateContact {
            name: self.name,
            kind: self.kind,
            prefix: self.prefix,
            given_name: self.given_name,
            middle_name: self.middle_name,
            family_name: self.family_name,
            suffix: self.suffix,
            nickname: self.nickname,
            phonetic_given: self.phonetic_given,
            phonetic_family: self.phonetic_family,
            organization: self.organization,
            department: self.department,
            job_title: self.job_title,
            emails: self.emails,
            phones: self.phones,
            urls: self.urls,
            addresses: self.addresses,
            profiles: self.profiles,
            dates: self.dates,
            related,
            birthday: self.birthday,
            notes: self.notes.filter(|_| notes),
            tags: None,
            favorite: None,
            user_id: None,
        }
    }

    /// As a new contact of `book`.
    fn new_in(self, book: Uuid, notes: bool) -> NewContact {
        let related = (self.related.unwrap_or_default().into_iter())
            .map(|r| Related {
                contact_id: None,
                ..r
            })
            .collect();
        NewContact {
            address_book_id: Some(book),
            space: None,
            kind: self.kind,
            name: self.name.unwrap_or_default(),
            prefix: self.prefix.unwrap_or_default(),
            given_name: self.given_name.unwrap_or_default(),
            middle_name: self.middle_name.unwrap_or_default(),
            family_name: self.family_name.unwrap_or_default(),
            suffix: self.suffix.unwrap_or_default(),
            nickname: self.nickname.unwrap_or_default(),
            phonetic_given: self.phonetic_given.unwrap_or_default(),
            phonetic_family: self.phonetic_family.unwrap_or_default(),
            organization: self.organization.unwrap_or_default(),
            department: self.department.unwrap_or_default(),
            job_title: self.job_title.unwrap_or_default(),
            emails: self.emails.unwrap_or_default(),
            phones: self.phones.unwrap_or_default(),
            urls: self.urls.unwrap_or_default(),
            addresses: self.addresses.unwrap_or_default(),
            profiles: self.profiles.unwrap_or_default(),
            dates: self.dates.unwrap_or_default(),
            related,
            birthday: self.birthday.flatten(),
            notes: self.notes.filter(|_| notes).unwrap_or_default(),
            tags: vec![],
            favorite: false,
            user_id: None,
        }
    }
}

/// A link opened by a visitor.
pub struct Opened {
    pub id: Uuid,
    pub allow_download: bool,
    pub expires_at: Option<DateTime<Utc>>,
    /// A password is needed and the visitor hasn't given it.
    pub locked: bool,
    /// Visitors see the notes.
    pub include_notes: bool,
    allow_edit: bool,
    title: Option<String>,
    books: Vec<Book>,
    /// The creator's eyes.
    viewer: Viewer,
}

async fn row_of(db: &PgPool, token: &str) -> Result<Row> {
    let r: Option<Row> = sqlx::query_as(&format!("{SELECT} WHERE s.token_hash = $1"))
        .bind(auth::hash_token(token))
        .fetch_optional(db)
        .await?;
    r.filter(|r| status_of(r, true) == "active")
        .ok_or_else(gone)
}

/// Open a link: 404 when it doesn't work (unknown, stopped, expired, waiting, or none of its
/// books is left). `grant` is what [`unlock`] gave for a link with a password.
pub async fn open(db: &PgPool, token: &str, grant: Option<&str>) -> Result<Opened> {
    let r = row_of(db, token).await?;
    let viewer = creator(db, r.household_id, r.created_by)
        .await?
        .ok_or_else(gone)?;
    let books = visible(db, &viewer, &r.book_ids).await?;
    if books.is_empty() {
        return Err(gone());
    }
    Ok(Opened {
        id: r.id,
        allow_download: r.allow_download,
        expires_at: r.expires_at,
        locked: share_links::grant(&r.token_hash, r.password_hash.as_deref())
            .is_some_and(|want| grant != Some(want.as_str())),
        include_notes: r.include_notes,
        allow_edit: r.allow_edit,
        title: r.title,
        books,
        viewer,
    })
}

/// Check a link's password; the answer is the grant to send with every request.
pub async fn unlock(db: &PgPool, token: &str, password: &str) -> Result<String> {
    let r = row_of(db, token).await?;
    share_links::unlock(r.id, &r.token_hash, r.password_hash.as_deref(), password)
}

/// Count a visit.
pub async fn viewed(db: &PgPool, id: Uuid) -> Result<()> {
    sqlx::query(
        "UPDATE contact_shares SET views = views + 1, last_viewed_at = now() WHERE id = $1",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

impl Opened {
    fn require_unlocked(&self) -> Result<()> {
        if self.locked {
            Err(share_links::locked())
        } else {
            Ok(())
        }
    }

    /// Its books; none while locked.
    pub fn books(&self) -> Vec<SharedBook> {
        if self.locked {
            return vec![];
        }
        self.books
            .iter()
            .map(|b| SharedBook {
                id: b.id,
                name: b.name.clone(),
                can_edit: self.can_edit(b),
            })
            .collect()
    }

    fn title(&self) -> String {
        (self.title.clone()).unwrap_or_else(|| title(&self.books))
    }

    /// What it is called; empty while locked.
    pub fn name(&self) -> String {
        if self.locked {
            String::new()
        } else {
            self.title()
        }
    }

    fn can_edit(&self, b: &Book) -> bool {
        self.allow_edit && b.editable(&self.viewer)
    }

    /// One of its books, which its visitors may change.
    fn editable(&self, book: Uuid) -> Result<&Book> {
        self.require_unlocked()?;
        let b = (self.books.iter())
            .find(|b| b.id == book)
            .ok_or_else(|| Error::not_found("address book"))?;
        if !self.can_edit(b) {
            return Err(Error::Forbidden(
                "This link doesn't let you change contacts.".into(),
            ));
        }
        Ok(b)
    }

    /// One of its contacts, which its visitors may change.
    async fn editable_contact(&self, db: &PgPool, id: Uuid) -> Result<Contact> {
        self.require_unlocked()?;
        let c = super::get(db, &self.viewer, id).await?;
        if !self.books.iter().any(|b| b.id == c.address_book_id) {
            return Err(Error::not_found("contact"));
        }
        self.editable(c.address_book_id)?;
        Ok(c)
    }

    /// Keep that a visitor changed something: which link, what they did, never the content.
    fn log(&self, what: &str, contact: Uuid) {
        homy_logs::Entry::new(
            homy_logs::Level::Info,
            "contacts.link_changed",
            format!("a visitor {what} a contact"),
        )
        .with("link", self.id.to_string())
        .with("contact", contact.to_string())
        .record();
    }

    fn shown(&self, mut c: Contact) -> SharedContact {
        self.screen(&mut c);
        c.into()
    }

    /// Add a contact to one of its books (the first one that can change when none is named).
    pub async fn add(&self, db: &PgPool, input: SharedContactInput) -> Result<SharedContact> {
        self.require_unlocked()?;
        let book = match input.address_book_id {
            Some(id) => id,
            None => (self.books.iter().find(|b| self.can_edit(b)))
                .or(self.books.first())
                .map(|b| b.id)
                .ok_or_else(gone)?,
        };
        self.editable(book)?;
        let held: i64 =
            sqlx::query_scalar("SELECT count(*) FROM contacts WHERE address_book_id = $1")
                .bind(book)
                .fetch_one(db)
                .await?;
        if held >= MAX_BOOK {
            return Err(Error::validation("This address book is full."));
        }
        let c = super::create(db, &self.viewer, input.new_in(book, self.include_notes)).await?;
        self.log("added", c.id);
        Ok(self.shown(c))
    }

    /// Change one of its contacts.
    pub async fn change(
        &self,
        db: &PgPool,
        id: Uuid,
        input: SharedContactInput,
    ) -> Result<SharedContact> {
        let cur = self.editable_contact(db, id).await?;
        let input = input.change(&cur, self.include_notes);
        let c = super::update(db, &self.viewer, id, input).await?;
        self.log("changed", id);
        Ok(self.shown(c))
    }

    /// Delete one of its contacts.
    pub async fn remove(&self, db: &PgPool, id: Uuid) -> Result<()> {
        self.editable_contact(db, id).await?;
        super::delete(db, &self.viewer, id).await?;
        self.log("deleted", id);
        Ok(())
    }

    /// Whether a visitor may change this contact, to ask before reading a photo they send.
    pub async fn check_contact(&self, db: &PgPool, id: Uuid) -> Result<()> {
        self.editable_contact(db, id).await.map(drop)
    }

    /// Set (or remove, with none) the photo of one of its contacts.
    pub async fn set_photo(
        &self,
        db: &PgPool,
        id: Uuid,
        photo: Option<(Vec<u8>, &str)>,
    ) -> Result<SharedContact> {
        self.editable_contact(db, id).await?;
        let c = match photo {
            Some((bytes, mime)) => super::set_photo(db, &self.viewer, id, bytes, mime).await?,
            None => super::delete_photo(db, &self.viewer, id).await?,
        };
        self.log("changed the photo of", id);
        Ok(self.shown(c))
    }

    /// The contacts of its books, without what isn't the visitor's to know.
    async fn read(&self, db: &PgPool) -> Result<Vec<Contact>> {
        self.require_unlocked()?;
        let ids: Vec<Uuid> = self.books.iter().map(|b| b.id).collect();
        let mut all = super::in_books(db, &self.viewer, &ids).await?;
        for c in &mut all {
            self.screen(c);
        }
        Ok(all)
    }

    fn screen(&self, c: &mut Contact) {
        if !self.include_notes {
            c.notes.clear();
        }
        c.tags.clear();
        c.favorite = false;
        c.user_id = None;
        let related = std::mem::take(&mut c.related.0);
        c.related = Json(
            related
                .into_iter()
                .map(|r| Related {
                    contact_id: None,
                    ..r
                })
                .collect(),
        );
    }

    pub async fn contacts(&self, db: &PgPool) -> Result<Vec<SharedContact>> {
        Ok(self.read(db).await?.into_iter().map(Into::into).collect())
    }

    /// The photo of one of its contacts, with its ETag.
    pub async fn photo(&self, db: &PgPool, contact: Uuid) -> Result<(Vec<u8>, String)> {
        self.require_unlocked()?;
        let c = super::get(db, &self.viewer, contact).await?;
        if !self.books.iter().any(|b| b.id == c.address_book_id) {
            return Err(Error::not_found("photo"));
        }
        super::photo(db, &self.viewer, contact).await
    }

    /// Its contacts (or one of them, or one book's) as vCard 3.0, with a file name.
    pub async fn vcard(
        &self,
        db: &PgPool,
        contact: Option<Uuid>,
        book: Option<Uuid>,
    ) -> Result<(String, String)> {
        self.require_unlocked()?;
        if !self.allow_download {
            return Err(Error::Forbidden(
                "This link doesn't allow downloads.".into(),
            ));
        }
        let mut all = self.read(db).await?;
        all.retain(|c| {
            contact.is_none_or(|id| c.id == id) && book.is_none_or(|b| c.address_book_id == b)
        });
        let name = match (contact, book) {
            (Some(_), _) => all
                .first()
                .map(|c| c.name.clone())
                .ok_or_else(|| Error::not_found("contact"))?,
            (None, Some(b)) => self
                .books
                .iter()
                .find(|x| x.id == b)
                .map(|x| x.name.clone())
                .ok_or_else(|| Error::not_found("address book"))?,
            (None, None) => self.title(),
        };
        let text = vcard::write(&super::cards_of(db, &all).await?);
        Ok((super::vcard_name(&name), text))
    }
}
