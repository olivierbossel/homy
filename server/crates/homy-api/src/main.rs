use homy_api::{
    app,
    config::Config,
    managed::{Event, Reason, tell},
    options::{Args, OPTIONS, Settings},
    state::AppState,
};
use std::sync::Arc;
use tracing_subscriber::{
    EnvFilter, Layer, filter::LevelFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt,
};

const COMMANDS: &str = "\
usage: homy-server [command] [options]

  serve [--managed]          run the server (what it does without a command)
  setup                      choose the settings, step by step
  backup <file>              back up the database and the files
  restore <file> [--replace] put a backup back
  backups <folder>...        list the backups in folders, as JSON
  check-backup <file>        whether a backup is whole and can be restored here
  healthcheck                whether the server of this computer answers
  version, openapi, help

options (also in homy.toml; the command line wins, then the environment):
  --config <file>            another homy.toml
";

fn usage() -> String {
    let mut text = COMMANDS.to_string();
    for o in OPTIONS {
        text += &format!("  --{:<24} {}\n", o.name, o.help);
    }
    text
}

/// Wrong command line or settings.
fn refuse(managed: bool, code: i32, message: &str) -> ! {
    if managed {
        tell(&Event::Failed {
            reason: Reason::Settings,
            message: message.into(),
        });
    }
    eprintln!("error: {message}");
    std::process::exit(code);
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => refuse(false, 64, &e.to_string()),
    };
    let managed = args.has("managed");
    let command = match args.words.first().map(String::as_str) {
        _ if args.has("help") => "help",
        _ if args.has("version") => "version",
        Some("-h") => "help",
        Some("-V") => "version",
        Some(c) => c,
        None => "serve",
    };
    // `homy-server openapi` prints the OpenAPI document (used to generate the TS client).
    match command {
        "openapi" => {
            println!("{}", serde_json::to_string_pretty(&homy_api::openapi())?);
            return Ok(());
        }
        "version" => {
            println!("homy-server {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "help" => {
            print!("{}", usage());
            return Ok(());
        }
        _ => {}
    }
    let _ = dotenvy::dotenv();
    let settings = match Settings::load(&args, |k: &str| std::env::var(k).ok()) {
        Ok(s) => s,
        Err(e) if command == "setup" => refuse(false, 2, &e.to_string()),
        Err(e) => refuse(managed, 2, &e.to_string()),
    };
    if let Err(e) = settings.check() {
        refuse(managed, 2, &e.to_string());
    }
    if command == "setup" {
        return setup(&args, settings.path.as_deref());
    }
    // `homy-server healthcheck` exits 0 when the local server answers /api/health (Docker).
    if command == "healthcheck" {
        let port = settings
            .get("HOMY_BIND")
            .and_then(|b| b.rsplit(':').next().and_then(|p| p.parse().ok()))
            .unwrap_or(8787);
        std::process::exit(if healthcheck(port).await { 0 } else { 1 });
    }
    let console = settings
        .get("RUST_LOG")
        .and_then(|v| EnvFilter::try_new(v).ok())
        .unwrap_or_else(|| "info,homy=debug".into());
    // A program reads stdout when it runs the server: logs go beside it.
    let read_by_program = managed || command == "backups";
    let writer = move || -> Box<dyn std::io::Write> {
        if read_by_program {
            Box::new(std::io::stderr())
        } else {
            Box::new(std::io::stdout())
        }
    };
    tracing_subscriber::registry()
        .with(
            fmt::layer()
                .with_ansi(!managed)
                .with_writer(writer)
                .with_filter(console),
        )
        .with(homy_logs::Capture.with_filter(LevelFilter::DEBUG))
        .init();
    if let Some(path) = &settings.path {
        tracing::info!("settings from {}", path.display());
    }

    let config = match Config::from_lookup(|k| settings.get(k)) {
        Ok(c) => c,
        Err(e) => refuse(managed, 2, &e.to_string()),
    };
    match (command, args.words.get(1)) {
        ("serve", None) => serve(config, managed).await,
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
            let replace = args.has("replace");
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
        ("backups", Some(_)) => {
            let mut found = Vec::new();
            for folder in &args.words[1..] {
                match homy_api::backup::list(std::path::Path::new(folder)) {
                    Ok(list) => found.extend(list),
                    Err(e) => return fail(&e.to_string()),
                }
            }
            found.sort_by(|a, b| b.created_at.cmp(&a.created_at));
            println!("{}", serde_json::to_string(&found)?);
            Ok(())
        }
        ("check-backup", Some(file)) => {
            match homy_api::backup::check(&config, std::path::Path::new(file)).await {
                Ok(()) => {
                    println!("{file} is whole and can be restored");
                    Ok(())
                }
                Err(e) => fail(&e.to_string()),
            }
        }
        _ => {
            eprint!("{}", usage());
            std::process::exit(64);
        }
    }
}

