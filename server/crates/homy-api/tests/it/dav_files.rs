use crate::common;
use crate::files_ops::put;
use crate::files_view::png;
use crate::guests::join;
use axum::{Router, body::Body, http::Request};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use common::*;
use serde_json::json;
use sqlx::PgPool;

/// An app password for `email`; returns the Basic header.
pub(crate) async fn basic(app: &Router, token: &str, email: &str) -> String {
    let r = send(
        app,
        "POST",
        "/api/files/app-passwords",
        Some(token),
        Some(json!({"name": "Laptop"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let secret = r.json["secret"].as_str().unwrap();
    format!("Basic {}", B64.encode(format!("{email}:{secret}")))
}

pub(crate) async fn dav(
    app: &Router,
    auth: &str,
    method: &str,
    uri: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> (u16, String) {
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", auth);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let (s, _, bytes) = send_raw(app, req.body(Body::from(body.to_vec())).unwrap()).await;
    (s, String::from_utf8_lossy(&bytes).into_owned())
}

/// The names a PROPFIND lists (displayname), in order.
fn listed(xml: &str) -> Vec<String> {
    xml.split("<D:displayname>")
        .skip(1)
        .map(|s| s.split("</D:displayname>").next().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_computer_mounts_files_and_changes_them(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let auth = basic(&app, &mom, "owner@example.com").await;

    let (s, _) = dav(
        &app,
        "Basic bm9wZTpub3Bl",
        "PROPFIND",
        "/dav/files/",
        &[],
        b"",
    )
    .await;
    assert_eq!(s, 401);
    let (s, xml) = dav(
        &app,
        &auth,
        "PROPFIND",
        "/dav/files/shared/",
        &[("depth", "1")],
        b"",
    )
    .await;
    assert_eq!(s, 207, "{xml}");
    assert_eq!(listed(&xml), vec!["shared", "Photos", "Documents", "Files"]);
    assert!(xml.contains("<D:collection/>"));
    let (s, _) = dav(&app, &auth, "PROPFIND", "/dav/files/shared/Nope/", &[], b"").await;
    assert_eq!(s, 404);

    // A folder, a file in it, saved twice: one file, the new content, nothing in the Trash.
    let (s, _) = dav(
        &app,
        &auth,
        "MKCOL",
        "/dav/files/shared/Files/Plans/",
        &[],
        b"",
    )
    .await;
    assert_eq!(s, 201);
    let (s, _) = dav(
        &app,
        &auth,
        "MKCOL",
        "/dav/files/shared/Files/Plans/",
        &[],
        b"",
    )
    .await;
    assert_eq!(s, 405);
    let (s, _) = dav(
        &app,
        &auth,
        "MKCOL",
        "/dav/files/shared/Files/No/Such/",
        &[],
        b"",
    )
    .await;
    assert_eq!(s, 409);
    let plan = "/dav/files/shared/Files/Plans/plan%20A.txt";
    let (s, _) = dav(&app, &auth, "PUT", plan, &[], b"first").await;
    assert_eq!(s, 201);
    let (s, _) = dav(&app, &auth, "PUT", plan, &[], b"second draft").await;
    assert_eq!(s, 204);
    let (s, body) = dav(&app, &auth, "GET", plan, &[], b"").await;
    assert_eq!((s, body.as_str()), (200, "second draft"));
    let (s, xml) = dav(&app, &auth, "PROPFIND", plan, &[("depth", "0")], b"").await;
    assert_eq!(s, 207);
    assert!(
        xml.contains("<D:getcontentlength>12</D:getcontentlength>"),
        "{xml}"
    );
    let trash = send(&app, "GET", "/api/files/trash", Some(&mom), None).await;
    assert_eq!(trash.json, json!([]));
    // Finder's clutter is never stored.
    let (s, _) = dav(
        &app,
        &auth,
        "PUT",
        "/dav/files/shared/Files/Plans/._plan%20A.txt",
        &[],
        b"x",
    )
    .await;
    assert_eq!(s, 201);
    let (s, _) = dav(
        &app,
        &auth,
        "PUT",
        "/dav/files/shared/Files/.DS_Store",
        &[],
        b"x",
    )
    .await;
    assert_eq!(s, 201);
    let (_, xml) = dav(
        &app,
        &auth,
        "PROPFIND",
        "/dav/files/shared/Files/Plans/",
        &[("depth", "1")],
        b"",
    )
    .await;
    assert_eq!(listed(&xml), vec!["Plans", "plan A.txt"]);

    // Renamed in place, copied into Documents (a document there), moved to another folder.
    let (s, _) = dav(
        &app,
        &auth,
        "MOVE",
        plan,
        &[(
            "destination",
            "http://localhost/dav/files/shared/Files/Plans/plan.txt",
        )],
        b"",
    )
    .await;
    assert_eq!(s, 201);
    let (s, _) = dav(
        &app,
        &auth,
        "COPY",
        "/dav/files/shared/Files/Plans/plan.txt",
        &[("destination", "/dav/files/shared/Documents/plan.txt")],
        b"",
    )
    .await;
    assert_eq!(s, 201);
    let docs = send(&app, "GET", "/api/documents", Some(&mom), None).await;
    assert_eq!(docs.json["items"].as_array().unwrap().len(), 1);
    let (s, _) = dav(
        &app,
        &auth,
        "MKCOL",
        "/dav/files/shared/Files/Old/",
        &[],
        b"",
    )
    .await;
    assert_eq!(s, 201);
    let (s, _) = dav(
        &app,
        &auth,
        "MOVE",
        "/dav/files/shared/Files/Plans/",
        &[("destination", "/dav/files/shared/Files/Old/Plans%202025/")],
        b"",
    )
    .await;
    assert_eq!(s, 201);
    let (_, xml) = dav(
        &app,
        &auth,
        "PROPFIND",
        "/dav/files/shared/Files/Old/",
        &[("depth", "1")],
        b"",
    )
    .await;
    assert_eq!(listed(&xml), vec!["Old", "Plans 2025"]);
    // Overwrite: F keeps what is there.
    put(&app, &mom, "shared/Files", "a.txt", b"a", "ask").await;
    put(&app, &mom, "shared/Files", "b.txt", b"b", "ask").await;
    let (s, _) = dav(
        &app,
        &auth,
        "COPY",
        "/dav/files/shared/Files/a.txt",
        &[
            ("destination", "/dav/files/shared/Files/b.txt"),
            ("overwrite", "F"),
        ],
        b"",
    )
    .await;
    assert_eq!(s, 412);
    let (s, _) = dav(
        &app,
        &auth,
        "COPY",
        "/dav/files/shared/Files/a.txt",
        &[("destination", "/dav/files/shared/Files/b.txt")],
        b"",
    )
    .await;
    assert_eq!(s, 204);
    let (_, body) = dav(
        &app,
        &auth,
        "GET",
        "/dav/files/shared/Files/b.txt",
        &[],
        b"",
    )
    .await;
    assert_eq!(body, "a");

    // A photo put in Photos is a photo; it can't be renamed.
    let (s, _) = dav(
        &app,
        &auth,
        "PUT",
        "/dav/files/shared/Photos/pic.png",
        &[],
        &png(),
    )
    .await;
    assert_eq!(s, 201);
    let photos = send(&app, "GET", "/api/photos", Some(&mom), None).await;
    assert_eq!(
        photos.json["items"].as_array().map(Vec::len),
        Some(1),
        "{:?}",
        photos.json
    );

    // Deleted: in the Trash. Locks are answered.
    let (s, _) = dav(
        &app,
        &auth,
        "DELETE",
        "/dav/files/shared/Files/Old/",
        &[],
        b"",
    )
    .await;
    assert_eq!(s, 204);
    let trash = send(&app, "GET", "/api/files/trash", Some(&mom), None).await;
    assert!(
        trash
            .json
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "Old")
    );
    let (s, xml) = dav(
        &app,
        &auth,
        "LOCK",
        "/dav/files/shared/Files/a.txt",
        &[],
        b"",
    )
    .await;
    assert_eq!(s, 200);
    assert!(xml.contains("opaquelocktoken:"));
    let (s, _) = dav(
        &app,
        &auth,
        "UNLOCK",
        "/dav/files/shared/Files/a.txt",
        &[],
        b"",
    )
    .await;
    assert_eq!(s, 204);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn webdav_keeps_each_members_access(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let (dad, dad_id) = join(&app, &mom, "dad@example.com", json!({"role": "member"})).await;
    let (guest, _) = join(
        &app,
        &mom,
        "gran@example.com",
        json!({"role": "member", "profile": "guest"}),
    )
    .await;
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
    put(&app, &mom, "owner/Files", "diary.txt", b"dear diary", "ask").await;

    let auth = basic(&app, &dad, "dad@example.com").await;
    let (s, body) = dav(
        &app,
        &auth,
        "GET",
        "/dav/files/spaces/Parents/Files/will.txt",
        &[],
        b"",
    )
    .await;
    assert_eq!((s, body.as_str()), (200, "the will"));
    let (s, _) = dav(
        &app,
        &auth,
        "PUT",
        "/dav/files/spaces/Parents/Files/new.txt",
        &[],
        b"x",
    )
    .await;
    assert_eq!(s, 403);
    let (s, _) = dav(
        &app,
        &auth,
        "DELETE",
        "/dav/files/spaces/Parents/Files/will.txt",
        &[],
        b"",
    )
    .await;
    assert_eq!(s, 403);
    let (s, _) = dav(
        &app,
        &auth,
        "GET",
        "/dav/files/owner/Files/diary.txt",
        &[],
        b"",
    )
    .await;
    assert_eq!(s, 404);
    let (_, xml) = dav(
        &app,
        &auth,
        "PROPFIND",
        "/dav/files/",
        &[("depth", "1")],
        b"",
    )
    .await;
    assert!(!listed(&xml).contains(&"owner".to_string()), "{xml}");

    let r = send(
        &app,
        "POST",
        "/api/files/app-passwords",
        Some(&guest),
        Some(json!({"name": "x"})),
    )
    .await;
    if r.status == 201 {
        let secret = r.json["secret"].as_str().unwrap();
        let g = format!("Basic {}", B64.encode(format!("gran@example.com:{secret}")));
        let (s, _) = dav(&app, &g, "PROPFIND", "/dav/files/", &[], b"").await;
        assert_eq!(s, 403);
    } else {
        assert_eq!(r.status, 403);
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_mounted_drive_lists_every_space(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let auth = basic(&app, &mom, "owner@example.com").await;
    // The top is laid out as on a storage, whatever spaces the member selected in the app.
    let (_, ana) = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let r = send(
        &app,
        "POST",
        "/api/spaces",
        Some(&mom),
        Some(json!({"name": "Parents", "members": [{"user_id": ana}]})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let only = json!({"selected": [r.json["id"]]});
    let r = send(&app, "PUT", "/api/spaces/view", Some(&mom), Some(only)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let top = [("depth", "1")];
    let (_, xml) = dav(&app, &auth, "PROPFIND", "/dav/files/", &top, b"").await;
    assert_eq!(listed(&xml), vec!["Homy", "shared", "owner", "spaces"]);
}
