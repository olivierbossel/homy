//! Portable data: a member exports what is theirs and imports it into another household.
use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use futures::AsyncReadExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::BTreeMap;

fn items(v: &Value) -> Vec<Value> {
    v.get("items")
        .unwrap_or(v)
        .as_array()
        .cloned()
        .unwrap_or_default()
}

async fn invite(app: &Router, owner: &str, email: &str) -> (String, String) {
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(owner),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(app, email, inv.json["code"].as_str()).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    (
        r.json["token"].as_str().unwrap().to_string(),
        r.json["user"]["id"].as_str().unwrap().to_string(),
    )
}

async fn upload_doc(app: &Router, token: &str, name: &str, bytes: &[u8], space: &str) -> String {
    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\n{space}\r\n--{b}\r\n\
         Content-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: text/plain\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post("/api/documents")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, 201, "{v:?}");
    v["id"].as_str().unwrap().to_string()
}

async fn get_bytes(app: &Router, token: &str, uri: &str) -> (u16, Vec<u8>) {
    let req = Request::get(uri)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    (status, bytes)
}

/// Export the member's data and wait for the archive; returns the export.
async fn export(
    app: &Router,
    state: &homy_api::state::AppState,
    token: &str,
    scope: &str,
) -> Value {
    let r = send(
        app,
        "POST",
        "/api/portability/exports",
        Some(token),
        Some(json!({"scope": scope})),
    )
    .await;
    assert_eq!(r.status, 202, "{:?}", r.json);
    assert_eq!(r.json["status"], "queued");
    drain(state, 20).await;
    let r = send(app, "GET", "/api/portability/exports", Some(token), None).await;
    let e = items(&r.json).into_iter().next().expect("an export");
    assert_eq!(e["status"], "ready", "{e:?}");
    e
}

/// An export's download link.
fn link(e: &Value) -> String {
    format!(
        "/api/portability/exports/{}/download?key={}",
        e["id"].as_str().unwrap(),
        e["download_key"].as_str().unwrap()
    )
}

/// Every entry of an archive, by name.
async fn entries(zip: Vec<u8>) -> BTreeMap<String, Vec<u8>> {
    let reader = async_zip::base::read::mem::ZipFileReader::new(zip)
        .await
        .unwrap();
    let mut out = BTreeMap::new();
    for i in 0..reader.file().entries().len() {
        let name = reader.file().entries()[i]
            .filename()
            .as_str()
            .unwrap()
            .to_string();
        let mut buf = vec![];
        reader
            .reader_with_entry(i)
            .await
            .unwrap()
            .read_to_end(&mut buf)
            .await
            .unwrap();
        out.insert(name, buf);
    }
    out
}

