//! Changing a file's content: saves, conflicts, earlier versions, and who may.
use crate::common;
use crate::files_ops::put;
use crate::files_view::urlencoding;
use crate::guests::join;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// PUT new content; `base` is the file the change started from.
async fn save(
    app: &Router,
    token: &str,
    uri: &str,
    base: Option<&str>,
    bytes: &[u8],
) -> (u16, Value) {
    let b = "homyboundary";
    let mut body = Vec::new();
    if let Some(base) = base {
        body.extend_from_slice(
            format!("--{b}\r\nContent-Disposition: form-data; name=\"base\"\r\n\r\n{base}\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"x\"\r\n\
             Content-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::put(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn read(app: &Router, token: &str, uri: &str) -> (u16, String) {
    let req = Request::get(uri)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let (s, _, b) = send_raw(app, req).await;
    (s, String::from_utf8_lossy(&b).into_owned())
}

async fn document(app: &Router, t: &str, name: &str, space: &str, text: &str) -> Value {
    let b = "homyboundary";
    let body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\n{space}\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\r\n\
         {text}\r\n--{b}--\r\n"
    );
    let req = Request::post("/api/documents")
        .header("authorization", format!("Bearer {t}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(status, 201, "{v:?}");
    v
}

/// The file named `name` in a Files folder.
async fn entry(app: &Router, t: &str, folder: &str, name: &str) -> Value {
    let r = send(
        app,
        "GET",
        &format!("/api/files/tree?path={}", urlencoding(folder)),
        Some(t),
        None,
    )
    .await;
    r.json["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == name)
        .unwrap_or_else(|| panic!("{name} in {:?}", r.json))
        .clone()
}

async fn versions(app: &Router, t: &str, item: &str) -> Value {
    let r = send(app, "GET", &format!("{item}/versions"), Some(t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}

async fn files(db: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM files")
        .fetch_one(db)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_save_keeps_what_was_there(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    put(&app, &mom, "shared/Files", "note.md", b"one", "ask").await;
    let f = entry(&app, &mom, "shared/Files", "note.md").await;
    assert_eq!(f["mime"], "text/markdown");
    let item = format!("/api/files/items/{}", s(&f["item_id"]));
    let content = format!("{item}/content");

    let (st, two) = save(&app, &mom, &content, Some(s(&f["id"])), b"two").await;
    assert_eq!(st, 200, "{two:?}");
    let now = entry(&app, &mom, "shared/Files", "note.md").await;
    assert_eq!(now["id"], two["file_id"]);
    assert_eq!(now["item_id"], f["item_id"], "still the same item");
    assert_eq!(now["mime"], "text/markdown");

    // Someone who still has the first content open is told, and nothing is lost.
    let (st, v) = save(&app, &mom, &content, Some(s(&f["id"])), b"mine").await;
    assert_eq!((st, s(&v["error"]["code"])), (409, "changed"));
    // Nothing to keep when nothing changed.
    let (st, same) = save(&app, &mom, &content, Some(s(&two["file_id"])), b"two").await;
    assert_eq!((st, &same["file_id"]), (200, &two["file_id"]));

    let (st, _) = save(&app, &mom, &content, Some(s(&two["file_id"])), b"three").await;
    assert_eq!(st, 200);
    let v = versions(&app, &mom, &item).await;
    let earlier = v["earlier"].as_array().unwrap();
    assert_eq!(earlier.len(), 2);
    assert_eq!(earlier[0]["is_original"], false);
    assert_eq!(earlier[1]["is_original"], true);
    assert!(earlier[1]["saved_by"].is_string());
    let first = s(&earlier[1]["id"]).to_string();
    assert_eq!(
        read(&app, &mom, &format!("{item}/versions/{first}/content")).await,
        (200, "one".into())
    );

    // Back to the first; what it replaced is a version too.
    let r = send(
        &app,
        "POST",
        &format!("{item}/versions/{first}/restore"),
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let id = s(&r.json["file_id"]);
    assert_eq!(
        read(&app, &mom, &format!("/api/files/{id}/content"))
            .await
            .1,
        "one"
    );
    let v = versions(&app, &mom, &item).await;
    assert_eq!(v["earlier"].as_array().unwrap().len(), 3);
    assert_eq!(
        v["earlier"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["is_original"] == true)
            .count(),
        1
    );

    // Through the Trash and back, the versions stay; for good, everything goes.
    let trash = |app: Router, mom: String| async move {
        let r = send(
            &app,
            "POST",
            "/api/files/delete",
            Some(&mom),
            Some(json!({"paths": ["shared/Files/note.md"]})),
        )
        .await;
        r.json["done"][0]["trash_ids"].clone()
    };
    let ids = trash(app.clone(), mom.clone()).await;
    let r = send(&app, "GET", &format!("{item}/versions"), Some(&mom), None).await;
    assert_eq!(r.status, 404, "not from the Trash");
    let r = send(
        &app,
        "POST",
        "/api/files/trash/restore",
        Some(&mom),
        Some(json!({ "ids": ids })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(
        versions(&app, &mom, &item).await["earlier"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let ids = trash(app.clone(), mom.clone()).await;
    let r = send(
        &app,
        "POST",
        "/api/files/trash/purge",
        Some(&mom),
        Some(json!({ "ids": ids })),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    assert_eq!(files(&db).await, 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn old_versions_go_and_the_original_stays(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let mom = owner(&app).await;
    put(&app, &mom, "shared/Files", "a.txt", b"0", "ask").await;
    let f = entry(&app, &mom, "shared/Files", "a.txt").await;
    let item = format!("/api/files/items/{}", s(&f["item_id"]));
    for i in 1..=25 {
        let (st, v) = save(
            &app,
            &mom,
            &format!("{item}/content"),
            None,
            i.to_string().as_bytes(),
        )
        .await;
        assert_eq!(st, 200, "{v:?}");
    }
    let sweep = || homy_core::files_edit::sweep(&state.db, &state.storage);
    assert_eq!(sweep().await.unwrap(), 4);
    let v = versions(&app, &mom, &item).await;
    assert_eq!(v["earlier"].as_array().unwrap().len(), 21);
    sqlx::query("UPDATE file_versions SET replaced_at = now() - interval '91 days'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(sweep().await.unwrap(), 20);
    let v = versions(&app, &mom, &item).await;
    let left = v["earlier"].as_array().unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["is_original"], true);
    assert_eq!(
        read(
            &app,
            &mom,
            &format!("{item}/versions/{}/content", s(&left[0]["id"]))
        )
        .await
        .1,
        "0"
    );
    assert_eq!(files(&db).await, 2);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_edited_document_is_read_again(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let mom = owner(&app).await;
    let doc = document(&app, &mom, "plan.md", "family", "a word: girafe").await;
    drain(&state, 20).await;
    let uri = format!("/api/documents/{}", s(&doc["id"]));
    assert_eq!(doc["imported"], false);
    let (st, v) = save(
        &app,
        &mom,
        &format!("{uri}/file"),
        Some(s(&doc["file_id"])),
        b"another: elephant",
    )
    .await;
    assert_eq!(st, 200, "{v:?}");
    drain(&state, 20).await;
    for (q, n) in [("elephant", 1), ("girafe", 0)] {
        let r = send(
            &app,
            "GET",
            &format!("/api/documents?q={q}"),
            Some(&mom),
            None,
        )
        .await;
        assert_eq!(r.json["total"], n, "{q}");
    }
    let d = send(&app, "GET", &uri, Some(&mom), None).await.json;
    assert_eq!(d["file_id"], v["file_id"]);
    assert_eq!(d["title"], doc["title"]);

    // Its versions go with it.
    let r = send(&app, "DELETE", &uri, Some(&mom), None).await;
    assert_eq!(r.status, 204);
    assert_eq!(files(&db).await, 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn only_members_who_can_edit_the_space_save(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let (dad, dad_id) = join(&app, &mom, "dad@example.com", json!({"role": "member"})).await;
    let r = send(
        &app,
        "POST",
        "/api/spaces",
        Some(&mom),
        Some(json!({"name": "House", "members": [{"user_id": dad_id, "role": "read"}]})),
    )
    .await;
    let space = s(&r.json["id"]).to_string();
    let doc = document(&app, &mom, "rules.md", &space, "be kind").await;
    let uri = format!("/api/documents/{}", s(&doc["id"]));
    // Dad reads it (the file too), and changes nothing.
    assert_eq!(
        read(&app, &dad, &format!("{uri}/file")).await,
        (200, "be kind".into())
    );
    let (st, _) = save(&app, &dad, &format!("{uri}/file"), None, b"be loud").await;
    assert_eq!(st, 403);
    let r = send(&app, "GET", &format!("{uri}/versions"), Some(&dad), None).await;
    assert_eq!(r.status, 403);

    // A private one isn't there at all for him.
    let doc = document(&app, &mom, "diary.md", "mine", "dear diary").await;
    let uri = format!("/api/documents/{}", s(&doc["id"]));
    assert_eq!(
        save(&app, &dad, &format!("{uri}/file"), None, b"x").await.0,
        404
    );
    let me = send(&app, "GET", "/api/me", Some(&mom), None).await;
    let mine = format!("{}/Files", s(&me.json["user"]["name"]));
    put(&app, &mom, &mine, "secret.txt", b"mine", "ask").await;
    let f = entry(&app, &mom, &mine, "secret.txt").await;
    let item = format!("/api/files/items/{}", s(&f["item_id"]));
    assert_eq!(
        save(&app, &dad, &format!("{item}/content"), None, b"x")
            .await
            .0,
        404
    );

    // Documents off: its routes are gone.
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&mom),
        Some(json!({"enabled": ["photos"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(
        save(&app, &mom, &format!("{uri}/file"), None, b"x").await.0,
        404
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn on_a_connected_storage_the_file_keeps_its_name(db: PgPool) {
    let dir = std::env::temp_dir().join(format!("homy-versions-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    let root = dir.display().to_string();
    let (app, state) = test_app_with_state(db.clone(), &[("HOMY_STORAGE_ROOTS", &root)]);
    let mom = owner(&app).await;
    let nas = send(
        &app,
        "POST",
        "/api/storage/locations",
        Some(&mom),
        Some(json!({"name": "NAS", "settings": {"kind": "folder", "path": root}})),
    )
    .await;
    let r = send(
        &app,
        "PUT",
        "/api/storage/routes",
        Some(&mom),
        Some(json!({"routes": [
            {"target": "default", "location_id": nas.json["id"]},
            {"target": "documents", "location_id": nas.json["id"]}], "move_existing": false})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let doc = document(&app, &mom, "lease.txt", "family", "first").await;
    drain(&state, 30).await;
    let path = dir.join("Homy/shared/Documents/lease.txt");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "first");
    let uri = format!("/api/documents/{}", s(&doc["id"]));
    let (st, _) = save(&app, &mom, &format!("{uri}/file"), None, b"second").await;
    assert_eq!(st, 200);
    drain(&state, 30).await;
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
    assert!(!dir.join("Homy/shared/Documents/lease (2).txt").exists());
    let kept: Vec<_> = std::fs::read_dir(dir.join("Homy/.homy/versions"))
        .unwrap()
        .collect();
    assert_eq!(kept.len(), 1);
    let v = versions(&app, &mom, &uri).await;
    let first = s(&v["earlier"][0]["id"]);
    assert_eq!(
        read(&app, &mom, &format!("{uri}/versions/{first}/content"))
            .await
            .1,
        "first"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn versions_move_with_their_file(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let mom = owner(&app).await;
    let doc = document(&app, &mom, "menu.txt", "family", "pasta").await;
    let uri = format!("/api/documents/{}", s(&doc["id"]));
    save(&app, &mom, &format!("{uri}/file"), None, b"pizza").await;
    let r = send(
        &app,
        "PUT",
        "/api/storage/private-encryption",
        Some(&mom),
        Some(json!({"enabled": true})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    // To her own space: the earlier version follows, and is encrypted too.
    let r = send(
        &app,
        "PATCH",
        &uri,
        Some(&mom),
        Some(json!({"space": "mine"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    drain(&state, 30).await;
    let (spaces, plain): (i64, i64) = sqlx::query_as(
        "SELECT count(DISTINCT space_id), count(*) FILTER (WHERE identity_id IS NULL) FROM files",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!((spaces, plain), (1, 0));
    let v = versions(&app, &mom, &uri).await;
    let first = s(&v["earlier"][0]["id"]);
    assert_eq!(
        read(&app, &mom, &format!("{uri}/versions/{first}/content"))
            .await
            .1,
        "pasta"
    );

    // To the Trash and back as a document.
    let path = {
        let me = send(&app, "GET", "/api/me", Some(&mom), None).await;
        format!("{}/Documents/menu.txt", s(&me.json["user"]["name"]))
    };
    let r = send(
        &app,
        "POST",
        "/api/files/delete",
        Some(&mom),
        Some(json!({ "paths": [path] })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/files/trash/restore",
        Some(&mom),
        Some(json!({"ids": r.json["done"][0]["trash_ids"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let list = send(&app, "GET", "/api/documents", Some(&mom), None).await;
    let uri = format!("/api/documents/{}", s(&list.json["items"][0]["id"]));
    let v = versions(&app, &mom, &uri).await;
    assert_eq!(v["earlier"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_computer_saving_again_and_again_makes_one_version(db: PgPool) {
    use crate::dav_files::{basic, dav};
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let me = send(&app, "GET", "/api/me", Some(&mom), None).await;
    let auth = basic(&app, &mom, s(&me.json["user"]["email"])).await;
    let uri = "/dav/files/shared/Files/plan.txt";
    for text in ["v1", "v2", "v3", "v4"] {
        let (st, _) = dav(&app, &auth, "PUT", uri, &[], text.as_bytes()).await;
        assert!(st < 300);
    }
    let f = entry(&app, &mom, "shared/Files", "plan.txt").await;
    let item = format!("/api/files/items/{}", s(&f["item_id"]));
    let v = versions(&app, &mom, &item).await;
    let earlier = v["earlier"].as_array().unwrap();
    assert_eq!(earlier.len(), 1);
    assert_eq!(earlier[0]["is_original"], true);
    assert_eq!(files(&db).await, 2);
}
