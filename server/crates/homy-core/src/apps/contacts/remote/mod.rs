//! External address books: books of a member's connected account (CardDAV, Google over CardDAV,
//! Microsoft Graph) added to Homy and synced both ways.
//!
//! Each sync sends Homy's changes first (marked by `mark_contact_remote_dirty`, migration 0091),
//! then reads the account's; the account wins a conflict. Cards are stored through
//! [`super::dav`], the path phones use, with `homy.syncing` on so the sync's own writes aren't
//! sent back.

pub mod carddav;
pub mod graph;

/// Syncs one external address book.
pub const SYNC_JOB: &str = "contacts.sync";

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use super::books::{self, AddressBook};
use super::dav;
use crate::apps::AppId;
use crate::auth::AuthContext;
use crate::calendar::providers::{Providers, RemoteError, check_address};
use crate::connections::{self, Credentials, catalog::Service};
use crate::error::{Error, Result};
use crate::members;
use crate::new_id;
use crate::secret::ServerKey;
use crate::spaces::{Space, Viewer};

/// An address book on the account.
#[derive(Debug, Clone)]
pub struct RemoteBook {
    pub remote_id: String,
    pub name: String,
    pub writable: bool,
}

/// A card on the account: where it is, its version and its vCard.
#[derive(Debug, Clone)]
pub struct RemoteCard {
    pub href: String,
    pub etag: Option<String>,
    pub vcard: String,
}

/// An address book of a connected account, and the Homy book it was added as.
#[derive(Debug, Serialize, ToSchema)]
pub struct RemoteAddressBook {
    pub remote_id: String,
    pub name: String,
    /// The account lets the member change it.
    pub writable: bool,
    /// Added to Homy as this book.
    pub address_book_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AddRemoteAddressBook {
    pub remote_id: String,
    /// Its name in Homy; the account's name by default.
    pub name: Option<String>,
    /// Where it goes: the member's own space by default. The Family's needs the owner or an
    /// admin, as for any Family book.
    pub space: Option<Space>,
}

/// How to reach a connection's address books.
enum Session<'a> {
    Dav {
        client: carddav::Client<'a>,
        /// Where discovery starts.
        start: String,
    },
    Graph(String),
}

/// The connection's member, provider and a session to its contacts.
async fn open<'a>(
    db: &PgPool,
    p: &'a Providers,
    key: &ServerKey,
    connection_id: Uuid,
) -> Result<std::result::Result<Session<'a>, RemoteError>> {
    let c = connections::load(db, key, connection_id).await?;
    let http = &p.http;
    Ok(match (c.provider.as_str(), c.creds) {
        (_, Credentials::Password { username, password }) => {
            let start = c
                .servers
                .carddav
                .ok_or_else(|| Error::validation("this account has no CardDAV address"))?;
            // Addresses members typed are checked again on each sync (DNS can change).
            check_address(db, &start).await?;
            Ok(Session::Dav {
                client: carddav::Client {
                    http,
                    auth: carddav::Auth::Basic { username, password },
                    post_new: false,
                },
                start,
            })
        }
        ("google", Credentials::Oauth { .. }) => {
            match connections::tokens::access_token(db, p, key, connection_id, Service::Contacts)
                .await
            {
                Ok(t) => Ok(Session::Dav {
                    client: carddav::Client {
                        http,
                        auth: carddav::Auth::Bearer(t),
                        post_new: true,
                    },
                    start: p.endpoints.google_carddav.clone(),
                }),
                Err(e) => Err(e),
            }
        }
        ("microsoft", Credentials::Oauth { .. }) => {
            connections::tokens::access_token(db, p, key, connection_id, Service::Contacts)
                .await
                .map(Session::Graph)
        }
        _ => Err(RemoteError::Other("this account has no contacts".into())),
    })
}

async fn remote_list(
    p: &Providers,
    s: &Session<'_>,
) -> std::result::Result<Vec<RemoteBook>, RemoteError> {
    match s {
        Session::Dav { client, start } => client.discover(start).await,
        Session::Graph(t) => graph::folders(&p.http, &p.endpoints, t).await,
    }
}

/// Test a CardDAV login before a connection is saved: the account must have an address book.
pub(crate) async fn check_carddav(
    db: &PgPool,
    p: &Providers,
    url: &str,
    username: &str,
    password: &str,
) -> Result<()> {
    check_address(db, url).await?;
    let client = carddav::Client {
        http: &p.http,
        auth: carddav::Auth::Basic {
            username: username.into(),
            password: password.into(),
        },
        post_new: false,
    };
    match client.discover(url).await {
        Ok(books) if books.is_empty() => {
            Err(Error::validation("no address book on this CardDAV account"))
        }
        Ok(_) => Ok(()),
        Err(RemoteError::Auth) => Err(Error::validation(
            "the CardDAV server refused the login: check the login and password",
        )),
        Err(e) => Err(Error::validation(format!("CardDAV: {e}"))),
    }
}