fn setup(args: &Args, found: Option<&std::path::Path>) -> anyhow::Result<()> {
    let path = args
        .config
        .clone()
        .or_else(|| found.map(Into::into))
        .or_else(homy_api::options::default_file)
        .ok_or_else(|| anyhow::anyhow!("say where to write the settings with --config"))?;
    let current = homy_api::options::File::read(&path)?.unwrap_or_default();
    let data_dir = path.with_file_name("data");
    let file = homy_api::setup::ask(
        &mut std::io::stdin().lock(),
        &mut std::io::stdout(),
        &current,
        &data_dir,
    )?;
    file.write(&path)?;
    println!("\nSaved in {}.", path.display());
    println!("Start Homy with `homy-server`.");
    Ok(())
}

/// The server can't start: says why, to the program that runs it too.
fn give_up(managed: bool, reason: Reason, code: i32, message: &str) -> ! {
    tracing::error!("{message}");
    if managed {
        tell(&Event::Failed {
            reason,
            message: message.into(),
        });
    }
    std::process::exit(code);
}

/// Whether another program has the port. Asked before the database starts, to say it at once.
async fn port_problem(bind: std::net::SocketAddr) -> Option<String> {
    let e = tokio::net::TcpListener::bind(bind).await.err()?;
    Some(match e.kind() {
        std::io::ErrorKind::AddrInUse => format!(
            "port {} is taken by another program. Stop it, or choose another port with --port",
            bind.port()
        ),
        _ => format!("cannot listen on {bind}: {e}"),
    })
}

fn reason_of(e: &homy_db::OpenError) -> Reason {
    use homy_db::embedded::EmbeddedError as E;
    match e {
        homy_db::OpenError::Embedded(E::Locked(_)) => Reason::Locked,
        homy_db::OpenError::Embedded(E::NotWritable { .. }) => Reason::Folder,
        homy_db::OpenError::Embedded(E::Full { .. }) => Reason::Space,
        _ => Reason::Database,
    }
}

fn fail(message: &str) -> anyhow::Result<()> {
    tracing::error!("{message}");
    eprintln!("error: {message}");
    std::process::exit(1);
}

async fn serve(config: Config, managed: bool) -> anyhow::Result<()> {
    // Listened to from the start: the program may give up while the database opens.
    let commands = managed.then(homy_api::managed::commands);
    if managed {
        tell(&Event::Starting {
            version: env!("CARGO_PKG_VERSION"),
        });
    }
    // From the first line on: what is logged before the database opens is written after.
    let logs = homy_logs::Logs::new();
    homy_logs::set_global(&logs);
    homy_logs::catch_panics();
    if let Some(problem) = port_problem(config.bind).await {
        give_up(managed, Reason::Port, 4, &problem);
    }
    if let Err(e) = std::fs::create_dir_all(&config.data_dir) {
        let message = format!("cannot make {}: {e}", config.data_dir.display());
        give_up(managed, Reason::Folder, 2, &message);
    }
    let opened = match homy_db::open(config.database_url.as_deref(), &config.data_dir).await {
        Ok(o) => o,
        Err(e) => give_up(managed, reason_of(&e), 2, &e.to_string()),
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
            opened.pool.close().await;
            drop(opened);
            give_up(managed, Reason::Update, 3, &e.to_string());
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
        homy_api::routes::apps::todo::schedule_messages(state.clone()),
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
    let name = state
        .config
        .name
        .clone()
        .unwrap_or_else(homy_api::discovery::computer_name);
    let announced = announce(&state.config, &name);
    if managed {
        let first_run = sqlx::query_scalar("SELECT NOT EXISTS (SELECT 1 FROM users)")
            .fetch_one(&state.db)
            .await?;
        tell(&Event::Ready {
            version: env!("CARGO_PKG_VERSION"),
            name,
            port: bind.port(),
            addresses: homy_api::managed::addresses(bind),
            data_dir: state.config.data_dir.clone(),
            first_run,
        });
    }
    let orders = state.clone();
    let stop = async move {
        match commands {
            Some(c) => tokio::select! {
                _ = shutdown() => {},
                _ = homy_api::managed::obey(c, orders) => {},
            },
            None => shutdown().await,
        }
    };
    let served = axum::serve(listener, router)
        .with_graceful_shutdown(stop)
        .await;
    drop(announced);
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

/// Let the apps find the server on the home network. It works without: an address does too.
fn announce(config: &Config, name: &str) -> Option<homy_api::discovery::Announced> {
    use homy_api::discovery;
    if !config.discovery || !discovery::makes_sense(config.bind.ip()) {
        return None;
    }
    let id = discovery::server_id(&config.data_dir)
        .map_err(|e| tracing::warn!("cannot keep the server's id: {e}"))
        .ok()?;
    discovery::announce(config.bind, name, &id)
        .map_err(|e| tracing::warn!("cannot announce the server on the network: {e}"))
        .ok()
}

async fn healthcheck(port: u16) -> bool {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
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
