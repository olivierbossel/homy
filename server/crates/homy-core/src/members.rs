//! What the owner lets each member use (their policy), the member's own preferences, and their
//! usage of storage and AI.

use crate::apps::{AppId, AppSet};
use crate::auth::{AuthContext, AuthVia};
use crate::households::Role;
use crate::invoices::double_option;
use crate::{Error, Result};
use chrono::{Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

const GB: i64 = 1024 * 1024 * 1024;

/// Adults manage themselves; children are supervised by the owner and admins; guests (a
/// babysitter, grandparents) only see the Family calendar and lists, until a date.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema,
)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    #[default]
    Adult,
    Child,
    Guest,
}

/// What the owner lets a member use.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct MemberPolicy {
    pub profile: Profile,
    /// Apps turned off for this member, on top of the household's apps.
    pub disabled_apps: Vec<AppId>,
    /// Their own storage quota; `None` means the household default.
    pub storage_quota_bytes: Option<i64>,
    pub ai_enabled: bool,
    /// Assistant messages a month; `None` means no limit.
    pub ai_monthly_messages: Option<i32>,
    /// Documents read with AI a month; `None` means no limit.
    pub ai_monthly_scans: Option<i32>,
    /// May link and use Telegram or WhatsApp.
    pub channels_allowed: bool,
    /// The assistant may create and change things for this member.
    pub assistant_can_write: bool,
    /// A guest's last day; `None` means no end.
    pub access_until: Option<NaiveDate>,
    /// A child's uploads to Family wait for a guardian.
    pub uploads_need_approval: bool,
}

impl Default for MemberPolicy {
    fn default() -> Self {
        MemberPolicy {
            profile: Profile::Adult,
            disabled_apps: vec![],
            storage_quota_bytes: None,
            ai_enabled: true,
            ai_monthly_messages: None,
            ai_monthly_scans: None,
            channels_allowed: true,
            assistant_can_write: true,
            access_until: None,
            uploads_need_approval: false,
        }
    }
}

/// The money apps a child does not need.
pub const MONEY_APPS: [AppId; 1] = [AppId::Money];

impl MemberPolicy {
    /// Defaults applied when a member becomes a child.
    pub fn child() -> Self {
        MemberPolicy {
            profile: Profile::Child,
            disabled_apps: MONEY_APPS.to_vec(),
            storage_quota_bytes: Some(2 * GB),
            ai_enabled: true,
            ai_monthly_messages: Some(200),
            ai_monthly_scans: Some(50),
            channels_allowed: true,
            assistant_can_write: false,
            access_until: None,
            uploads_need_approval: true,
        }
    }

    /// Defaults applied when a member becomes a guest: Calendar and Shopping, no files, no AI.
    pub fn guest() -> Self {
        MemberPolicy {
            profile: Profile::Guest,
            disabled_apps: AppId::ALL
                .into_iter()
                .filter(|a| !GUEST_APPS.contains(a))
                .collect(),
            storage_quota_bytes: Some(0),
            ai_enabled: false,
            ai_monthly_messages: None,
            ai_monthly_scans: None,
            channels_allowed: false,
            assistant_can_write: false,
            access_until: None,
            uploads_need_approval: false,
        }
    }
}

/// The only apps a guest can have.
pub const GUEST_APPS: [AppId; 2] = [AppId::Calendar, AppId::Shopping];

/// The guest's access has ended (their last day is before `today`).
pub fn guest_expired(p: &MemberPolicy, today: NaiveDate) -> bool {
    p.profile == Profile::Guest && p.access_until.is_some_and(|d| d < today)
}

/// Membership columns loaded with every request (`m` = household_members, `h` = households).
pub(crate) const ACCESS_COLUMNS: &str = "m.household_id, m.role, h.disabled_apps AS household_disabled, \
     m.profile, m.disabled_apps, m.storage_quota_bytes, m.ai_enabled, m.ai_monthly_messages, \
     m.ai_monthly_scans, m.channels_allowed, m.assistant_can_write, m.access_until, \
     m.uploads_need_approval";

