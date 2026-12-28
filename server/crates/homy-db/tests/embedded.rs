//! The built-in database's life: made on first start, private, kept across restarts, recovered
//! after a crash, one server per folder. Needs a Postgres runtime folder in `HOMY_PG_RUNTIME`
//! (the CI archive, unpacked); skipped without one.

use homy_db::embedded::{Embedded, EmbeddedError, Layout, Runtime};
use std::path::PathBuf;

fn runtime() -> Option<Runtime> {
    let dir = std::env::var_os("HOMY_PG_RUNTIME")?;
    Some(Runtime {
        root: PathBuf::from(dir),
    })
}

fn temp() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("homy é {}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[tokio::test]
async fn the_built_in_database_lives_with_the_server() {
    let Some(rt) = runtime() else {
        eprintln!("skipped: set HOMY_PG_RUNTIME to a Postgres runtime folder");
        return;
    };
    let data_dir = temp();
    let layout = Layout::new(&data_dir);

    // First start makes the cluster, private to its owner.
    let pg = Embedded::start(&data_dir, rt.clone()).await.unwrap();
    assert!(layout.exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&layout.password)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    // Never on the network: a socket, or this computer only where there are none (Windows).
    let listens = if cfg!(windows) { "127.0.0.1" } else { "" };
    let conf = std::fs::read_to_string(layout.data.join("homy.conf")).unwrap();
    assert!(conf.contains(&format!("listen_addresses = '{listens}'")));
    let pool = homy_db::connect_with(pg.options()).await.unwrap();
    let tcp: String = sqlx::query_scalar("SHOW listen_addresses")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(tcp, listens);
    for ext in ["pgcrypto", "pg_trgm", "vector"] {
        sqlx::query(&format!("CREATE EXTENSION IF NOT EXISTS {ext}"))
            .execute(&pool)
            .await
            .unwrap_or_else(|e| panic!("{ext}: {e}"));
    }
    sqlx::raw_sql("CREATE TABLE kept (v text); INSERT INTO kept VALUES ('yes')")
        .execute(&pool)
        .await
        .unwrap();

    // A second server on the same folder is refused.
    let err = Embedded::start(&data_dir, rt.clone()).await.unwrap_err();
    assert!(matches!(err, EmbeddedError::Locked(_)), "{err}");

    // A clean stop, then a restart keeps the data.
    pool.close().await;
    drop(pg);
    assert!(!layout.data.join("postmaster.pid").exists());
    let pg = Embedded::start(&data_dir, rt.clone()).await.unwrap();
    let pool = homy_db::connect_with(pg.options()).await.unwrap();
    let v: String = sqlx::query_scalar("SELECT v FROM kept LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(v, "yes");
    pool.close().await;

    // The server killed without stopping Postgres (its guard never runs): the next server
    // finds the orphan Postgres, stops it and starts its own. (The forgotten guard keeps its
    // flock in this process, so the next server's lock is handed over directly.)
    std::mem::forget(pg);
    assert!(layout.data.join("postmaster.pid").exists());
    let lock = std::fs::OpenOptions::new()
        .write(true)
        .open(&layout.lock)
        .unwrap();
    let pg = Embedded::start_locked(&data_dir, rt.clone(), lock)
        .await
        .unwrap();
    let pool = homy_db::connect_with(pg.options()).await.unwrap();
    let v: String = sqlx::query_scalar("SELECT v FROM kept LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(v, "yes");
    pool.close().await;
    drop(pg);

    // A cluster from another Postgres major is refused before anything changes. (The lock is
    // still held by the forgotten guard above, so it is handed over again.)
    std::fs::write(layout.data.join("PG_VERSION"), "16\n").unwrap();
    let lock = std::fs::OpenOptions::new()
        .write(true)
        .open(&layout.lock)
        .unwrap();
    let err = Embedded::start_locked(&data_dir, rt, lock)
        .await
        .unwrap_err();
    assert!(matches!(err, EmbeddedError::Version { .. }), "{err}");
    let _ = std::fs::remove_dir_all(&data_dir);
}
