use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::str::FromStr;

fn temp_root() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("homy-crypt-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

async fn upload(app: &Router, token: &str, filename: &str, text: &str, space: &str) -> String {
    let boundary = "homyboundary";
    let body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\n{space}\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: text/plain\r\n\r\n{text}\r\n--{boundary}--\r\n"
    );
    let req = Request::post("/api/documents")
        .header("authorization", format!("Bearer {token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(status, 201, "{v:?}");
    v["id"].as_str().unwrap().to_string()
}

async fn download(app: &Router, token: &str, id: &str) -> Vec<u8> {
    let req = Request::get(format!("/api/documents/{id}/file"))
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let (status, _, body) = send_raw(app, req).await;
    assert_eq!(status, 200);
    body
}

fn decrypt(key: &str, data: &[u8]) -> Vec<u8> {
    let identity = age::x25519::Identity::from_str(key).unwrap();
    age::decrypt(&identity, data).unwrap()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_encrypted_storage_keeps_only_age_files(db: PgPool) {
    let dir = temp_root();
    let roots = dir.display().to_string();
    let (app, state) = test_app_with_state(db, &[("HOMY_STORAGE_ROOTS", &roots)]);
    let t = owner(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/storage/locations",
        Some(&t),
        Some(json!({"name": "Vault", "encrypted": true,
                    "settings": {"kind": "folder", "path": roots}})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["encrypted"], true);
    let nas = r.json["id"].as_str().unwrap().to_string();
    send(
        &app,
        "PUT",
        "/api/storage/routes",
        Some(&t),
        Some(json!({"routes": [{"target": "default", "location_id": nas}]})),
    )
    .await;

    let id = upload(&app, &t, "lease.txt", "the secret lease", "family").await;
    drain(&state, 20).await;
    let file = dir.join("Homy/shared/Documents/lease.txt.age");
    let stored = std::fs::read(&file).unwrap();
    assert!(stored.starts_with(b"age-encryption.org/v1"));
    assert!(!String::from_utf8_lossy(&stored).contains("secret lease"));
    assert_eq!(download(&app, &t, &id).await, b"the secret lease");

    // The exported key opens the file without Homy, after the password.
    let r = send(
        &app,
        "POST",
        "/api/storage/keys/export",
        Some(&t),
        Some(json!({"location_id": nas, "password": "wrong"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "POST",
        "/api/storage/keys/export",
        Some(&t),
        Some(json!({"location_id": nas, "password": "correct horse battery"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let key = r.json["key"].as_str().unwrap();
    assert!(key.starts_with("AGE-SECRET-KEY-1"));
    assert!(r.json["recipient"].as_str().unwrap().starts_with("age1"));
    assert_eq!(decrypt(key, &stored), b"the secret lease");

    // Renames keep the .age name.
    send(
        &app,
        "PATCH",
        &format!("/api/documents/{id}"),
        Some(&t),
        Some(json!({"title": "Lease"})),
    )
    .await;
    drain(&state, 20).await;
    let names = |d: &std::path::Path| {
        let mut v: Vec<String> = std::fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    };
    let folder = dir.join("Homy/shared/Documents");
    assert_eq!(names(&folder), ["Lease.txt.age"]);
    let renamed = folder.join("Lease.txt.age");

    // Turning encryption off decrypts what is there.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/storage/locations/{nas}"),
        Some(&t),
        Some(json!({"encrypted": false})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    drain(&state, 20).await;
    assert!(!renamed.exists());
    assert_eq!(names(&folder), ["Lease.txt"]);
    assert_eq!(
        std::fs::read_to_string(dir.join("Homy/shared/Documents/Lease.txt")).unwrap(),
        "the secret lease"
    );
    assert_eq!(download(&app, &t, &id).await, b"the secret lease");
    std::fs::remove_dir_all(dir).unwrap();
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn private_spaces_are_encrypted_on_the_server(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let before = upload(&app, &t, "diary.txt", "dear diary", "mine").await;
    let family = upload(&app, &t, "menu.txt", "pasta", "family").await;
    drain(&state, 20).await;

    let stored = |id: String| {
        let db = db.clone();
        let state = state.clone();
        async move {
            let key: String = sqlx::query_scalar(
                "SELECT f.storage_key FROM files f JOIN documents d ON d.file_id = f.id
                 WHERE d.id = $1::uuid",
            )
            .bind(id)
            .fetch_one(&db)
            .await
            .unwrap();
            (key.clone(), state.storage.server().get(&key).await.unwrap())
        }
    };
    let (key, _) = stored(before.clone()).await;
    assert!(!key.ends_with(".age"));

    let r = send(
        &app,
        "PUT",
        "/api/storage/private-encryption",
        Some(&t),
        Some(json!({"enabled": true})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let overview = send(&app, "GET", "/api/storage", Some(&t), None).await;
    assert_eq!(overview.json["encrypt_private"], true);
    drain(&state, 20).await;

    // The private file that was there is encrypted now; the Family one isn't.
    let (key, bytes) = stored(before.clone()).await;
    assert!(key.ends_with(".age"), "{key}");
    assert!(bytes.starts_with(b"age-encryption.org/v1"));
    assert!(!stored(family.clone()).await.0.ends_with(".age"));
    assert_eq!(download(&app, &t, &before).await, b"dear diary");

    // New private files are never stored in the clear.
    let new = upload(&app, &t, "notes.txt", "private notes", "mine").await;
    let (key, bytes) = stored(new.clone()).await;
    assert!(key.ends_with(".age"));
    assert!(!String::from_utf8_lossy(&bytes).contains("private notes"));
    assert_eq!(download(&app, &t, &new).await, b"private notes");
    let r = send(
        &app,
        "POST",
        "/api/storage/keys/export",
        Some(&t),
        Some(json!({"password": "correct horse battery"})),
    )
    .await;
    assert_eq!(
        decrypt(r.json["key"].as_str().unwrap(), &bytes),
        b"private notes"
    );

    // Sharing it with the family decrypts it.
    send(
        &app,
        "PATCH",
        &format!("/api/documents/{new}"),
        Some(&t),
        Some(json!({"space": "family"})),
    )
    .await;
    drain(&state, 20).await;
    assert!(!stored(new.clone()).await.0.ends_with(".age"));

    // Turning it off decrypts the rest.
    send(
        &app,
        "PUT",
        "/api/storage/private-encryption",
        Some(&t),
        Some(json!({"enabled": false})),
    )
    .await;
    drain(&state, 20).await;
    let (key, bytes) = stored(before.clone()).await;
    assert!(!key.ends_with(".age"));
    assert_eq!(&bytes[..], b"dear diary");
}
