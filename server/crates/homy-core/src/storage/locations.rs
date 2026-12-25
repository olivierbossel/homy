//! Connected storages, the routes that send data to them, and their health.

use super::{PLACE_JOB, Stores, place};
use crate::auth::AuthContext;
use crate::households::Role;
use crate::{Error, Result, instance, new_id};
use chrono::{DateTime, Utc};
use homy_storage::{Backend, Storage};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::{FromRow, PgPool};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;
use utoipa::ToSchema;
use uuid::Uuid;

/// A kind of data a household can send to a storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// Everything without a route of its own.
    Default,
    Photos,
    Documents,
    Inbox,
    /// Photo thumbnails and previews. Without a route they stay on the Homy server, where
    /// they load fastest.
    Thumbnails,
}

impl Target {
    pub const ALL: [Target; 5] = [
        Target::Default,
        Target::Photos,
        Target::Documents,
        Target::Inbox,
        Target::Thumbnails,
    ];
}

/// How to reach a storage. Secrets (`secret_access_key`, `password`, `private_key`) are
/// write-only: they are sealed with the server key and never returned.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LocationSettings {
    /// Any S3-compatible bucket.
    S3 {
        bucket: String,
        #[serde(default)]
        region: Option<String>,
        /// Leave empty for AWS.
        #[serde(default)]
        endpoint: Option<String>,
        #[serde(default)]
        access_key_id: Option<String>,
        #[serde(default)]
        secret_access_key: Option<String>,
    },
    Webdav {
        url: String,
        #[serde(default)]
        username: Option<String>,
        #[serde(default)]
        password: Option<String>,
    },
    Sftp {
        host: String,
        #[serde(default)]
        port: Option<u16>,
        user: String,
        #[serde(default)]
        password: Option<String>,
        /// An OpenSSH private key.
        #[serde(default)]
        private_key: Option<String>,
    },
    Smb {
        host: String,
        #[serde(default)]
        port: Option<u16>,
        share: String,
        #[serde(default)]
        domain: Option<String>,
        user: String,
        #[serde(default)]
        password: Option<String>,
    },
    /// A folder on the server (installation admins only, under `HOMY_STORAGE_ROOTS`).
    Folder { path: String },
}

const SECRETS: [&str; 3] = ["secret_access_key", "password", "private_key"];

