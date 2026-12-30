//! `homy-server backup` then `restore`: the database, the files and the server key come back.
//! Needs `pg_dump` and `pg_restore` (on the PATH or in `HOMY_PG_BIN`); skipped without them.

use crate::common;
use common::*;
use homy_api::backup;
use homy_db::tools::PgTools;
use sqlx::{ConnectOptions, PgPool};
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "homy-backup-{name}-{}",
        uuid::Uuid::now_v7().simple()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The URL of the test database `name`, with the credentials of `DATABASE_URL`.
fn url_of(db: &PgPool, name: &str) -> String {
    let mut u = db.connect_options().to_url_lossy();
    let base = std::env::var("DATABASE_URL").unwrap();
    let password = base
        .split_once("://")
        .and_then(|(_, r)| r.split('@').next())
        .and_then(|a| a.split_once(':'))
        .map(|(_, p)| p.to_string());
    if let Some(p) = password {
        let _ = u.set_password(Some(&p));
    }
    u.set_path(&format!("/{name}"));
    u.to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_backup_restores_into_a_new_installation(db: PgPool) {
    let server: i32 = sqlx::query_scalar("SELECT current_setting('server_version_num')::int")
        .fetch_one(&db)
        .await
        .unwrap();
    match PgTools::locate(None).dump_major().await {
        Ok(major) if major as i32 >= server / 10000 => {}
        _ => {
            eprintln!("skipped: no pg_dump as recent as the server (set HOMY_PG_BIN)");
            return;
        }
    }
    let (app, _) = test_app_with_state(db.clone(), &[]);
    let _owner = owner(&app).await;
    let households: i64 = sqlx::query_scalar("SELECT count(*) FROM households")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(households, 1);

    let source_name = db.connect_options().get_database().unwrap().to_string();
    let data = temp("data");
    std::fs::create_dir_all(data.join("files/h1")).unwrap();
    std::fs::write(data.join("files/h1/bill.pdf"), b"%PDF").unwrap();
    std::fs::write(data.join("secret.key"), b"key").unwrap();
    let source = test_config(&[
        ("DATABASE_URL", &url_of(&db, &source_name)),
        ("HOMY_DATA_DIR", data.to_str().unwrap()),
    ]);
    let archive = temp("out").join("homy.tar.gz");
    let manifest = backup::backup(&source, &archive).await.unwrap();
    assert_eq!(manifest.database, "external");
    assert_eq!(
        manifest.schema_version,
        homy_db::update::latest(&homy_db::MIGRATOR)
    );

    // It is listed, whole, and refused once cut.
    let listed = backup::list(archive.parent().unwrap()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        listed[0].version.as_deref(),
        Some(&*manifest.server_version)
    );
    backup::check(&source, &archive).await.unwrap();
    let cut = temp("cut").join("homy.tar.gz");
    let bytes = std::fs::read(&archive).unwrap();
    std::fs::write(&cut, &bytes[..bytes.len() / 2]).unwrap();
    assert!(backup::check(&source, &cut).await.is_err());

    // A second, empty installation.
    let target_name = format!("homy_restore_{}", uuid::Uuid::now_v7().simple());
    sqlx::query(&format!("CREATE DATABASE {target_name}"))
        .execute(&db)
        .await
        .unwrap();
    let data2 = temp("data2");
    std::fs::write(data2.join("stale.txt"), b"old").unwrap();
    let target = test_config(&[
        ("DATABASE_URL", &url_of(&db, &target_name)),
        ("HOMY_DATA_DIR", data2.to_str().unwrap()),
    ]);
    let restored = backup::restore(&target, &archive, false).await.unwrap();
    assert_eq!(
        std::fs::read(data2.join("files/h1/bill.pdf")).unwrap(),
        b"%PDF"
    );
    assert_eq!(std::fs::read(data2.join("secret.key")).unwrap(), b"key");
    let aside = restored.previous_files.expect("old files moved aside");
    assert!(aside.join("stale.txt").exists());

    let pool = homy_db::connect(&url_of(&db, &target_name)).await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM households")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    pool.close().await;

    // A database with data is only replaced on request.
    let err = backup::restore(&target, &archive, false).await.unwrap_err();
    assert!(err.to_string().contains("--replace"), "{err}");
    backup::restore(&target, &archive, true).await.unwrap();

    // An archive from deploy/backup.sh (Docker): db.dump, files.tar and env, no manifest.
    let docker = archive.parent().unwrap().join("homy-backup-docker.tar.gz");
    {
        let unpacked = archive.parent().unwrap().join("unpacked");
        std::fs::create_dir_all(&unpacked).unwrap();
        let mut t = tar::Archive::new(flate2::read::GzDecoder::new(
            std::fs::File::open(&archive).unwrap(),
        ));
        t.unpack(&unpacked).unwrap();
        std::fs::write(unpacked.join("env"), "POSTGRES_PASSWORD=x\n").unwrap();
        let gz = flate2::write::GzEncoder::new(
            std::fs::File::create(&docker).unwrap(),
            flate2::Compression::fast(),
        );
        let mut out = tar::Builder::new(gz);
        for name in ["db.dump", "files.tar", "env"] {
            out.append_path_with_name(unpacked.join(name), format!("./{name}"))
                .unwrap();
        }
        out.into_inner().unwrap().finish().unwrap();
    }
    std::fs::remove_file(data2.join("secret.key")).unwrap();
    let r = backup::restore(&target, &docker, true).await.unwrap();
    assert!(r.manifest.is_none());
    assert_eq!(std::fs::read(data2.join("secret.key")).unwrap(), b"key");

    // A pre-update backup (a bare dump) restores the database and leaves the files alone.
    let bare = archive.parent().unwrap().join("pre-update.dump");
    let source_target = homy_db::tools::Target::from_url(&url_of(&db, &source_name)).unwrap();
    PgTools::locate(None)
        .dump(&source_target, &bare)
        .await
        .unwrap();
    let r = backup::restore(&target, &bare, true).await.unwrap();
    assert!(r.previous_files.is_none());
    assert_eq!(
        std::fs::read(data2.join("files/h1/bill.pdf")).unwrap(),
        b"%PDF"
    );

    sqlx::query(&format!("DROP DATABASE {target_name} WITH (FORCE)"))
        .execute(&db)
        .await
        .unwrap();
    for d in [data, data2, archive.parent().unwrap().to_path_buf()] {
        let _ = std::fs::remove_dir_all(d);
    }
}
