//! The installation as a whole: its admins, who may sign up and create households, and an
//! overview of households and users. Admins see sizes and counts, never household content.

use crate::{Error, Result, households::Role};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum Signup {
    /// Anyone can create an account (and a household with it).
    Open,
    /// New accounts need an invite code.
    InviteOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum HouseholdCreation {
    /// Anyone signed in.
    Anyone,
    /// Only the installation's admins.
    Admins,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum ExternalStorage {
    /// Households keep their files on the Homy server.
    Off,
    /// Only the installation's admins connect storages, in households they own.
    Admins,
    /// Household owners connect their own storages.
    Owners,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InstanceSettings {
    pub signup: Signup,
    pub household_creation: HouseholdCreation,
    /// Who may connect storages (NAS, S3…) to a household.
    pub external_storage: ExternalStorage,
    /// Whether storages may be on private networks (a NAS at home). Turn it off on a shared
    /// server so households can't reach into the server's own network.
    pub storage_private_networks: bool,
    /// How long logs are kept, in days (1 to 365).
    pub log_retention_days: i32,
    /// The disk space logs may take: past it the oldest days are forgotten first.
    pub log_max_mb: i32,
    /// Everything is recorded until then, ordinary reads included.
    pub log_detail_until: Option<DateTime<Utc>>,
    /// The only household recorded in full detail; `null` for all.
    pub log_detail_household: Option<Uuid>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateInstanceSettings {
    pub signup: Option<Signup>,
    pub household_creation: Option<HouseholdCreation>,
    pub external_storage: Option<ExternalStorage>,
    pub storage_private_networks: Option<bool>,
    pub log_retention_days: Option<i32>,
    pub log_max_mb: Option<i32>,
    /// Record everything for this many hours (24 at most); 0 stops it.
    pub log_detail_hours: Option<i32>,
    /// With `log_detail_hours`: only this household.
    pub log_detail_household: Option<Uuid>,
}

fn env_signup(allow_signup: bool) -> Signup {
    if allow_signup {
        Signup::Open
    } else {
        Signup::InviteOnly
    }
}

/// The settings; signup follows `HOMY_ALLOW_SIGNUP` (`allow_signup`) until an admin sets it.
pub async fn settings(db: &PgPool, allow_signup: bool) -> Result<InstanceSettings> {
    let mut conn = db.acquire().await?;
    settings_in(&mut conn, allow_signup).await
}

pub(crate) async fn settings_in(
    conn: &mut PgConnection,
    allow_signup: bool,
) -> Result<InstanceSettings> {
    #[derive(FromRow)]
    struct Row {
        signup: Option<Signup>,
        household_creation: HouseholdCreation,
        external_storage: ExternalStorage,
        storage_private_networks: bool,
        #[sqlx(flatten)]
        logs: homy_logs::Settings,
    }
    let r: Row = sqlx::query_as(
        "SELECT signup, household_creation, external_storage, storage_private_networks,
                log_retention_days, log_max_mb, log_detail_until, log_detail_household
         FROM instance_settings",
    )
    .fetch_one(conn)
    .await?;
    let detail = r.logs.detail_until.filter(|t| *t > Utc::now());
    Ok(InstanceSettings {
        signup: r.signup.unwrap_or(env_signup(allow_signup)),
        household_creation: r.household_creation,
        external_storage: r.external_storage,
        storage_private_networks: r.storage_private_networks,
        log_retention_days: r.logs.retention_days,
        log_max_mb: r.logs.max_mb,
        log_detail_household: detail.and(r.logs.detail_household),
        log_detail_until: detail,
    })
}

pub async fn update(
    db: &PgPool,
    input: UpdateInstanceSettings,
    allow_signup: bool,
) -> Result<InstanceSettings> {
    if input
        .log_retention_days
        .is_some_and(|d| !(1..=365).contains(&d))
    {
        return Err(Error::validation("logs are kept from 1 to 365 days"));
    }
    if input
        .log_max_mb
        .is_some_and(|m| !(50..=102_400).contains(&m))
    {
        return Err(Error::validation("logs may take from 50 MB to 100 GB"));
    }
    if input
        .log_detail_hours
        .is_some_and(|h| !(0..=24).contains(&h))
    {
        return Err(Error::validation("full detail lasts 24 hours at most"));
    }
    sqlx::query(
        "UPDATE instance_settings
         SET signup = coalesce($1, signup), household_creation = coalesce($2, household_creation),
             external_storage = coalesce($3, external_storage),
             storage_private_networks = coalesce($4, storage_private_networks),
             log_retention_days = coalesce($5, log_retention_days),
             log_max_mb = coalesce($6, log_max_mb),
             log_detail_until = CASE WHEN $7::int IS NULL THEN log_detail_until
                                     WHEN $7 > 0 THEN now() + make_interval(hours => $7) END,
             log_detail_household = CASE WHEN $7::int IS NULL THEN log_detail_household
                                         WHEN $7 > 0 THEN $8 END",
    )
    .bind(input.signup)
    .bind(input.household_creation)
    .bind(input.external_storage)
    .bind(input.storage_private_networks)
    .bind(input.log_retention_days)
    .bind(input.log_max_mb)
    .bind(input.log_detail_hours)
    .bind(input.log_detail_household)
    .execute(db)
    .await?;
    settings(db, allow_signup).await
}

pub async fn is_admin(db: &PgPool, user_id: Uuid) -> Result<bool> {
    Ok(
        sqlx::query_scalar("SELECT is_admin FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(db)
            .await?
            .unwrap_or(false),
    )
}

/// 403 unless `user_id` is an admin of the installation.
pub async fn require_admin(db: &PgPool, user_id: Uuid) -> Result<()> {
    if is_admin(db, user_id).await? {
        Ok(())
    } else {
        Err(Error::Forbidden(
            "only the installation's admins can do this".into(),
        ))
    }
}

/// Whether `user_id` may create a household on this installation.
pub async fn can_create(db: &PgPool, user_id: Uuid) -> Result<bool> {
    let creation: HouseholdCreation =
        sqlx::query_scalar("SELECT household_creation FROM instance_settings")
            .fetch_one(db)
            .await?;
    Ok(creation == HouseholdCreation::Anyone || is_admin(db, user_id).await?)
}

/// Make `user_id` an admin when their email is listed in `HOMY_ADMIN_EMAILS`.
pub async fn promote_listed(
    db: &PgPool,
    user_id: Uuid,
    email: &str,
    listed: &[String],
) -> Result<()> {
    if listed.iter().any(|e| e.eq_ignore_ascii_case(email.trim())) {
        sqlx::query("UPDATE users SET is_admin = true WHERE id = $1 AND NOT is_admin")
            .bind(user_id)
            .execute(db)
            .await?;
    }
    Ok(())
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct HouseholdSummary {
    pub id: Uuid,
    pub name: String,
    pub owner_name: Option<String>,
    pub owner_email: Option<String>,
    pub members: i64,
    pub storage_bytes: i64,
    /// Number of apps turned on.
    pub apps: i64,
    pub created_at: DateTime<Utc>,
}

/// Every household with its size: no content.
pub async fn households(db: &PgPool) -> Result<Vec<HouseholdSummary>> {
    let total_apps = crate::apps::catalog().len() as i64;
    Ok(sqlx::query_as(
        "SELECT h.id, h.name,
                o.name AS owner_name, o.email AS owner_email,
                (SELECT count(*) FROM household_members m WHERE m.household_id = h.id) AS members,
                (SELECT coalesce(sum(f.size_bytes), 0)::bigint FROM files f
                  WHERE f.household_id = h.id) AS storage_bytes,
                ($1 - cardinality(h.disabled_apps))::bigint AS apps,
                h.created_at
         FROM households h
         LEFT JOIN LATERAL (
             SELECT u.name, u.email FROM household_members m JOIN users u ON u.id = m.user_id
             WHERE m.household_id = h.id AND m.role = $2 ORDER BY m.joined_at LIMIT 1
         ) o ON true
         ORDER BY h.created_at",
    )
    .bind(total_apps)
    .bind(Role::Owner)
    .fetch_all(db)
    .await?)
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct UserSummary {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub households: i64,
    pub is_admin: bool,
    pub created_at: DateTime<Utc>,
}

pub async fn users(db: &PgPool) -> Result<Vec<UserSummary>> {
    Ok(sqlx::query_as(
        "SELECT u.id, u.name, u.email,
                (SELECT count(*) FROM household_members m WHERE m.user_id = u.id) AS households,
                u.is_admin, u.created_at
         FROM users u ORDER BY u.created_at",
    )
    .fetch_all(db)
    .await?)
}

/// Grant or take away admin rights. The last admin stays.
pub async fn set_admin(db: &PgPool, user_id: Uuid, is_admin: bool) -> Result<UserSummary> {
    let mut tx = db.begin().await?;
    sqlx::query("LOCK TABLE users IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await?;
    if !is_admin {
        let others: i64 =
            sqlx::query_scalar("SELECT count(*) FROM users WHERE is_admin AND id <> $1")
                .bind(user_id)
                .fetch_one(&mut *tx)
                .await?;
        if others == 0 {
            return Err(Error::validation(
                "the installation needs at least one admin",
            ));
        }
    }
    let r = sqlx::query("UPDATE users SET is_admin = $2 WHERE id = $1")
        .bind(user_id)
        .bind(is_admin)
        .execute(&mut *tx)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("user"));
    }
    tx.commit().await?;
    users(db)
        .await?
        .into_iter()
        .find(|u| u.id == user_id)
        .ok_or_else(|| Error::not_found("user"))
}
