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

    let storage = homy_storage::Storage::open(&config.storage)?;
    let bind = config.bind;
    let state = AppState {
        db,
        config: Arc::new(config),
        storage,
    };
    let _worker = homy_api::worker::worker(&state).spawn(4, std::time::Duration::from_secs(2));
    let _bots = homy_api::routes::channels::supervise(state.clone());
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!("homy listening on http://{bind}");
    axum::serve(listener, app(state))
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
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
