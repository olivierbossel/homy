//! CardDAV storage: the cards of an address book (contacts and Apple group cards), rendered
//! from Homy's fields plus what clients sent that Homy doesn't read, and the change log behind
//! sync tokens and ETags.

use super::books::AddressBook;
use super::vcard::{self, Card};
use super::{COLUMNS, Contact, Data, FROM, insert_named, photos_of, process_photo, store_photo};
use crate::calendar::dav::{Preconditions, Put, check_pre, etag};
use crate::error::{Error, Result};
use crate::new_id;
use crate::spaces::Viewer;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

pub use crate::calendar::dav::{ObjectInfo, PRECONDITION_FAILED};

/// A card, rendered as vCard.
#[derive(Debug, Clone)]
pub struct Object {
    pub name: String,
    pub etag: String,
    pub vcard: String,
}

/// Name given to a card that has none.
const NO_NAME: &str = "No name";

/// The book's sync position: its CTag and sync token.
pub async fn position(db: &PgPool, book_id: Uuid) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT coalesce(max(seq), 0) FROM address_book_changes WHERE address_book_id = $1",
    )
    .bind(book_id)
    .fetch_one(db)
    .await?)
}

/// Names and ETags of every card of a book, or of those named.
pub async fn list(db: &PgPool, book_id: Uuid, names: Option<&[String]>) -> Result<Vec<ObjectInfo>> {
    let rows: Vec<(String, Option<i64>)> = sqlx::query_as(
        "SELECT n.dav_name,
                (SELECT max(ch.seq) FROM address_book_changes ch
                  WHERE ch.address_book_id = $1 AND ch.dav_name = n.dav_name)
         FROM (SELECT dav_name FROM contacts WHERE address_book_id = $1
               UNION ALL
               SELECT dav_name FROM contact_group_cards WHERE address_book_id = $1) n
         WHERE $2::text[] IS NULL OR n.dav_name = ANY($2)
         ORDER BY n.dav_name",
    )
    .bind(book_id)
    .bind(names)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(name, seq)| ObjectInfo {
            name,
            etag: etag(seq.unwrap_or(0)),
        })
        .collect())
}

#[derive(FromRow)]
struct Row {
    #[sqlx(flatten)]
    c: Contact,
    dav_name: String,
    vcard: Option<String>,
}

#[derive(FromRow)]
struct GroupRow {
    uid: String,
    dav_name: String,
    name: String,
    vcard: String,
}

/// A group's members: the book's contacts that have the group.
async fn members(db: &PgPool, book_id: Uuid, group: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT uid FROM contacts WHERE address_book_id = $1 AND $2 = ANY(tags) ORDER BY uid",
    )
    .bind(book_id)
    .bind(group)
    .fetch_all(db)
    .await?)
}

/// The cards of a book (or those named), rendered.
pub async fn get_many(db: &PgPool, book_id: Uuid, names: Option<&[String]>) -> Result<Vec<Object>> {
    let infos = list(db, book_id, names).await?;
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS}, c.dav_name, c.vcard FROM {FROM}
         WHERE c.address_book_id = $1 AND ($2::text[] IS NULL OR c.dav_name = ANY($2))"
    ))
    .bind(book_id)
    .bind(names)
    .fetch_all(db)
    .await?;
    let with_photo: Vec<Uuid> = rows
        .iter()
        .filter(|r| r.c.photo_etag.is_some())
        .map(|r| r.c.id)
        .collect();
    let mut photos = photos_of(db, &with_photo).await?;
    let mut text: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for r in rows {
        let photo = photos.remove(&r.c.id);
        let extras = r
            .vcard
            .as_deref()
            .map(|raw| vcard::extras(raw, photo.is_some()))
            .unwrap_or_default();
        let card = Data::of(&r.c).card(&r.c.uid, photo);
        text.insert(r.dav_name, vcard::write_one(&card, &extras));
    }
    let groups: Vec<GroupRow> = sqlx::query_as(
        "SELECT uid, dav_name, name, vcard FROM contact_group_cards
         WHERE address_book_id = $1 AND ($2::text[] IS NULL OR dav_name = ANY($2))",
    )
    .bind(book_id)
    .bind(names)
    .fetch_all(db)
    .await?;
    for g in groups {
        let m = members(db, book_id, &g.name).await?;
        text.insert(
            g.dav_name,
            vcard::write_group(&g.vcard, &g.uid, &g.name, &m),
        );
    }
    Ok(infos
        .into_iter()
        .filter_map(|i| {
            Some(Object {
                vcard: text.remove(&i.name)?,
                name: i.name,
                etag: i.etag,
            })
        })
        .collect())
}