/// Upload an archive with the resumable uploads and import it into `target`.
async fn import(
    app: &Router,
    state: &homy_api::state::AppState,
    token: &str,
    zip: &[u8],
    target: &str,
) -> Value {
    let sha = format!("{:x}", Sha256::digest(zip));
    let r = send(
        app,
        "POST",
        "/api/uploads",
        Some(token),
        Some(json!({"filename": "lea.homy", "size": zip.len(), "sha256": sha})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let up = r.json["id"].as_str().unwrap().to_string();
    let req = Request::put(format!("/api/uploads/{up}/rest"))
        .header("authorization", format!("Bearer {token}"))
        .header("upload-offset", "0")
        .header("content-type", "application/octet-stream")
        .body(Body::from(zip.to_vec()))
        .unwrap();
    let (status, _, body) = send_raw(app, req).await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let r = send(
        app,
        "POST",
        "/api/portability/imports",
        Some(token),
        Some(json!({"upload_id": up, "target": target})),
    )
    .await;
    assert_eq!(r.status, 202, "{:?}", r.json);
    drain(state, 50).await;
    let r = send(app, "GET", "/api/portability/imports", Some(token), None).await;
    items(&r.json).into_iter().next().expect("an import")
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn lea_moves_out_with_her_data(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let mom = owner(&app).await;
    let (lea, _) = invite(&app, &mom, "lea@example.com").await;
    // Dad makes "Mom and Léa" a shared space rather than everyone.
    invite(&app, &mom, "dad@example.com").await;
    let me = send(&app, "GET", "/api/me", Some(&mom), None).await;
    let mom_id = me.json["user"]["id"].as_str().unwrap().to_string();

    // Léa's own list with two items, a private document, a Family document she added, a list
    // she shares with Mom, and a private bill. Mom has a private list of her own.
    let r = send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&lea),
        Some(json!({"name": "Flat", "space": "mine"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let flat_id = r.json["id"].as_str().unwrap().to_string();
    for text in ["kettle", "lamp"] {
        let r = send(
            &app,
            "POST",
            &format!("/api/shopping/lists/{flat_id}/items"),
            Some(&lea),
            Some(json!({"text": text})),
        )
        .await;
        assert!(r.status < 300, "{:?}", r.json);
    }
    // Moving out: a section, a task for Léa with a sub-task, and a comment.
    let post = async |path: &str, body: Value| {
        let r = send(&app, "POST", path, Some(&lea), Some(body)).await;
        assert_eq!(r.status, 201, "{path}: {:?}", r.json);
        r.json
    };
    let id_of = |v: &Value| v["id"].as_str().unwrap().to_string();
    let moving = json!({"name": "Moving", "space": "mine"});
    let moving = id_of(&post("/api/todo/lists", moving).await);
    let url = format!("/api/todo/lists/{moving}");
    let before = id_of(&post(&format!("{url}/sections"), json!({"name": "Before"})).await);
    let me = send(&app, "GET", "/api/me", Some(&lea), None).await;
    let task = json!({"title": "Pack", "section_id": before, "due_date": "2030-05-01",
        "assignee_id": me.json["user"]["id"]});
    let pack = id_of(&post(&format!("{url}/tasks"), json!({"tasks": [task]})).await[0]);
    let part = json!({"tasks": [{"title": "Boxes", "parent_id": pack}]});
    post(&format!("{url}/tasks"), part).await;
    let comments = format!("/api/todo/tasks/{pack}/comments");
    post(&comments, json!({"body": "Ask Paul"})).await;
    let files = format!("/api/todo/tasks/{pack}/files");
    let (s, _) = crate::contacts::multipart(&app, &lea, &files, "plan.txt", b"the van").await;
    assert_eq!(s, 201);
    upload_doc(&app, &lea, "lease.txt", b"the lease of my flat", "mine").await;
    upload_doc(&app, &lea, "recipes.txt", b"grandma's recipes", "family").await;
    let r = send(
        &app,
        "POST",
        "/api/spaces/for",
        Some(&lea),
        Some(json!({"members": [mom_id]})),
    )
    .await;
    let shared = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "PATCH",
        &format!("/api/spaces/{shared}"),
        Some(&lea),
        Some(json!({"icon": "gift"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&lea),
        Some(json!({"name": "Gift for Dad", "space": shared})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["space_id"], json!(shared), "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/invoices",
        Some(&lea),
        Some(json!({"payee": "Landlord", "amount_minor": 90000, "space": "mine"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&mom),
        Some(json!({"name": "Mom's secret", "space": "mine"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);

    // Léa plans groceries in her own budget; Mom plans leisure in the Family's.
    let cats = send(&app, "GET", "/api/categories", Some(&lea), None).await;
    let cat = |key: &str| {
        items(&cats.json).iter().find(|c| c["key"] == key).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    for (t, key, space) in [(&lea, "groceries", "mine"), (&mom, "leisure", "family")] {
        let r = send(
            &app,
            "PUT",
            &format!("/api/budget/{}?space={space}", cat(key)),
            Some(t),
            Some(json!({"amount_minor": 40000})),
        )
        .await;
        assert_eq!(r.status, 204, "{:?}", r.json);
    }

    // Léa exports what is hers.
    let e = export(&app, &state, &lea, "mine").await;
    let id = e["id"].as_str().unwrap();
    assert!(e["size_bytes"].as_i64().unwrap() > 0);
    let url = link(&e);
    // The link needs its key.
    let guess = format!("/api/portability/exports/{id}/download?key=guess");
    assert_eq!(get_bytes(&app, &mom, &guess).await.0, 404);
    // Mom doesn't see Léa's exports.
    let r = send(&app, "GET", "/api/portability/exports", Some(&mom), None).await;
    assert!(items(&r.json).is_empty(), "{:?}", r.json);
    let (status, zip) = get_bytes(&app, &lea, &url).await;
    assert_eq!(status, 200);

    let files = entries(zip.clone()).await;
    let manifest: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    assert_eq!(manifest["format"], 1);
    assert_eq!(manifest["member"]["email"], "lea@example.com");
    assert_eq!(manifest["counts"]["shopping_lists"], 2, "{manifest:?}");
    assert_eq!(manifest["counts"]["shopping_items"], 2, "{manifest:?}");
    assert_eq!(manifest["counts"]["documents"], 2, "{manifest:?}");
    assert_eq!(manifest["counts"]["invoices"], 1, "{manifest:?}");
    assert_eq!(manifest["counts"]["budgets"], 1, "{manifest:?}");
    let text = String::from_utf8_lossy(&files["data/shopping_lists.ndjson"]).to_string();
    assert!(
        text.contains("Gift for Dad") && !text.contains("Mom's secret"),
        "{text}"
    );
    // No secrets, and nobody else's data.
    let all: String = files
        .iter()
        .filter(|(k, _)| !k.starts_with("files/"))
        .map(|(_, v)| String::from_utf8_lossy(v).to_string())
        .collect();
    assert!(!all.contains("password") && !all.contains("Mom's secret"));
    let blobs = files.keys().filter(|k| k.starts_with("files/")).count();
    // Two documents, and the file on her task.
    assert_eq!(blobs, 3, "{:?}", files.keys().collect::<Vec<_>>());

    // Léa starts her own household and brings it all in as Family.
    let r = register(&app, "lea.home@example.com", None).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let home = r.json["token"].as_str().unwrap().to_string();
    let done = import(&app, &state, &home, &zip, "family").await;
    assert_eq!(done["status"], "done", "{done:?}");
    assert_eq!(done["summary"]["imported"]["shopping_lists"], 2, "{done:?}");
    assert_eq!(done["summary"]["imported"]["documents"], 2, "{done:?}");

    // Her budget comes along, into the Family budget of her new household.
    let b = send(&app, "GET", "/api/budget?space=family", Some(&home), None).await;
    assert_eq!(b.json["planned_minor"], 40000, "{:?}", b.json);

    let r = send(&app, "GET", "/api/shopping/lists", Some(&home), None).await;
    let lists = items(&r.json);
    let names: Vec<&str> = lists.iter().map(|l| l["name"].as_str().unwrap()).collect();
    assert!(
        names.contains(&"Flat") && names.contains(&"Gift for Dad"),
        "{names:?}"
    );
    let flat = lists.iter().find(|l| l["name"] == "Flat").unwrap();
    // Her tasks come along in their section, given to nobody, and words are nobody's.
    let r = send(&app, "GET", "/api/todo/lists", Some(&home), None).await;
    let url = format!("/api/todo/lists/{}", r.json[0]["id"].as_str().unwrap());
    let moved = send(&app, "GET", &url, Some(&home), None).await.json;
    let task = |title: &str| {
        let all = moved["tasks"].as_array().unwrap();
        all.iter().find(|t| t["title"] == title).unwrap().clone()
    };
    let pack = task("Pack");
    assert_eq!(pack["section_id"], moved["sections"][0]["id"]);
    assert_eq!(
        (&pack["assignee_id"], &pack["due_date"]),
        (&json!(null), &json!("2030-05-01"))
    );
    assert_eq!(task("Boxes")["parent_id"], pack["id"]);
    let url = format!("/api/todo/tasks/{}", pack["id"].as_str().unwrap());
    let one = send(&app, "GET", &url, Some(&home), None).await.json;
    assert_eq!(one["comments"][0]["body"], "Ask Paul");
    assert_eq!(one["comments"][0]["author_id"], json!(null));
    assert_eq!(one["attachments"][0]["name"], "plan.txt");
    let file = one["attachments"][0]["id"].as_str().unwrap();
    let req = axum::http::Request::get(format!("/api/todo/files/{file}"))
        .header("authorization", format!("Bearer {home}"))
        .body(axum::body::Body::empty())
        .unwrap();
    assert_eq!(send_raw(&app, req).await.2, b"the van");
    // Every item has a new id.
    assert_ne!(flat["id"].as_str().unwrap(), flat_id);
    let fam = family_space(&app, &home).await;
    assert_eq!(flat["space_id"], fam);
    // The items follow their list.
    let r = send(
        &app,
        "GET",
        &format!("/api/shopping/lists/{}/items", flat["id"].as_str().unwrap()),
        Some(&home),
        None,
    )
    .await;
    assert_eq!(items(&r.json).len(), 2, "{:?}", r.json);
    // The shared list is in a new shared space with Léa alone, ready to share again.
    let gift = lists.iter().find(|l| l["name"] == "Gift for Dad").unwrap();
    let r = send(&app, "GET", "/api/spaces", Some(&home), None).await;
    let space = items(&r.json)
        .into_iter()
        .find(|s| s["id"] == gift["space_id"])
        .expect("the shared space");
    assert_eq!(space["kind"], "shared");
    assert_eq!(space["icon"], "gift", "its icon came along");
    assert_eq!(
        space["members"].as_array().map(|m| m.len()),
        Some(1),
        "{space:?}"
    );
    // The files came along, byte for byte.
    let r = send(&app, "GET", "/api/documents", Some(&home), None).await;
    let lease = items(&r.json)
        .into_iter()
        .find(|d| d["title"].as_str().unwrap_or_default().contains("lease"))
        .expect("the lease");
    let (status, bytes) = get_bytes(
        &app,
        &home,
        &format!("/api/documents/{}/file", lease["id"].as_str().unwrap()),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(bytes, b"the lease of my flat");
    let r = send(&app, "GET", "/api/invoices", Some(&home), None).await;
    assert_eq!(items(&r.json).len(), 1, "{:?}", r.json);

    // Nothing reached the first household: Mom has her own list, and Léa's under its space.
    let r = send(&app, "GET", "/api/shopping/lists", Some(&mom), None).await;
    assert_eq!(items(&r.json).len(), 1, "{:?}", r.json);

    // Léa deletes the export; it is gone.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/portability/exports/{id}"),
        Some(&lea),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    assert_eq!(get_bytes(&app, &lea, &url).await.0, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn imports_stay_within_the_quota_and_the_role(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    upload_doc(&app, &t, "big.txt", &vec![b'x'; 200_000], "mine").await;
    let e = export(&app, &state, &t, "mine").await;
    let (_, zip) = get_bytes(&app, &t, &link(&e)).await;

    // A member may import into their own space only.
    let (kid, _) = invite(&app, &t, "kid@example.com").await;
    let sha = format!("{:x}", Sha256::digest(&zip));
    let r = send(
        &app,
        "POST",
        "/api/uploads",
        Some(&kid),
        Some(json!({"filename": "a.homy", "size": zip.len(), "sha256": sha})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let up = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/portability/imports",
        Some(&kid),
        Some(json!({"upload_id": up, "target": "family"})),
    )
    .await;
    assert_eq!(r.status, 403, "{:?}", r.json);

    // A household too full for the files refuses the import, and nothing is half imported.
    let r = register(&app, "full@example.com", None).await;
    let other = r.json["token"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "PUT",
        "/api/households/current/quotas",
        Some(&other),
        Some(json!({"default_quota_bytes": 1000, "shared_quota_bytes": 1000})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let done = import(&app, &state, &other, &zip, "family").await;
    assert_eq!(done["status"], "failed", "{done:?}");
    assert!(
        done["error"].as_str().unwrap_or_default().contains("fit"),
        "{done:?}"
    );
    let r = send(&app, "GET", "/api/documents", Some(&other), None).await;
    assert!(items(&r.json).is_empty(), "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_owner_exports_what_a_former_member_left(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let (dad, dad_id) = invite(&app, &t, "dad@example.com").await;
    let r = send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&dad),
        Some(json!({"name": "Dad's tools", "space": "mine"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/households/current/members/{dad_id}"),
        Some(&t),
        None,
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    let r = send(
        &app,
        "GET",
        "/api/households/current/former-spaces",
        Some(&t),
        None,
    )
    .await;
    let space = items(&r.json)[0]["id"].as_str().unwrap().to_string();

    let url = format!("/api/households/current/former-spaces/{space}/export");
    let (member, _) = invite(&app, &t, "ana@example.com").await;
    assert_eq!(
        send(&app, "POST", &url, Some(&member), None).await.status,
        403
    );
    let r = send(&app, "POST", &url, Some(&t), None).await;
    assert_eq!(r.status, 202, "{:?}", r.json);
    drain(&state, 20).await;
    let r = send(&app, "GET", "/api/portability/exports", Some(&t), None).await;
    let e = &items(&r.json)[0];
    assert_eq!(e["status"], "ready", "{e:?}");
    let (status, zip) = get_bytes(&app, &t, &link(e)).await;
    assert_eq!(status, 200);
    let files = entries(zip).await;
    let text = String::from_utf8_lossy(&files["data/shopping_lists.ndjson"]).to_string();
    assert!(text.contains("Dad's tools"), "{text}");
}

/// Records of an external app leave with their member, and wait where the app isn't.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_records_of_an_external_app_travel(db: PgPool) {
    const APP: &str = "/api/external-apps/homy.meters";
    let (app, state) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let ok = async |method: &str, uri: &str, t: &str, body: Value| {
        let r = send(&app, method, uri, Some(t), Some(body)).await;
        assert!(r.status < 300, "{method} {uri}: {} {:?}", r.status, r.json);
        r.json
    };
    let open = async |t: &str| {
        let r = ok("POST", &format!("{APP}/open"), t, json!({})).await;
        r["token"].as_str().unwrap().to_string()
    };
    const READINGS: &str = "/api/ext/v1/records/readings";
    let add = async |token: &str, value: i64| {
        let data = json!({"meter": "Water", "value": value, "read_on": "2026-12-30"});
        ok("POST", READINGS, token, json!({"data": data})).await
    };
    let accept = json!({"permissions": ["todo:read", "todo:write"]});
    let t = owner(&app).await;
    ok("PUT", APP, &t, accept.clone()).await;
    let (lea, _) = invite(&app, &t, "lea@example.com").await;
    add(&open(&t).await, 1).await;
    let hers = open(&lea).await;
    add(&hers, 2).await;
    add(&hers, 3).await;

    let e = export(&app, &state, &lea, "everything").await;
    let (_, zip) = get_bytes(&app, &lea, &link(&e)).await;
    let inside = entries(zip.clone()).await;
    let records = String::from_utf8(inside["data/ext_records.ndjson"].clone()).unwrap();
    assert_eq!(records.lines().count(), 2, "not the owner's own: {records}");
    assert!(inside.contains_key("data/ext_apps.ndjson"));

    // Into a household that has the app: they are there at once, in her own space.
    let i = import(&app, &state, &t, &zip, "mine").await;
    assert_eq!(i["summary"]["imported"]["ext_records"], 2, "{i}");
    let all = ok("GET", READINGS, &open(&t).await, Value::Null).await;
    assert_eq!(all["total"], 3);

    // Into one that doesn't: nothing is installed, and they come with the app.
    let new = json!({"email": "new@example.com", "name": "New", "password": "correct horse battery",
        "household_name": "New"});
    let new = send(&app, "POST", "/api/auth/register", None, Some(new))
        .await
        .json;
    let new = new["token"].as_str().unwrap();
    let i = import(&app, &state, new, &zip, "mine").await;
    assert_eq!(i["summary"]["waiting"], 2, "{i}");
    let apps = ok("GET", "/api/external-apps", new, Value::Null).await;
    assert_eq!(apps[0]["installed"], false);
    // They leave again with an export made meanwhile.
    let e = export(&app, &state, new, "mine").await;
    assert_eq!(e["counts"]["ext_records"], 2, "{e}");
    ok("PUT", APP, new, accept).await;
    let all = ok("GET", READINGS, &open(new).await, Value::Null).await;
    assert_eq!(all["total"], 2);
}
