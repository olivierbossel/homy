use crate::common;
use axum::{Router, body::Body, http::Request};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

struct Dav {
    status: u16,
    etag: Option<String>,
    location: Option<String>,
    body: String,
}

async fn dav(
    app: &Router,
    method: &str,
    path: &str,
    auth: &(String, String),
    headers: &[(&str, &str)],
    body: &str,
) -> Dav {
    let mut req = Request::builder().method(method).uri(path).header(
        "authorization",
        format!("Basic {}", B64.encode(format!("{}:{}", auth.0, auth.1))),
    );
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let resp = app
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let h = |n: &str| {
        resp.headers()
            .get(n)
            .map(|v| v.to_str().unwrap().to_string())
    };
    let (etag, location) = (h("etag"), h("location"));
    let status = resp.status().as_u16();
    let bytes = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .unwrap()
        .to_bytes();
    Dav {
        status,
        etag,
        location,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

/// An app password made from Contacts, for `token`'s member.
async fn app_password(app: &Router, token: &str, email: &str) -> (String, String) {
    let r = send(
        app,
        "POST",
        "/api/contacts/app-passwords",
        Some(token),
        Some(json!({"name": "iPhone"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    (
        email.to_string(),
        r.json["secret"].as_str().unwrap().to_string(),
    )
}

fn vcf(uid: &str, fn_: &str, extra: &str) -> String {
    format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nPRODID:-//Apple Inc.//iOS 18//EN\r\nUID:{uid}\r\nFN:{fn_}\r\n\
N:;{fn_};;;\r\n{extra}END:VCARD\r\n"
    )
}

fn sync_body(token: &str) -> String {
    format!(
        r#"<d:sync-collection xmlns:d="DAV:"><d:sync-token>{token}</d:sync-token><d:sync-level>1</d:sync-level><d:prop><d:getetag/></d:prop></d:sync-collection>"#
    )
}

fn token_of(body: &str) -> String {
    let s = body.split("<d:sync-token>").last().unwrap();
    s.split("</d:sync-token>").next().unwrap().to_string()
}

fn names(r: &Value) -> Vec<String> {
    r.as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect()
}

const PROPFIND_BOOKS: &str = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/" xmlns:card="urn:ietf:params:xml:ns:carddav">
<d:prop><d:displayname/><d:resourcetype/><cs:getctag/><d:sync-token/><card:supported-address-data/><d:current-user-privilege-set/></d:prop></d:propfind>"#;

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn carddav_discovery_cards_and_sync(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let books = send(&app, "GET", "/api/contact-books", Some(&t), None).await;
    let family = books.json[0]["id"].as_str().unwrap().to_string();
    let me = app_password(&app, &t, "owner@example.com").await;
    let r = send(&app, "GET", "/api/calendar/app-passwords", Some(&t), None).await;
    assert_eq!(r.json[0]["name"], "iPhone", "one list for both apps");

    // Discovery: well-known, then the principal's address book home.
    let (status, _, _) = send_raw(
        &app,
        Request::builder()
            .uri("/.well-known/carddav")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert!((300..400).contains(&status), "{status}");
    let r = dav(
        &app,
        "PROPFIND",
        "/dav/",
        &me,
        &[("Depth", "0")],
        r#"<d:propfind xmlns:d="DAV:" xmlns:card="urn:ietf:params:xml:ns:carddav"><d:prop><d:current-user-principal/><card:addressbook-home-set/></d:prop></d:propfind>"#,
    )
    .await;
    assert_eq!(r.status, 207, "{}", r.body);
    assert!(r.body.contains("/dav/addressbooks/"), "{}", r.body);
    let r = dav(
        &app,
        "PROPFIND",
        "/dav/addressbooks/",
        &me,
        &[("Depth", "1")],
        PROPFIND_BOOKS,
    )
    .await;
    assert_eq!(r.status, 207, "{}", r.body);
    let book = format!("/dav/addressbooks/{family}/");
    assert!(r.body.contains(&book), "{}", r.body);
    assert!(r.body.contains("addressbook"), "{}", r.body);
    assert!(
        r.body.contains("<d:displayname>Family</d:displayname>"),
        "{}",
        r.body
    );
    let start = token_of(
        &dav(
            &app,
            "PROPFIND",
            &book,
            &me,
            &[("Depth", "0")],
            PROPFIND_BOOKS,
        )
        .await
        .body,
    );

    // A new card from the phone, with a property Homy doesn't model.
    let href = format!("{book}anne.vcf");
    let card = vcf(
        "card-1",
        "Anne Favre",
        "TEL;TYPE=CELL:+41 79 123 45 67\r\nX-PHONETIC-ORG:Ka-bi-nè\r\nCATEGORIES:santé\r\n",
    );
    let r = dav(
        &app,
        "PUT",
        &href,
        &me,
        &[("If-None-Match", "*"), ("Content-Type", "text/vcard")],
        &card,
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let etag = r.etag.clone().unwrap();
    let r = dav(&app, "PUT", &href, &me, &[("If-None-Match", "*")], &card).await;
    assert_eq!(r.status, 412, "already there");
    let r = dav(&app, "PUT", &href, &me, &[("If-Match", "\"nope\"")], &card).await;
    assert_eq!(r.status, 412, "stale");
    let r = dav(
        &app,
        "PUT",
        &format!("{book}x.vcf"),
        &me,
        &[],
        &vcf("card-1", "Twin", ""),
    )
    .await;
    assert_eq!(r.status, 409, "a UID is unique per book");

    let list = send(&app, "GET", "/api/contacts", Some(&t), None).await;
    assert_eq!(names(&list.json), ["Anne Favre"]);
    let anne = list.json[0]["id"].as_str().unwrap().to_string();
    assert_eq!(list.json[0]["phones"][0]["value"], "+41 79 123 45 67");
    assert_eq!(list.json[0]["phones"][0]["label"], "mobile");
    assert_eq!(list.json[0]["tags"], json!(["santé"]));

    // The phone reads back what it wrote, unknown properties included.
    let r = dav(&app, "GET", &href, &me, &[], "").await;
    assert_eq!(r.status, 200);
    assert_eq!(r.etag.as_deref(), Some(etag.as_str()));
    assert!(r.body.contains("UID:card-1"), "{}", r.body);
    assert!(r.body.contains("X-PHONETIC-ORG:Ka-bi-nè"), "{}", r.body);

    // An edit in Homy shows up in the next sync, and keeps the unknown properties.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/contacts/{anne}"),
        Some(&t),
        Some(json!({"name": "Dr Anne Favre", "job_title": "Dentiste"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = dav(
        &app,
        "REPORT",
        &book,
        &me,
        &[("Depth", "1")],
        &sync_body(&start),
    )
    .await;
    assert_eq!(r.status, 207, "{}", r.body);
    assert!(r.body.contains("anne.vcf"), "{}", r.body);
    let after_edit = token_of(&r.body);
    assert_ne!(after_edit, start);
    let multiget = format!(
        r#"<card:addressbook-multiget xmlns:d="DAV:" xmlns:card="urn:ietf:params:xml:ns:carddav"><d:prop><d:getetag/><card:address-data/></d:prop><d:href>{href}</d:href></card:addressbook-multiget>"#
    );
    let r = dav(&app, "REPORT", &book, &me, &[("Depth", "1")], &multiget).await;
    assert_eq!(r.status, 207, "{}", r.body);
    assert!(r.body.contains("FN:Dr Anne Favre"), "{}", r.body);
    assert!(r.body.contains("TITLE:Dentiste"), "{}", r.body);
    assert!(r.body.contains("X-PHONETIC-ORG:Ka-bi-nè"), "{}", r.body);
    assert!(!r.body.contains(&etag), "the ETag changed");

    // Contacts made in Homy are cards too, and a query lists them all.
    send(
        &app,
        "POST",
        "/api/contacts",
        Some(&t),
        Some(
            json!({"name": "Léo Martin", "space": "family", "emails": [{"label": "home", "value": "leo@martin.ch"}]}),
        ),
    )
    .await;
    let r = dav(
        &app,
        "REPORT",
        &book,
        &me,
        &[("Depth", "1")],
        r#"<card:addressbook-query xmlns:d="DAV:" xmlns:card="urn:ietf:params:xml:ns:carddav"><d:prop><d:getetag/><card:address-data/></d:prop></card:addressbook-query>"#,
    )
    .await;
    assert_eq!(r.status, 207, "{}", r.body);
    assert!(r.body.contains("FN:Léo Martin"), "{}", r.body);
    assert!(r.body.contains("leo@martin.ch"), "{}", r.body);

    // Apple group cards become the members' groups, and back.
    let group = format!("{book}group-sport.vcf");
    let r = dav(
        &app,
        "PUT",
        &group,
        &me,
        &[("If-None-Match", "*")],
        "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:group-1\r\nFN:Sport\r\nN:Sport\r\nX-ADDRESSBOOKSERVER-KIND:group\r\n\
X-ADDRESSBOOKSERVER-MEMBER:urn:uuid:card-1\r\nEND:VCARD\r\n",
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let r = send(
        &app,
        "GET",
        &format!("/api/contacts/{anne}"),
        Some(&t),
        None,
    )
    .await;
    let mut tags: Vec<String> = serde_json::from_value(r.json["tags"].clone()).unwrap();
    tags.sort();
    assert_eq!(tags, ["Sport", "santé"]);
    let list = send(&app, "GET", "/api/contacts", Some(&t), None).await;
    assert_eq!(
        list.json.as_array().unwrap().len(),
        2,
        "a group is no contact"
    );
    let r = send(
        &app,
        "PATCH",
        &format!("/api/contacts/{anne}"),
        Some(&t),
        Some(json!({"tags": ["santé"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = dav(
        &app,
        "REPORT",
        &book,
        &me,
        &[("Depth", "1")],
        &sync_body(&after_edit),
    )
    .await;
    assert!(r.body.contains("group-sport.vcf"), "{}", r.body);
    let r = dav(&app, "GET", &group, &me, &[], "").await;
    assert_eq!(r.status, 200);
    assert!(r.body.contains("FN:Sport"), "{}", r.body);
    assert!(!r.body.contains("card-1"), "{}", r.body);

    // Deleting from the phone deletes in Homy and shows in sync.
    let tag = dav(&app, "GET", &href, &me, &[], "").await.etag.unwrap();
    let r = dav(&app, "DELETE", &href, &me, &[("If-Match", "\"old\"")], "").await;
    assert_eq!(r.status, 412);
    let r = dav(
        &app,
        "DELETE",
        &href,
        &me,
        &[("If-Match", tag.as_str())],
        "",
    )
    .await;
    assert_eq!(r.status, 204);
    assert_eq!(dav(&app, "GET", &href, &me, &[], "").await.status, 404);
    let list = send(&app, "GET", "/api/contacts", Some(&t), None).await;
    assert_eq!(names(&list.json), ["Léo Martin"]);
    let r = dav(
        &app,
        "REPORT",
        &book,
        &me,
        &[("Depth", "1")],
        &sync_body(&after_edit),
    )
    .await;
    assert!(
        r.body.contains("anne.vcf") && r.body.contains("404"),
        "{}",
        r.body
    );
    assert!(r.location.is_none());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn carddav_spaces_read_only_and_gating(db: PgPool) {
    let app = test_app(db.clone());
    let t = owner(&app).await;
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let ana = ana.json["token"].as_str().unwrap().to_string();
    let ana_dav = app_password(&app, &ana, "ana@example.com").await;
    let me = app_password(&app, &t, "owner@example.com").await;
    let books = send(&app, "GET", "/api/contact-books", Some(&ana), None).await;
    let family = books.json[0]["id"].as_str().unwrap().to_string();
    let personal = books
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "Personal")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Someone else's own book doesn't exist for the owner.
    let r = dav(
        &app,
        "PROPFIND",
        "/dav/addressbooks/",
        &me,
        &[("Depth", "1")],
        PROPFIND_BOOKS,
    )
    .await;
    assert!(!r.body.contains(&personal), "{}", r.body);
    let theirs = format!("/dav/addressbooks/{personal}/");
    let r = dav(
        &app,
        "PROPFIND",
        &theirs,
        &me,
        &[("Depth", "0")],
        PROPFIND_BOOKS,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = dav(
        &app,
        "PUT",
        &format!("{theirs}a.vcf"),
        &me,
        &[],
        &vcf("a", "A", ""),
    )
    .await;
    assert_eq!(r.status, 404);
    // Ana writes into it, and the owner still doesn't see it.
    let r = dav(
        &app,
        "PUT",
        &format!("{theirs}a.vcf"),
        &ana_dav,
        &[],
        &vcf("a", "Coach", ""),
    )
    .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let list = send(&app, "GET", "/api/contacts", Some(&t), None).await;
    assert_eq!(list.json.as_array().unwrap().len(), 0);

    // A read-only book can be read and not written.
    sqlx::query("UPDATE address_books SET read_only = true WHERE id = $1::uuid")
        .bind(&family)
        .execute(&db)
        .await
        .unwrap();
    let r = dav(
        &app,
        "PROPFIND",
        &format!("/dav/addressbooks/{family}/"),
        &me,
        &[("Depth", "0")],
        PROPFIND_BOOKS,
    )
    .await;
    assert_eq!(r.status, 207);
    assert!(!r.body.contains("<d:write/>"), "{}", r.body);
    let r = dav(
        &app,
        "PUT",
        &format!("/dav/addressbooks/{family}/b.vcf"),
        &me,
        &[],
        &vcf("b", "B", ""),
    )
    .await;
    assert_eq!(r.status, 403);

    // With Contacts off, CardDAV is gone and CalDAV stays.
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(json!({"enabled": ["calendar"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = dav(
        &app,
        "PROPFIND",
        "/dav/addressbooks/",
        &me,
        &[("Depth", "1")],
        "",
    )
    .await;
    assert_eq!(r.status, 404);
    let r = dav(
        &app,
        "PROPFIND",
        "/dav/calendars/",
        &me,
        &[("Depth", "1")],
        "",
    )
    .await;
    assert_eq!(r.status, 207);
    let r = dav(&app, "PROPFIND", "/dav/", &me, &[("Depth", "0")], "").await;
    assert_eq!(r.status, 207);
    assert!(!r.body.contains("addressbook-home-set"), "{}", r.body);
    let r = send(&app, "GET", "/api/contacts/app-passwords", Some(&t), None).await;
    assert_eq!(r.status, 404);

    // With both off, the principal is gone too.
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(json!({"enabled": ["shopping"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = dav(&app, "PROPFIND", "/dav/", &me, &[("Depth", "0")], "").await;
    assert_eq!(r.status, 404);
}

async fn get_plain(app: &Router, path: &str) -> (u16, String) {
    let (status, _ct, body) = send_raw(
        app,
        Request::builder().uri(path).body(Body::empty()).unwrap(),
    )
    .await;
    (status, String::from_utf8_lossy(&body).into_owned())
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn apple_profile_adds_contacts(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let new = json!({"name": "Ana's Mac", "server_url": "https://homy.example.org"});

    // Both apps on: one profile, both accounts, one app password.
    let r = send(
        &app,
        "POST",
        "/api/contacts/devices/profile",
        Some(&t),
        Some(new.clone()),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let path = r.json["path"].as_str().unwrap().to_string();
    assert!(path.starts_with("/api/contacts/profile/") && path.ends_with(".mobileconfig"));
    let (status, body) = get_plain(&app, &path).await;
    assert_eq!(status, 200);
    assert!(body.contains("<string>com.apple.caldav.account</string>"));
    assert!(body.contains("<string>com.apple.carddav.account</string>"));
    let secret = body
        .split("<key>CardDAVPassword</key>")
        .nth(1)
        .and_then(|s| s.split("<string>").nth(1))
        .and_then(|s| s.split("</string>").next())
        .unwrap()
        .to_string();
    let r = dav(
        &app,
        "PROPFIND",
        "/dav/addressbooks/",
        &("owner@example.com".into(), secret),
        &[("Depth", "1")],
        PROPFIND_BOOKS,
    )
    .await;
    assert_eq!(r.status, 207);
    let r = send(&app, "GET", "/api/contacts/app-passwords", Some(&t), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);
    assert_eq!(get_plain(&app, &path).await.0, 404, "once only");

    // Calendar off: contacts only. The Calendar page's links follow the same rule.
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&t),
        Some(json!({"enabled": ["contacts"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/contacts/devices/profile",
        Some(&t),
        Some(new.clone()),
    )
    .await;
    let (status, body) = get_plain(&app, r.json["path"].as_str().unwrap()).await;
    assert_eq!(status, 200);
    assert!(!body.contains("com.apple.caldav.account"));
    assert!(body.contains("<string>com.apple.carddav.account</string>"));
}
