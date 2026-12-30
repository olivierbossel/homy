//! External apps: packages that come with Homy and run in a sealed frame, as if a stranger had
//! written them. The owner installs one and grants its permissions, then each member allows it to
//! use their own data. An open app calls with a token of its own ([`Caller`]).

pub mod packages;
pub mod records;
pub mod tools;

use crate::auth::{AuthContext, AuthVia, generate_token, hash_token};
use crate::households::Role;
use crate::members::Profile;
use crate::spaces::Viewer;
use crate::{Error, Result, new_id};
use chrono::{DateTime, Duration, Utc};
use packages::{ExternalManifest, Package};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;
use utoipa::ToSchema;
use uuid::Uuid;

pub const CALL_PREFIX: &str = "hox_";
const FRAME_PREFIX: &str = "hof_";
const CALL_MINUTES: i64 = 10;
const FRAME_HOURS: i64 = 12;
const CALLS_A_MINUTE: u32 = 600;

/// An app of the household, as one member has it.
#[derive(Debug, FromRow)]
struct Row {
    id: Uuid,
    app: String,
    granted: Vec<String>,
    enabled: bool,
    member_enabled: Option<bool>,
    allowed: Option<Vec<String>>,
}

const ROW: &str = "SELECT i.id, i.app, i.granted, i.enabled, m.enabled AS member_enabled, m.allowed
     FROM ext_installations i
     LEFT JOIN ext_members m ON m.installation_id = i.id AND m.user_id = $2
     WHERE i.household_id = $1";

