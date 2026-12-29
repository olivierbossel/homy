//! Links to documents and folders of Documents, links that let visitors change files, and links sent
//! by email.

use crate::common;
use crate::files_view::{get_raw, member, png};
use axum::{
    Router,
    body::Body,
    http::{Method, Request},
};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn form(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    fields: &[(&str, &str)],
    (name, mime, bytes): (&str, &str, &[u8]),
) -> (u16, Value) {
    let b = "homyboundary";
    let mut body = Vec::new();
    for (k, v) in fields {
        let part = format!("--{b}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n");
        body.extend(part.as_bytes());
    }
    let head = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: {mime}\r\n\r\n"
    );
    body.extend(head.as_bytes());
    body.extend(bytes);
    body.extend(format!("\r\n--{b}--\r\n").as_bytes());
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", format!("multipart/form-data; boundary={b}"));
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let (status, _, bytes) = send_raw(app, req.body(Body::from(body)).unwrap()).await;
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

async fn call(app: &Router, method: &str, uri: &str, t: Option<&str>, body: Value) -> (u16, Value) {
    let body = (!body.is_null()).then_some(body);
    let r = send(app, method, uri, t, body).await;
    (r.status, r.json)
}

async fn get(app: &Router, t: &str, uri: &str) -> Value {
    let (s, v) = call(app, "GET", uri, Some(t), Value::Null).await;
    assert_eq!(s, 200, "{uri}: {v:?}");
    v
}

async fn folder(app: &Router, t: &str, name: &str, parent: Option<&Value>) -> Value {
    let body = json!({"name": name, "parent_id": parent.map(|p| &p["id"]), "space": "family"});
    let (s, f) = call(app, "POST", "/api/folders", Some(t), body).await;
    assert_eq!(s, 201, "{f:?}");
    f
}

async fn document(app: &Router, t: &str, name: &str, folder: Option<&Value>, text: &[u8]) -> Value {
    let id = folder.map(|f| f["id"].as_str().unwrap().to_string());
    let mut fields = vec![("space", "family")];
    if let Some(id) = &id {
        fields.push(("folder_id", id));
    }
    let file = (name, "text/plain", text);
    let (s, d) = form(app, Method::POST, "/api/documents", Some(t), &fields, file).await;
    assert_eq!(s, 201, "{d:?}");
    d
}

async fn link(app: &Router, t: &str, body: Value) -> Value {
    let (s, l) = call(app, "POST", "/api/files/shares", Some(t), body).await;
    assert_eq!(s, 201, "{l:?}");
    l
}

