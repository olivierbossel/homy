//! Remote access at run time: the public address in use, and the built-in iroh tunnel that serves
//! the API to the Homy apps from anywhere.

use axum::Router;
use homy_core::remote::{RelayMode, RemoteDefaults, RemoteSettings};
use homy_tunnel::{Endpoint, Relay};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Mutex, OnceLock, RwLock},
    time::{Duration, Instant},
};
use tokio::task::JoinHandle;
use utoipa::ToSchema;

/// How long a reachability check waits for its own request to come back.
const NONCE_TTL: Duration = Duration::from_secs(60);

pub struct Remote {
    defaults: RemoteDefaults,
    data_dir: PathBuf,
    /// The public address in use: the admin's, else `HOMY_PUBLIC_URL`.
    public_url: RwLock<Option<String>>,
    /// The whole app, served to tunnel streams (set once the router is built).
    router: OnceLock<Router>,
    running: tokio::sync::Mutex<Option<Running>>,
    last_error: RwLock<Option<String>>,
    /// Reachability checks waiting for their request to come back through the public address.
    nonces: Mutex<HashMap<String, Instant>>,
}

struct Running {
    endpoint: Endpoint,
    relay: Relay,
    accept: JoinHandle<()>,
}

/// The tunnel as it runs now.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TunnelStatus {
    pub running: bool,
    /// The server's endpoint id (its public key); stays the same across restarts.
    pub endpoint_id: Option<String>,
    /// The pairing code the apps use.
    pub ticket: Option<String>,
    /// The relay the server keeps a connection to, if any.
    pub relay_url: Option<String>,
    pub relay_connected: bool,
    /// Addresses the apps can reach the server at directly.
    pub direct_addresses: Vec<String>,
    /// Why it isn't running or the relay isn't connected.
    pub error: Option<String>,
}

impl Remote {
    pub fn new(defaults: RemoteDefaults, data_dir: PathBuf) -> Self {
        Self {
            public_url: RwLock::new(defaults.public_url.clone()),
            defaults,
            data_dir,
            router: OnceLock::new(),
            running: tokio::sync::Mutex::new(None),
            last_error: RwLock::new(None),
            nonces: Mutex::new(HashMap::new()),
        }
    }

    pub fn defaults(&self) -> &RemoteDefaults {
        &self.defaults
    }

    /// The address people reach Homy at, when one is known.
    pub fn public_url(&self) -> Option<String> {
        self.public_url.read().unwrap().clone()
    }

    pub(crate) fn set_router(&self, router: Router) {
        let _ = self.router.set(router);
    }

    /// Follow new settings: the public address, and start, restart or stop the tunnel.
    pub async fn apply(&self, settings: &RemoteSettings) {
        *self.public_url.write().unwrap() = settings.public_url.clone();
        let want = settings.tunnel_enabled.then(|| relay_of(settings));
        let mut running = self.running.lock().await;
        if running.as_ref().map(|r| &r.relay) == want.as_ref() {
            return;
        }
        if let Some(old) = running.take() {
            old.accept.abort();
            old.endpoint.close().await;
        }
        *self.last_error.write().unwrap() = None;
        let Some(relay) = want else { return };
        match self.start(relay).await {
            Ok(r) => *running = Some(r),
            Err(e) => {
                tracing::warn!("remote access tunnel: {e}");
                *self.last_error.write().unwrap() = Some(e);
            }
        }
    }

    async fn start(&self, relay: Relay) -> Result<Running, String> {
        let router = self
            .router
            .get()
            .cloned()
            .ok_or("the server is still starting")?;
        let key = self
            .key()
            .map_err(|e| format!("cannot read iroh.key: {e}"))?;
        let endpoint = homy_tunnel::bind_server(key, &relay)
            .await
            .map_err(|e| e.to_string())?;
        tracing::info!(id = %endpoint.id(), "remote access tunnel started");
        let accept = tokio::spawn(homy_tunnel::accept_loop(
            endpoint.clone(),
            move |send, recv| serve(router.clone(), send, recv),
        ));
        Ok(Running {
            endpoint,
            relay,
            accept,
        })
    }