#[derive(FromRow)]
pub(crate) struct AccessRow {
    pub household_id: Uuid,
    pub role: Role,
    household_disabled: Vec<String>,
    profile: Profile,
    disabled_apps: Vec<String>,
    storage_quota_bytes: Option<i64>,
    ai_enabled: bool,
    ai_monthly_messages: Option<i32>,
    ai_monthly_scans: Option<i32>,
    channels_allowed: bool,
    assistant_can_write: bool,
    access_until: Option<NaiveDate>,
    uploads_need_approval: bool,
}

impl AccessRow {
    pub fn policy(&self) -> MemberPolicy {
        MemberPolicy {
            profile: self.profile,
            disabled_apps: self
                .disabled_apps
                .iter()
                .filter_map(|a| a.parse().ok())
                .collect(),
            storage_quota_bytes: self.storage_quota_bytes,
            ai_enabled: self.ai_enabled,
            ai_monthly_messages: self.ai_monthly_messages,
            ai_monthly_scans: self.ai_monthly_scans,
            channels_allowed: self.channels_allowed,
            assistant_can_write: self.assistant_can_write,
            access_until: self.access_until,
            uploads_need_approval: self.uploads_need_approval,
        }
    }

    /// The household's apps minus the member's own; a guest never gets more than Calendar and
    /// Shopping.
    pub fn apps(&self) -> AppSet {
        let set = AppSet::from_disabled(&self.household_disabled).without(&self.disabled_apps);
        if self.profile != Profile::Guest {
            return set;
        }
        let others: Vec<&str> = AppId::ALL
            .into_iter()
            .filter(|a| !GUEST_APPS.contains(a))
            .map(|a| a.as_str())
            .collect();
        set.without(&others)
    }

    /// Build the request context once the supervised members are known.
    pub async fn into_context(
        self,
        db: &PgPool,
        user_id: Uuid,
        via: AuthVia,
    ) -> Result<AuthContext> {
        // A member acting for someone else (a job, a child's guardian) stays the one who acts.
        homy_logs::set(|d| {
            if via != AuthVia::Internal || d.user_id.is_none() {
                d.user_id = Some(user_id);
                d.household_id = Some(self.household_id);
            }
            if let AuthVia::ApiToken(id) | AuthVia::Agent(id) = via {
                d.token_id = Some(id);
            }
        });
        let policy = self.policy();
        if guest_expired(&policy, Utc::now().date_naive()) {
            return Err(Error::Forbidden(format!(
                "guest access ended on {}",
                policy.access_until.unwrap_or_default()
            )));
        }
        let supervised = supervised(db, self.household_id, self.role).await?;
        let spaces = crate::spaces::access(db, self.household_id, user_id, &supervised).await?;
        Ok(AuthContext {
            user_id,
            household_id: self.household_id,
            role: self.role,
            via,
            apps: self.apps(),
            policy,
            supervised,
            spaces,
            rights: Default::default(),
        })
    }
}

/// The child members whose private items an owner or admin may see.
async fn supervised(db: &PgPool, household_id: Uuid, role: Role) -> Result<Vec<Uuid>> {
    if role < Role::Admin {
        return Ok(vec![]);
    }
    Ok(sqlx::query_scalar(
        "SELECT user_id FROM household_members WHERE household_id = $1 AND profile = 'child'",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?)
}

async fn access_row(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<AccessRow> {
    sqlx::query_as(&format!(
        "SELECT {ACCESS_COLUMNS} FROM household_members m
         JOIN households h ON h.id = m.household_id
         WHERE m.household_id = $1 AND m.user_id = $2"
    ))
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("member"))
}

/// The context of a member acting outside an HTTP request (a chat channel, a background job).
/// Delete every item of a space. Returns the files to [`crate::files::release`] once the
/// transaction is committed.
pub async fn purge_space(
    tx: &mut sqlx::PgConnection,
    household_id: Uuid,
    space: Uuid,
) -> Result<Vec<Uuid>> {
    let mut files: Vec<Uuid> = sqlx::query_scalar::<_, Option<Uuid>>(
        "SELECT unnest(ARRAY[file_id, thumb_file_id, preview_file_id, motion_file_id, video_file_id]) FROM photos
          WHERE household_id = $1 AND space_id = $2
         UNION SELECT file_id FROM documents WHERE household_id = $1 AND space_id = $2
         UNION SELECT file_id FROM inbox_items WHERE household_id = $1 AND space_id = $2
         UNION SELECT id FROM files WHERE household_id = $1 AND space_id = $2",
    )
    .bind(household_id)
    .bind(space)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .flatten()
    .collect();
    files.sort();
    files.dedup();
    for table in [
        "albums",
        "photos",
        "invoices",
        "documents",
        "inbox_items",
        "events",
        "calendars",
        "contacts",
        "address_books",
        "shopping_lists",
        "todo_lists",
        "folders",
        "money_goals",
        "subscriptions",
        "accounts",
        "storage_imports",
    ] {
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE household_id = $1 AND space_id = $2"
        ))
        .bind(household_id)
        .bind(space)
        .execute(&mut *tx)
        .await?;
    }
    Ok(files)
}

