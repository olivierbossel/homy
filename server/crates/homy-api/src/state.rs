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
}