    /// The tunnel's key, kept in the data directory (and its backups) so the pairing code stays
    /// the same.
    fn key(&self) -> std::io::Result<[u8; 32]> {
        let path = self.data_dir.join("iroh.key");
        if let Ok(hex) = std::fs::read_to_string(&path)
            && let Some(key) = decode_hex(hex.trim())
        {
            return Ok(key);
        }
        let key = homy_tunnel::generate_key();
        std::fs::create_dir_all(&self.data_dir)?;
        std::fs::write(&path, encode_hex(&key))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(key)
    }

    pub async fn status(&self) -> TunnelStatus {
        let running = self.running.lock().await;
        let error = self.last_error.read().unwrap().clone();
        let Some(r) = running.as_ref() else {
            return TunnelStatus {
                running: false,
                endpoint_id: None,
                ticket: None,
                relay_url: None,
                relay_connected: false,
                direct_addresses: vec![],
                error,
            };
        };
        let relays = homy_tunnel::relays(&r.endpoint);
        let home = relays.iter().find(|s| s.connected).or(relays.first());
        TunnelStatus {
            running: true,
            endpoint_id: Some(r.endpoint.id().to_string()),
            ticket: Some(homy_tunnel::ticket(&r.endpoint).to_string()),
            relay_url: home.map(|s| s.url.clone()),
            relay_connected: home.is_some_and(|s| s.connected),
            direct_addresses: homy_tunnel::direct_addrs(&r.endpoint)
                .iter()
                .map(|a| a.to_string())
                .collect(),
            error: error.or_else(|| home.filter(|s| !s.connected).and_then(|s| s.error.clone())),
        }
    }

    /// The pairing code, while the tunnel runs.
    pub async fn ticket(&self) -> Option<String> {
        let running = self.running.lock().await;
        running
            .as_ref()
            .map(|r| homy_tunnel::ticket(&r.endpoint).to_string())
    }

    /// A one-time value a reachability check expects to see come back.
    pub fn new_nonce(&self) -> String {
        let nonce = uuid::Uuid::new_v4().simple().to_string();
        let mut nonces = self.nonces.lock().unwrap();
        nonces.retain(|_, at| at.elapsed() < NONCE_TTL);
        nonces.insert(nonce.clone(), Instant::now());
        nonce
    }

    /// Whether `nonce` is a check of this server's in progress.
    pub fn knows_nonce(&self, nonce: &str) -> bool {
        self.nonces
            .lock()
            .unwrap()
            .get(nonce)
            .is_some_and(|at| at.elapsed() < NONCE_TTL)
    }

    pub fn forget_nonce(&self, nonce: &str) {
        self.nonces.lock().unwrap().remove(nonce);
    }
}

fn relay_of(s: &RemoteSettings) -> Relay {
    match (s.relay_mode, &s.relay_url) {
        (RelayMode::Custom, Some(url)) => Relay::Custom(url.clone()),
        (RelayMode::Disabled, _) => Relay::Disabled,
        _ => Relay::N0,
    }
}

/// Serve one HTTP/1.1 connection carried by a tunnel stream with the whole app.
async fn serve(
    router: Router,
    send: impl tokio::io::AsyncWrite + Send + Unpin + 'static,
    recv: impl tokio::io::AsyncRead + Send + Unpin + 'static,
) {
    let io = hyper_util::rt::TokioIo::new(tokio::io::join(recv, send));
    let service = hyper_util::service::TowerToHyperService::new(router);
    if let Err(e) = hyper::server::conn::http1::Builder::new()
        .serve_connection(io, service)
        .await
    {
        tracing::debug!("tunnel stream: {e}");
    }
}

fn encode_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn decode_hex(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}