fn opt(v: &Option<String>) -> Option<String> {
    v.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

impl LocationSettings {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::S3 { .. } => "s3",
            Self::Webdav { .. } => "webdav",
            Self::Sftp { .. } => "sftp",
            Self::Smb { .. } => "smb",
            Self::Folder { .. } => "folder",
        }
    }

    /// The public part (with `kind`) and the secrets.
    fn split(&self) -> (Value, Map<String, Value>) {
        let mut all = serde_json::to_value(self).expect("settings serialize");
        let obj = all.as_object_mut().expect("settings are an object");
        let mut secrets = Map::new();
        for k in SECRETS {
            if let Some(v) = obj.remove(k)
                && v.as_str().is_some_and(|s| !s.is_empty())
            {
                secrets.insert(k.into(), v);
            }
        }
        obj.retain(|_, v| !v.is_null());
        (all, secrets)
    }

    /// `split`, with the secrets left out taken from `saved`, the same storage's settings.
    fn split_with(&self, saved: Option<&Self>) -> (Value, Map<String, Value>) {
        let (public, mut secrets) = self.split();
        if let Some(saved) = saved
            && saved.kind() == self.kind()
        {
            for (k, v) in saved.split().1 {
                secrets.entry(k).or_insert(v);
            }
        }
        (public, secrets)
    }

    /// These settings as they would be saved over `saved`: secrets left out keep their value.
    pub(super) fn over(&self, saved: Option<&Self>) -> Result<Self> {
        let (public, secrets) = self.split_with(saved);
        Self::join(&public, secrets)
    }

    fn join(public: &Value, secrets: Map<String, Value>) -> Result<Self> {
        let mut v = public.clone();
        if let Some(obj) = v.as_object_mut() {
            obj.extend(secrets);
        }
        serde_json::from_value(v).map_err(|e| Error::internal(format!("storage settings: {e}")))
    }

    fn validate(&self) -> Result<()> {
        let missing = |what: &str| Err(Error::validation(format!("{what} is required")));
        match self {
            Self::S3 { bucket, .. } if bucket.trim().is_empty() => missing("the bucket"),
            Self::Webdav { url, .. } if reqwest::Url::parse(url.trim()).is_err() => {
                Err(Error::validation(
                    "the WebDAV address must be a full URL, like https://nas.local/dav",
                ))
            }
            Self::Sftp { host, user, .. } | Self::Smb { host, user, .. }
                if host.trim().is_empty() || user.trim().is_empty() =>
            {
                missing("the host and user")
            }
            Self::Smb { share, .. } if share.trim().is_empty() => missing("the share"),
            Self::Folder { path } if !Path::new(path.trim()).is_absolute() => {
                Err(Error::validation("the folder must be an absolute path"))
            }
            _ => Ok(()),
        }
    }

    /// The host this storage connects to, if any.
    fn host(&self) -> Option<String> {
        let from_url = |u: &str| {
            reqwest::Url::parse(u.trim())
                .ok()
                .and_then(|u| u.host_str().map(|h| h.trim_matches(['[', ']']).to_string()))
        };
        match self {
            Self::S3 { endpoint, .. } => opt(endpoint).and_then(|e| from_url(&e)),
            Self::Webdav { url, .. } => from_url(url),
            Self::Sftp { host, .. } | Self::Smb { host, .. } => Some(host.trim().to_string()),
            Self::Folder { .. } => None,
        }
    }

    fn port(&self) -> u16 {
        match self {
            Self::Sftp { port, .. } => port.unwrap_or(22),
            Self::Smb { port, .. } => port.unwrap_or(445),
            _ => 443,
        }
    }

    /// The backend to open. An SFTP key is written to `data_dir/keys/<id>.key` (mode 0600).
    pub(crate) fn backend(&self, id: Uuid, data_dir: &Path) -> Result<Backend> {
        Ok(match self {
            Self::S3 {
                bucket,
                region,
                endpoint,
                access_key_id,
                secret_access_key,
            } => Backend::S3 {
                bucket: bucket.trim().into(),
                region: opt(region),
                endpoint: opt(endpoint),
                access_key_id: opt(access_key_id),
                secret_access_key: secret_access_key.clone().filter(|s| !s.is_empty()),
            },
            Self::Webdav {
                url,
                username,
                password,
            } => Backend::Webdav {
                url: url.trim().into(),
                username: opt(username),
                password: password.clone().filter(|s| !s.is_empty()),
            },
            Self::Sftp {
                host,
                user,
                password,
                private_key,
                ..
            } => {
                let key_path = match private_key.as_deref().filter(|k| !k.trim().is_empty()) {
                    Some(key) => Some(write_key(data_dir, id, key)?),
                    None => None,
                };
                Backend::Sftp {
                    host: host.trim().into(),
                    port: self.port(),
                    user: user.trim().into(),
                    password: password.clone().filter(|s| !s.is_empty()),
                    key_path,
                }
            }
            Self::Smb {
                host,
                share,
                domain,
                user,
                password,
                ..
            } => Backend::Smb {
                host: host.trim().into(),
                port: self.port(),
                share: share.trim().into(),
                domain: opt(domain),
                user: user.trim().into(),
                password: password.clone().unwrap_or_default(),
            },
            Self::Folder { path } => Backend::Folder {
                path: PathBuf::from(path.trim()),
            },
        })
    }
}

pub(super) fn key_file(data_dir: &Path, id: Uuid) -> PathBuf {
    data_dir.join("keys").join(format!("{id}.key"))
}

fn write_key(data_dir: &Path, id: Uuid, key: &str) -> Result<PathBuf> {
    let path = key_file(data_dir, id);
    let mut text = key.trim().replace("\r\n", "\n");
    text.push('\n');
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        std::fs::create_dir_all(path.parent().expect("keys dir")).map_err(Error::internal)?;
        std::fs::write(&path, text).map_err(Error::internal)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
                .map_err(Error::internal)?;
        }
    }
    Ok(path)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum LocationStatus {
    Ok,
    Unreachable,
}

