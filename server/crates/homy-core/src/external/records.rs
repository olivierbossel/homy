//! The records of external apps: JSON checked against the package's fields, in a space.

use super::{Caller, packages};
use crate::spaces::{self, Space, SpaceFilter, Viewer};
use crate::{Error, Result, new_id};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, PgPool};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

pub const MAX_RECORD: usize = 64 * 1024;
pub const MAX_APP: i64 = 20 * 1024 * 1024;
const MAX_PAGE: i64 = 200;

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Record {
    pub id: Uuid,
    pub space_id: Uuid,
    #[schema(value_type = Object)]
    pub data: Value,
    pub version: i32,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const COLUMNS: &str = "id, space_id, data, version, created_by, created_at, updated_at";

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListQuery {
    /// `all` (the selected spaces), `mine`, `family` or a space's id.
    #[param(value_type = Option<String>)]
    pub space: Option<SpaceFilter>,
    /// A field to sort by, `-field` from the highest. The newest first without it.
    pub sort: Option<String>,
    /// Only the records whose `field` is `equals`.
    pub field: Option<String>,
    pub equals: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecordPage {
    pub records: Vec<Record>,
    pub total: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewRecord {
    #[schema(value_type = Object)]
    pub data: Value,
    /// The member's own space unless named (or Family, when they chose it for new items).
    pub space: Option<Space>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateRecord {
    #[schema(value_type = Object)]
    pub data: Value,
    /// The version the change was made from.
    pub version: i32,
    /// Move it to this space.
    pub space: Option<Space>,
}

pub async fn list(db: &PgPool, c: &Caller, collection: &str, q: ListQuery) -> Result<RecordPage> {
    let fields = &c.package.collection(collection)?.fields;
    let known = |f: &str| {
        fields
            .contains_key(f)
            .then(|| f.to_string())
            .ok_or_else(|| Error::validation(format!("unknown field: {f}")))
    };
    let (sort, down) = match q.sort.as_deref() {
        Some(s) => match s.strip_prefix('-') {
            Some(f) => (Some(known(f)?), true),
            None => (Some(known(s)?), false),
        },
        None => (None, false),
    };
    let field = q.field.as_deref().map(known).transpose()?;
    let v = Viewer::of(&c.auth);
    let scope = v.scope(q.space);
    let filter = "installation_id = $1 AND household_id = $2 AND collection = $3
         AND ($4::uuid[] IS NULL OR space_id = ANY($4))
         AND ($5::text IS NULL OR data->>$5::text IS NOT DISTINCT FROM $6)";
    // JSON values sort by what they are: numbers as numbers.
    let order = match (&sort, down) {
        (None, _) => "id DESC",
        (Some(_), false) => "data->$7::text ASC NULLS LAST, id DESC",
        (Some(_), true) => "data->$7::text DESC NULLS LAST, id DESC",
    };
    let records = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM ext_records WHERE {filter} AND ($7::text IS NULL OR true)
         ORDER BY {order} LIMIT $8 OFFSET $9"
    ))
    .bind(c.installation)
    .bind(c.auth.household_id)
    .bind(collection)
    .bind(&scope.owners)
    .bind(&field)
    .bind(&q.equals)
    .bind(&sort)
    .bind(q.limit.unwrap_or(MAX_PAGE).clamp(1, MAX_PAGE))
    .bind(q.offset.unwrap_or(0).max(0))
    .fetch_all(db)
    .await?;
    let total = sqlx::query_scalar(&format!("SELECT count(*) FROM ext_records WHERE {filter}"))
        .bind(c.installation)
        .bind(c.auth.household_id)
        .bind(collection)
        .bind(&scope.owners)
        .bind(&field)
        .bind(&q.equals)
        .fetch_one(db)
        .await?;
    Ok(RecordPage { records, total })
}

pub async fn get(db: &PgPool, c: &Caller, collection: &str, id: Uuid) -> Result<Record> {
    c.package.collection(collection)?;
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM ext_records
         WHERE id = $1 AND installation_id = $2 AND household_id = $3 AND collection = $4 AND {}",
        Viewer::sql("space_id", 5)
    ))
    .bind(id)
    .bind(c.installation)
    .bind(c.auth.household_id)
    .bind(collection)
    .bind(Viewer::of(&c.auth).bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("record"))
}