/// The member's connection, with contacts on and the Contacts app on.
async fn own(db: &PgPool, ctx: &AuthContext, connection_id: Uuid) -> Result<()> {
    let c = connections::get(db, ctx, connection_id).await?;
    ctx.apps.require(AppId::Contacts)?;
    if !c.services.contains(&Service::Contacts) {
        return Err(Error::validation("turn contacts on for this account first"));
    }
    Ok(())
}

/// A remote error as an API error; a refused sign-in marks the connection.
async fn remote_err(db: &PgPool, connection_id: Uuid, e: RemoteError) -> Error {
    if matches!(e, RemoteError::Auth) {
        let _ = connections::needs_sign_in(db, connection_id, &e.to_string()).await;
    }
    e.into()
}

/// The address books of one of my connections, and which are in Homy.
pub async fn remote_books(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    connection_id: Uuid,
) -> Result<Vec<RemoteAddressBook>> {
    own(db, ctx, connection_id).await?;
    let session = match open(db, p, key, connection_id).await? {
        Ok(s) => s,
        Err(e) => return Err(remote_err(db, connection_id, e).await),
    };
    let list = match remote_list(p, &session).await {
        Ok(l) => l,
        Err(e) => return Err(remote_err(db, connection_id, e).await),
    };
    let added: Vec<(String, Uuid)> =
        sqlx::query_as("SELECT remote_id, id FROM address_books WHERE account_id = $1")
            .bind(connection_id)
            .fetch_all(db)
            .await?;
    let added: HashMap<String, Uuid> = added.into_iter().collect();
    Ok(list
        .into_iter()
        .map(|b| RemoteAddressBook {
            address_book_id: added.get(&b.remote_id).copied(),
            remote_id: b.remote_id,
            name: b.name,
            writable: b.writable,
        })
        .collect())
}

/// Add an address book of one of my connections to Homy, then sync it.
pub async fn add_book(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    connection_id: Uuid,
    input: AddRemoteAddressBook,
) -> Result<AddressBook> {
    let found = remote_books(db, p, key, ctx, connection_id)
        .await?
        .into_iter()
        .find(|b| b.remote_id == input.remote_id)
        .ok_or_else(|| Error::not_found("address book"))?;
    if found.address_book_id.is_some() {
        return Err(Error::Conflict(
            "this address book is already in Homy".into(),
        ));
    }
    let provider: String = sqlx::query_scalar("SELECT provider FROM connections WHERE id = $1")
        .bind(connection_id)
        .fetch_one(db)
        .await?;
    let source = match provider.as_str() {
        "google" => "google",
        "microsoft" => "microsoft",
        _ => "carddav",
    };
    let v = Viewer::of(ctx);
    let space = v.resolve(db, input.space.unwrap_or(Space::Mine)).await?;
    if v.is_family(space) && ctx.role < crate::households::Role::Admin {
        return Err(Error::Forbidden(
            "only the owner and admins add Family address books".into(),
        ));
    }
    let name: String = input
        .name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or(&found.name)
        .chars()
        .take(100)
        .collect();
    let id = new_id();
    sqlx::query(
        "INSERT INTO address_books (id, household_id, space_id, name, color, source, position,
                                    created_by, account_id, remote_id, read_only)
         VALUES ($1, $2, $3, $4, 'teal', $5,
                 (SELECT coalesce(max(position), 0) + 1 FROM address_books
                  WHERE household_id = $2 AND space_id = $3), $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(space)
    .bind(&name)
    .bind(source)
    .bind(ctx.user_id)
    .bind(connection_id)
    .bind(&found.remote_id)
    .bind(!found.writable)
    .execute(db)
    .await?;
    // A first sync that fails leaves the book with its error; it retries later.
    let _ = sync_book(db, p, key, id).await;
    books::get(db, &v, id).await
}

/// Sync every address book of one of my connections now.
pub async fn sync_connection(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    connection_id: Uuid,
) -> Result<()> {
    if !ctx.apps.contains(AppId::Contacts) {
        return Ok(());
    }
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM address_books WHERE account_id = $1 AND household_id = $2",
    )
    .bind(connection_id)
    .bind(ctx.household_id)
    .fetch_all(db)
    .await?;
    for id in ids {
        let _ = sync_book(db, p, key, id).await;
    }
    Ok(())
}

