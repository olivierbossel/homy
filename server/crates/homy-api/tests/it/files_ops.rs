use crate::common;
use crate::files_view::{get_raw, names, png, upload, urlencoding, zip_entries};
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Upload into a Files folder; returns (status, body).
pub(crate) async fn put(
    app: &Router,
    token: &str,
    folder: &str,
    relative: &str,
    bytes: &[u8],
    conflict: &str,
) -> (u16, Value) {
    let b = "homyboundary";
    let name = relative.rsplit('/').next().unwrap();
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"path\"\r\n\r\n{folder}\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"relative\"\r\n\r\n{relative}\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"conflict\"\r\n\r\n{conflict}\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post("/api/files/upload")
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

async fn tree(app: &Router, token: &str, path: &str) -> Value {
    let r = send(
        app,
        "GET",
        &format!("/api/files/tree?path={}", urlencoding(path)),
        Some(token),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{path}: {:?}", r.json);
    r.json
}

async fn op(app: &Router, token: &str, uri: &str, body: Value) -> (u16, Value) {
    let r = send(app, "POST", uri, Some(token), Some(body)).await;
    (r.status, r.json)
}

fn to(v: &Value) -> String {
    v["done"][0]["to"].as_str().unwrap_or_default().to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_files_area_holds_folders_and_any_file(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let me = send(&app, "GET", "/api/me", Some(&mom), None).await;
    let mine = me.json["user"]["name"].as_str().unwrap().to_string();

    // Every space has an empty Files folder.
    let t = tree(&app, &mom, "shared").await;
    assert_eq!(names(&t, "folders"), vec!["Photos", "Documents", "Files"]);
    assert!(tree(&app, &mom, "shared/Files").await["can_edit"] == true);
    assert!(tree(&app, &mom, "shared").await["can_edit"] == false);

    // A folder, then files in it.
    let (s, v) = op(
        &app,
        &mom,
        "/api/files/folders",
        json!({"parent": "shared/Files", "name": "Plans"}),
    )
    .await;
    assert_eq!(s, 201, "{v:?}");
    assert_eq!(to(&v), "shared/Files/Plans");
    let (s, _) = op(
        &app,
        &mom,
        "/api/files/folders",
        json!({"parent": "shared/Files", "name": "plans"}),
    )
    .await;
    assert_eq!(s, 409);
    let t = tree(&app, &mom, "shared/Files").await;
    assert_eq!(t["folders"][0]["kind"], "folder");
    assert_eq!(t["folders"][0]["files"], 0);

    let (s, v) = put(
        &app,
        &mom,
        "shared/Files/Plans",
        "notes.txt",
        b"hello",
        "ask",
    )
    .await;
    assert_eq!(s, 201, "{v:?}");
    assert_eq!(v["to"], "shared/Files/Plans/notes.txt");
    let (s, _) = put(
        &app,
        &mom,
        "shared/Files/Plans",
        "notes.txt",
        b"again",
        "ask",
    )
    .await;
    assert_eq!(s, 409);
    let (_, v) = put(
        &app,
        &mom,
        "shared/Files/Plans",
        "notes.txt",
        b"again",
        "keep_both",
    )
    .await;
    assert_eq!(v["to"], "shared/Files/Plans/notes (2).txt");
    let (s, v) = put(&app, &mom, "shared/Files/Plans", "notes.txt", b"x", "skip").await;
    assert_eq!((s, v), (201, Value::Null));
    // A folder upload makes its folders.
    let (_, v) = put(
        &app,
        &mom,
        "shared/Files",
        "Trip/day 1/plan.md",
        b"# Day 1",
        "ask",
    )
    .await;
    assert_eq!(v["to"], "shared/Files/Trip/day 1/plan.md");
    let (_, v) = put(
        &app,
        &mom,
        "shared/Files",
        "Trip/day 1/map.txt",
        b"map",
        "ask",
    )
    .await;
    assert_eq!(v["to"], "shared/Files/Trip/day 1/map.txt");
    assert_eq!(
        names(&tree(&app, &mom, "shared/Files").await, "folders"),
        vec!["Plans", "Trip"]
    );

    // Rename.
    let (s, v) = op(
        &app,
        &mom,
        "/api/files/rename",
        json!({"path": "shared/Files/Plans/notes (2).txt", "name": "draft.txt"}),
    )
    .await;
    assert_eq!(s, 200, "{v:?}");
    assert_eq!(to(&v), "shared/Files/Plans/draft.txt");
    let (s, _) = op(
        &app,
        &mom,
        "/api/files/rename",
        json!({"path": "shared/Files/Plans/draft.txt", "name": "NOTES.txt"}),
    )
    .await;
    assert_eq!(s, 409);

    // A copy into Documents is a document; a move out of it is a plain file again.
    let (s, v) = op(
        &app,
        &mom,
        "/api/files/transfer",
        json!({"paths": ["shared/Files/Plans/notes.txt"], "target": "shared/Documents", "copy": true}),
    )
    .await;
    assert_eq!(s, 200, "{v:?}");
    assert_eq!(to(&v), "shared/Documents/notes.txt");
    assert!(v["done"][0]["from"].is_null());
    let docs = send(&app, "GET", "/api/documents", Some(&mom), None).await;
    assert_eq!(docs.json["items"][0]["title"], "notes", "{:?}", docs.json);
    assert_eq!(
        names(&tree(&app, &mom, "shared/Files/Plans").await, "files"),
        vec!["draft.txt", "notes.txt"]
    );
    let personal = format!("{mine}/Files");
    let (s, v) = op(
        &app,
        &mom,
        "/api/files/transfer",
        json!({"paths": ["shared/Documents/notes.txt"], "target": personal}),
    )
    .await;
    assert_eq!(s, 200, "{v:?}");
    assert_eq!(to(&v), format!("{mine}/Files/notes.txt"));
    assert_eq!(v["done"][0]["from"], "shared/Documents/notes.txt");
    let docs = send(&app, "GET", "/api/documents", Some(&mom), None).await;
    assert_eq!(docs.json["items"].as_array().unwrap().len(), 0);
    let (_, _, bytes) = get_raw(
        &app,
        &mom,
        &format!(
            "/api/files/{}/content",
            tree(&app, &mom, &personal).await["files"][0]["id"]
                .as_str()
                .unwrap()
        ),
    )
    .await;
    assert_eq!(bytes, b"hello");

    // Name clashes: ask lists them and does nothing.
    let (_, v) = op(
        &app,
        &mom,
        "/api/files/transfer",
        json!({"paths": [format!("{mine}/Files/notes.txt")], "target": "shared/Files/Plans", "copy": true}),
    )
    .await;
    assert_eq!(v["conflicts"], json!(["notes.txt"]));
    assert_eq!(v["done"], json!([]));
    let (_, v) = op(
        &app,
        &mom,
        "/api/files/transfer",
        json!({"paths": [format!("{mine}/Files/notes.txt")], "target": "shared/Files/Plans",
               "copy": true, "conflict": "keep_both"}),
    )
    .await;
    assert_eq!(to(&v), "shared/Files/Plans/notes (2).txt");
    let (_, v) = op(
        &app,
        &mom,
        "/api/files/transfer",
        json!({"paths": [format!("{mine}/Files/notes.txt")], "target": "shared/Files/Plans",
               "conflict": "replace"}),
    )
    .await;
    assert_eq!(v["done"][0]["from"], "shared/Files/Plans/notes.txt");
    assert_eq!(v["done"][0]["trash_ids"].as_array().unwrap().len(), 1);
    assert_eq!(v["done"][1]["to"], "shared/Files/Plans/notes.txt");
    // A folder can't go inside itself.
    let (s, _) = op(
        &app,
        &mom,
        "/api/files/transfer",
        json!({"paths": ["shared/Files/Trip"], "target": "shared/Files/Trip/day 1"}),
    )
    .await;
    assert_eq!(s, 400);
    // A folder moves with what it holds.
    let (_, v) = op(
        &app,
        &mom,
        "/api/files/transfer",
        json!({"paths": ["shared/Files/Trip"], "target": personal}),
    )
    .await;
    assert_eq!(to(&v), format!("{mine}/Files/Trip"));
    assert_eq!(
        names(
            &tree(&app, &mom, &format!("{mine}/Files/Trip/day 1")).await,
            "files"
        ),
        vec!["map.txt", "plan.md"]
    );
    // A Files folder copied into Documents becomes Documents folders.
    let (_, v) = op(
        &app,
        &mom,
        "/api/files/transfer",
        json!({"paths": [format!("{mine}/Files/Trip")], "target": "shared/Documents", "copy": true}),
    )
    .await;
    assert_eq!(to(&v), "shared/Documents/Trip");
    let t = tree(&app, &mom, "shared/Documents/Trip/day 1").await;
    assert_eq!(names(&t, "files"), vec!["map.txt", "plan.md"]);

    // ZIP files are made and unpacked in Files.
    let (s, v) = op(
        &app,
        &mom,
        "/api/files/compress",
        json!({"paths": [format!("{mine}/Files/Trip")], "target": personal, "name": "Trip"}),
    )
    .await;
    assert_eq!(s, 201, "{v:?}");
    assert_eq!(to(&v), format!("{mine}/Files/Trip.zip"));
    let zip = tree(&app, &mom, &personal).await["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "Trip.zip")
        .unwrap()
        .clone();
    let (_, _, bytes) = get_raw(
        &app,
        &mom,
        &format!("/api/files/{}/content", zip["id"].as_str().unwrap()),
    )
    .await;
    let mut entries: Vec<String> = zip_entries(&bytes).into_iter().map(|(n, _)| n).collect();
    entries.sort();
    assert_eq!(entries, vec!["Trip/day 1/map.txt", "Trip/day 1/plan.md"]);
    let (s, v) = op(
        &app,
        &mom,
        "/api/files/extract",
        json!({"path": format!("{mine}/Files/Trip.zip")}),
    )
    .await;
    assert_eq!(s, 201, "{v:?}");
    assert_eq!(to(&v), format!("{mine}/Files/Trip (2)"));
    let t = tree(&app, &mom, &format!("{mine}/Files/Trip (2)/Trip/day 1")).await;
    assert_eq!(names(&t, "files"), vec!["map.txt", "plan.md"]);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn photos_and_documents_follow_their_apps_and_come_back_from_the_trash(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let photo = upload(&app, &mom, "/api/photos", "beach.png", &png(), "family").await;
    let photo_id = photo["id"].as_str().unwrap().to_string();
    upload(
        &app,
        &mom,
        "/api/documents",
        "lease.txt",
        b"the lease",
        "family",
    )
    .await;

    // An album made in Files, and a photo moved in it.
    let (s, v) = op(
        &app,
        &mom,
        "/api/files/folders",
        json!({"parent": "shared/Photos", "name": "Trips"}),
    )
    .await;
    assert_eq!(s, 201, "{v:?}");
    let albums = send(&app, "GET", "/api/albums", Some(&mom), None).await;
    assert_eq!(albums.json[0]["name"], "Trips", "{:?}", albums.json);
    let t = tree(&app, &mom, "shared/Photos").await;
    let year = t["folders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["kind"] == "date")
        .unwrap()["name"]
        .as_str()
        .unwrap()
        .to_string();
    let month = tree(&app, &mom, &format!("shared/Photos/{year}")).await["folders"][0]["name"]
        .as_str()
        .unwrap()
        .to_string();
    let at = format!("shared/Photos/{year}/{month}/beach.png");
    let (s, v) = op(
        &app,
        &mom,
        "/api/files/transfer",
        json!({"paths": [at], "target": "shared/Photos/Trips"}),
    )
    .await;
    assert_eq!(s, 200, "{v:?}");
    assert_eq!(to(&v), "shared/Photos/Trips/beach.png");
    // Photos keep their names; text files don't go in Photos.
    let (s, _) = op(
        &app,
        &mom,
        "/api/files/rename",
        json!({"path": "shared/Photos/Trips/beach.png", "name": "sea.png"}),
    )
    .await;
    assert_eq!(s, 400);
    let (s, _) = op(
        &app,
        &mom,
        "/api/files/transfer",
        json!({"paths": ["shared/Documents/lease.txt"], "target": "shared/Photos/Trips", "copy": true}),
    )
    .await;
    assert_eq!(s, 400);
    // Albums don't leave Photos.
    let (s, _) = op(
        &app,
        &mom,
        "/api/files/transfer",
        json!({"paths": ["shared/Photos/Trips"], "target": "shared/Files"}),
    )
    .await;
    assert_eq!(s, 400);
    // A document renamed in Files changes its title.
    let (_, v) = op(
        &app,
        &mom,
        "/api/files/rename",
        json!({"path": "shared/Documents/lease.txt", "name": "Lease 2026.txt"}),
    )
    .await;
    assert_eq!(to(&v), "shared/Documents/Lease 2026.txt");
    let docs = send(&app, "GET", "/api/documents", Some(&mom), None).await;
    assert_eq!(docs.json["items"][0]["title"], "Lease 2026");

    // Deleting puts them in the Trash; Restore brings them back where they were.
    let (s, v) = op(
        &app,
        &mom,
        "/api/files/delete",
        json!({"paths": ["shared/Photos/Trips", "shared/Documents/Lease 2026.txt"]}),
    )
    .await;
    assert_eq!(s, 200, "{v:?}");
    let ids: Vec<Value> = v["done"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|d| d["trash_ids"].as_array().unwrap().clone())
        .collect();
    assert_eq!(ids.len(), 2);
    let r = send(
        &app,
        "GET",
        &format!("/api/photos/{photo_id}"),
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    assert_eq!(
        send(&app, "GET", "/api/albums", Some(&mom), None)
            .await
            .json,
        json!([])
    );
    let docs = send(&app, "GET", "/api/documents", Some(&mom), None).await;
    assert_eq!(docs.json["items"].as_array().unwrap().len(), 0);
    let trash = send(&app, "GET", "/api/files/trash", Some(&mom), None).await;
    let was: Vec<&str> = trash
        .json
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["was"].as_str().unwrap())
        .collect();
    assert_eq!(was.len(), 2, "{:?}", trash.json);
    assert!(was.contains(&"album") && was.contains(&"document"));
    // A trashed item isn't in Files, nor in the ZIP of its space.
    assert!(!names(&tree(&app, &mom, "shared/Photos").await, "folders").contains(&"Trips".into()));

    let (s, v) = op(&app, &mom, "/api/files/trash/restore", json!({"ids": ids})).await;
    assert_eq!(s, 200, "{v:?}");
    let albums = send(&app, "GET", "/api/albums", Some(&mom), None).await;
    assert_eq!(albums.json[0]["name"], "Trips");
    assert_eq!(albums.json[0]["photo_count"], 1);
    assert_eq!(
        names(&tree(&app, &mom, "shared/Photos/Trips").await, "files"),
        vec!["beach.png"]
    );
    let docs = send(&app, "GET", "/api/documents", Some(&mom), None).await;
    assert_eq!(docs.json["items"][0]["title"], "Lease 2026");
    let trash = send(&app, "GET", "/api/files/trash", Some(&mom), None).await;
    assert_eq!(trash.json, json!([]));

    // Purge and Empty delete for good.
    let (_, v) = op(
        &app,
        &mom,
        "/api/files/delete",
        json!({"paths": ["shared/Documents/Lease 2026.txt"]}),
    )
    .await;
    let id = v["done"][0]["trash_ids"][0].clone();
    let (s, _) = op(&app, &mom, "/api/files/trash/purge", json!({"ids": [id]})).await;
    assert_eq!(s, 204);
    let (s, _) = op(&app, &mom, "/api/files/trash/restore", json!({"ids": [id]})).await;
    assert_eq!(s, 404);
    op(
        &app,
        &mom,
        "/api/files/delete",
        json!({"paths": ["shared/Photos/Trips"]}),
    )
    .await;
    let r = send(&app, "DELETE", "/api/files/trash", Some(&mom), None).await;
    assert_eq!(r.status, 204);
    let trash = send(&app, "GET", "/api/files/trash", Some(&mom), None).await;
    assert_eq!(trash.json, json!([]));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn read_only_members_change_nothing(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&mom),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(&app, "dad@example.com", inv.json["code"].as_str()).await;
    let dad = r.json["token"].as_str().unwrap().to_string();
    let dad_id = r.json["user"]["id"].as_str().unwrap().to_string();
    let dad_name = r.json["user"]["name"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/spaces",
        Some(&mom),
        Some(json!({"name": "Parents", "members": [{"user_id": dad_id, "role": "read"}]})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    put(
        &app,
        &mom,
        "spaces/Parents/Files",
        "will.txt",
        b"the will",
        "ask",
    )
    .await;
    let (_, v) = op(
        &app,
        &mom,
        "/api/files/delete",
        json!({"paths": ["spaces/Parents/Files/will.txt"]}),
    )
    .await;
    let trashed = v["done"][0]["trash_ids"][0].clone();
    put(
        &app,
        &mom,
        "spaces/Parents/Files",
        "will.txt",
        b"the will",
        "ask",
    )
    .await;

    let t = tree(&app, &dad, "spaces/Parents/Files").await;
    assert_eq!(t["can_edit"], false);
    assert_eq!(t["files"][0]["can_edit"], false);
    let (s, _) = put(&app, &dad, "spaces/Parents/Files", "mine.txt", b"x", "ask").await;
    assert_eq!(s, 403);
    let (s, _) = op(
        &app,
        &dad,
        "/api/files/folders",
        json!({"parent": "spaces/Parents/Files", "name": "X"}),
    )
    .await;
    assert_eq!(s, 403);
    for (uri, body) in [
        (
            "/api/files/delete",
            json!({"paths": ["spaces/Parents/Files/will.txt"]}),
        ),
        (
            "/api/files/rename",
            json!({"path": "spaces/Parents/Files/will.txt", "name": "w.txt"}),
        ),
        (
            "/api/files/transfer",
            json!({"paths": ["spaces/Parents/Files/will.txt"], "target": format!("{dad_name}/Files")}),
        ),
    ] {
        let (s, v) = op(&app, &dad, uri, body).await;
        assert_eq!(s, 403, "{uri}: {v:?}");
    }
    // Copying out is reading.
    let (s, v) = op(
        &app,
        &dad,
        "/api/files/transfer",
        json!({"paths": ["spaces/Parents/Files/will.txt"], "target": format!("{dad_name}/Files"),
               "copy": true}),
    )
    .await;
    assert_eq!(s, 200, "{v:?}");
    // Mom's Trash isn't Dad's to restore.
    let trash = send(&app, "GET", "/api/files/trash", Some(&dad), None).await;
    assert_eq!(trash.json, json!([]));
    let (s, _) = op(
        &app,
        &dad,
        "/api/files/trash/restore",
        json!({"ids": [trashed]}),
    )
    .await;
    assert_eq!(s, 403);
    // Mom can.
    let (s, _) = op(
        &app,
        &mom,
        "/api/files/trash/restore",
        json!({"ids": [trashed]}),
    )
    .await;
    assert_eq!(s, 200);
}