/// What changed in a book since a sync position: each name with its ETag, or `None` when it is
/// gone; and the new position.
pub async fn changes(
    db: &PgPool,
    book_id: Uuid,
    since: i64,
) -> Result<(Vec<(String, Option<String>)>, i64)> {
    let now = position(db, book_id).await?;
    if since > now || since < 0 {
        return Err(Error::validation("invalid sync token"));
    }
    let names: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT dav_name FROM address_book_changes
         WHERE address_book_id = $1 AND seq > $2 AND seq <= $3",
    )
    .bind(book_id)
    .bind(since)
    .bind(now)
    .fetch_all(db)
    .await?;
    let current = list(db, book_id, Some(&names)).await?;
    let out = names
        .into_iter()
        .map(|n| {
            let tag = current.iter().find(|c| c.name == n).map(|c| c.etag.clone());
            (n, tag)
        })
        .collect();
    Ok((out, now))
}

async fn current_etag(
    tx: &mut sqlx::PgConnection,
    book_id: Uuid,
    name: &str,
) -> Result<Option<String>> {
    let seq: Option<i64> = sqlx::query_scalar(
        "SELECT max(seq) FROM address_book_changes WHERE address_book_id = $1 AND dav_name = $2",
    )
    .bind(book_id)
    .bind(name)
    .fetch_one(&mut *tx)
    .await?;
    Ok(seq.map(etag))
}

fn writable(book: &AddressBook) -> Result<()> {
    if book.read_only {
        return Err(Error::Forbidden("this address book is read-only".into()));
    }
    Ok(())
}

/// Store a card a client sent under `name` in `book` (which the viewer can see).
pub async fn put(
    db: &PgPool,
    v: &Viewer,
    book: &AddressBook,
    name: &str,
    body: &str,
    pre: &Preconditions,
) -> Result<Put> {
    writable(book)?;
    let card = prepare(body).await?;
    let mut tx = db.begin().await?;
    let put = put_in(
        &mut tx,
        v.household_id,
        v.user_id,
        book,
        name,
        body,
        card,
        pre,
    )
    .await?;
    tx.commit().await?;
    Ok(put)
}

/// Store a card read from the account of a synced book, in the sync's transaction: read-only
/// books take it too.
pub(crate) async fn put_synced(
    tx: &mut sqlx::PgConnection,
    book: &AddressBook,
    name: &str,
    body: &str,
) -> Result<Put> {
    let card = prepare(body).await?;
    let household_id: Uuid =
        sqlx::query_scalar("SELECT household_id FROM address_books WHERE id = $1")
            .bind(book.id)
            .fetch_one(&mut *tx)
            .await?;
    put_in(
        tx,
        household_id,
        None,
        book,
        name,
        body,
        card,
        &Preconditions::default(),
    )
    .await
}

/// The card of a body, its photo decoded (slow: before any transaction). A photo Homy can't
/// read is left alone.
async fn prepare(body: &str) -> Result<(Card, Option<Vec<u8>>)> {
    let mut card = vcard::parse(body)
        .map_err(Error::validation)?
        .into_iter()
        .next()
        .ok_or_else(|| Error::validation("no vCard in the body"))?;
    if card.group {
        return Ok((card, None));
    }
    let photo = match card.photo.take() {
        Some(p) => match process_photo(p, String::new()).await {
            Ok(jpeg) => Some(jpeg),
            Err(_) => {
                card.photo_unreadable = true;
                None
            }
        },
        None => None,
    };
    Ok((card, photo))
}

