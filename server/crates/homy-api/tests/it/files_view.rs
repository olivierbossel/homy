use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::io::{Cursor, Read};

pub(crate) async fn upload(
    app: &Router,
    token: &str,
    uri: &str,
    name: &str,
    bytes: &[u8],
    space: &str,
) -> Value {
    let b = "homyboundary";
    let ct = if name.ends_with(".png") {
        "image/png"
    } else {
        "text/plain"
    };
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\n{space}\r\n\
         --{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: {ct}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, 201, "{v:?}");
    v
}

pub(crate) async fn get_raw(app: &Router, token: &str, uri: &str) -> (u16, String, Vec<u8>) {
    let req = Request::get(uri)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    send_raw(app, req).await
}

pub(crate) async fn member(app: &Router, owner: &str, email: &str) -> String {
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(owner),
        Some(json!({ "role": "member" })),
    )
    .await;
    let r = register(app, email, inv.json["code"].as_str()).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["token"].as_str().unwrap().to_string()
}

pub(crate) fn names(v: &Value, key: &str) -> Vec<String> {
    v[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap().to_string())
        .collect()
}

pub(crate) fn zip_entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("a valid zip");
    let mut out = vec![];
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let mut data = vec![];
        f.read_to_end(&mut data).unwrap();
        out.push((f.name().expect("a UTF-8 name").to_string(), data));
    }
    out.sort();
    out
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn files_are_browsed_as_folders_and_zipped(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let ana = member(&app, &t, "ana@example.com").await;

    let report = upload(
        &app,
        &t,
        "/api/documents",
        "report.txt",
        b"family report",
        "family",
    )
    .await;
    upload(
        &app,
        &t,
        "/api/documents",
        "report.txt",
        b"second report",
        "family",
    )
    .await;
    upload(
        &app,
        &ana,
        "/api/documents",
        "diary.txt",
        b"dear diary",
        "mine",
    )
    .await;
    upload(&app, &t, "/api/inbox", "scan.txt", b"a scan", "family").await;
    drain(&state, 50).await;

    // A folder for the family documents.
    let folder = send(
        &app,
        "POST",
        "/api/folders",
        Some(&t),
        Some(json!({"name": "Taxes"})),
    )
    .await;
    assert_eq!(folder.status, 201, "{:?}", folder.json);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/documents/{}", report["id"].as_str().unwrap()),
        Some(&t),
        Some(json!({"folder_id": folder.json["id"], "title": "Tax 2026"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);

    // The owner sees Family, not Ana's private space.
    let root = send(&app, "GET", "/api/files/tree", Some(&t), None).await;
    assert_eq!(root.status, 200, "{:?}", root.json);
    assert_eq!(names(&root.json, "folders"), vec!["shared", "owner"]);
    let shared = send(&app, "GET", "/api/files/tree?path=shared", Some(&t), None).await;
    // Every space shows its apps, even empty, and its Files area.
    assert_eq!(
        names(&shared.json, "folders"),
        vec!["Photos", "Documents", "Files"]
    );
    let mine = send(&app, "GET", "/api/files/tree?path=owner", Some(&t), None).await;
    assert_eq!(
        names(&mine.json, "folders"),
        vec!["Photos", "Documents", "Files", "Inbox"]
    );
    let fam = send(
        &app,
        "GET",
        "/api/files/tree?path=shared/Documents",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(names(&fam.json, "folders"), vec!["Taxes"]);
    assert_eq!(names(&fam.json, "files"), vec!["report.txt"]);
    assert_eq!(fam.json["total_files"], 2);
    assert_eq!(fam.json["files"][0]["encrypted"], false);
    assert!(fam.json["files"][0]["storage"].is_null());
    let taxes = send(
        &app,
        "GET",
        "/api/files/tree?path=shared/Documents/Taxes",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(names(&taxes.json, "files"), vec!["Tax 2026.txt"]);

    // Ana sees Family and her own space.
    let root = send(&app, "GET", "/api/files/tree", Some(&ana), None).await;
    assert_eq!(names(&root.json, "folders"), vec!["shared", "ana"]);
    let r = send(
        &app,
        "GET",
        "/api/files/tree?path=ana/Documents",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "GET",
        "/api/files/tree?path=shared/../x",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 400);

    // One file, under its Files-view name; someone else's private file is not found.
    let file_id = taxes.json["files"][0]["id"].as_str().unwrap();
    let (s, _, body) = get_raw(&app, &t, &format!("/api/files/{file_id}/content")).await;
    assert_eq!((s, body.as_slice()), (200, &b"family report"[..]));
    let diary = send(
        &app,
        "GET",
        "/api/files/tree?path=ana/Documents",
        Some(&ana),
        None,
    )
    .await;
    let diary_id = diary.json["files"][0]["id"].as_str().unwrap();
    let (s, _, _) = get_raw(&app, &t, &format!("/api/files/{diary_id}/content")).await;
    assert_eq!(s, 404);

    // A folder as a ZIP, its names starting at the folder.
    let (s, headers, body) = get_raw(&app, &t, "/api/files/zip?path=shared/Documents").await;
    assert_eq!(s, 200, "{}", String::from_utf8_lossy(&body));
    assert_eq!(headers, "application/zip");
    assert_eq!(
        zip_entries(&body),
        vec![
            (
                "Documents/Taxes/Tax 2026.txt".to_string(),
                b"family report".to_vec()
            ),
            (
                "Documents/report.txt".to_string(),
                b"second report".to_vec()
            ),
        ]
    );
    // Everything: Ana's diary is in hers, not in the owner's.
    let (_, _, body) = get_raw(&app, &t, "/api/files/zip").await;
    let all: Vec<String> = zip_entries(&body).into_iter().map(|e| e.0).collect();
    assert_eq!(
        all,
        vec![
            "owner/Inbox/scan.txt",
            "shared/Documents/Taxes/Tax 2026.txt",
            "shared/Documents/report.txt",
        ]
    );
    let (_, _, body) = get_raw(&app, &ana, "/api/files/zip?path=ana").await;
    assert_eq!(
        zip_entries(&body),
        vec![(
            "ana/Documents/diary.txt".to_string(),
            b"dear diary".to_vec()
        )]
    );
    let (s, _, _) = get_raw(&app, &t, "/api/files/zip?path=shared/Photos").await;
    assert_eq!(s, 404);

    // A turned-off app leaves the tree; the Files area stays.
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(json!({"enabled": ["money"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let root = send(&app, "GET", "/api/files/tree", Some(&t), None).await;
    assert_eq!(names(&root.json, "folders"), vec!["shared", "owner"]);
    let shared = send(&app, "GET", "/api/files/tree?path=shared", Some(&t), None).await;
    assert_eq!(names(&shared.json, "folders"), vec!["Files"]);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn zip_decrypts_encrypted_files(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let r = send(
        &app,
        "PUT",
        "/api/storage/private-encryption",
        Some(&t),
        Some(json!({"enabled": true})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    upload(
        &app,
        &t,
        "/api/documents",
        "secret.txt",
        b"top secret",
        "mine",
    )
    .await;
    drain(&state, 50).await;

    let root = send(&app, "GET", "/api/files/tree", Some(&t), None).await;
    let space = root.json["folders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "owner")
        .unwrap()
        .clone();
    assert_eq!(space["encrypted"], true);
    let path = space["path"].as_str().unwrap();
    let (s, _, body) = get_raw(&app, &t, &format!("/api/files/zip?path={path}")).await;
    assert_eq!(s, 200);
    assert_eq!(
        zip_entries(&body),
        vec![(
            "owner/Documents/secret.txt".to_string(),
            b"top secret".to_vec()
        )]
    );
}

pub(crate) fn png() -> Vec<u8> {
    use image::{ImageBuffer, ImageEncoder, Rgb};
    let img: ImageBuffer<Rgb<u8>, _> = ImageBuffer::from_pixel(64, 48, Rgb([40, 120, 200]));
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&img, 64, 48, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

pub(crate) async fn post_raw(
    app: &Router,
    token: &str,
    uri: &str,
    body: Value,
) -> (u16, String, Vec<u8>) {
    let req = Request::post(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    send_raw(app, req).await
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn folders_say_what_they_are_and_who_may_change_them(db: PgPool) {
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

    // A space Mom edits and Dad only reads.
    let r = send(
        &app,
        "POST",
        "/api/spaces",
        Some(&mom),
        Some(json!({"name": "Parents", "members": [{"user_id": dad_id, "role": "read"}]})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let parents = r.json["id"].as_str().unwrap().to_string();
    upload(
        &app,
        &mom,
        "/api/documents",
        "will.txt",
        b"the will",
        &parents,
    )
    .await;
    upload(&app, &mom, "/api/documents", "plan.png", &png(), "mine").await;

    let r = send(&app, "GET", "/api/files/tree", Some(&dad), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let spaces = r.json["folders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "spaces")
        .expect("the shared spaces");
    assert_eq!(spaces["kind"], "spaces");
    assert_eq!(spaces["can_edit"], false);

    // A shared space opens (its folder is two segments: spaces/Parents).
    let r = send(&app, "GET", "/api/files/tree?path=spaces", Some(&dad), None).await;
    assert_eq!(names(&r.json, "folders"), vec!["Parents"]);
    assert_eq!(r.json["folders"][0]["kind"], "space");
    assert_eq!(r.json["folders"][0]["can_edit"], false);
    let docs = "/api/files/tree?path=spaces/Parents/Documents";
    let r = send(&app, "GET", docs, Some(&dad), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(names(&r.json, "files"), vec!["will.txt"]);
    assert_eq!(r.json["files"][0]["can_edit"], false);
    assert_eq!(r.json["files"][0]["has_thumb"], false);
    assert!(r.json["files"][0]["modified_at"].is_string());
    let r = send(&app, "GET", docs, Some(&mom), None).await;
    assert_eq!(r.json["files"][0]["can_edit"], true);
    let r = send(
        &app,
        "GET",
        "/api/files/tree?path=spaces/Parents",
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.json["folders"][0]["kind"], "app");

    // An image that isn't a photo gets a thumbnail; a text file and someone else's file don't.
    let me = send(&app, "GET", "/api/me", Some(&mom), None).await;
    let mine = me.json["user"]["name"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "GET",
        &format!("/api/files/tree?path={}/Documents", urlencoding(&mine)),
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let plan = r.json["files"][0].clone();
    assert_eq!(plan["has_thumb"], true);
    let thumb = format!("/api/files/{}/thumbnail", plan["id"].as_str().unwrap());
    let (status, ct, bytes) = get_raw(&app, &mom, &thumb).await;
    assert_eq!(status, 200);
    assert_eq!(ct, "image/jpeg");
    assert!(bytes.starts_with(&[0xFF, 0xD8]));
    let (status, _, _) = get_raw(&app, &dad, &thumb).await;
    assert_eq!(status, 404);

    // Several items as one ZIP, each starting at its own name.
    let (status, _, bytes) = post_raw(
        &app,
        &mom,
        "/api/files/zip",
        json!({"paths": ["spaces/Parents/Documents", format!("{mine}/Documents/plan.png")]}),
    )
    .await;
    assert_eq!(status, 200);
    let entries: Vec<String> = zip_entries(&bytes).into_iter().map(|(n, _)| n).collect();
    assert_eq!(entries, vec!["Documents/will.txt", "plan.png"]);
    // Nothing Dad can't see, and not the top.
    let (status, _, _) = post_raw(
        &app,
        &dad,
        "/api/files/zip",
        json!({"paths": [format!("{mine}/Documents/plan.png")]}),
    )
    .await;
    assert_eq!(status, 404);
    let (status, _, _) = post_raw(&app, &mom, "/api/files/zip", json!({"paths": [""]})).await;
    assert_eq!(status, 400);
}

pub(crate) fn urlencoding(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
