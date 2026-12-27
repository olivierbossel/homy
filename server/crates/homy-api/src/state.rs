use crate::config::Config;
use homy_core::Stores;
use sqlx::PgPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    /// The Homy server's storage and the households' connected storages.
    pub storage: Stores,
    /// Models downloaded to this server, and their runtime.
    pub models: Arc<homy_core::models::Models>,
    /// Remote access: the public address in use and the built-in tunnel.
    pub remote: Arc<crate::remote::Remote>,
    /// What happens, kept for the installation's admins and households' owners.
    pub logs: homy_logs::Logs,
}

impl AppState {
    /// The address people reach Homy at (set by an admin, else `HOMY_PUBLIC_URL`).
    pub fn public_url(&self) -> Option<String> {
        self.remote.public_url()
    }
}
