//! Models downloaded to this server (the installation admin's choice): their catalog, downloads
//! with progress, the households using them, and the runtime that runs them.

use crate::ai::AiTestResult;
use crate::error::{Error, Result};
use homy_models::{Catalog, ModelError, ModelSpec, Runtime, Store};
use serde::Serialize;
use sqlx::PgPool;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use utoipa::ToSchema;

pub struct Models {
    pub catalog: Catalog,
    pub store: Store,
    pub runtime: Runtime,
    http: reqwest::Client,
}

impl std::fmt::Debug for Models {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Models")
            .field("root", &self.store.root())
            .finish()
    }
}

impl Models {
    /// Models live in `<data_dir>/models`. `catalog` replaces the built-in one.
    pub fn new(data_dir: &Path, catalog: Option<&Path>) -> std::result::Result<Self, String> {
        let catalog = match catalog {
            Some(p) => Catalog::from_file(p).map_err(|e| e.to_string())?,
            None => Catalog::builtin(),
        };
        let store = Store::new(data_dir.join("models"));
        let cpus = std::thread::available_parallelism().map_or(2, |n| n.get());
        Ok(Self {
            catalog,
            runtime: Runtime::new(store.clone(), 2, (cpus / 2).max(1)),
            store,
            http: reqwest::Client::new(),
        })
    }

    /// The model, when it is in the catalog and fully downloaded.
    pub fn ready(&self, id: &str) -> Option<&ModelSpec> {
        self.catalog.get(id).filter(|m| self.store.installed(m))
    }

    fn spec(&self, id: &str) -> Result<&ModelSpec> {
        self.catalog
            .get(id)
            .ok_or_else(|| Error::not_found("model"))
    }
}

