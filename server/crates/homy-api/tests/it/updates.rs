//! Safe updates: refusals, the pre-update backup, all-or-nothing migrations, one migrator at a
//! time, and the admin's view of it.

use crate::common;
use common::*;
use homy_db::tools::{PgTools, Target};
use homy_db::update::{self, BackupPolicy, UpdateError};
use sqlx::PgPool;
use sqlx::migrate::Migrator;
use std::path::{Path, PathBuf};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "homy-updates-{name}-{}-{}",
        std::process::id(),
        uuid::Uuid::now_v7().simple()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A migrator over the given `(file name, sql)` migrations.
async fn migrator(files: &[(&str, &str)]) -> (Migrator, PathBuf) {
    let dir = temp("migrations");
    for (name, sql) in files {
        std::fs::write(dir.join(name), sql).unwrap();
    }
    (Migrator::new(dir.as_path()).await.unwrap(), dir)
}

/// A stand-in `pg_dump` that writes a small file where the real one would write the dump.
fn fake_pg_dump(major: u32) -> PathBuf {
    let dir = temp("bin");
    let script = dir.join("pg_dump");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 'pg_dump (PostgreSQL) {major}.1'; exit 0; fi\n\
             while [ $# -gt 0 ]; do if [ \"$1\" = --file ]; then echo \"dump of $PGDATABASE\" > \"$2\"; fi; shift; done\n"
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir
}

fn policy(bin: &Path, dir: &Path, keep: usize, required: bool) -> BackupPolicy {
    BackupPolicy {
        dir: dir.to_path_buf(),
        keep,
        tools: PgTools {
            bin: Some(bin.to_path_buf()),
        },
        target: Target {
            host: "localhost".into(),
            port: 5432,
            user: "homy".into(),
            password: None,
            database: "homy".into(),
        },
        required,
    }
}

const HOUSEHOLDS: &str = "CREATE TABLE households (id int primary key);";

#[sqlx::test(migrations = false)]
async fn a_failed_migration_is_named_and_rolled_back(db: PgPool) {
    let (m, _) = migrator(&[
        ("0001_households.sql", HOUSEHOLDS),
        (
            "0002_broken.sql",
            "CREATE TABLE half (id int); SELECT * FROM no_such_table;",
        ),
    ])
    .await;
    let err = update::run(&db, &m, None).await.unwrap_err();
    match &err {
        UpdateError::Failed {
            version,
            description,
            ..
        } => {
            assert_eq!(*version, 2);
            assert_eq!(description, "broken");
        }
        e => panic!("unexpected {e}"),
    }
    assert!(err.to_string().contains("still at the migration before it"));
    // Nothing of migration 2 remains; migration 1 stays applied.
    let half: bool = sqlx::query_scalar("SELECT to_regclass('half') IS NOT NULL")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(!half);
    assert_eq!(update::schema_version(&db).await.unwrap(), 1);
}

#[sqlx::test(migrations = false)]
async fn an_older_server_refuses_a_newer_database(db: PgPool) {
    let (newer, _) = migrator(&[
        ("0001_households.sql", HOUSEHOLDS),
        ("0002_more.sql", "CREATE TABLE more (id int);"),
    ])
    .await;
    update::run(&db, &newer, None).await.unwrap();
    let (older, _) = migrator(&[("0001_households.sql", HOUSEHOLDS)]).await;
    let err = update::run(&db, &older, None).await.unwrap_err();
    assert!(
        matches!(&err, UpdateError::Newer { unknown, .. } if unknown == &vec![2]),
        "{err}"
    );
    assert!(err.to_string().contains("newer Homy"));
}

#[sqlx::test(migrations = false)]
async fn an_edited_migration_is_refused(db: PgPool) {
    let (m, _) = migrator(&[("0001_households.sql", HOUSEHOLDS)]).await;
    update::run(&db, &m, None).await.unwrap();
    let (edited, _) = migrator(&[(
        "0001_households.sql",
        "CREATE TABLE households (id bigint primary key);",
    )])
    .await;
    let err = update::run(&db, &edited, None).await.unwrap_err();
    assert!(
        matches!(err, UpdateError::Edited { version: 1, .. }),
        "{err}"
    );
}

#[sqlx::test(migrations = false)]
async fn data_is_backed_up_before_new_migrations(db: PgPool) {
    let bin = fake_pg_dump(99);
    let backups = temp("backups");
    let (v1, _) = migrator(&[("0001_households.sql", HOUSEHOLDS)]).await;

    // A new database: nothing to lose, no backup.
    let o = update::run(&db, &v1, Some(&policy(&bin, &backups, 2, true)))
        .await
        .unwrap();
    assert!(o.backup.is_none());
    // Up to date: no backup either.
    sqlx::query("INSERT INTO households VALUES (1)")
        .execute(&db)
        .await
        .unwrap();
    let o = update::run(&db, &v1, Some(&policy(&bin, &backups, 2, true)))
        .await
        .unwrap();
    assert!(o.backup.is_none() && o.applied.is_empty());

    // Each update with data makes one; only the newest `keep` stay.
    let mut files = vec![("0001_households.sql", HOUSEHOLDS)];
    let names = ["0002_a.sql", "0003_b.sql", "0004_c.sql"];
    for (i, name) in names.iter().enumerate() {
        files.push((name, "SELECT 1;"));
        let (m, _) = migrator(&files).await;
        let o = update::run(&db, &m, Some(&policy(&bin, &backups, 2, true)))
            .await
            .unwrap();
        let path = o.backup.expect("a backup");
        assert!(
            path.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .ends_with(&format!("-{:04}-to-{:04}.dump", i + 1, i + 2)),
            "{}",
            path.display()
        );
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .starts_with("dump of")
        );
        // Names are stamped to the second.
        tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    }
    assert_eq!(update::backups(&backups).len(), 2);
}

