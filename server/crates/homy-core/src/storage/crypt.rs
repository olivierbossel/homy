//! Encryption at rest, in the age format: a storage can encrypt everything on it, and a
//! household can encrypt its members' private files wherever they are. Each key is an age X25519
//! identity sealed with the server key; an owner can export it to decrypt files without Homy
//! (`age -d -i homy-key.txt photo.jpg.age > photo.jpg`).
//!
//! age 0.13 deprecates X25519 for its post-quantum recipients; every key and file so far is
//! X25519, which age keeps reading, so this module stays on it until keys move to `age::pq`.
#![allow(deprecated)]

use super::Stores;
use crate::{Error, Result, new_id};
use age::secrecy::ExposeSecret;
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::str::FromStr;
use utoipa::ToSchema;
use uuid::Uuid;

/// What an encrypted file's name ends with.
pub const SUFFIX: &str = ".age";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum KeyKind {
    Location,
    Private,
}

impl KeyKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Location => "location",
            Self::Private => "private",
        }
    }
}

/// A new key for the household.
pub(crate) async fn create(
    db: &PgPool,
    stores: &Stores,
    household_id: Uuid,
    kind: KeyKind,
) -> Result<Uuid> {
    let identity = age::x25519::Identity::generate();
    let id = new_id();
    sqlx::query(
        "INSERT INTO storage_identities (id, household_id, kind, identity, recipient)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(household_id)
    .bind(kind.as_str())
    .bind(
        stores
            .key()
            .seal(identity.to_string().expose_secret().as_bytes()),
    )
    .bind(identity.to_public().to_string())
    .execute(db)
    .await?;
    Ok(id)
}

async fn recipient(db: &PgPool, id: Uuid) -> Result<age::x25519::Recipient> {
    let text: String = sqlx::query_scalar("SELECT recipient FROM storage_identities WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("key"))?;
    age::x25519::Recipient::from_str(&text).map_err(Error::internal)
}

/// The secret key, as age writes it (`AGE-SECRET-KEY-1…`).
pub(crate) async fn secret(db: &PgPool, stores: &Stores, id: Uuid) -> Result<String> {
    let sealed: Vec<u8> =
        sqlx::query_scalar("SELECT identity FROM storage_identities WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await?
            .ok_or_else(|| Error::not_found("key"))?;
    String::from_utf8(stores.key().open(&sealed)?).map_err(Error::internal)
}

pub(crate) async fn encrypt(db: &PgPool, id: Uuid, plain: &[u8]) -> Result<Bytes> {
    let r = recipient(db, id).await?;
    let plain = plain.to_vec();
    tokio::task::spawn_blocking(move || age::encrypt(&r, &plain))
        .await
        .map_err(Error::internal)?
        .map(Bytes::from)
        .map_err(Error::internal)
}

pub(crate) async fn decrypt(db: &PgPool, stores: &Stores, id: Uuid, data: Bytes) -> Result<Bytes> {
    let identity =
        age::x25519::Identity::from_str(&secret(db, stores, id).await?).map_err(Error::internal)?;
    tokio::task::spawn_blocking(move || age::decrypt(&identity, &data))
        .await
        .map_err(Error::internal)?
        .map(Bytes::from)
        .map_err(|e| Error::internal(format!("can't decrypt the file: {e}")))
}

/// The key a file should be encrypted with on `dest` (`None` = the Homy server): the storage's
/// key when it encrypts, else the household's private key for a private file when the household
/// encrypts private spaces.
pub(crate) async fn wanted(
    db: &PgPool,
    stores: &Stores,
    household_id: Uuid,
    dest: Option<Uuid>,
    private: bool,
) -> Result<Option<Uuid>> {
    if let Some(l) = dest {
        let (encrypted, identity): (bool, Option<Uuid>) =
            sqlx::query_as("SELECT encrypted, identity_id FROM storage_locations WHERE id = $1")
                .bind(l)
                .fetch_one(db)
                .await?;
        if encrypted {
            return Ok(Some(match identity {
                Some(i) => i,
                None => location_key(db, stores, household_id, l).await?,
            }));
        }
    }
    if !private {
        return Ok(None);
    }
    let (on, identity): (bool, Option<Uuid>) =
        sqlx::query_as("SELECT encrypt_private, private_identity_id FROM households WHERE id = $1")
            .bind(household_id)
            .fetch_one(db)
            .await?;
    if !on {
        return Ok(None);
    }
    Ok(Some(match identity {
        Some(i) => i,
        None => private_key(db, stores, household_id).await?,
    }))
}

/// The storage's key, made on first use.
pub(crate) async fn location_key(
    db: &PgPool,
    stores: &Stores,
    household_id: Uuid,
    location: Uuid,
) -> Result<Uuid> {
    let id = create(db, stores, household_id, KeyKind::Location).await?;
    Ok(sqlx::query_scalar(
        "UPDATE storage_locations SET identity_id = coalesce(identity_id, $2)
         WHERE id = $1 RETURNING identity_id",
    )
    .bind(location)
    .bind(id)
    .fetch_one(db)
    .await?)
}

/// The household's key for private spaces, made on first use.
pub(crate) async fn private_key(db: &PgPool, stores: &Stores, household_id: Uuid) -> Result<Uuid> {
    let id = create(db, stores, household_id, KeyKind::Private).await?;
    Ok(sqlx::query_scalar(
        "UPDATE households SET private_identity_id = coalesce(private_identity_id, $2)
         WHERE id = $1 RETURNING private_identity_id",
    )
    .bind(household_id)
    .bind(id)
    .fetch_one(db)
    .await?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn round_trip() {
        let id = age::x25519::Identity::generate();
        let sealed = age::encrypt(&id.to_public(), b"hello").unwrap();
        assert!(sealed.starts_with(b"age-encryption.org/v1"));
        assert_eq!(age::decrypt(&id, &sealed).unwrap(), b"hello");
    }
}