fn at(link: &Value, rest: &str) -> String {
    format!("/api/s/{}{rest}", link["token"].as_str().unwrap())
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_document_and_a_folder_open_by_link(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let house = folder(&app, &mom, "House", None).await;
    let lease = document(&app, &mom, "lease.txt", Some(&house), b"the lease").await;
    document(&app, &mom, "secret.txt", None, b"no").await;

    let one = link(&app, &mom, json!({"document_id": lease["id"]})).await;
    assert_eq!(one["document_id"], lease["id"]);
    assert_eq!(one["allow_edit"], false);
    let all = link(
        &app,
        &mom,
        json!({"folder_id": house["id"], "name": "For the notary"}),
    )
    .await;
    assert_eq!(all["folder_id"], house["id"]);
    assert_eq!(all["item_name"], "House");

    // Each item lists its own links.
    for (query, id) in [
        (
            format!("document_id={}", lease["id"].as_str().unwrap()),
            &one,
        ),
        (format!("folder_id={}", house["id"].as_str().unwrap()), &all),
    ] {
        let l = get(&app, &mom, &format!("/api/files/shares?{query}")).await;
        assert_eq!(l.as_array().unwrap().len(), 1, "{l:?}");
        assert_eq!(l[0]["id"], id["id"]);
    }

    let (_, info) = call(&app, "GET", &at(&one, ""), None, Value::Null).await;
    assert_eq!(info["file"]["name"], "lease.txt");
    let (_, info) = call(&app, "GET", &at(&all, ""), None, Value::Null).await;
    assert_eq!(info["name"], "For the notary");
    assert_eq!(info["allow_edit"], false);
    let (_, tree) = call(&app, "GET", &at(&all, "/tree"), None, Value::Null).await;
    assert_eq!(tree["files"].as_array().unwrap().len(), 1);

    // Someone who doesn't see it can't share it.
    let dad = member(&app, &mom, "dad@example.com").await;
    let mine = {
        let file = ("mine.txt", "text/plain", b"mine".as_slice());
        let fields = [("space", "mine")];
        form(
            &app,
            Method::POST,
            "/api/documents",
            Some(&mom),
            &fields,
            file,
        )
        .await
    };
    let body = json!({"document_id": mine.1["id"]});
    let (s, _) = call(&app, "POST", "/api/files/shares", Some(&dad), body).await;
    assert_eq!(s, 404);

    // A link that only shows changes nothing.
    let file = ("lease.txt", "text/plain", b"changed".as_slice());
    let (s, _) = form(&app, Method::PUT, &at(&one, "/content"), None, &[], file).await;
    assert_eq!(s, 403);
    let (s, _) = form(&app, Method::POST, &at(&all, "/files"), None, &[], file).await;
    assert_eq!(s, 403);
    let lease_path = at(&all, "/content?path=lease.txt");
    let (s, _) = call(&app, "DELETE", &lease_path, None, Value::Null).await;
    assert_eq!(s, 403);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn visitors_change_what_the_link_lets_them(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let house = folder(&app, &mom, "House", None).await;
    let works = folder(&app, &mom, "Works", Some(&house)).await;
    let lease = document(&app, &mom, "lease.txt", Some(&house), b"the lease").await;
    document(&app, &mom, "quote.txt", Some(&works), b"a quote").await;
    document(&app, &mom, "secret.txt", None, b"no").await;
    let all = link(
        &app,
        &mom,
        json!({"folder_id": house["id"], "allow_edit": true, "password": "cake"}),
    )
    .await;
    assert_eq!(all["allow_edit"], true);

    // Nothing before the password.
    let text = |b: &'static [u8]| ("new.txt", "text/plain", b);
    let uri = at(&all, "/content?path=lease.txt");
    let (s, _) = form(&app, Method::PUT, &uri, None, &[], text(b"x")).await;
    assert_eq!(s, 401);
    let (_, info) = call(&app, "GET", &at(&all, ""), None, Value::Null).await;
    assert_eq!(info["name"], "", "while locked, not even its name");
    let (s, g) = call(
        &app,
        "POST",
        &at(&all, "/unlock"),
        None,
        json!({"password": "cake"}),
    )
    .await;
    assert_eq!(s, 200);
    let grant = g["grant"].as_str().unwrap();
    let on = |rest: &str, path: &str| {
        let path = crate::files_view::urlencoding(path);
        at(&all, &format!("{rest}?grant={grant}&path={path}"))
    };

    // Save: an earlier version is kept, and a stale base is refused.
    let (_, tree) = call(&app, "GET", &on("/tree", ""), None, Value::Null).await;
    let base = tree["files"][0]["file_id"].as_str().unwrap();
    let uri = on("/content", "lease.txt");
    let (s, saved) = form(
        &app,
        Method::PUT,
        &uri,
        None,
        &[("base", base)],
        text(b"signed"),
    )
    .await;
    assert_eq!(s, 200, "{saved:?}");
    let (s, e) = form(
        &app,
        Method::PUT,
        &uri,
        None,
        &[("base", base)],
        text(b"late"),
    )
    .await;
    assert_eq!((s, &e["error"]["code"]), (409, &json!("changed")));
    let (_, _, bytes) = get_raw(&app, "", &uri).await;
    assert_eq!(bytes, b"signed");
    let id = lease["id"].as_str().unwrap();
    let versions = get(&app, &mom, &format!("/api/documents/{id}/versions")).await;
    assert_eq!(versions["earlier"].as_array().unwrap().len(), 1);

    // Add in a folder below; a name already there gets a number.
    let uri = on("/files", "Works");
    let file = ("quote.txt", "text/plain", b"another".as_slice());
    let (s, added) = form(&app, Method::POST, &uri, None, &[], file).await;
    assert_eq!(s, 201, "{added:?}");
    let path = added["path"].as_str().unwrap();
    assert!(
        path.starts_with("Works/quote") && path != "Works/quote.txt",
        "{path}"
    );
    // A path in the name makes no folders, and nothing goes outside.
    let up = ("../out.txt", "text/plain", b"x".as_slice());
    let (s, added) = form(&app, Method::POST, &on("/files", ""), None, &[], up).await;
    assert!(s == 400 || added["path"] == "out.txt", "{s} {added:?}");
    let (s, _) = form(&app, Method::POST, &on("/files", ".."), None, &[], file).await;
    assert!(s == 400 || s == 404);

    // Rename and delete, inside only. What is deleted waits in the Trash.
    let body = json!({"name": "offer.txt"});
    let uri = on("/rename", "Works/quote.txt");
    let (s, e) = call(&app, "POST", &uri, None, body.clone()).await;
    assert_eq!(s, 204, "{e:?}");
    for bad in ["../secret.txt", "", "Works"] {
        let (s, _) = call(&app, "DELETE", &on("/content", bad), None, Value::Null).await;
        assert!(s == 400 || s == 404, "{bad}: {s}");
        let (s, _) = call(&app, "POST", &on("/rename", bad), None, body.clone()).await;
        assert!(s == 400 || s == 404, "{bad}: {s}");
    }
    let uri = on("/content", "Works/offer.txt");
    let (s, e) = call(&app, "DELETE", &uri, None, Value::Null).await;
    assert_eq!(s, 204, "{e:?}");
    let trash = get(&app, &mom, "/api/files/trash").await;
    assert_eq!(trash.as_array().unwrap().len(), 1, "{trash:?}");

    // Turned off again, it only shows, at the same address.
    let uri = format!("/api/files/shares/{}", all["id"].as_str().unwrap());
    let (s, l) = call(
        &app,
        "PATCH",
        &uri,
        Some(&mom),
        json!({"allow_edit": false}),
    )
    .await;
    assert_eq!((s, &l["token"]), (200, &all["token"]));
    let uri = on("/content", "lease.txt");
    let (s, _) = form(&app, Method::PUT, &uri, None, &[], text(b"x")).await;
    assert_eq!(s, 403);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_link_to_one_file_edits_it_and_no_more(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let lease = document(&app, &mom, "lease.txt", None, b"the lease").await;
    let one = link(
        &app,
        &mom,
        json!({"document_id": lease["id"], "allow_edit": true}),
    )
    .await;
    let file = ("x.txt", "text/plain", b"signed".as_slice());
    let (s, _) = form(&app, Method::PUT, &at(&one, "/content"), None, &[], file).await;
    assert_eq!(s, 200);
    let (s, _) = call(&app, "DELETE", &at(&one, "/content"), None, Value::Null).await;
    assert_eq!(s, 403);
    let (s, _) = call(
        &app,
        "POST",
        &at(&one, "/rename"),
        None,
        json!({"name": "y.txt"}),
    )
    .await;
    assert_eq!(s, 403);
    let (s, _) = form(&app, Method::POST, &at(&one, "/files"), None, &[], file).await;
    assert_eq!(s, 404);

    // A picture is edited in place.
    let png = png();
    let shot = ("roof.png", "image/png", png.as_slice());
    let fields = [("space", "family")];
    let (_, d) = form(
        &app,
        Method::POST,
        "/api/documents",
        Some(&mom),
        &fields,
        shot,
    )
    .await;
    let pic = link(
        &app,
        &mom,
        json!({"document_id": d["id"], "allow_edit": true}),
    )
    .await;
    let turn = json!({"edit": {"turns": 1}});
    let (s, r) = call(&app, "POST", &at(&pic, "/picture"), None, turn).await;
    assert_eq!(s, 200, "{r:?}");
    let copy = json!({"edit": {"turns": 1}, "copy_as": "b.png"});
    let (s, _) = call(&app, "POST", &at(&pic, "/picture"), None, copy).await;
    assert_eq!(s, 400);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_link_never_does_more_than_its_creator(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let dad = member(&app, &mom, "dad@example.com").await;
    let me = get(&app, &dad, "/api/me").await["user"]["id"].clone();
    // A space Dad only reads.
    let body = json!({"name": "Readers", "members": [{"user_id": me, "role": "read"}]});
    let (s, space) = call(&app, "POST", "/api/spaces", Some(&mom), body).await;
    assert_eq!(s, 201, "{space:?}");
    let id = space["id"].as_str().unwrap();
    let file = ("rules.txt", "text/plain", b"rules".as_slice());
    let fields = [("space", id)];
    let (s, d) = form(
        &app,
        Method::POST,
        "/api/documents",
        Some(&mom),
        &fields,
        file,
    )
    .await;
    assert_eq!(s, 201, "{d:?}");
    let body = json!({"document_id": d["id"], "allow_edit": true});
    let (s, _) = call(&app, "POST", "/api/files/shares", Some(&dad), body).await;
    assert_eq!(s, 400);
    let shown = link(&app, &dad, json!({"document_id": d["id"]})).await;
    let uri = format!("/api/files/shares/{}", shown["id"].as_str().unwrap());
    let (s, _) = call(&app, "PATCH", &uri, Some(&dad), json!({"allow_edit": true})).await;
    assert_eq!(s, 400);
    // Allowed once and not any more: checked on each request.
    sqlx::query("UPDATE file_shares SET allow_edit = true")
        .execute(&db)
        .await
        .unwrap();
    let (s, _) = form(&app, Method::PUT, &at(&shown, "/content"), None, &[], file).await;
    assert_eq!(s, 403);
    let (_, info) = call(&app, "GET", &at(&shown, ""), None, Value::Null).await;
    assert_eq!(info["allow_edit"], false);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn links_are_sent_by_email(db: PgPool) {
    let smtp = fake_smtp::start().await;
    let mut env = smtp.env().to_vec();
    env.push(("HOMY_PUBLIC_URL", "https://homy.example.ch"));
    let (app, _) = test_app_with_state(db.clone(), &env);
    let mom = owner(&app).await;
    let ways = get(&app, &mom, "/api/shares/ways").await;
    assert_eq!(ways["email"], true, "{ways:?}");
    let lease = document(&app, &mom, "lease.txt", None, b"the lease").await;
    let one = link(
        &app,
        &mom,
        json!({"document_id": lease["id"], "password": "cake"}),
    )
    .await;
    let mail = |to: Value| json!({"kind": "files", "link_id": one["id"], "to": to, "message": "Here it is"});
    let to = json!(["zoe@example.org", "max@example.org"]);
    let (s, r) = call(&app, "POST", "/api/shares/email", Some(&mom), mail(to)).await;
    assert_eq!((s, &r["sent"]), (200, &json!(2)), "{r:?}");
    let sent = smtp.messages();
    assert_eq!(sent.len(), 2);
    // Quoted-printable breaks long lines.
    let data = sent[0].data.replace("=\r\n", "").replace("=\n", "");
    assert!(data.contains(one["token"].as_str().unwrap()), "{data}");
    assert!(data.contains("Here it is"));
    assert!(!data.contains("max@example.org") && !data.contains("cake"));

    let (s, _) = call(
        &app,
        "POST",
        "/api/shares/email",
        Some(&mom),
        mail(json!(["no"])),
    )
    .await;
    assert_eq!(s, 400);
    // Only links of one's own, and only while they work.
    let dad = member(&app, &mom, "dad@example.com").await;
    let to = || mail(json!(["zoe@example.org"]));
    let (s, _) = call(&app, "POST", "/api/shares/email", Some(&dad), to()).await;
    assert_eq!(s, 404);
    let uri = format!("/api/files/shares/{}", one["id"].as_str().unwrap());
    call(&app, "DELETE", &uri, Some(&mom), Value::Null).await;
    let (s, _) = call(&app, "POST", "/api/shares/email", Some(&mom), to()).await;
    assert_eq!(s, 400);
    assert_eq!(smtp.messages().len(), 2);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn without_mail_settings_nothing_is_sent(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let ways = get(&app, &mom, "/api/shares/ways").await;
    assert_eq!(
        (&ways["email"], &ways["email_needs"]),
        (&json!(false), &json!("smtp"))
    );
}