pub fn model_error(e: ModelError) -> Error {
    match e {
        ModelError::Unknown(_) => Error::not_found("model"),
        ModelError::NotInstalled(m) => {
            Error::Validation(format!("the model {m} is not downloaded"))
        }
        e => Error::Unavailable(e.to_string()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModelStatus {
    /// In the catalog, not downloaded.
    Available,
    Downloading,
    Ready,
    /// The last download failed (see `error`).
    Failed,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LocalModel {
    pub id: String,
    pub name: String,
    pub description: String,
    pub capabilities: Vec<homy_models::Capability>,
    pub license: String,
    pub license_url: String,
    pub commercial_use: bool,
    pub source: String,
    /// Download size.
    pub size: u64,
    pub status: ModelStatus,
    /// Bytes downloaded so far, while downloading.
    pub bytes_done: u64,
    pub error: Option<String>,
    /// Space it takes on this server.
    pub disk_bytes: u64,
    /// Households that use it.
    pub households: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ModelsOverview {
    pub models: Vec<LocalModel>,
    /// Space all models take.
    pub disk_bytes: u64,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: String,
    status: String,
    bytes_done: i64,
    error: Option<String>,
}

async fn view(db: &PgPool, m: &Models, spec: &ModelSpec) -> Result<LocalModel> {
    let row = sqlx::query_as::<_, Row>(
        "SELECT id, status, bytes_done, error FROM ai_models WHERE id = $1",
    )
    .bind(&spec.id)
    .fetch_optional(db)
    .await?;
    let households: i64 = sqlx::query_scalar(
        "SELECT count(DISTINCT household_id) FROM ai_capabilities WHERE model_id = $1",
    )
    .bind(&spec.id)
    .fetch_one(db)
    .await?;
    Ok(to_view(m, spec, row.as_ref(), households))
}

fn to_view(m: &Models, spec: &ModelSpec, row: Option<&Row>, households: i64) -> LocalModel {
    let installed = m.store.installed(spec);
    let (status, error) = match row.map(|r| r.status.as_str()) {
        Some("downloading") => (ModelStatus::Downloading, None),
        _ if installed => (ModelStatus::Ready, None),
        Some("failed") => (ModelStatus::Failed, row.and_then(|r| r.error.clone())),
        _ => (ModelStatus::Available, None),
    };
    LocalModel {
        id: spec.id.clone(),
        name: spec.name.clone(),
        description: spec.description.clone(),
        capabilities: spec.capabilities.clone(),
        license: spec.license.clone(),
        license_url: spec.license_url.clone(),
        commercial_use: spec.commercial_use,
        source: spec.source.clone(),
        size: spec.size(),
        status,
        bytes_done: match status {
            ModelStatus::Downloading => row.map_or(0, |r| r.bytes_done.max(0) as u64),
            ModelStatus::Ready => spec.size(),
            _ => 0,
        },
        error,
        disk_bytes: m.store.disk_usage(&spec.id),
        households,
    }
}

/// Every catalog model with its state on this server.
pub async fn list(db: &PgPool, m: &Models) -> Result<ModelsOverview> {
    let rows = sqlx::query_as::<_, Row>("SELECT id, status, bytes_done, error FROM ai_models")
        .fetch_all(db)
        .await?;
    let uses: Vec<(String, i64)> = sqlx::query_as(
        "SELECT model_id, count(DISTINCT household_id) FROM ai_capabilities
         WHERE model_id IS NOT NULL GROUP BY model_id",
    )
    .fetch_all(db)
    .await?;
    let models: Vec<LocalModel> = m
        .catalog
        .models
        .iter()
        .map(|spec| {
            let row = rows.iter().find(|r| r.id == spec.id);
            let n = uses
                .iter()
                .find(|(id, _)| *id == spec.id)
                .map_or(0, |(_, n)| *n);
            to_view(m, spec, row, n)
        })
        .collect();
    Ok(ModelsOverview {
        disk_bytes: models.iter().map(|m| m.disk_bytes).sum(),
        models,
    })
}

/// Start downloading a model in the background. Ready models are left alone.
pub async fn download(db: &PgPool, m: Arc<Models>, id: &str) -> Result<LocalModel> {
    let spec = m.spec(id)?.clone();
    if m.store.installed(&spec) {
        return view(db, &m, &spec).await;
    }
    let claimed = sqlx::query(
        "INSERT INTO ai_models (id, status, bytes_done, bytes_total, error)
         VALUES ($1, 'downloading', 0, $2, NULL)
         ON CONFLICT (id) DO UPDATE SET status = 'downloading', bytes_done = 0,
            bytes_total = EXCLUDED.bytes_total, error = NULL, updated_at = now()
         WHERE ai_models.status <> 'downloading'",
    )
    .bind(&spec.id)
    .bind(spec.size() as i64)
    .execute(db)
    .await?
    .rows_affected();
    if claimed == 0 {
        return Err(Error::Conflict("this model is already downloading".into()));
    }
    let (db2, m2, spec2) = (db.clone(), m.clone(), spec.clone());
    tokio::spawn(async move { run_download(db2, m2, spec2).await });
    view(db, &m, &spec).await
}

async fn run_download(db: PgPool, m: Arc<Models>, spec: ModelSpec) {
    let (tx, mut rx) = tokio::sync::watch::channel(0u64);
    let progress_db = db.clone();
    let id = spec.id.clone();
    // Progress goes to the database at most once a second.
    let reporter = tokio::spawn(async move {
        let mut last = Instant::now() - Duration::from_secs(1);
        while rx.changed().await.is_ok() {
            if last.elapsed() < Duration::from_secs(1) {
                tokio::time::sleep(Duration::from_secs(1) - last.elapsed()).await;
            }
            let done = *rx.borrow_and_update() as i64;
            let _ = sqlx::query(
                "UPDATE ai_models SET bytes_done = $2, updated_at = now()
                 WHERE id = $1 AND status = 'downloading'",
            )
            .bind(&id)
            .bind(done)
            .execute(&progress_db)
            .await;
            last = Instant::now();
        }
    });
    let result = homy_models::download(&m.http, &m.store, &spec, |n| {
        let _ = tx.send(n);
    })
    .await;
    drop(tx);
    let _ = reporter.await;
    let (status, error) = match &result {
        Ok(()) => ("ready", None),
        Err(e) => {
            tracing::warn!(model = %spec.id, "model download failed: {e}");
            ("failed", Some(e.to_string()))
        }
    };
    let _ = sqlx::query(
        "UPDATE ai_models SET status = $2, error = $3, updated_at = now() WHERE id = $1",
    )
    .bind(&spec.id)
    .bind(status)
    .bind(error)
    .execute(&db)
    .await;
    if result.is_ok() {
        // Households that chose it before it was here analyse their photos now.
        let households: Vec<uuid::Uuid> = sqlx::query_scalar(
            "SELECT DISTINCT household_id FROM ai_capabilities WHERE model_id = $1",
        )
        .bind(&spec.id)
        .fetch_all(&db)
        .await
        .unwrap_or_default();
        for h in households {
            if let Err(e) = crate::photos::analysis::backfill(&db, h).await {
                tracing::warn!(household = %h, "cannot queue photo analysis: {e}");
            }
        }
        // Households that read documents with it give their scans a text layer.
        let readers: Vec<uuid::Uuid> = sqlx::query_scalar(
            "SELECT household_id FROM ai_capabilities
             WHERE model_id = $1 AND capability = 'document_text' AND source = 'local'",
        )
        .bind(&spec.id)
        .fetch_all(&db)
        .await
        .unwrap_or_default();
        for h in readers {
            if let Err(e) = crate::documents::text_layers::backfill(&db, h).await {
                tracing::warn!(household = %h, "cannot queue text layers: {e}");
            }
        }
    }
}

/// Downloads cut short by a restart are marked failed, to be started again.
pub async fn recover(db: &PgPool) -> Result<()> {
    sqlx::query(
        "UPDATE ai_models SET status = 'failed', error = 'Interrupted by a restart',
            updated_at = now()
         WHERE status = 'downloading'",
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Delete a model from this server. Households that used it fall back to off.
pub async fn remove(db: &PgPool, m: &Models, id: &str) -> Result<()> {
    let spec = m.spec(id)?;
    let downloading: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM ai_models WHERE id = $1 AND status = 'downloading')",
    )
    .bind(&spec.id)
    .fetch_one(db)
    .await?;
    if downloading {
        return Err(Error::Conflict("wait for the download to finish".into()));
    }
    sqlx::query("DELETE FROM ai_capabilities WHERE model_id = $1")
        .bind(&spec.id)
        .execute(db)
        .await?;
    sqlx::query("DELETE FROM ai_models WHERE id = $1")
        .bind(&spec.id)
        .execute(db)
        .await?;
    m.runtime.unload(&spec.id);
    m.store.remove(&spec.id).map_err(model_error)
}

/// Load the model and run it once.
pub async fn test(m: &Models, id: &str) -> AiTestResult {
    let mut result = AiTestResult {
        ok: false,
        target: m
            .catalog
            .get(id)
            .map_or_else(|| id.to_string(), |s| s.name.clone()),
        latency_ms: 0,
        error: None,
    };
    match m.ready(id) {
        None => result.error = Some("the model is not downloaded".into()),
        Some(spec) => match m.runtime.self_test(spec).await {
            Ok(ms) => {
                result.ok = true;
                result.latency_ms = ms;
            }
            Err(e) => result.error = Some(e.to_string()),
        },
    }
    result
}