#[allow(clippy::too_many_arguments)]
async fn put_in(
    tx: &mut sqlx::PgConnection,
    household_id: Uuid,
    created_by: Option<Uuid>,
    book: &AddressBook,
    name: &str,
    body: &str,
    (card, photo): (Card, Option<Vec<u8>>),
    pre: &Preconditions,
) -> Result<Put> {
    if card.group {
        return put_group(tx, book, name, body, card, pre).await;
    }
    let unreadable = card.photo_unreadable;
    let uid: String = card.uid.chars().take(500).collect();
    let mut d = Data::of_card(card);
    if d.name.trim().is_empty() {
        d.name = NO_NAME.into();
    }
    let d = d.clean()?;
    let raw = vcard::without_photo(body);

    let existing: Option<(Uuid, bool, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, favorite, user_id FROM contacts
         WHERE address_book_id = $1 AND dav_name = $2 FOR UPDATE",
    )
    .bind(book.id)
    .bind(name)
    .fetch_optional(&mut *tx)
    .await?;
    let is_group: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM contact_group_cards WHERE address_book_id = $1 AND dav_name = $2)",
    )
    .bind(book.id)
    .bind(name)
    .fetch_one(&mut *tx)
    .await?;
    if is_group {
        return Err(Error::Conflict("a group card has this name".into()));
    }
    let cur = match existing {
        Some(_) => current_etag(&mut *tx, book.id, name).await?,
        None => None,
    };
    check_pre(pre, cur.as_deref())?;
    let uid = if uid.trim().is_empty() {
        existing
            .map(|e| format!("{}@homy", e.0))
            .unwrap_or_else(|| format!("{}@homy", new_id()))
    } else {
        uid
    };
    let clash: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM contacts
                        WHERE address_book_id = $1 AND uid = $2 AND dav_name <> $3)",
    )
    .bind(book.id)
    .bind(&uid)
    .bind(name)
    .fetch_one(&mut *tx)
    .await?;
    if clash {
        return Err(Error::Conflict(
            "another card of this address book has this UID".into(),
        ));
    }

    let id = match existing {
        Some((id, favorite, user_id)) => {
            // Homy-only fields stay.
            let d = Data {
                favorite,
                user_id,
                ..d
            };
            super::write(&mut *tx, id, &d).await?;
            sqlx::query("UPDATE contacts SET uid = $2, vcard = $3 WHERE id = $1")
                .bind(id)
                .bind(&uid)
                .bind(&raw)
                .execute(&mut *tx)
                .await?;
            id
        }
        None => {
            let id = new_id();
            insert_named(
                &mut *tx,
                household_id,
                created_by,
                book,
                id,
                &uid,
                &d,
                Some(name),
                Some(&raw),
            )
            .await?;
            id
        }
    };
    match photo {
        Some(jpeg) => store_photo(&mut *tx, id, &jpeg).await?,
        None if !unreadable => {
            sqlx::query("DELETE FROM contact_photos WHERE contact_id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        None => {}
    }
    let tag = current_etag(&mut *tx, book.id, name)
        .await?
        .unwrap_or_else(|| etag(0));
    Ok(if existing.is_some() {
        Put::Updated(tag)
    } else {
        Put::Created(tag)
    })
}

/// Remove `group` from the book's contacts, except those with these UIDs.
async fn drop_group(
    tx: &mut sqlx::PgConnection,
    book_id: Uuid,
    group: &str,
    keep: &[String],
) -> Result<()> {
    sqlx::query(
        "UPDATE contacts SET tags = array_remove(tags, $2)
         WHERE address_book_id = $1 AND $2 = ANY(tags) AND NOT (uid = ANY($3))",
    )
    .bind(book_id)
    .bind(group)
    .bind(keep)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// An Apple group card: its members get the group, the book's other contacts lose it.
async fn put_group(
    tx: &mut sqlx::PgConnection,
    book: &AddressBook,
    name: &str,
    body: &str,
    card: Card,
    pre: &Preconditions,
) -> Result<Put> {
    let group: String = {
        let n = card.name.trim();
        if n.is_empty() { "Group" } else { n }
    }
    .chars()
    .take(100)
    .collect();
    let existing: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, name FROM contact_group_cards
         WHERE address_book_id = $1 AND dav_name = $2 FOR UPDATE",
    )
    .bind(book.id)
    .bind(name)
    .fetch_optional(&mut *tx)
    .await?;
    let is_contact: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM contacts WHERE address_book_id = $1 AND dav_name = $2)",
    )
    .bind(book.id)
    .bind(name)
    .fetch_one(&mut *tx)
    .await?;
    if is_contact {
        return Err(Error::Conflict("a contact has this name".into()));
    }
    let cur = match existing {
        Some(_) => current_etag(&mut *tx, book.id, name).await?,
        None => None,
    };
    check_pre(pre, cur.as_deref())?;
    let uid: String = if card.uid.trim().is_empty() {
        format!("{}@homy", new_id())
    } else {
        card.uid.chars().take(500).collect()
    };
    let raw = vcard::without_photo(body);
    match &existing {
        Some((id, old)) => {
            if *old != group {
                drop_group(&mut *tx, book.id, old, &[]).await?;
            }
            sqlx::query(
                "UPDATE contact_group_cards SET uid = $2, name = $3, vcard = $4 WHERE id = $1",
            )
            .bind(id)
            .bind(&uid)
            .bind(&group)
            .bind(&raw)
            .execute(&mut *tx)
            .await?;
        }
        None => {
            sqlx::query(
                "INSERT INTO contact_group_cards (id, household_id, address_book_id, uid, dav_name,
                                                  name, vcard)
                 SELECT $1, household_id, id, $3, $4, $5, $6 FROM address_books WHERE id = $2",
            )
            .bind(new_id())
            .bind(book.id)
            .bind(&uid)
            .bind(name)
            .bind(&group)
            .bind(&raw)
            .execute(&mut *tx)
            .await
            .map_err(|e| match e {
                sqlx::Error::Database(d) if d.is_unique_violation() => {
                    Error::Conflict("another card of this address book has this UID".into())
                }
                e => e.into(),
            })?;
        }
    }
    drop_group(&mut *tx, book.id, &group, &card.members).await?;
    super::add_group(&mut *tx, book.id, &group, &card.members).await?;
    let tag = current_etag(&mut *tx, book.id, name)
        .await?
        .unwrap_or_else(|| etag(0));
    Ok(if existing.is_some() {
        Put::Updated(tag)
    } else {
        Put::Created(tag)
    })
}

/// Delete a card. Deleting a group card takes the group off its members.
pub async fn delete(
    db: &PgPool,
    book: &AddressBook,
    name: &str,
    pre: &Preconditions,
) -> Result<()> {
    writable(book)?;
    let mut tx = db.begin().await?;
    let contact: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM contacts WHERE address_book_id = $1 AND dav_name = $2 FOR UPDATE",
    )
    .bind(book.id)
    .bind(name)
    .fetch_optional(&mut *tx)
    .await?;
    let group: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, name FROM contact_group_cards
         WHERE address_book_id = $1 AND dav_name = $2 FOR UPDATE",
    )
    .bind(book.id)
    .bind(name)
    .fetch_optional(&mut *tx)
    .await?;
    if contact.is_none() && group.is_none() {
        return Err(Error::not_found("contact"));
    }
    let tag = current_etag(&mut tx, book.id, name).await?;
    check_pre(pre, tag.as_deref())?;
    if let Some(id) = contact {
        sqlx::query("DELETE FROM contacts WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    if let Some((id, group)) = group {
        drop_group(&mut tx, book.id, &group, &[]).await?;
        sqlx::query("DELETE FROM contact_group_cards WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}