#[sqlx::test(migrations = false)]
async fn a_backup_that_cant_be_made_stops_only_the_built_in_database(db: PgPool) {
    let backups = temp("backups");
    let (v1, _) = migrator(&[("0001_households.sql", HOUSEHOLDS)]).await;
    update::run(&db, &v1, None).await.unwrap();
    sqlx::query("INSERT INTO households VALUES (1)")
        .execute(&db)
        .await
        .unwrap();
    let (v2, _) = migrator(&[
        ("0001_households.sql", HOUSEHOLDS),
        ("0002_more.sql", "CREATE TABLE more (id int);"),
    ])
    .await;
    // pg_dump older than the server can't dump it.
    let old = fake_pg_dump(9);
    let err = update::run(&db, &v2, Some(&policy(&old, &backups, 5, true)))
        .await
        .unwrap_err();
    assert!(matches!(err, UpdateError::Backup(_)), "{err}");
    assert_eq!(update::schema_version(&db).await.unwrap(), 1);
    // External database: a warning, and the update goes on.
    let o = update::run(&db, &v2, Some(&policy(&old, &backups, 5, false)))
        .await
        .unwrap();
    assert_eq!(o.applied, vec![2]);
    assert!(o.backup.is_none());
}

#[sqlx::test(migrations = false)]
async fn one_server_migrates_at_a_time(db: PgPool) {
    let (m, _) = migrator(&[
        ("0001_households.sql", HOUSEHOLDS),
        (
            "0002_slow.sql",
            "SELECT pg_sleep(0.5); CREATE TABLE slow (id int);",
        ),
    ])
    .await;
    let (a, b) = tokio::join!(update::run(&db, &m, None), update::run(&db, &m, None));
    let (a, b) = (a.unwrap(), b.unwrap());
    // One applied everything, the other found nothing left to do.
    let mut applied = [a.applied.len(), b.applied.len()];
    applied.sort();
    assert_eq!(applied, [0, 2]);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn admins_see_the_version_and_database(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let admin = owner(&app).await;
    let sam = register(&app, "sam@example.com", None).await.json["token"]
        .as_str()
        .unwrap()
        .to_string();
    let r = send(&app, "GET", "/api/instance/about", Some(&sam), None).await;
    assert_eq!(r.status, 403);
    let r = send(&app, "GET", "/api/instance/about", Some(&admin), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(r.json["database"], "external");
    let latest = homy_db::update::latest(&homy_db::MIGRATOR);
    assert_eq!(r.json["schema_version"], latest);
    assert_eq!(r.json["latest_schema_version"], latest);
}