/// Take a member out of a household: delete their membership, chat links, tokens,
/// conversations, rewards and pocket money there, unassign their chores, take them out of shared spaces,
/// and keep their personal space, archived, for the owner to move or delete. Returns the files
/// to [`crate::files::release`] once the transaction is committed (none today: their items stay).
pub async fn detach(
    tx: &mut sqlx::PgConnection,
    household_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<Uuid>> {
    crate::spaces::archive_member(&mut *tx, household_id, user_id).await?;
    let files = Vec::new();
    for table in [
        "channel_links",
        "channel_link_codes",
        "calendar_feeds",
        "calendar_accounts",
        "calendar_profile_links",
        "calendar_oauth_states",
        "api_tokens",
        "oauth_grants",
        "assistant_conversations",
        "pocket_entries",
        "reward_progress",
        "reward_wins",
        "rewards",
        "allowances",
        "ai_usage",
        "household_members",
    ] {
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE household_id = $1 AND user_id = $2"
        ))
        .bind(household_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("UPDATE contacts SET user_id = NULL WHERE household_id = $1 AND user_id = $2")
        .bind(household_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE chores SET assignee_id = NULL WHERE household_id = $1 AND assignee_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    Ok(files)
}

pub async fn context(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<AuthContext> {
    context_via(db, household_id, user_id, AuthVia::Internal).await
}

/// The member as they are now, for something that acts for them.
pub async fn context_via(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    via: AuthVia,
) -> Result<AuthContext> {
    access_row(db, household_id, user_id)
        .await?
        .into_context(db, user_id, via)
        .await
}

/// A member's policy (the household default when they are not a member any more).
pub async fn policy_of(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<MemberPolicy> {
    match access_row(db, household_id, user_id).await {
        Ok(r) => Ok(r.policy()),
        Err(Error::NotFound(_)) => Ok(MemberPolicy::default()),
        Err(e) => Err(e),
    }
}

/// Read a member's policy: the owner reads anyone's, a member their own.
pub async fn get_policy(db: &PgPool, ctx: &AuthContext, user_id: Uuid) -> Result<MemberPolicy> {
    if user_id != ctx.user_id {
        ctx.require(Role::Owner)?;
    }
    Ok(access_row(db, ctx.household_id, user_id).await?.policy())
}

/// A partial policy change. `null` clears a limit (no limit, or the household quota).
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdatePolicy {
    /// Switching to `child` first applies the child defaults, then the other fields given.
    pub profile: Option<Profile>,
    pub disabled_apps: Option<Vec<AppId>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<i64>)]
    pub storage_quota_bytes: Option<Option<i64>>,
    pub ai_enabled: Option<bool>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<i32>)]
    pub ai_monthly_messages: Option<Option<i32>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<i32>)]
    pub ai_monthly_scans: Option<Option<i32>>,
    pub channels_allowed: Option<bool>,
    pub assistant_can_write: Option<bool>,
    /// A guest's last day; `null` for no end. Ignored for other profiles.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<NaiveDate>)]
    pub access_until: Option<Option<NaiveDate>>,
    /// Only for children.
    pub uploads_need_approval: Option<bool>,
}