/// Contacts turned off on a connection: its books leave Homy, nothing changes on the account.
pub(crate) async fn unlink(db: &PgPool, connection_id: Uuid) -> Result<()> {
    let mut tx = db.begin().await?;
    syncing(&mut tx).await?;
    let ids: Vec<Uuid> =
        sqlx::query_scalar("DELETE FROM address_books WHERE account_id = $1 RETURNING id")
            .bind(connection_id)
            .fetch_all(&mut *tx)
            .await?;
    sqlx::query("DELETE FROM address_book_changes WHERE address_book_id = ANY($1)")
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Queue a sync of each external book that is due: with changes to send, or not synced for 15
/// minutes. Syncs don't pile up while they are paused or behind one another.
pub async fn queue_due(db: &PgPool) -> Result<usize> {
    let due: Vec<(Uuid, Uuid)> = sqlx::query_as(&format!(
        "SELECT b.id, b.household_id FROM address_books b
         JOIN connections c ON c.id = b.account_id
         JOIN households o ON o.id = b.household_id
         WHERE c.status <> 'reauth' AND 'contacts' = ANY(c.services)
           AND NOT ('contacts' = ANY(o.disabled_apps)) AND {} AND (
             b.synced_at IS NULL OR b.synced_at < now() - interval '15 minutes'
             OR EXISTS (SELECT 1 FROM contacts x WHERE x.address_book_id = b.id AND x.remote_dirty)
             OR EXISTS (SELECT 1 FROM contact_remote_deletes d WHERE d.address_book_id = b.id))
         ORDER BY b.synced_at NULLS FIRST LIMIT 50",
        homy_jobs::may_queue(SYNC_JOB, "b.household_id", "address_book_id", "b.id")
    ))
    .fetch_all(db)
    .await?;
    for (id, household_id) in &due {
        let job = homy_jobs::NewJob::new(SYNC_JOB, serde_json::json!({ "address_book_id": id }));
        homy_jobs::enqueue(db, job.household(*household_id)).await?;
    }
    Ok(due.len())
}

/// The scheduled sync of one book. A problem with the account is saved on the book, which shows
/// it, and tried again in 15 minutes: it isn't a failure of the job.
pub async fn run_sync(db: &PgPool, p: &Providers, key: &ServerKey, id: Uuid) -> Result<()> {
    let synced_at = "SELECT synced_at FROM address_books WHERE id = $1";
    let before: Option<Option<DateTime<Utc>>> = sqlx::query_scalar(synced_at)
        .bind(id)
        .fetch_optional(db)
        .await?;
    // Removed while the job waited.
    let Some(before) = before else {
        return Ok(());
    };
    match sync_book(db, p, key, id).await {
        Ok(()) => Ok(()),
        Err(e @ Error::Internal(_)) => Err(e),
        Err(e) => {
            tracing::debug!(address_book = %id, error = %e, "address book sync failed");
            // It failed before it reached the account.
            sqlx::query(
                "UPDATE address_books SET synced_at = now(), sync_error = $2
                 WHERE id = $1 AND synced_at IS NOT DISTINCT FROM $3",
            )
            .bind(id)
            .bind(e.to_string())
            .bind(before)
            .execute(db)
            .await?;
            Ok(())
        }
    }
}

// ---------------------------------------------------------------- sync

/// Writes made by the sync aren't sent back to the account.
async fn syncing(tx: &mut sqlx::PgConnection) -> Result<()> {
    sqlx::query("SELECT set_config('homy.syncing', 'on', true)")
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// Where a book's cards are.
enum Place<'a> {
    Dav(&'a carddav::Client<'a>, String),
    Graph(&'a str, String),
}

/// Send Homy's changes to the account, then read the account's. Records the outcome on the book
/// and, for a refused sign-in, on the connection.
pub async fn sync_book(db: &PgPool, p: &Providers, key: &ServerKey, book_id: Uuid) -> Result<()> {
    let row: Option<(Uuid, Uuid, String)> = sqlx::query_as(
        "SELECT household_id, account_id, coalesce(remote_id, '') FROM address_books
         WHERE id = $1 AND account_id IS NOT NULL",
    )
    .bind(book_id)
    .fetch_optional(db)
    .await?;
    let Some((household_id, connection_id, remote_id)) = row else {
        return Err(Error::not_found("external address book"));
    };
    let user_id: Uuid = sqlx::query_scalar("SELECT user_id FROM connections WHERE id = $1")
        .bind(connection_id)
        .fetch_one(db)
        .await?;
    let ctx = members::context(db, household_id, user_id).await?;
    ctx.apps.require(AppId::Contacts)?;
    let book = books::get(db, &Viewer::system(household_id), book_id).await?;

    homy_logs::set(|d| d.space_id = Some(book.space_id));
    let sync = async {
        let session = open(db, p, key, connection_id)
            .await
            .map_err(|e| RemoteError::Other(e.to_string()))??;
        let place = match &session {
            Session::Dav { client, .. } => Place::Dav(client, remote_id.clone()),
            Session::Graph(t) => Place::Graph(t, remote_id.clone()),
        };
        if !book.read_only {
            push(db, p, &place, &book).await?;
        }
        pull(db, p, &place, &book).await
    };
    let outcome = homy_logs::outbound("contacts", "sync address book", sync).await;

    let error = outcome.as_ref().err().map(|e| e.to_string());
    sqlx::query("UPDATE address_books SET synced_at = now(), sync_error = $2 WHERE id = $1")
        .bind(book_id)
        .bind(&error)
        .execute(db)
        .await?;
    if let Err(RemoteError::Auth) = &outcome {
        connections::needs_sign_in(db, connection_id, &RemoteError::Auth.to_string()).await?;
    }
    outcome.map_err(Error::from)
}

fn dbe(e: impl std::fmt::Display) -> RemoteError {
    RemoteError::Other(e.to_string())
}

/// Send deletions and changed cards.
async fn push(
    db: &PgPool,
    p: &Providers,
    place: &Place<'_>,
    book: &AddressBook,
) -> std::result::Result<(), RemoteError> {
    let gone: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT remote_href, remote_etag FROM contact_remote_deletes WHERE address_book_id = $1",
    )
    .bind(book.id)
    .fetch_all(db)
    .await
    .map_err(dbe)?;
    for (href, etag) in gone {
        let r = match place {
            Place::Dav(c, _) => c.delete(&href, etag.as_deref()).await,
            Place::Graph(t, _) => graph::delete(&p.http, &p.endpoints, t, &href).await,
        };
        match r {
            // Changed or not allowed there: it comes back with the read that follows.
            Ok(()) | Err(RemoteError::Precondition | RemoteError::Forbidden) => {}
            Err(e) => return Err(e),
        }
        sqlx::query(
            "DELETE FROM contact_remote_deletes WHERE address_book_id = $1 AND remote_href = $2",
        )
        .bind(book.id)
        .bind(&href)
        .execute(db)
        .await
        .map_err(dbe)?;
    }

    let dirty: Vec<(Uuid, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT id, dav_name, remote_href, remote_etag FROM contacts
         WHERE address_book_id = $1 AND remote_dirty",
    )
    .bind(book.id)
    .fetch_all(db)
    .await
    .map_err(dbe)?;
    for (id, name, href, etag) in dirty {
        let card = dav::get_many(db, book.id, Some(std::slice::from_ref(&name)))
            .await
            .map_err(dbe)?;
        let Some(card) = card.into_iter().next() else {
            continue;
        };
        let sent = match place {
            Place::Dav(c, collection) => match &href {
                Some(h) => c
                    .put(h, &card.vcard, etag.as_deref())
                    .await
                    .map(|t| (h.clone(), t)),
                None => c.create(collection, &name, &card.vcard).await,
            },
            Place::Graph(t, folder) => {
                graph::put(
                    &p.http,
                    &p.endpoints,
                    t,
                    folder,
                    href.as_deref(),
                    &card.vcard,
                )
                .await
            }
        };
        let mut tx = db.begin().await.map_err(dbe)?;
        syncing(&mut tx).await.map_err(dbe)?;
        match sent {
            Ok((new_href, new_etag)) => {
                sqlx::query(
                    "UPDATE contacts SET remote_href = $2, remote_etag = $3, remote_dirty = false
                     WHERE id = $1",
                )
                .bind(id)
                .bind(&new_href)
                .bind(&new_etag)
                .execute(&mut *tx)
                .await
                .map_err(dbe)?;
            }
            // The account's version wins: forget ours, so the read replaces it.
            Err(RemoteError::Precondition | RemoteError::Forbidden) => {
                sqlx::query(
                    "UPDATE contacts SET remote_etag = NULL, remote_dirty = false WHERE id = $1",
                )
                .bind(id)
                .execute(&mut *tx)
                .await
                .map_err(dbe)?;
            }
            Err(e) => return Err(e),
        }
        tx.commit().await.map_err(dbe)?;
    }
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Known {
    dav_name: String,
    remote_href: String,
    remote_etag: Option<String>,
    group_card: bool,
}

/// A safe card name for an account's href or id.
fn card_name(href: &str) -> String {
    let last = href
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(href);
    let mut s: String = last
        .trim_end_matches(".vcf")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@') {
                c
            } else {
                '_'
            }
        })
        .take(180)
        .collect();
    if s.is_empty() {
        s = new_id().to_string();
    }
    s.push_str(".vcf");
    s
}