/// A connected storage, without its secrets.
#[derive(Debug, Serialize, ToSchema)]
pub struct Location {
    pub id: Uuid,
    pub name: String,
    /// s3, webdav, sftp, smb or folder.
    pub kind: String,
    /// The settings without secrets (host, bucket, share…).
    #[schema(value_type = Object)]
    pub config: Value,
    /// Which secrets are stored (e.g. `password`), never their values.
    pub secrets: Vec<String>,
    /// The folder on the storage that Homy writes under.
    pub root: String,
    /// Files on it are encrypted (age), and named `….age`.
    pub encrypted: bool,
    pub status: LocationStatus,
    pub last_error: Option<String>,
    pub checked_at: Option<DateTime<Utc>>,
    /// Files Homy keeps there, and their size.
    pub files: i64,
    pub bytes: i64,
    /// The data routed to it.
    pub routes: Vec<Target>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewLocation {
    pub name: String,
    /// Default `Homy`. Use `/` for the top of the storage.
    #[serde(default)]
    pub root: Option<String>,
    /// Encrypt the files Homy puts there.
    #[serde(default)]
    pub encrypted: bool,
    pub settings: LocationSettings,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateLocation {
    pub name: Option<String>,
    pub root: Option<String>,
    /// Turning it on or off re-encrypts or decrypts the files already there.
    pub encrypted: Option<bool>,
    /// Secrets left out keep their stored value.
    pub settings: Option<LocationSettings>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Route {
    pub target: Target,
    /// `None`: the Homy server.
    pub location_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetRoutes {
    pub routes: Vec<Route>,
    /// Also move the files already stored to their new storage.
    #[serde(default)]
    pub move_existing: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MoveStatus {
    /// Files waiting to be moved.
    pub pending: i64,
    /// Files whose move gave up; they stay where they were.
    pub failed: i64,
}

/// Everything the storage settings show.
#[derive(Debug, Serialize, ToSchema)]
pub struct StorageOverview {
    /// Whether this member may connect storages here.
    pub allowed: bool,
    /// Why not, when they may not.
    pub reason: Option<String>,
    /// Folders on the server an installation admin may connect (empty for others).
    pub folder_roots: Vec<String>,
    pub locations: Vec<Location>,
    pub routes: Vec<Route>,
    pub moves: MoveStatus,
    /// Members' private files are encrypted, wherever they are stored.
    pub encrypt_private: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetPrivateEncryption {
    pub enabled: bool,
}

/// Which key to export: a storage's, or the household's key for private spaces.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ExportKey {
    /// The storage; leave out for the private-spaces key.
    pub location_id: Option<Uuid>,
    /// The owner's password, again.
    pub password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExportedKey {
    /// The age secret key (`AGE-SECRET-KEY-1…`). Keep it safe: it opens every file it encrypted.
    pub key: String,
    /// Its public half (`age1…`).
    pub recipient: String,
}

#[derive(FromRow)]
pub(crate) struct LocationRow {
    pub household_id: Uuid,
    pub name: String,
    pub config: Value,
    pub secret: Option<Vec<u8>>,
    pub root: String,
    pub updated_at: DateTime<Utc>,
}

impl LocationRow {
    pub(crate) fn settings(&self, key: &crate::secret::ServerKey) -> Result<LocationSettings> {
        let secrets = match &self.secret {
            Some(sealed) => serde_json::from_slice(&key.open(sealed)?).map_err(Error::internal)?,
            None => Map::new(),
        };
        LocationSettings::join(&self.config, secrets)
    }
}

pub(crate) async fn load(db: &PgPool, id: Uuid) -> Result<LocationRow> {
    sqlx::query_as(
        "SELECT household_id, name, config, secret, root, updated_at
         FROM storage_locations WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("storage"))
}

pub(super) async fn load_in(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<LocationRow> {
    let row = load(db, id).await?;
    if row.household_id != household_id {
        return Err(Error::not_found("storage"));
    }
    Ok(row)
}

#[derive(FromRow)]
struct ListRow {
    id: Uuid,
    name: String,
    kind: String,
    config: Value,
    secret: Option<Vec<u8>>,
    root: String,
    encrypted: bool,
    status: LocationStatus,
    last_error: Option<String>,
    checked_at: Option<DateTime<Utc>>,
    files: i64,
    bytes: i64,
    routes: Vec<Target>,
    created_at: DateTime<Utc>,
}

const LIST: &str = "SELECT l.id, l.name, l.kind, l.config, l.secret, l.root, l.encrypted, l.status, l.last_error,
        l.checked_at, l.created_at,
        (SELECT count(*) FROM files f WHERE f.location_id = l.id AND f.import_id IS NULL) AS files,
        (SELECT coalesce(sum(size_bytes), 0)::BIGINT FROM files f
          WHERE f.location_id = l.id AND f.import_id IS NULL) AS bytes,
        ARRAY(SELECT r.target FROM storage_routes r WHERE r.location_id = l.id ORDER BY r.target) AS routes
    FROM storage_locations l";

fn to_location(r: ListRow, key: &crate::secret::ServerKey) -> Location {
    let secrets = r
        .secret
        .as_deref()
        .and_then(|s| key.open(s).ok())
        .and_then(|b| serde_json::from_slice::<Map<String, Value>>(&b).ok())
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    let mut config = r.config;
    if let Some(obj) = config.as_object_mut() {
        obj.remove("kind");
    }
    Location {
        id: r.id,
        name: r.name,
        kind: r.kind,
        config,
        secrets,
        root: r.root,
        encrypted: r.encrypted,
        status: r.status,
        last_error: r.last_error,
        checked_at: r.checked_at,
        files: r.files,
        bytes: r.bytes,
        routes: r.routes,
        created_at: r.created_at,
    }
}

pub async fn list(db: &PgPool, stores: &Stores, household_id: Uuid) -> Result<Vec<Location>> {
    let rows: Vec<ListRow> = sqlx::query_as(&format!(
        "{LIST} WHERE l.household_id = $1 ORDER BY l.created_at"
    ))
    .bind(household_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| to_location(r, stores.key()))
        .collect())
}

pub async fn get(db: &PgPool, stores: &Stores, household_id: Uuid, id: Uuid) -> Result<Location> {
    let row: ListRow = sqlx::query_as(&format!("{LIST} WHERE l.household_id = $1 AND l.id = $2"))
        .bind(household_id)
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("storage"))?;
    Ok(to_location(row, stores.key()))
}

pub(crate) fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || (o[0] == 100 && (64..128).contains(&o[1]))
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            v6.is_loopback()
                || v6.is_unspecified()
                || (s[0] & 0xfe00) == 0xfc00
                || (s[0] & 0xffc0) == 0xfe80
                || v6
                    .to_ipv4_mapped()
                    .is_some_and(|v4| is_private(IpAddr::V4(v4)))
        }
    }
}

pub async fn overview(db: &PgPool, stores: &Stores, ctx: &AuthContext) -> Result<StorageOverview> {
    ctx.require(Role::Owner)?;
    let admin = instance::is_admin(db, ctx.user_id).await?;
    let mode: instance::ExternalStorage =
        sqlx::query_scalar("SELECT external_storage FROM instance_settings")
            .fetch_one(db)
            .await?;
    let reason = match mode {
        instance::ExternalStorage::Off => {
            Some("Connecting storages is turned off on this installation.".to_string())
        }
        instance::ExternalStorage::Admins if !admin => {
            Some("Only the installation's admins can connect storages.".to_string())
        }
        _ => None,
    };
    Ok(StorageOverview {
        allowed: reason.is_none(),
        reason,
        folder_roots: if admin {
            stores
                .roots()
                .iter()
                .map(|p| p.display().to_string())
                .collect()
        } else {
            Vec::new()
        },
        locations: list(db, stores, ctx.household_id).await?,
        routes: routes(db, ctx.household_id).await?,
        moves: moves(db, ctx.household_id).await?,
        encrypt_private: sqlx::query_scalar("SELECT encrypt_private FROM households WHERE id = $1")
            .bind(ctx.household_id)
            .fetch_one(db)
            .await?,
    })
}

/// Encrypt (or stop encrypting) members' private files; the files already stored follow.
pub async fn set_private_encryption(
    db: &PgPool,
    ctx: &AuthContext,
    input: SetPrivateEncryption,
) -> Result<MoveStatus> {
    ctx.require(Role::Owner)?;
    sqlx::query("UPDATE households SET encrypt_private = $2 WHERE id = $1")
        .bind(ctx.household_id)
        .bind(input.enabled)
        .execute(db)
        .await?;
    let files: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM files WHERE household_id = $1 AND import_id IS NULL
           AND (space_kind(space_id) <> 'family' OR identity_id IS NOT NULL)",
    )
    .bind(ctx.household_id)
    .fetch_all(db)
    .await?;
    place::queue(db, ctx.household_id, &files, Duration::ZERO).await?;
    moves(db, ctx.household_id).await
}

/// A key, for decrypting files without Homy. Asks for the owner's password again.
pub async fn export_key(
    db: &PgPool,
    stores: &Stores,
    ctx: &AuthContext,
    input: ExportKey,
) -> Result<ExportedKey> {
    ctx.require(Role::Owner)?;
    let hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
        .bind(ctx.user_id)
        .fetch_one(db)
        .await?;
    if !crate::auth::verify_password(&input.password, &hash) {
        return Err(Error::Forbidden("the password is not right".into()));
    }
    let identity: Option<Uuid> = match input.location_id {
        Some(l) => sqlx::query_scalar(
            "SELECT identity_id FROM storage_locations WHERE id = $1 AND household_id = $2",
        )
        .bind(l)
        .bind(ctx.household_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("storage"))?,
        None => {
            sqlx::query_scalar("SELECT private_identity_id FROM households WHERE id = $1")
                .bind(ctx.household_id)
                .fetch_one(db)
                .await?
        }
    };
    let Some(identity) = identity else {
        return Err(Error::NotFound("nothing has been encrypted yet".into()));
    };
    let recipient: String =
        sqlx::query_scalar("SELECT recipient FROM storage_identities WHERE id = $1")
            .bind(identity)
            .fetch_one(db)
            .await?;
    Ok(ExportedKey {
        key: super::crypt::secret(db, stores, identity).await?,
        recipient,
    })
}

/// Owners connect storages, if the installation lets them. Answers whether storages may be on
/// private networks.
async fn may_connect(db: &PgPool, ctx: &AuthContext) -> Result<bool> {
    ctx.require(Role::Owner)?;
    let (mode, private_ok): (String, bool) =
        sqlx::query_as("SELECT external_storage, storage_private_networks FROM instance_settings")
            .fetch_one(db)
            .await?;
    match mode.as_str() {
        "off" => {
            return Err(Error::Forbidden(
                "connecting storages is turned off on this installation".into(),
            ));
        }
        "admins" if !instance::is_admin(db, ctx.user_id).await? => {
            return Err(Error::Forbidden(
                "only the installation's admins can connect storages".into(),
            ));
        }
        _ => {}
    }
    Ok(private_ok)
}

/// Folders on the server are for owners who are installation admins.
pub(super) async fn may_use_server_folders(db: &PgPool, ctx: &AuthContext) -> Result<()> {
    may_connect(db, ctx).await?;
    if !instance::is_admin(db, ctx.user_id).await? {
        return Err(Error::Forbidden(
            "only the installation's admins can connect a folder on the server".into(),
        ));
    }
    Ok(())
}

/// Whether these settings may be used: folders on the server need an installation admin and one
/// of `HOMY_STORAGE_ROOTS`; private addresses need the installation to allow them.
pub(super) async fn authorize(
    db: &PgPool,
    stores: &Stores,
    ctx: &AuthContext,
    settings: &LocationSettings,
) -> Result<()> {
    let private_ok = may_connect(db, ctx).await?;
    settings.validate()?;
    if let LocationSettings::Folder { path } = settings {
        may_use_server_folders(db, ctx).await?;
        let path = std::fs::canonicalize(path.trim())
            .map_err(|_| Error::validation("this folder doesn't exist on the server"))?;
        let allowed = stores
            .roots()
            .iter()
            .any(|root| std::fs::canonicalize(root).is_ok_and(|root| path.starts_with(root)));
        if !allowed {
            return Err(Error::validation(
                "this folder isn't in HOMY_STORAGE_ROOTS, the folders the installation may use",
            ));
        }
        return Ok(());
    }
    if !private_ok && let Some(host) = settings.host() {
        let addrs: Vec<IpAddr> = tokio::net::lookup_host((host.as_str(), settings.port()))
            .await
            .map_err(|_| Error::validation(format!("can't find the host {host}")))?
            .map(|a| a.ip())
            .collect();
        if addrs.iter().any(|ip| is_private(*ip)) {
            return Err(Error::validation(format!(
                "{host} is on a private network, which this installation doesn't allow"
            )));
        }
    }
    Ok(())
}

/// Write, read back and delete a small file, within 20 seconds.
async fn test(storage: &Storage) -> std::result::Result<(), String> {
    match tokio::time::timeout(Duration::from_secs(20), storage.check()).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("no answer within 20 seconds".into()),
    }
}

