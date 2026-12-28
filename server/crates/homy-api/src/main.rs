use homy_api::{app, config::Config, state::AppState};
use std::sync::Arc;
use tracing_subscriber::{
    EnvFilter, Layer, filter::LevelFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt,
};

const USAGE: &str = "usage: homy-server [serve | backup <file> | restore <file> [--replace] | version | openapi | healthcheck]";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("serve");
    // `homy-server openapi` prints the OpenAPI document (used to generate the TS client).
    match command {
        "openapi" => {
            println!("{}", serde_json::to_string_pretty(&homy_api::openapi())?);
            return Ok(());
        }
        "version" | "--version" | "-V" => {
            println!("homy-server {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "help" | "--help" | "-h" => {
            println!("{USAGE}");
            return Ok(());
        }
        _ => {}
    }
    let _ = dotenvy::dotenv();
    // `homy-server healthcheck` exits 0 when the local server answers /api/health (Docker).
    if command == "healthcheck" {
        std::process::exit(if healthcheck().await { 0 } else { 1 });
    }
    let console = EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,homy=debug".into());
    tracing_subscriber::registry()
        .with(fmt::layer().with_filter(console))
        .with(homy_logs::Capture.with_filter(LevelFilter::DEBUG))
        .init();

    let config = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("{e}");
            std::process::exit(2);
        }
    };
    match (command, args.get(1)) {
        ("serve", _) => serve(config).await,
        ("backup", Some(file)) => {
            match homy_api::backup::backup(&config, std::path::Path::new(file)).await {
                Ok(m) => {
                    println!(
                        "wrote {file} (schema {}, {} database)",
                        m.schema_version, m.database
                    );
                    if let Some(elsewhere) = m.files_not_included {
                        println!("note: files kept in {elsewhere} are not in the archive");
                    }
                    Ok(())
                }
                Err(e) => fail(&e.to_string()),
            }
        }
        ("restore", Some(file)) => {
            let replace = args.iter().any(|a| a == "--replace");
            match homy_api::backup::restore(&config, std::path::Path::new(file), replace).await {
                Ok(r) => {
                    println!("restored {file}");
                    if let Some(aside) = r.previous_files {
                        println!("the files it replaced were moved to {}", aside.display());
                    }
                    println!("start the server: it applies any newer migrations");
                    Ok(())
                }
                Err(e) => fail(&e.to_string()),
            }
        }
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(64);
        }
    }
}

fn fail(message: &str) -> anyhow::Result<()> {
    tracing::error!("{message}");
    eprintln!("error: {message}");
    std::process::exit(1);
}

