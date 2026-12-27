//! Households, membership, roles and invitations.

use crate::apps::{self, AppId, AppSet};
use crate::members::Profile;
use crate::{Error, Result, auth::AuthContext, new_id};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

/// Ordered from least to most privileged.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type, ToSchema,
)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Member,
    Admin,
    Owner,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Household {
    pub id: Uuid,
    pub name: String,
    pub currency: String,
    pub role: Role,
    /// My profile in the household: a guest's role is always member.
    pub profile: Profile,
    /// Apps turned on for the household, in navigation order.
    pub apps: Vec<AppId>,
    /// The apps this member can use: the household's apps minus those the owner turned off for
    /// them.
    pub my_apps: Vec<AppId>,
    /// False until the owner has chosen the household's apps.
    pub apps_setup_done: bool,
}

#[derive(FromRow)]
struct HouseholdRow {
    id: Uuid,
    name: String,
    currency: String,
    role: Role,
    profile: Profile,
    disabled_apps: Vec<String>,
    member_disabled: Vec<String>,
    apps_setup_done: bool,
}

impl From<HouseholdRow> for Household {
    fn from(r: HouseholdRow) -> Self {
        let apps = AppSet::from_disabled(&r.disabled_apps);
        Household {
            id: r.id,
            name: r.name,
            currency: r.currency,
            role: r.role,
            profile: r.profile,
            apps: apps.iter().collect(),
            my_apps: apps.without(&r.member_disabled).iter().collect(),
            apps_setup_done: r.apps_setup_done,
        }
    }
}

const HOUSEHOLD_COLUMNS: &str = "h.id, h.name, h.currency, m.role, m.profile, h.disabled_apps, m.disabled_apps AS member_disabled, \
     h.apps_setup_done";

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct Member {
    pub user_id: Uuid,
    pub name: String,
    pub email: String,
    pub role: Role,
    pub profile: crate::members::Profile,
    /// A guest's last day.
    pub access_until: Option<NaiveDate>,
    pub joined_at: DateTime<Utc>,
}

pub(crate) async fn create_in_tx(tx: &mut PgConnection, owner: Uuid, name: &str) -> Result<Uuid> {
    let id = new_id();
    sqlx::query("INSERT INTO households (id, name) VALUES ($1, $2)")
        .bind(id)
        .bind(name)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO household_members (household_id, user_id, role) VALUES ($1, $2, 'owner')",
    )
    .bind(id)
    .bind(owner)
    .execute(&mut *tx)
    .await?;
    Ok(id)
}

/// A new household owned by `user_id`, who starts using it.
pub async fn create(
    db: &PgPool,
    user_id: Uuid,
    name: &str,
    currency: Option<&str>,
) -> Result<Household> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::validation("name is required"));
    }
    let currency = currency.map(|c| c.trim().to_uppercase());
    if let Some(c) = &currency
        && (c.len() != 3 || !c.chars().all(|ch| ch.is_ascii_alphabetic()))
    {
        return Err(Error::validation("currency must be a 3-letter code"));
    }
    let mut tx = db.begin().await?;
    let id = create_in_tx(&mut tx, user_id, name).await?;
    if let Some(c) = currency {
        sqlx::query("UPDATE households SET currency = $2 WHERE id = $1")
            .bind(id)
            .bind(c)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    use_household(db, user_id, id).await?;
    get_for_user(db, user_id, id).await
}

/// Remember `id` as the household `user_id` uses: it opens by default next time.
pub async fn use_household(db: &PgPool, user_id: Uuid, id: Uuid) -> Result<()> {
    let r = sqlx::query(
        "UPDATE household_members SET last_used_at = now() WHERE household_id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(user_id)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("household"));
    }
    Ok(())
}