fn apply(mut p: MemberPolicy, u: UpdatePolicy) -> Result<MemberPolicy> {
    if let Some(profile) = u.profile
        && profile != p.profile
    {
        p = match profile {
            Profile::Child => MemberPolicy::child(),
            Profile::Guest => MemberPolicy::guest(),
            Profile::Adult => MemberPolicy::default(),
        };
    }
    if let Some(mut apps) = u.disabled_apps {
        apps.sort();
        apps.dedup();
        p.disabled_apps = apps;
    }
    if let Some(q) = u.storage_quota_bytes {
        p.storage_quota_bytes = q;
    }
    if let Some(v) = u.ai_enabled {
        p.ai_enabled = v;
    }
    if let Some(v) = u.ai_monthly_messages {
        p.ai_monthly_messages = v;
    }
    if let Some(v) = u.ai_monthly_scans {
        p.ai_monthly_scans = v;
    }
    if let Some(v) = u.channels_allowed {
        p.channels_allowed = v;
    }
    if let Some(v) = u.assistant_can_write {
        p.assistant_can_write = v;
    }
    if let Some(v) = u.access_until {
        p.access_until = v;
    }
    if let Some(v) = u.uploads_need_approval {
        p.uploads_need_approval = v;
    }
    if p.profile != Profile::Guest {
        p.access_until = None;
    }
    if p.profile != Profile::Child {
        p.uploads_need_approval = false;
    }
    if p.storage_quota_bytes.is_some_and(|q| q < 0)
        || p.ai_monthly_messages.is_some_and(|q| q < 0)
        || p.ai_monthly_scans.is_some_and(|q| q < 0)
    {
        return Err(Error::validation("limits cannot be negative"));
    }
    Ok(p)
}

/// Store a member's policy.
pub(crate) async fn write_policy<'e>(
    db: impl sqlx::PgExecutor<'e>,
    household_id: Uuid,
    user_id: Uuid,
    p: &MemberPolicy,
) -> Result<()> {
    sqlx::query(
        "UPDATE household_members SET profile = $3, disabled_apps = $4, storage_quota_bytes = $5,
                ai_enabled = $6, ai_monthly_messages = $7, ai_monthly_scans = $8,
                channels_allowed = $9, assistant_can_write = $10, access_until = $11,
                uploads_need_approval = $12
         WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(p.profile)
    .bind(
        p.disabled_apps
            .iter()
            .map(|a| a.as_str())
            .collect::<Vec<_>>(),
    )
    .bind(p.storage_quota_bytes)
    .bind(p.ai_enabled)
    .bind(p.ai_monthly_messages)
    .bind(p.ai_monthly_scans)
    .bind(p.channels_allowed)
    .bind(p.assistant_can_write)
    .bind(p.access_until)
    .bind(p.uploads_need_approval)
    .execute(db)
    .await?;
    Ok(())
}

/// The policy a new member starts with.
pub fn initial_policy(profile: Profile, access_until: Option<NaiveDate>) -> MemberPolicy {
    match profile {
        Profile::Adult => MemberPolicy::default(),
        Profile::Child => MemberPolicy::child(),
        Profile::Guest => MemberPolicy {
            access_until,
            ..MemberPolicy::guest()
        },
    }
}

/// Change a member's policy. Owner only; owners are never restricted.
pub async fn update_policy(
    db: &PgPool,
    ctx: &AuthContext,
    user_id: Uuid,
    input: UpdatePolicy,
) -> Result<MemberPolicy> {
    ctx.require(Role::Owner)?;
    let row = access_row(db, ctx.household_id, user_id).await?;
    if row.role == Role::Owner {
        return Err(Error::validation("owners have no limits"));
    }
    let p = apply(row.policy(), input)?;
    if p.profile == Profile::Guest && row.role != Role::Member {
        return Err(Error::validation("admins cannot be guests"));
    }
    write_policy(db, ctx.household_id, user_id, &p).await?;
    Ok(p)
}

// ---------------------------------------------------------------- household quotas

#[derive(Debug, Default, Serialize, Deserialize, FromRow, ToSchema)]
pub struct HouseholdQuotas {
    /// Quota of members without their own; `None` means no limit.
    pub default_quota_bytes: Option<i64>,
    /// Quota of the shared Family space; `None` means no limit.
    pub shared_quota_bytes: Option<i64>,
}

pub async fn quotas(db: &PgPool, household_id: Uuid) -> Result<HouseholdQuotas> {
    Ok(sqlx::query_as(
        "SELECT default_quota_bytes, shared_quota_bytes FROM households WHERE id = $1",
    )
    .bind(household_id)
    .fetch_one(db)
    .await?)
}

/// Replace the household quotas. Owner only.
pub async fn set_quotas(
    db: &PgPool,
    ctx: &AuthContext,
    input: HouseholdQuotas,
) -> Result<HouseholdQuotas> {
    ctx.require(Role::Owner)?;
    if input.default_quota_bytes.is_some_and(|q| q < 0)
        || input.shared_quota_bytes.is_some_and(|q| q < 0)
    {
        return Err(Error::validation("quotas cannot be negative"));
    }
    sqlx::query(
        "UPDATE households SET default_quota_bytes = $2, shared_quota_bytes = $3 WHERE id = $1",
    )
    .bind(ctx.household_id)
    .bind(input.default_quota_bytes)
    .bind(input.shared_quota_bytes)
    .execute(db)
    .await?;
    quotas(db, ctx.household_id).await
}

// ---------------------------------------------------------------- preferences

/// A member's own settings; they follow them across devices and into chat.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Preferences {
    /// `en` or `fr`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// `light`, `dark` or `system`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// IANA time zone, e.g. Europe/Zurich.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_zone: Option<String>,
    /// Where new uploads go: `mine` or `family`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_space: Option<String>,
}