async fn serve(config: Config) -> anyhow::Result<()> {
    // From the first line on: what is logged before the database opens is written after.
    let logs = homy_logs::Logs::new();
    homy_logs::set_global(&logs);
    homy_logs::catch_panics();
    std::fs::create_dir_all(&config.data_dir)?;
    let opened = match homy_db::open(config.database_url.as_deref(), &config.data_dir).await {
        Ok(o) => o,
        Err(e) => {
            tracing::error!("{e}");
            std::process::exit(2);
        }
    };
    let _watch = opened.embedded.as_ref().map(|pg| pg.watch());
    let policy = homy_db::update::BackupPolicy {
        dir: config.data_dir.join("backups"),
        keep: config.update_backups,
        tools: opened.tools.clone(),
        target: opened.target.clone(),
        required: opened.mode == homy_db::Mode::BuiltIn,
    };
    match homy_db::update::run(&opened.pool, &homy_db::MIGRATOR, Some(&policy)).await {
        Ok(o) if !o.applied.is_empty() => {
            tracing::info!(applied = ?o.applied, "database updated")
        }
        Ok(_) => {}
        Err(e) => {
            tracing::error!("{e}");
            opened.pool.close().await;
            drop(opened);
            std::process::exit(3);
        }
    }
    let db = opened.pool.clone();
    logs.start(db.clone());
    homy_logs::Entry::new(
        homy_logs::Level::Info,
        "server.started",
        "the server started",
    )
    .with("version", homy_logs::VERSION)
    .with("commit", homy_logs::COMMIT)
    .with("schema", homy_db::update::schema_version(&db).await?)
    .with("database", opened.mode.as_str())
    .record();

    let key = homy_core::secret::ServerKey::load(config.secret_key.as_deref(), &config.data_dir)
        .map_err(|e| anyhow::anyhow!(e))?;
    let mut config = config;
    config.ai.key = Some(key.clone());
    config.database_mode = opened.mode;
    homy_core::ai::seal_legacy_keys(&db, &key).await?;
    // Email addresses and calendar accounts made before connected accounts become ones.
    homy_core::connections::adopt(&db, &key).await?;
    let interrupted = homy_core::models::recover(&db).await?;
    let models = homy_core::models::Models::new(
        &config.data_dir,
        config.model_catalog.as_deref(),
        config.llama_server.as_deref(),
    )
    .map_err(|e| anyhow::anyhow!(e))?;
    let storage = homy_core::Stores::new(
        homy_storage::Storage::open(&config.storage)?,
        key,
        config.data_dir.clone(),
        config.storage_roots.clone(),
    );
    let bind = config.bind;
    let remote = Arc::new(homy_api::remote::Remote::new(
        config.remote.clone(),
        config.data_dir.clone(),
    ));
    let state = AppState {
        db,
        config: Arc::new(config),
        storage,
        models: Arc::new(models),
        remote,
        logs,
    };
    // Before anything queues work: what was running when the server stopped goes on.
    match homy_jobs::recover(&state.db).await {
        Ok(0) => {}
        Ok(n) => tracing::info!(jobs = n, "interrupted jobs go on"),
        Err(e) => tracing::warn!("cannot take up interrupted jobs: {e}"),
    }
    // Scans stored before they carried text get it, in the background.
    if let Err(e) =
        homy_core::documents::text_layers::backfill_all(&state.db, &state.config.ai, &state.models)
            .await
    {
        tracing::warn!("cannot queue text layers: {e}");
    }
    // Documents embedded by another model than the one that searches them now are done again.
    if let Err(e) =
        homy_core::documents::meaning::backfill_all(&state.db, &state.config.ai, &state.models)
            .await
    {
        tracing::warn!("cannot queue document search: {e}");
    }
    // Photos not measured yet by this version (their hash, how sharp they are) are.
    if let Err(e) = homy_core::photos::analysis::backfill_all(&state.db).await {
        tracing::warn!("cannot queue photo analysis: {e}");
    }
    // Photos from before they had a blur get it, in the background.
    {
        let (db, storage) = (state.db.clone(), state.storage.clone());
        homy_logs::spawn(async move {
            if let Err(e) = homy_core::photos::blur::backfill_all(&db, &storage).await {
                tracing::warn!("cannot make the blurs of older photos: {e}");
            }
        });
    }
    homy_core::models::resume(&state.db, &state.models, &state.config.ai, &interrupted).await;
    // The models households use by default come by themselves, in the background.
    let mut background = Vec::new();
    if state.config.model_auto_download {
        background.push(homy_core::models::keep_defaults(
            state.db.clone(),
            state.models.clone(),
            state.config.ai.clone(),
        ));
    }
    background.extend([
        homy_api::worker::worker(&state).spawn(
            homy_core::activity::WORKERS,
            std::time::Duration::from_secs(2),
        ),
        homy_api::routes::channels::supervise(state.clone()),
        homy_api::routes::digests::schedule(state.clone()),
        homy_api::routes::logs::schedule_alerts(state.clone()),
        homy_api::routes::apps::calendar::schedule_reminders(state.clone()),
        homy_api::routes::apps::calendar::schedule_external_sync(state.clone()),
        homy_api::routes::connections::schedule_contacts_sync(state.clone()),
        homy_api::routes::storage::schedule(state.clone()),
        homy_api::routes::activity::schedule(state.clone()),
        homy_api::routes::mailboxes::schedule(state.clone()),
        homy_api::routes::apps::insights::schedule(state.clone()),
    ]);
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!("homy listening on http://{bind}");
    let router = app(state.clone());
    // Remote access: the admin's public address, and the tunnel when it is on.
    homy_api::routes::remote::start(&state).await;
    let served = axum::serve(listener, router)
        .with_graceful_shutdown(shutdown())
        .await;
    // Stop the background work, close connections, then stop the built-in database (dropping
    // it runs `pg_ctl stop`).
    for task in &background {
        task.abort();
    }
    for task in background {
        let _ = task.await;
    }
    let _ = tokio::time::timeout(std::time::Duration::from_secs(3), state.models.llm.stop()).await;
    homy_logs::Entry::new(
        homy_logs::Level::Info,
        "server.stopped",
        "the server stopped",
    )
    .record();
    state.logs.flush().await;
    opened.pool.close().await;
    drop(opened);
    served?;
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