/// Read the account's cards and replace what changed.
async fn pull(
    db: &PgPool,
    p: &Providers,
    place: &Place<'_>,
    book: &AddressBook,
) -> std::result::Result<(), RemoteError> {
    let known: Vec<Known> = sqlx::query_as(
        "SELECT dav_name, remote_href, remote_etag, false AS group_card FROM contacts
         WHERE address_book_id = $1 AND remote_href IS NOT NULL
         UNION ALL
         SELECT dav_name, remote_href, remote_etag, true FROM contact_group_cards
         WHERE address_book_id = $1 AND remote_href IS NOT NULL",
    )
    .bind(book.id)
    .fetch_all(db)
    .await
    .map_err(dbe)?;
    let by_href: HashMap<&str, &Known> =
        known.iter().map(|k| (k.remote_href.as_str(), k)).collect();
    let changed = |href: &str, etag: &Option<String>| {
        by_href
            .get(href)
            .is_none_or(|k| k.remote_etag.is_none() || k.remote_etag != *etag)
    };

    let (present, cards): (HashSet<String>, Vec<RemoteCard>) = match place {
        Place::Dav(c, collection) => {
            let list = c.list(collection).await?;
            let wanted: Vec<String> = list
                .iter()
                .filter(|(h, e)| changed(h, e))
                .map(|(h, _)| h.clone())
                .collect();
            let cards = if wanted.is_empty() {
                vec![]
            } else {
                c.fetch(collection, &wanted).await?
            };
            (list.into_iter().map(|(h, _)| h).collect(), cards)
        }
        Place::Graph(t, folder) => {
            let all = graph::list(&p.http, &p.endpoints, t, folder).await?;
            let present = all.iter().map(|c| c.href.clone()).collect();
            (
                present,
                all.into_iter()
                    .filter(|c| changed(&c.href, &c.etag))
                    .collect(),
            )
        }
    };

    for card in cards {
        let name = by_href
            .get(card.href.as_str())
            .map(|k| k.dav_name.clone())
            .unwrap_or_else(|| card_name(&card.href));
        let mut tx = db.begin().await.map_err(dbe)?;
        syncing(&mut tx).await.map_err(dbe)?;
        match dav::put_synced(&mut tx, book, &name, &card.vcard).await {
            Ok(_) => {
                for table in ["contacts", "contact_group_cards"] {
                    let extra = if table == "contacts" {
                        ", remote_dirty = false"
                    } else {
                        ""
                    };
                    sqlx::query(&format!(
                        "UPDATE {table} SET remote_href = $3, remote_etag = $4{extra}
                         WHERE address_book_id = $1 AND dav_name = $2"
                    ))
                    .bind(book.id)
                    .bind(&name)
                    .bind(&card.href)
                    .bind(&card.etag)
                    .execute(&mut *tx)
                    .await
                    .map_err(dbe)?;
                }
                tx.commit().await.map_err(dbe)?;
            }
            // A card Homy can't read (or a UID used twice) is skipped, not fatal.
            Err(e) => {
                tracing::debug!(href = %card.href, error = %e, "remote card skipped");
                tx.rollback().await.map_err(dbe)?;
            }
        }
    }

    let removed: Vec<&Known> = known
        .iter()
        .filter(|k| !present.contains(&k.remote_href))
        .collect();
    if !removed.is_empty() {
        let mut tx = db.begin().await.map_err(dbe)?;
        syncing(&mut tx).await.map_err(dbe)?;
        for k in removed {
            let table = if k.group_card {
                "contact_group_cards"
            } else {
                "contacts"
            };
            sqlx::query(&format!(
                "DELETE FROM {table} WHERE address_book_id = $1 AND dav_name = $2"
            ))
            .bind(book.id)
            .bind(&k.dav_name)
            .execute(&mut *tx)
            .await
            .map_err(dbe)?;
        }
        tx.commit().await.map_err(dbe)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::card_name;

    #[test]
    fn card_names_are_safe() {
        assert_eq!(card_name("https://x.test/books/a/abc-1.vcf"), "abc-1.vcf");
        assert_eq!(card_name("AAMkAD/x+y="), "x_y_.vcf");
        assert!(card_name("https://x.test/books/a/").ends_with(".vcf"));
    }
}