pub async fn preferences(db: &PgPool, user_id: Uuid) -> Result<Preferences> {
    let v: serde_json::Value = sqlx::query_scalar("SELECT preferences FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(db)
        .await?;
    Ok(serde_json::from_value(v).unwrap_or_default())
}

fn check_choice(field: &str, v: &Option<String>, allowed: &[&str]) -> Result<()> {
    match v {
        Some(s) if !s.is_empty() && !allowed.contains(&s.as_str()) => Err(Error::validation(
            format!("{field} must be one of {}", allowed.join(", ")),
        )),
        _ => Ok(()),
    }
}

/// Merge the given preferences into the member's (an empty string clears one).
pub async fn update_preferences(
    db: &PgPool,
    user_id: Uuid,
    input: Preferences,
) -> Result<Preferences> {
    check_choice("language", &input.language, &["en", "fr"])?;
    check_choice("theme", &input.theme, &["light", "dark", "system"])?;
    check_choice("default_space", &input.default_space, &["mine", "family"])?;
    if let Some(tz) = input.time_zone.as_deref().filter(|t| !t.is_empty()) {
        crate::calendar::parse_tz(tz)?;
    }
    let mut p = preferences(db, user_id).await?;
    let merge = |slot: &mut Option<String>, v: Option<String>| {
        if let Some(v) = v {
            *slot = Some(v.trim().to_string()).filter(|s| !s.is_empty());
        }
    };
    merge(&mut p.language, input.language);
    merge(&mut p.theme, input.theme);
    merge(&mut p.time_zone, input.time_zone);
    merge(&mut p.default_space, input.default_space);
    sqlx::query("UPDATE users SET preferences = $2 WHERE id = $1")
        .bind(user_id)
        .bind(sqlx::types::Json(&p))
        .execute(db)
        .await?;
    Ok(p)
}

// ---------------------------------------------------------------- usage

/// The first day of the current month (UTC), the key of AI usage.
pub fn this_month() -> NaiveDate {
    let today = Utc::now().date_naive();
    NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today)
}

/// A member's use of storage and AI this month, with their limits.
#[derive(Debug, Serialize, ToSchema)]
pub struct MemberUsage {
    pub user_id: Uuid,
    pub month: NaiveDate,
    pub storage_used_bytes: i64,
    /// The quota that applies (their own, else the household default); `None` means no limit.
    pub storage_quota_bytes: Option<i64>,
    /// The shared Family space, which every member fills.
    pub family_used_bytes: i64,
    pub family_quota_bytes: Option<i64>,
    pub ai_enabled: bool,
    pub messages_used: i64,
    pub messages_limit: Option<i32>,
    pub scans_used: i64,
    pub scans_limit: Option<i32>,
    pub input_tokens: i64,
    pub output_tokens: i64,
}