/// A package, and what this household and this member made of it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ExternalApp {
    pub manifest: ExternalManifest,
    /// The household has it.
    pub installed: bool,
    /// On for the household.
    pub enabled: bool,
    /// This member has it.
    pub mine: bool,
    /// What the owner granted.
    pub granted: Vec<String>,
    /// What the package asks for that the owner hasn't granted.
    pub wants: Vec<String>,
    /// What this member allows; `null` until they answered.
    pub allowed: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InstallExternal {
    /// The permissions the owner saw and grants: all that the package asks for.
    pub permissions: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AllowExternal {
    /// Among the granted ones. Empty refuses.
    pub permissions: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MemberApp {
    pub user_id: Uuid,
    pub name: String,
    pub enabled: bool,
    /// For a child, whether the app may use their data: the owner answers. An adult's own answer
    /// is theirs alone, and `null` here.
    pub child_allows: Option<bool>,
}

/// What Homy's page needs to open an app. The frame only gets its address.
#[derive(Debug, Serialize, ToSchema)]
pub struct OpenedExternal {
    /// The address of the app's page, from the server's root.
    pub frame: String,
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

/// An open app calling for a member.
#[derive(Clone)]
pub struct Caller {
    pub auth: AuthContext,
    pub installation: Uuid,
    pub package: &'static Package,
    /// Granted by the owner and allowed by the member.
    permissions: Vec<String>,
}

impl Caller {
    pub fn require(&self, permission: &str) -> Result<()> {
        if self.permissions.iter().any(|p| p == permission) {
            return Ok(());
        }
        homy_logs::Entry::new(
            homy_logs::Level::Info,
            "ext.refused",
            "an app asked for what it isn't allowed",
        )
        .with("ext_app", self.package.manifest.id.as_str())
        .with("permission", permission)
        .record();
        Err(Error::Forbidden(format!("not allowed: {permission}")))
    }

    /// Its own records, with the member's eyes.
    pub fn reach(&self) -> records::Reach {
        records::Reach {
            installation: self.installation,
            package: self.package,
            user_id: self.auth.user_id,
            viewer: Viewer::of(&self.auth),
        }
    }

    pub fn permissions(&self) -> &[String] {
        &self.permissions
    }
}

/// Adults have what the household has, children what the owner turned on for them, guests nothing.
fn has(profile: Profile, row: &Row) -> bool {
    row.enabled && has_it(profile, row.member_enabled)
}

/// Whether a member has an app that is on, from what the owner chose for them.
fn has_it(profile: Profile, chosen: Option<bool>) -> bool {
    match profile {
        Profile::Guest => false,
        Profile::Child => chosen == Some(true),
        Profile::Adult => chosen != Some(false),
    }
}

fn log(event: &'static str, app: &str) {
    homy_logs::Entry::new(homy_logs::Level::Info, event, "external app")
        .with("ext_app", app)
        .record();
}

async fn row(db: &PgPool, ctx: &AuthContext, user: Uuid, app: &str) -> Result<Row> {
    sqlx::query_as(&format!("{ROW} AND i.app = $3"))
        .bind(ctx.household_id)
        .bind(user)
        .bind(app)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("app"))
}

/// The packages: every one for the owner, those they have for the others.
pub async fn list(db: &PgPool, ctx: &AuthContext) -> Result<Vec<ExternalApp>> {
    let rows: Vec<Row> = sqlx::query_as(ROW)
        .bind(ctx.household_id)
        .bind(ctx.user_id)
        .fetch_all(db)
        .await?;
    let mut rows: HashMap<String, Row> = rows.into_iter().map(|r| (r.app.clone(), r)).collect();
    Ok(packages::all()
        .iter()
        .filter_map(|p| {
            let r = rows.remove(&p.manifest.id);
            let mine = r.as_ref().is_some_and(|r| has(ctx.policy.profile, r));
            if !mine && ctx.role != Role::Owner {
                return None;
            }
            let granted = r.as_ref().map(|r| r.granted.clone()).unwrap_or_default();
            Some(ExternalApp {
                installed: r.is_some(),
                enabled: r.as_ref().is_some_and(|r| r.enabled),
                mine,
                wants: missing(&p.manifest, &granted),
                granted,
                allowed: r.and_then(|r| r.allowed),
                manifest: p.manifest.clone(),
            })
        })
        .collect())
}

fn missing(m: &ExternalManifest, granted: &[String]) -> Vec<String> {
    m.permissions
        .iter()
        .filter(|p| !granted.contains(p))
        .cloned()
        .collect()
}

/// Install a package, or grant what a new version also asks for. The owner sends back what they
/// saw, so that a package that changed meanwhile asks again.
pub async fn install(db: &PgPool, ctx: &AuthContext, app: &str, i: InstallExternal) -> Result<()> {
    ctx.require(Role::Owner)?;
    let m = &packages::get(app)?.manifest;
    if !missing(m, &i.permissions).is_empty() || i.permissions.len() != m.permissions.len() {
        return Err(Error::Conflict(
            "the app asks for other permissions than those accepted".into(),
        ));
    }
    sqlx::query(
        "INSERT INTO ext_installations (id, household_id, app, granted, installed_by)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (household_id, app) DO UPDATE SET granted = EXCLUDED.granted",
    )
    .bind(new_id())
    .bind(ctx.household_id)
    .bind(app)
    .bind(&m.permissions)
    .bind(ctx.user_id)
    .execute(db)
    .await?;
    log("ext.installed", app);
    records::receive(db, ctx.household_id, app).await?;
    Ok(())
}

/// Turn an app on or off for the household. Its records and permissions stay.
pub async fn set_enabled(db: &PgPool, ctx: &AuthContext, app: &str, on: bool) -> Result<()> {
    ctx.require(Role::Owner)?;
    let r = row(db, ctx, ctx.user_id, app).await?;
    sqlx::query("UPDATE ext_installations SET enabled = $2 WHERE id = $1")
        .bind(r.id)
        .bind(on)
        .execute(db)
        .await?;
    Ok(())
}

/// How many records removing the app deletes, for every member.
pub async fn record_count(db: &PgPool, ctx: &AuthContext, app: &str) -> Result<i64> {
    ctx.require(Role::Owner)?;
    let r = row(db, ctx, ctx.user_id, app).await?;
    Ok(
        sqlx::query_scalar("SELECT count(*) FROM ext_records WHERE installation_id = $1")
            .bind(r.id)
            .fetch_one(db)
            .await?,
    )
}

/// Remove an app, with its records.
pub async fn remove(db: &PgPool, ctx: &AuthContext, app: &str) -> Result<()> {
    ctx.require(Role::Owner)?;
    let r = row(db, ctx, ctx.user_id, app).await?;
    sqlx::query("DELETE FROM ext_installations WHERE id = $1")
        .bind(r.id)
        .execute(db)
        .await?;
    log("ext.removed", app);
    Ok(())
}

/// Who has the app. Guests never do, so they aren't listed.
pub async fn members(db: &PgPool, ctx: &AuthContext, app: &str) -> Result<Vec<MemberApp>> {
    ctx.require(Role::Owner)?;
    let r = row(db, ctx, ctx.user_id, app).await?;
    let rows: Vec<(Uuid, String, Profile, Option<bool>, bool)> = sqlx::query_as(
        "SELECT u.id, u.name, h.profile, m.enabled,
                COALESCE(cardinality(m.allowed) > 0, false) FROM household_members h
         JOIN users u ON u.id = h.user_id
         LEFT JOIN ext_members m ON m.installation_id = $2 AND m.user_id = u.id
         WHERE h.household_id = $1 AND h.profile <> 'guest' ORDER BY h.joined_at",
    )
    .bind(ctx.household_id)
    .bind(r.id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(user_id, name, profile, enabled, allowed)| MemberApp {
            user_id,
            name,
            enabled: enabled.unwrap_or(profile == Profile::Adult),
            child_allows: (profile == Profile::Child).then_some(allowed),
        })
        .collect())
}

pub async fn set_member(
    db: &PgPool,
    ctx: &AuthContext,
    app: &str,
    user: Uuid,
    on: bool,
) -> Result<()> {
    ctx.require(Role::Owner)?;
    let r = row(db, ctx, user, app).await?;
    if crate::members::context(db, ctx.household_id, user)
        .await?
        .policy
        .profile
        == Profile::Guest
    {
        return Err(Error::validation("guests have no external apps"));
    }
    sqlx::query(
        "INSERT INTO ext_members (installation_id, user_id, enabled) VALUES ($1, $2, $3)
         ON CONFLICT (installation_id, user_id) DO UPDATE SET enabled = EXCLUDED.enabled",
    )
    .bind(r.id)
    .bind(user)
    .bind(on)
    .execute(db)
    .await?;
    Ok(())
}

/// What an app may do with the data of `user`: each adult answers for themselves, the owner for a
/// child.
pub async fn allow(
    db: &PgPool,
    ctx: &AuthContext,
    app: &str,
    user: Uuid,
    a: AllowExternal,
) -> Result<()> {
    let profile = if user == ctx.user_id {
        ctx.policy.profile
    } else {
        ctx.require(Role::Owner)?;
        crate::members::context(db, ctx.household_id, user)
            .await?
            .policy
            .profile
    };
    let by_owner = user != ctx.user_id;
    if by_owner != (profile == Profile::Child) {
        return Err(Error::Forbidden(if by_owner {
            "each member answers for their own data".into()
        } else {
            "the household owner answers for a child".into()
        }));
    }
    let r = row(db, ctx, user, app).await?;
    if !has(profile, &r) {
        return Err(Error::not_found("app"));
    }
    if let Some(p) = a.permissions.iter().find(|p| !r.granted.contains(p)) {
        return Err(Error::validation(format!("not granted: {p}")));
    }
    sqlx::query(
        "INSERT INTO ext_members (installation_id, user_id, allowed) VALUES ($1, $2, $3)
         ON CONFLICT (installation_id, user_id) DO UPDATE SET allowed = EXCLUDED.allowed",
    )
    .bind(r.id)
    .bind(user)
    .bind(&a.permissions)
    .execute(db)
    .await?;
    Ok(())
}

/// Open an app, or give an open one a new token. Only for someone at Homy's page.
pub async fn open(db: &PgPool, ctx: &AuthContext, app: &str) -> Result<OpenedExternal> {
    let AuthVia::Session(session) = ctx.via else {
        return Err(Error::Forbidden("open this in Homy".into()));
    };
    let package = packages::get(app)?;
    let r = row(db, ctx, ctx.user_id, app).await?;
    if !has(ctx.policy.profile, &r) {
        return Err(Error::not_found("app"));
    }
    let (token, call) = generate_token(CALL_PREFIX);
    let (ticket, frame) = generate_token(FRAME_PREFIX);
    let expires_at = Utc::now() + Duration::minutes(CALL_MINUTES);
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM ext_tokens WHERE expires_at < now()")
        .execute(&mut *tx)
        .await?;
    for (hash, kind, until) in [
        (call, "call", expires_at),
        (frame, "frame", Utc::now() + Duration::hours(FRAME_HOURS)),
    ] {
        sqlx::query(
            "INSERT INTO ext_tokens
             (token_hash, kind, installation_id, household_id, user_id, session_id, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(hash)
        .bind(kind)
        .bind(r.id)
        .bind(ctx.household_id)
        .bind(ctx.user_id)
        .bind(session)
        .bind(until)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(OpenedExternal {
        frame: format!("/ext-frame/{ticket}/{}", package.manifest.page),
        token,
        expires_at,
    })
}

/// The member, package and app row behind a token, if all of them still stand.
async fn resolve(db: &PgPool, token: &str, kind: &str) -> Result<Option<(AuthContext, Row)>> {
    let found: Option<(Uuid, Uuid, Uuid, String)> = sqlx::query_as(
        "SELECT t.household_id, t.user_id, t.installation_id, i.app FROM ext_tokens t
         JOIN ext_installations i ON i.id = t.installation_id
         JOIN sessions s ON s.id = t.session_id AND s.revoked_at IS NULL AND s.expires_at > now()
         WHERE t.token_hash = $1 AND t.kind = $2 AND t.expires_at > now()",
    )
    .bind(hash_token(token))
    .bind(kind)
    .fetch_optional(db)
    .await?;
    let Some((household, user, installation, app)) = found else {
        return Ok(None);
    };
    let ctx =
        match crate::members::context_via(db, household, user, AuthVia::App(installation)).await {
            Ok(ctx) => ctx,
            Err(Error::NotFound(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
    let r = row(db, &ctx, user, &app).await?;
    Ok(has(ctx.policy.profile, &r).then_some((ctx, r)))
}

pub async fn authenticate(db: &PgPool, token: &str) -> Result<Caller> {
    let no = || Error::Unauthorized("invalid or expired token".into());
    if !token.starts_with(CALL_PREFIX) {
        return Err(no());
    }
    let (auth, r) = resolve(db, token, "call").await?.ok_or_else(no)?;
    slow_down(r.id, auth.user_id)?;
    let allowed = r.allowed.unwrap_or_default();
    let package = packages::get(&r.app)?;
    Ok(Caller {
        installation: r.id,
        package,
        // A permission the package no longer asks for is gone too.
        permissions: r
            .granted
            .into_iter()
            .filter(|p| allowed.contains(p) && package.manifest.permissions.contains(p))
            .collect(),
        auth,
    })
}

/// A file of an open app, for its frame.
pub async fn frame_file(db: &PgPool, ticket: &str, path: &str) -> Result<&'static [u8]> {
    let gone = || Error::not_found("file");
    let (_, r) = resolve(db, ticket, "frame").await?.ok_or_else(gone)?;
    packages::get(&r.app)?.file(path).ok_or_else(gone)
}

/// Calls of this minute, per installation and member.
fn slow_down(installation: Uuid, user: Uuid) -> Result<()> {
    type Calls = HashMap<(Uuid, Uuid), (Instant, u32)>;
    static CALLS: LazyLock<Mutex<Calls>> = LazyLock::new(Default::default);
    let mut calls = CALLS.lock().unwrap_or_else(|e| e.into_inner());
    calls.retain(|_, (since, _)| since.elapsed().as_secs() < 60);
    let (_, n) = calls
        .entry((installation, user))
        .or_insert_with(|| (Instant::now(), 0));
    *n += 1;
    if *n > CALLS_A_MINUTE {
        return Err(Error::TooMany("too many calls, wait a minute".into()));
    }
    Ok(())
}
