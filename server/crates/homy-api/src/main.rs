use homy_api::{app, config::Config, state::AppState};
use std::sync::Arc;
use tracing_subscriber::{EnvFilter, fmt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // `homy-server openapi` prints the OpenAPI document (used to generate the TS client).
    if std::env::args().nth(1).as_deref() == Some("openapi") {
        println!("{}", serde_json::to_string_pretty(&homy_api::openapi())?);
        return Ok(());
    }
    let _ = dotenvy::dotenv();
    // `homy-server healthcheck` exits 0 when the local server answers /api/health (Docker).
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        std::process::exit(if healthcheck().await { 0 } else { 1 });
    }
    fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,homy=debug".into()),
        )
        .init();

    let config = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("{e}");
            std::process::exit(2);
        }
    };

    let db = homy_db::connect(&config.database_url).await?;
    homy_db::migrate(&db).await?;
    std::fs::create_dir_all(&config.data_dir)?;

    let key = homy_core::secret::ServerKey::load(config.secret_key.as_deref(), &config.data_dir)
        .map_err(|e| anyhow::anyhow!(e))?;
    let mut config = config;
    config.ai.key = Some(key.clone());
    homy_core::ai::seal_legacy_keys(&db, &key).await?;
    homy_core::models::recover(&db).await?;
    let models = homy_core::models::Models::new(&config.data_dir, config.model_catalog.as_deref())
        .map_err(|e| anyhow::anyhow!(e))?;
    let storage = homy_core::Stores::new(
        homy_storage::Storage::open(&config.storage)?,
        key,
        config.data_dir.clone(),
        config.storage_roots.clone(),
    );
    let bind = config.bind;
    let state = AppState {
        db,
        config: Arc::new(config),
        storage,
        models: Arc::new(models),
    };
    // Scans stored before they carried text get it, in the background.
    if let Err(e) =
        homy_core::documents::text_layers::backfill_all(&state.db, &state.config.ai, &state.models)
            .await
    {
        tracing::warn!("cannot queue text layers: {e}");
    }
    let _worker = homy_api::worker::worker(&state).spawn(4, std::time::Duration::from_secs(2));
    let _bots = homy_api::routes::channels::supervise(state.clone());
    let _digests = homy_api::routes::digests::schedule(state.clone());
    let _reminders = homy_api::routes::apps::calendar::schedule_reminders(state.clone());
    let _calendar_sync = homy_api::routes::apps::calendar::schedule_external_sync(state.clone());
    let _storage_checks = homy_api::routes::storage::schedule(state.clone());
    let _job_cleanup = homy_api::routes::activity::schedule(state.clone());
    let _mail_checks = homy_api::routes::mailboxes::schedule(state.clone());
    let _money_notices = homy_api::routes::apps::insights::schedule(state.clone());
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!("homy listening on http://{bind}");
    axum::serve(listener, app(state))
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}

async fn healthcheck() -> bool {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let port = std::env::var("HOMY_BIND")
        .ok()
        .and_then(|b| b.rsplit(':').next().and_then(|p| p.parse::<u16>().ok()))
        .unwrap_or(8787);
    let attempt = async {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .ok()?;
        s.write_all(b"GET /api/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .ok()?;
        let mut buf = vec![0u8; 64];
        let n = s.read(&mut buf).await.ok()?;
        Some(buf[..n].starts_with(b"HTTP/1.1 200"))
    };
    tokio::time::timeout(std::time::Duration::from_secs(3), attempt)
        .await
        .ok()
        .flatten()
        .unwrap_or(false)
}

async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = term => {} }
    tracing::info!("shutting down");
}