fn clean_root(root: Option<&str>) -> String {
    match root.map(str::trim) {
        None => "Homy".into(),
        Some(r) => r
            .split(['/', '\\'])
            .filter(|s| !s.is_empty() && *s != "." && *s != "..")
            .collect::<Vec<_>>()
            .join("/"),
    }
}

fn clean_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(Error::validation("name is required"));
    }
    Ok(n.chars().take(80).collect())
}

async fn try_connect(
    stores: &Stores,
    id: Uuid,
    settings: &LocationSettings,
    root: &str,
) -> Result<()> {
    let backend = settings.backend(id, stores.data_dir())?;
    let storage = Storage::open_at(&backend, root)
        .map_err(|e| Error::validation(format!("Couldn't connect: {e}")))?;
    test(&storage)
        .await
        .map_err(|e| Error::validation(format!("Couldn't connect: {e}")))
}

/// Check the settings and the connection without saving anything.
pub async fn try_settings(
    db: &PgPool,
    stores: &Stores,
    ctx: &AuthContext,
    input: &NewLocation,
) -> Result<()> {
    authorize(db, stores, ctx, &input.settings).await?;
    let id = new_id();
    let result = try_connect(
        stores,
        id,
        &input.settings,
        &clean_root(input.root.as_deref()),
    )
    .await;
    let _ = std::fs::remove_file(key_file(stores.data_dir(), id));
    result
}