/// Delete a household with everything in it, its files on the Homy server included. Files on
/// the household's own storages stay there: they are the household's copy. The caller checks
/// who may.
pub async fn delete(db: &PgPool, storage: &crate::storage::Stores, id: Uuid) -> Result<()> {
    let keys: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT storage_key FROM files WHERE household_id = $1 AND location_id IS NULL",
    )
    .bind(id)
    .fetch_all(db)
    .await?;
    let r = sqlx::query("DELETE FROM households WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("household"));
    }
    homy_logs::forget_household(db, id).await?;
    homy_logs::set(|d| d.household_id = None);
    for key in keys {
        let (others,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM files WHERE storage_key = $1 AND location_id IS NULL",
        )
        .bind(&key)
        .fetch_one(db)
        .await?;
        if others == 0
            && let Err(e) = storage.server().delete(&key).await
        {
            tracing::warn!("could not delete blob {key}: {e}");
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DeleteHousehold {
    /// The household's name, typed again to confirm.
    pub name: String,
}

/// The owner deletes the current household. `confirm` must be its name.
pub async fn delete_current(
    db: &PgPool,
    storage: &crate::storage::Stores,
    ctx: &AuthContext,
    confirm: &str,
) -> Result<()> {
    ctx.require(Role::Owner)?;
    let name: String = sqlx::query_scalar("SELECT name FROM households WHERE id = $1")
        .bind(ctx.household_id)
        .fetch_one(db)
        .await?;
    if confirm.trim() != name.trim() {
        return Err(Error::validation("type the household's name to confirm"));
    }
    delete(db, storage, ctx.household_id).await
}

pub async fn list_for_user(db: &PgPool, user_id: Uuid) -> Result<Vec<Household>> {
    let rows: Vec<HouseholdRow> = sqlx::query_as(&format!(
        "SELECT {HOUSEHOLD_COLUMNS} FROM households h
         JOIN household_members m ON m.household_id = h.id
         WHERE m.user_id = $1 ORDER BY m.joined_at"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(Household::from).collect())
}

pub async fn get_for_user(db: &PgPool, user_id: Uuid, id: Uuid) -> Result<Household> {
    let row: Option<HouseholdRow> = sqlx::query_as(&format!(
        "SELECT {HOUSEHOLD_COLUMNS} FROM households h
         JOIN household_members m ON m.household_id = h.id
         WHERE m.user_id = $1 AND h.id = $2"
    ))
    .bind(user_id)
    .bind(id)
    .fetch_optional(db)
    .await?;
    row.map(Household::from)
        .ok_or_else(|| Error::not_found("household"))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetApps {
    /// The apps to turn on; every other app is turned off (its data is kept).
    pub enabled: Vec<AppId>,
}

/// Choose the household's apps. Owner only.
pub async fn set_apps(db: &PgPool, ctx: &AuthContext, input: SetApps) -> Result<Household> {
    ctx.require(Role::Owner)?;
    apps::set(db, ctx.household_id, input.enabled.into_iter().collect()).await?;
    get_for_user(db, ctx.user_id, ctx.household_id).await
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateHousehold {
    pub name: Option<String>,
    /// ISO 4217 code, e.g. CHF.
    pub currency: Option<String>,
}

pub async fn update(db: &PgPool, ctx: &AuthContext, input: UpdateHousehold) -> Result<Household> {
    ctx.require(Role::Admin)?;
    if let Some(name) = &input.name
        && name.trim().is_empty()
    {
        return Err(Error::validation("name cannot be empty"));
    }
    let currency = input.currency.map(|c| c.trim().to_uppercase());
    if let Some(c) = &currency
        && (c.len() != 3 || !c.chars().all(|ch| ch.is_ascii_alphabetic()))
    {
        return Err(Error::validation("currency must be a 3-letter ISO code"));
    }
    sqlx::query(
        "UPDATE households SET name = COALESCE($2, name), currency = COALESCE($3, currency) WHERE id = $1",
    )
    .bind(ctx.household_id)
    .bind(input.name.map(|n| n.trim().to_string()))
    .bind(currency)
    .execute(db)
    .await?;
    get_for_user(db, ctx.user_id, ctx.household_id).await
}

// ---------- Members ----------

pub async fn list_members(db: &PgPool, ctx: &AuthContext) -> Result<Vec<Member>> {
    Ok(sqlx::query_as(
        "SELECT u.id AS user_id, u.name, u.email, m.role, m.profile, m.access_until, m.joined_at
         FROM household_members m
         JOIN users u ON u.id = m.user_id WHERE m.household_id = $1 ORDER BY m.joined_at",
    )
    .bind(ctx.household_id)
    .fetch_all(db)
    .await?)
}

async fn owner_count(tx: &mut PgConnection, household_id: Uuid) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM household_members WHERE household_id = $1 AND role = 'owner'",
    )
    .bind(household_id)
    .fetch_one(tx)
    .await?)
}

async fn member_role(tx: &mut PgConnection, household_id: Uuid, user_id: Uuid) -> Result<Role> {
    sqlx::query_scalar(
        "SELECT role FROM household_members WHERE household_id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(tx)
    .await?
    .ok_or_else(|| Error::not_found("member"))
}

/// Remove a member (or leave, when `user_id` is the caller). Their private items, chat links,
/// tokens and pocket money in this household go with them.
pub async fn remove_member(
    db: &PgPool,
    storage: &crate::storage::Stores,
    ctx: &AuthContext,
    user_id: Uuid,
) -> Result<()> {
    if user_id != ctx.user_id {
        ctx.require(Role::Admin)?;
    }
    let mut tx = db.begin().await?;
    let role = member_role(&mut tx, ctx.household_id, user_id).await?;
    if role == Role::Owner && ctx.role != Role::Owner && user_id != ctx.user_id {
        return Err(Error::Forbidden("only owners can remove owners".into()));
    }
    if role == Role::Owner && owner_count(&mut tx, ctx.household_id).await? <= 1 {
        return Err(Error::validation(if user_id == ctx.user_id {
            "you are the last owner: make someone else owner first, or delete the household"
        } else {
            "cannot remove the last owner"
        }));
    }
    let files = crate::members::detach(&mut tx, ctx.household_id, user_id).await?;
    tx.commit().await?;
    for id in files {
        crate::files::release(db, storage, id).await?;
    }
    Ok(())
}

pub async fn set_role(db: &PgPool, ctx: &AuthContext, user_id: Uuid, role: Role) -> Result<()> {
    ctx.require(Role::Owner)?;
    let mut tx = db.begin().await?;
    let current = member_role(&mut tx, ctx.household_id, user_id).await?;
    if current == Role::Owner
        && role != Role::Owner
        && owner_count(&mut tx, ctx.household_id).await? <= 1
    {
        return Err(Error::validation("cannot demote the last owner"));
    }
    sqlx::query("UPDATE household_members SET role = $3 WHERE household_id = $1 AND user_id = $2")
        .bind(ctx.household_id)
        .bind(user_id)
        .bind(role)
        .execute(&mut *tx)
        .await?;
    if role == Role::Owner {
        // Owners have no limits.
        sqlx::query(
            "UPDATE household_members SET profile = 'adult', disabled_apps = '{}',
                    storage_quota_bytes = NULL, ai_enabled = true, ai_monthly_messages = NULL,
                    ai_monthly_scans = NULL, channels_allowed = true, assistant_can_write = true,
                    access_until = NULL, uploads_need_approval = false
             WHERE household_id = $1 AND user_id = $2",
        )
        .bind(ctx.household_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

// ---------- Invites ----------

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateInvite {
    pub role: Role,
    /// `guest` (Calendar and Shopping only) or `child`; default `adult`.
    #[serde(default)]
    pub profile: Profile,
    /// A guest's last day.
    pub access_until: Option<NaiveDate>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Invite {
    pub code: String,
    pub role: Role,
    pub profile: Profile,
    pub access_until: Option<NaiveDate>,
    pub expires_at: DateTime<Utc>,
}

pub async fn create_invite(db: &PgPool, ctx: &AuthContext, input: CreateInvite) -> Result<Invite> {
    ctx.require(Role::Admin)?;
    if input.role == Role::Owner {
        return Err(Error::validation("invites can grant admin or member only"));
    }
    if input.profile != Profile::Adult {
        ctx.require(Role::Owner)?;
        if input.role != Role::Member {
            return Err(Error::validation("guests and children join as members"));
        }
    }
    let access_until = input
        .access_until
        .filter(|_| input.profile == Profile::Guest);
    if access_until.is_some_and(|d| d < Utc::now().date_naive()) {
        return Err(Error::validation("the last day is in the past"));
    }
    let (code, hash) = crate::auth::generate_token("hi_");
    let expires_at = Utc::now() + Duration::days(7);
    sqlx::query(
        "INSERT INTO invites (id, household_id, role, code_hash, created_by, expires_at, profile,
                              access_until)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(new_id())
    .bind(ctx.household_id)
    .bind(input.role)
    .bind(hash)
    .bind(ctx.user_id)
    .bind(expires_at)
    .bind(input.profile)
    .bind(access_until)
    .execute(db)
    .await?;
    Ok(Invite {
        code,
        role: input.role,
        profile: input.profile,
        access_until,
        expires_at,
    })
}

/// Mark the invite used and add `user_id` to its household. Returns the household id. An invite
/// to a household the user is already in stays unused (409).
pub(crate) async fn redeem_invite(
    tx: &mut PgConnection,
    user_id: Uuid,
    code: &str,
) -> Result<Uuid> {
    let already: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM invites i JOIN household_members m
                          ON m.household_id = i.household_id AND m.user_id = $2
                        WHERE i.code_hash = $1 AND i.used_at IS NULL AND i.expires_at > now())",
    )
    .bind(crate::auth::hash_token(code.trim()))
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    if already {
        return Err(Error::Conflict(
            "you are already a member of this household".into(),
        ));
    }
    let row: Option<(Uuid, Uuid, Role, Profile, Option<NaiveDate>)> = sqlx::query_as(
        "UPDATE invites SET used_by = $2, used_at = now()
         WHERE code_hash = $1 AND used_at IS NULL AND expires_at > now()
         RETURNING id, household_id, role, profile, access_until",
    )
    .bind(crate::auth::hash_token(code.trim()))
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (_, household_id, role, profile, access_until) =
        row.ok_or_else(|| Error::validation("invite is invalid, expired or already used"))?;
    sqlx::query(
        "INSERT INTO household_members (household_id, user_id, role, last_used_at)
         VALUES ($1, $2, $3, now())
         ON CONFLICT DO NOTHING",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(role)
    .execute(&mut *tx)
    .await?;
    if profile != Profile::Adult {
        let p = crate::members::initial_policy(profile, access_until);
        crate::members::write_policy(&mut *tx, household_id, user_id, &p).await?;
    }
    Ok(household_id)
}

pub async fn accept_invite(db: &PgPool, user_id: Uuid, code: &str) -> Result<Household> {
    let mut tx = db.begin().await?;
    let id = redeem_invite(&mut tx, user_id, code).await?;
    tx.commit().await?;
    get_for_user(db, user_id, id).await
}

#[cfg(test)]
mod tests {
    use super::Role;

    #[test]
    fn role_order() {
        assert!(Role::Owner > Role::Admin && Role::Admin > Role::Member);
    }
}