/// Bytes in a member's own space (each stored blob counted once).
pub async fn storage_used(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<i64> {
    crate::files::space_used(db, household_id, Some(user_id)).await
}

/// Usage of one member. Members read their own; the owner reads anyone's (totals only).
pub async fn usage(db: &PgPool, ctx: &AuthContext, user_id: Uuid) -> Result<MemberUsage> {
    if user_id != ctx.user_id {
        ctx.require(Role::Owner)?;
    }
    let policy = access_row(db, ctx.household_id, user_id).await?.policy();
    let household = quotas(db, ctx.household_id).await?;
    let month = this_month();
    let rows: Vec<(String, i32, i64, i64)> = sqlx::query_as(
        "SELECT kind, calls, input_tokens, output_tokens FROM ai_usage
         WHERE household_id = $1 AND user_id = $2 AND month = $3",
    )
    .bind(ctx.household_id)
    .bind(user_id)
    .bind(month)
    .fetch_all(db)
    .await?;
    let calls = |k: &str| {
        rows.iter()
            .filter(|r| r.0 == k)
            .map(|r| r.1 as i64)
            .sum::<i64>()
    };
    Ok(MemberUsage {
        user_id,
        month,
        storage_used_bytes: storage_used(db, ctx.household_id, user_id).await?,
        storage_quota_bytes: policy.storage_quota_bytes.or(household.default_quota_bytes),
        family_used_bytes: crate::files::space_used(db, ctx.household_id, None).await?,
        family_quota_bytes: household.shared_quota_bytes,
        ai_enabled: policy.ai_enabled,
        messages_used: calls("chat"),
        messages_limit: policy.ai_monthly_messages,
        scans_used: calls("scan"),
        scans_limit: policy.ai_monthly_scans,
        input_tokens: rows.iter().map(|r| r.2).sum(),
        output_tokens: rows.iter().map(|r| r.3).sum(),
    })
}

/// How full one space is.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SpaceStorage {
    /// The member, or `None` for the Family space.
    pub user_id: Option<Uuid>,
    pub name: String,
    pub used_bytes: i64,
    /// `None` means no limit.
    pub quota_bytes: Option<i64>,
}

/// Storage of every space in the household: sizes only, never content. Owner only.
pub async fn storage_overview(db: &PgPool, ctx: &AuthContext) -> Result<Vec<SpaceStorage>> {
    ctx.require(Role::Owner)?;
    let household = quotas(db, ctx.household_id).await?;
    let mut out = vec![SpaceStorage {
        user_id: None,
        name: String::new(),
        used_bytes: crate::files::space_used(db, ctx.household_id, None).await?,
        quota_bytes: household.shared_quota_bytes,
    }];
    let members: Vec<(Uuid, String, Option<i64>)> = sqlx::query_as(
        "SELECT u.id, u.name, m.storage_quota_bytes FROM household_members m
         JOIN users u ON u.id = m.user_id WHERE m.household_id = $1 ORDER BY m.joined_at",
    )
    .bind(ctx.household_id)
    .fetch_all(db)
    .await?;
    for (user_id, name, quota) in members {
        out.push(SpaceStorage {
            user_id: Some(user_id),
            name,
            used_bytes: storage_used(db, ctx.household_id, user_id).await?,
            quota_bytes: quota.or(household.default_quota_bytes),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn child_profile_applies_defaults_then_overrides() {
        let p = apply(
            MemberPolicy::default(),
            UpdatePolicy {
                profile: Some(Profile::Child),
                ai_monthly_messages: Some(Some(10)),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(p.profile, Profile::Child);
        assert!(p.disabled_apps.contains(&AppId::Money));
        assert!(!p.assistant_can_write);
        assert_eq!(p.ai_monthly_messages, Some(10));
        assert_eq!(p.ai_monthly_scans, Some(50));

        // Same profile again keeps the member's changes.
        let q = apply(
            p.clone(),
            UpdatePolicy {
                profile: Some(Profile::Child),
                ai_monthly_scans: Some(None),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(q.ai_monthly_messages, Some(10));
        assert_eq!(q.ai_monthly_scans, None);

        assert!(
            apply(
                p,
                UpdatePolicy {
                    storage_quota_bytes: Some(Some(-1)),
                    ..Default::default()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn update_accepts_null_to_clear() {
        let u: UpdatePolicy = serde_json::from_str(r#"{"ai_monthly_messages": null}"#).unwrap();
        assert_eq!(u.ai_monthly_messages, Some(None));
        let u: UpdatePolicy = serde_json::from_str("{}").unwrap();
        assert_eq!(u.ai_monthly_messages, None);
    }
}