pub async fn create(
    db: &PgPool,
    stores: &Stores,
    ctx: &AuthContext,
    input: NewLocation,
) -> Result<Location> {
    let name = clean_name(&input.name)?;
    authorize(db, stores, ctx, &input.settings).await?;
    let id = new_id();
    let root = clean_root(input.root.as_deref());
    if let Err(e) = try_connect(stores, id, &input.settings, &root).await {
        let _ = std::fs::remove_file(key_file(stores.data_dir(), id));
        return Err(e);
    }
    let (public, secrets) = input.settings.split();
    let sealed = (!secrets.is_empty()).then(|| {
        stores
            .key()
            .seal(&serde_json::to_vec(&secrets).expect("json"))
    });
    sqlx::query(
        "INSERT INTO storage_locations
             (id, household_id, name, kind, config, secret, root, encrypted, status, checked_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'ok', now())",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(&name)
    .bind(input.settings.kind())
    .bind(&public)
    .bind(sealed)
    .bind(&root)
    .bind(input.encrypted)
    .execute(db)
    .await?;
    get(db, stores, ctx.household_id, id).await
}

pub async fn update(
    db: &PgPool,
    stores: &Stores,
    ctx: &AuthContext,
    id: Uuid,
    input: UpdateLocation,
) -> Result<Location> {
    ctx.require(Role::Owner)?;
    let row = load_in(db, ctx.household_id, id).await?;
    let current = row.settings(stores.key()).ok();
    let name = input.name.as_deref().map(clean_name).transpose()?;
    let root = input.root.as_deref().map(|r| clean_root(Some(r)));
    if let Some(r) = &root
        && *r != row.root
    {
        let (files,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM files WHERE location_id = $1 AND import_id IS NULL",
        )
        .bind(id)
        .fetch_one(db)
        .await?;
        if files > 0 {
            return Err(Error::Conflict(
                "files are stored under this folder: move them off the storage before changing it"
                    .into(),
            ));
        }
    }
    let mut sealed = None;
    let mut public = None;
    if let Some(settings) = input.settings {
        let (p, secrets) = settings.split_with(current.as_ref());
        let merged = LocationSettings::join(&p, secrets.clone())?;
        authorize(db, stores, ctx, &merged).await?;
        try_connect(stores, id, &merged, root.as_deref().unwrap_or(&row.root)).await?;
        if row.config["kind"] != p["kind"] {
            return Err(Error::validation("a storage's type can't change"));
        }
        public = Some(p);
        sealed = Some((!secrets.is_empty()).then(|| {
            stores
                .key()
                .seal(&serde_json::to_vec(&secrets).expect("json"))
        }));
    }
    sqlx::query(
        "UPDATE storage_locations SET
             name = coalesce($3, name),
             encrypted = coalesce($8, encrypted),
             root = coalesce($4, root),
             config = coalesce($5, config),
             secret = CASE WHEN $6 THEN $7 ELSE secret END,
             status = CASE WHEN $6 THEN 'ok' ELSE status END,
             last_error = CASE WHEN $6 THEN NULL ELSE last_error END,
             updated_at = now()
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(name)
    .bind(root)
    .bind(public)
    .bind(sealed.is_some())
    .bind(sealed.flatten())
    .bind(input.encrypted)
    .execute(db)
    .await?;
    stores.forget(id);
    if input.encrypted.is_some() {
        // Files already there are encrypted or decrypted to match.
        let files: Vec<Uuid> =
            sqlx::query_scalar("SELECT id FROM files WHERE location_id = $1 AND import_id IS NULL")
                .bind(id)
                .fetch_all(db)
                .await?;
        place::queue(db, ctx.household_id, &files, Duration::ZERO).await?;
    }
    get(db, stores, ctx.household_id, id).await
}

/// Remove a storage with no files left on it, and the routes to it.
pub async fn delete(db: &PgPool, stores: &Stores, ctx: &AuthContext, id: Uuid) -> Result<()> {
    ctx.require(Role::Owner)?;
    load_in(db, ctx.household_id, id).await?;
    let mut tx = db.begin().await?;
    // Moves to this storage take its row lock first, so none can start meanwhile.
    sqlx::query("SELECT id FROM storage_locations WHERE id = $1 FOR UPDATE")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let (imports,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM storage_imports WHERE location_id = $1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    if imports > 0 {
        return Err(Error::Conflict(
            "folders of this storage are imported: remove the imports first".into(),
        ));
    }
    let (files,): (i64,) = sqlx::query_as("SELECT count(*) FROM files WHERE location_id = $1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if files > 0 {
        return Err(Error::Conflict(format!(
            "{files} files are still on this storage: move them off first"
        )));
    }
    sqlx::query("DELETE FROM storage_routes WHERE location_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM storage_locations WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    stores.forget(id);
    let _ = std::fs::remove_file(key_file(stores.data_dir(), id));
    Ok(())
}

/// Stop routing data to the storage and move its files where their routes now point.
pub async fn empty(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<MoveStatus> {
    ctx.require(Role::Owner)?;
    let (n,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM storage_locations WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(ctx.household_id)
    .fetch_one(db)
    .await?;
    if n == 0 {
        return Err(Error::not_found("storage"));
    }
    sqlx::query("DELETE FROM storage_routes WHERE location_id = $1")
        .bind(id)
        .execute(db)
        .await?;
    let files: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM files WHERE location_id = $1 AND import_id IS NULL")
            .bind(id)
            .fetch_all(db)
            .await?;
    place::queue(db, ctx.household_id, &files, Duration::ZERO).await?;
    moves(db, ctx.household_id).await
}

/// Test the storage now and record the result.
pub async fn check(db: &PgPool, stores: &Stores, household_id: Uuid, id: Uuid) -> Result<Location> {
    load_in(db, household_id, id).await?;
    refresh(db, stores, id).await?;
    get(db, stores, household_id, id).await
}

/// Test a storage and record whether it answers. Returns whether it does.
pub async fn refresh(db: &PgPool, stores: &Stores, id: Uuid) -> Result<bool> {
    let result = match stores.location(db, id).await {
        Ok(s) => test(&s).await,
        Err(e) => Err(e.to_string()),
    };
    let was: Option<LocationStatus> = sqlx::query_scalar(
        "UPDATE storage_locations l SET status = $2, last_error = $3, checked_at = now()
         FROM (SELECT status FROM storage_locations WHERE id = $1) old
         WHERE l.id = $1 RETURNING old.status",
    )
    .bind(id)
    .bind(if result.is_ok() {
        LocationStatus::Ok
    } else {
        LocationStatus::Unreachable
    })
    .bind(result.as_ref().err())
    .fetch_optional(db)
    .await?;
    if result.is_ok() && was == Some(LocationStatus::Unreachable) {
        // Moves waiting on it can go now.
        sqlx::query(
            "UPDATE jobs SET run_at = now()
             WHERE kind = $1 AND status = 'queued' AND household_id =
                   (SELECT household_id FROM storage_locations WHERE id = $2)",
        )
        .bind(PLACE_JOB)
        .bind(id)
        .execute(db)
        .await?;
    }
    if let Err(e) = &result {
        tracing::warn!(location = %id, "storage unreachable: {e}");
    }
    Ok(result.is_ok())
}

/// Mark a storage unreachable after a failed read or write.
pub(crate) async fn mark_unreachable(db: &PgPool, id: Uuid, error: &str) {
    let _ = sqlx::query(
        "UPDATE storage_locations SET status = 'unreachable', last_error = $2, checked_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(error)
    .execute(db)
    .await;
}

/// Test every connected storage of the installation.
pub async fn refresh_all(db: &PgPool, stores: &Stores) -> Result<()> {
    let ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM storage_locations")
        .fetch_all(db)
        .await?;
    for id in ids {
        if let Err(e) = refresh(db, stores, id).await {
            tracing::warn!(location = %id, "storage check failed: {e}");
        }
    }
    Ok(())
}

/// Every target and where it goes.
pub async fn routes(db: &PgPool, household_id: Uuid) -> Result<Vec<Route>> {
    let set: Vec<(Target, Uuid)> =
        sqlx::query_as("SELECT target, location_id FROM storage_routes WHERE household_id = $1")
            .bind(household_id)
            .fetch_all(db)
            .await?;
    Ok(Target::ALL
        .iter()
        .map(|t| Route {
            target: *t,
            location_id: set.iter().find(|(st, _)| st == t).map(|(_, l)| *l),
        })
        .collect())
}

/// Where a target's files go (`None` = the Homy server). Targets without a route follow
/// `default`, except thumbnails.
pub async fn destination(db: &PgPool, household_id: Uuid, target: Target) -> Result<Option<Uuid>> {
    let fallback = if target == Target::Thumbnails {
        target
    } else {
        Target::Default
    };
    Ok(sqlx::query_scalar(
        "SELECT location_id FROM storage_routes
         WHERE household_id = $1 AND target IN ($2, $3)
         ORDER BY target = $3 LIMIT 1",
    )
    .bind(household_id)
    .bind(target)
    .bind(fallback)
    .fetch_optional(db)
    .await?)
}

pub async fn set_routes(db: &PgPool, ctx: &AuthContext, input: SetRoutes) -> Result<Vec<Route>> {
    ctx.require(Role::Owner)?;
    let mut tx = db.begin().await?;
    for r in &input.routes {
        match r.location_id {
            None => {
                sqlx::query("DELETE FROM storage_routes WHERE household_id = $1 AND target = $2")
                    .bind(ctx.household_id)
                    .bind(r.target)
                    .execute(&mut *tx)
                    .await?;
            }
            Some(l) => {
                let ok: Option<(Uuid,)> = sqlx::query_as(
                    "SELECT id FROM storage_locations WHERE id = $1 AND household_id = $2",
                )
                .bind(l)
                .bind(ctx.household_id)
                .fetch_optional(&mut *tx)
                .await?;
                if ok.is_none() {
                    return Err(Error::not_found("storage"));
                }
                sqlx::query(
                    "INSERT INTO storage_routes (household_id, target, location_id)
                     VALUES ($1, $2, $3)
                     ON CONFLICT (household_id, target) DO UPDATE SET location_id = $3",
                )
                .bind(ctx.household_id)
                .bind(r.target)
                .bind(l)
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    tx.commit().await?;
    if input.move_existing {
        move_all(db, ctx.household_id).await?;
    }
    routes(db, ctx.household_id).await
}

/// Queue every file of the household to go where its route points.
pub async fn move_all(db: &PgPool, household_id: Uuid) -> Result<MoveStatus> {
    let files: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM files WHERE household_id = $1 AND import_id IS NULL")
            .bind(household_id)
            .fetch_all(db)
            .await?;
    place::queue(db, household_id, &files, Duration::ZERO).await?;
    moves(db, household_id).await
}

pub async fn moves(db: &PgPool, household_id: Uuid) -> Result<MoveStatus> {
    let (pending, failed): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE status IN ('queued', 'running')),
                count(*) FILTER (WHERE status = 'failed' AND updated_at > now() - interval '1 day')
         FROM jobs WHERE kind = $1 AND household_id = $2",
    )
    .bind(PLACE_JOB)
    .bind(household_id)
    .fetch_one(db)
    .await?;
    Ok(MoveStatus { pending, failed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_split_out() {
        let s = LocationSettings::Smb {
            host: "nas.local".into(),
            port: None,
            share: "home".into(),
            domain: None,
            user: "ana".into(),
            password: Some("pw".into()),
        };
        let (public, secrets) = s.split();
        assert_eq!(public["kind"], "smb");
        assert!(public.get("password").is_none());
        assert!(public.get("port").is_none());
        assert_eq!(secrets["password"], "pw");
        let back = LocationSettings::join(&public, secrets).unwrap();
        assert!(matches!(back, LocationSettings::Smb { password: Some(p), .. } if p == "pw"));
    }

    #[test]
    fn private_addresses() {
        for ip in [
            "10.0.0.2",
            "192.168.1.10",
            "127.0.0.1",
            "100.100.1.1",
            "::1",
            "fd00::1",
        ] {
            assert!(is_private(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "2606:4700::1111"] {
            assert!(!is_private(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn roots_are_cleaned() {
        assert_eq!(clean_root(None), "Homy");
        assert_eq!(clean_root(Some("/")), "");
        assert_eq!(clean_root(Some("/a/../b//c/")), "a/b/c");
    }
}