fn check(package: &packages::Package, collection: &str, data: &Value) -> Result<i64> {
    package.collection(collection)?.check(data)?;
    let size = data.to_string().len();
    if size > MAX_RECORD {
        return Err(Error::Conflict(format!(
            "a record holds {MAX_RECORD} bytes at most, this one has {size}"
        )));
    }
    Ok(size as i64)
}

/// What the app's records take, with its installation locked so that two writes can't pass together.
async fn room(tx: &mut sqlx::PgConnection, c: &Caller, more: i64, but: Option<Uuid>) -> Result<()> {
    sqlx::query("SELECT 1 FROM ext_installations WHERE id = $1 FOR UPDATE")
        .bind(c.installation)
        .execute(&mut *tx)
        .await?;
    let used: i64 = sqlx::query_scalar(
        "SELECT coalesce(sum(octet_length(data::text)), 0)::bigint FROM ext_records
         WHERE installation_id = $1 AND id IS DISTINCT FROM $2",
    )
    .bind(c.installation)
    .bind(but)
    .fetch_one(tx)
    .await?;
    if used + more > MAX_APP {
        return Err(Error::Conflict(format!(
            "this app is full: {used} of {MAX_APP} bytes used"
        )));
    }
    Ok(())
}

pub async fn create(db: &PgPool, c: &Caller, collection: &str, n: NewRecord) -> Result<Record> {
    let size = check(c.package, collection, &n.data)?;
    let space = match n.space {
        Some(s) => s,
        None => spaces::default_space(db, Some(c.auth.user_id)).await?,
    };
    let space = Viewer::of(&c.auth).resolve(db, space).await?;
    let mut tx = db.begin().await?;
    room(&mut tx, c, size, None).await?;
    let r = sqlx::query_as(&format!(
        "INSERT INTO ext_records (id, household_id, installation_id, space_id, collection, data, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING {COLUMNS}"
    ))
    .bind(new_id())
    .bind(c.auth.household_id)
    .bind(c.installation)
    .bind(space)
    .bind(collection)
    .bind(&n.data)
    .bind(c.auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(r)
}

pub async fn update(
    db: &PgPool,
    c: &Caller,
    collection: &str,
    id: Uuid,
    u: UpdateRecord,
) -> Result<Record> {
    let size = check(c.package, collection, &u.data)?;
    let v = Viewer::of(&c.auth);
    let old = get(db, c, collection, id).await?;
    v.require_edit(old.space_id)?;
    let space = match u.space {
        Some(s) => v.resolve(db, s).await?,
        None => old.space_id,
    };
    let mut tx = db.begin().await?;
    room(&mut tx, c, size, Some(id)).await?;
    let r = sqlx::query_as(&format!(
        "UPDATE ext_records SET data = $2, space_id = $3, version = version + 1
         WHERE id = $1 AND version = $4 AND space_id = $5 RETURNING {COLUMNS}"
    ))
    .bind(id)
    .bind(&u.data)
    .bind(space)
    .bind(u.version)
    .bind(old.space_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| Error::Changed("this record was changed since it was read".into()))?;
    tx.commit().await?;
    Ok(r)
}

pub async fn delete(db: &PgPool, c: &Caller, collection: &str, id: Uuid) -> Result<()> {
    let old = get(db, c, collection, id).await?;
    Viewer::of(&c.auth).require_edit(old.space_id)?;
    sqlx::query("DELETE FROM ext_records WHERE id = $1 AND space_id = $2")
        .bind(id)
        .bind(old.space_id)
        .execute(db)
        .await?;
    Ok(())
}
