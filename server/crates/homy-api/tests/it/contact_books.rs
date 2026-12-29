use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// The owner and an adult member; their tokens.
async fn pair(app: &Router) -> (String, String) {
    let t = owner(app).await;
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(app, "ana@example.com", inv.json["code"].as_str()).await;
    (t, r.json["token"].as_str().unwrap().to_string())
}

fn names(r: &Value) -> Vec<String> {
    r.as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect()
}

fn id(r: &Value) -> String {
    r["id"].as_str().unwrap().to_string()
}

async fn contact(app: &Router, t: &str, body: Value) -> Value {
    let r = send(app, "POST", "/api/contacts", Some(t), Some(body)).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json
}

async fn upload(
    app: &Router,
    token: &str,
    method: &str,
    path: &str,
    mime: &str,
    content: &[u8],
) -> (u16, Value) {
    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"f\"\r\nContent-Type: {mime}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(content);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::builder()
        .method(method)
        .uri(path)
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

async fn get_raw(app: &Router, token: &str, path: &str) -> (u16, String, Vec<u8>) {
    let req = Request::get(path)
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    send_raw(app, req).await
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbImage::from_pixel(w, h, image::Rgb([30, 120, 200]));
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(img)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn books_per_space_and_who_manages_them(db: PgPool) {
    let app = test_app(db);
    let (t, ana) = pair(&app).await;

    let r = send(&app, "GET", "/api/contact-books", Some(&t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(names(&r.json), ["Family", "Personal"]);
    assert_eq!(r.json[0]["is_default"], true);
    assert_eq!(r.json[0]["agent_access"], "write");
    assert_eq!(r.json[1]["agent_access"], "write");
    let family = id(&r.json[0]);

    // A member adds their own book, but not a Family one.
    let r = send(
        &app,
        "POST",
        "/api/contact-books",
        Some(&ana),
        Some(json!({"name": "Work", "color": "teal", "space": "mine"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let work = id(&r.json);
    let r = send(
        &app,
        "POST",
        "/api/contact-books",
        Some(&ana),
        Some(json!({"name": "School", "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "POST",
        "/api/contact-books",
        Some(&t),
        Some(json!({"name": "School", "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 201);
    let school = id(&r.json);

    // Only managers change Family books; any member hides them.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/contact-books/{school}"),
        Some(&ana),
        Some(json!({"name": "Écoles"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/contact-books/{school}"),
        Some(&ana),
        Some(json!({"hidden": true})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["hidden"], true);

    // The owner doesn't see Ana's book.
    let r = send(&app, "GET", "/api/contact-books", Some(&t), None).await;
    assert_eq!(names(&r.json), ["Family", "School", "Personal"]);
    assert_eq!(r.json[1]["hidden"], false);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/contact-books/{work}"),
        Some(&t),
        Some(json!({"name": "x"})),
    )
    .await;
    assert_eq!(r.status, 404);

    // Defaults stay.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/contact-books/{family}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/contact-books/{work}"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn private_contacts_hidden_books_and_birthdays(db: PgPool) {
    let app = test_app(db);
    let (t, ana) = pair(&app).await;

    // Ana's own contact is hers only.
    let mine = contact(
        &app,
        &ana,
        json!({"given_name": "Léo", "family_name": "Martin", "space": "mine", "birthday": "1990-03-10"}),
    )
    .await;
    assert_eq!(mine["name"], "Léo Martin");
    assert!(!owner_of(&app, &ana, &mine).await.is_null());
    let r = send(
        &app,
        "GET",
        &format!("/api/contacts/{}", id(&mine)),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(&app, "GET", "/api/contacts?q=martin", Some(&t), None).await;
    assert_eq!(r.json, json!([]));

    // A Family contact: everyone sees and changes it.
    let fam = contact(
        &app,
        &t,
        json!({"name": "Dr Anne Favre", "space": "family", "birthday": "1980-03-14",
               "phones": [{"label": "work", "value": "+41 21 555 00 00"}]}),
    )
    .await;
    assert!(owner_of(&app, &t, &fam).await.is_null());
    let r = send(
        &app,
        "PATCH",
        &format!("/api/contacts/{}", id(&fam)),
        Some(&ana),
        Some(json!({"job_title": "Dentiste"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["job_title"], "Dentiste");
    assert_eq!(r.json["phones"][0]["label"], "work");

    let range = "/api/events?from=2027-03-01&to=2027-03-31&tz=Europe/Zurich";
    let birthdays = |r: &Value| -> Vec<String> {
        r.as_array()
            .unwrap()
            .iter()
            .filter(|o| o["kind"] == "birthday")
            .map(|o| o["title"].as_str().unwrap().to_string())
            .collect()
    };
    let r = send(&app, "GET", range, Some(&ana), None).await;
    assert_eq!(birthdays(&r.json), ["Léo Martin", "Dr Anne Favre"]);
    let r = send(&app, "GET", range, Some(&t), None).await;
    assert_eq!(birthdays(&r.json), ["Dr Anne Favre"]);
    let r = send(
        &app,
        "GET",
        &format!("{range}&space=mine"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(birthdays(&r.json), ["Léo Martin"]);

    // Ana hides the Family book: its contacts and birthdays leave her view only.
    let books = send(&app, "GET", "/api/contact-books", Some(&ana), None).await;
    let family = id(&books.json[0]);
    send(
        &app,
        "PATCH",
        &format!("/api/contact-books/{family}"),
        Some(&ana),
        Some(json!({"hidden": true})),
    )
    .await;
    let r = send(&app, "GET", "/api/contacts", Some(&ana), None).await;
    assert_eq!(names(&r.json), ["Léo Martin"]);
    let r = send(
        &app,
        "GET",
        &format!("/api/contacts?address_book_id={family}"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(names(&r.json), ["Dr Anne Favre"]);
    let r = send(&app, "GET", range, Some(&ana), None).await;
    assert_eq!(birthdays(&r.json), ["Léo Martin"]);
    let r = send(&app, "GET", "/api/contacts", Some(&t), None).await;
    assert_eq!(names(&r.json), ["Dr Anne Favre"]);
}

async fn rpc(app: &Router, token: &str, id: u32, name: &str, args: Value) -> Value {
    let r = send(
        app,
        "POST",
        "/mcp?tz=Europe/Zurich",
        Some(token),
        Some(json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": name, "arguments": args}
        })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["result"].clone()
}

fn text(r: &Value) -> String {
    r["content"][0]["text"].as_str().unwrap().to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn agents_follow_each_books_access(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let tok = send(
        &app,
        "POST",
        "/api/tokens",
        Some(&t),
        Some(json!({"name": "agent"})),
    )
    .await;
    let agent = tok.json["secret"].as_str().unwrap().to_string();
    let mut books = std::collections::HashMap::new();
    for (name, access) in [("Closed", "none"), ("Archive", "read"), ("Work", "write")] {
        let r = send(
            &app,
            "POST",
            "/api/contact-books",
            Some(&t),
            Some(json!({"name": name, "agent_access": access})),
        )
        .await;
        assert_eq!(r.status, 201, "{:?}", r.json);
        books.insert(name, id(&r.json));
    }
    contact(
        &app,
        &t,
        json!({"name": "Secret Santa", "address_book_id": books["Closed"], "birthday": "1990-12-24"}),
    )
    .await;
    contact(&app, &t, json!({"name": "Santa Claus"})).await;

    let r = rpc(
        &app,
        &agent,
        1,
        "search_contacts",
        json!({"query": "santa"}),
    )
    .await;
    let s = text(&r);
    assert!(s.contains("Santa Claus") && !s.contains("Secret"), "{s}");
    let r = rpc(&app, &agent, 2, "address_books", json!({})).await;
    let s = text(&r);
    assert!(s.contains("Work") && !s.contains("Closed"), "{s}");
    let r = rpc(
        &app,
        &agent,
        3,
        "calendar",
        json!({"from": "2026-12-01", "to": "2026-12-31"}),
    )
    .await;
    assert!(!text(&r).contains("Secret"), "{}", text(&r));

    // Archive is read-only for agents; Work and the default books are writable.
    let r = rpc(
        &app,
        &agent,
        4,
        "add_contact",
        json!({"name": "Bea", "address_book": "Archive"}),
    )
    .await;
    assert_eq!(r["isError"], true, "{r:?}");
    let r = rpc(&app, &agent, 4, "add_contact", json!({"name": "Zoé"})).await;
    assert_eq!(r["isError"], false, "{r:?}");
    let r = rpc(
        &app,
        &agent,
        5,
        "add_contact",
        json!({"name": "Bea Keller", "address_book": "work", "emails": ["bea@keller.ch"]}),
    )
    .await;
    assert_eq!(r["isError"], false, "{r:?}");
    let r = send(
        &app,
        "GET",
        &format!("/api/contacts?address_book_id={}", books["Work"]),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(names(&r.json), ["Bea Keller"]);
    assert_eq!(r.json[0]["emails"][0]["value"], "bea@keller.ch");
    let bea = id(&r.json[0]);
    let r = rpc(
        &app,
        &agent,
        6,
        "update_contact",
        json!({"id": bea, "job_title": "Architecte"}),
    )
    .await;
    assert_eq!(r["isError"], false, "{r:?}");
    let anne = contact(
        &app,
        &t,
        json!({"name": "Anne", "address_book_id": books["Archive"]}),
    )
    .await;
    let r = rpc(
        &app,
        &agent,
        7,
        "update_contact",
        json!({"id": id(&anne), "job_title": "x"}),
    )
    .await;
    assert_eq!(r["isError"], true, "{r:?}");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn photos_and_vcards(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let c = contact(
        &app,
        &t,
        json!({"prefix": "Dr", "given_name": "Anne", "family_name": "Favre", "nickname": "Annette",
               "organization": "Cabinet", "department": "Soins", "job_title": "Dentiste",
               "emails": [{"label": "work", "value": "anne@favre.ch"}],
               "phones": [{"label": "Cabinet", "value": "+41 21 555 00 00"}],
               "addresses": [{"label": "work", "street": "Av. de la Gare 1", "locality": "Lausanne", "postal_code": "1003", "country": "Suisse"}],
               "urls": [{"label": "homepage", "value": "https://favre.ch"}],
               "profiles": [{"service": "signal", "value": "+41 79 000 00 00"}],
               "related": [{"label": "spouse", "name": "Marc Favre"}],
               "dates": [{"label": "anniversary", "date": "2010-06-15"}],
               "tags": ["santé"]}),
    )
    .await;
    let cid = id(&c);
    assert_eq!(c["name"], "Dr Anne Favre");
    assert!(c["photo_etag"].is_null());

    let (status, r) = upload(
        &app,
        &t,
        "PUT",
        &format!("/api/contacts/{cid}/photo"),
        "image/png",
        &png(1500, 1000),
    )
    .await;
    assert_eq!(status, 200, "{r:?}");
    let etag = r["photo_etag"].as_str().unwrap().to_string();
    let (status, ct, body) = get_raw(&app, &t, &format!("/api/contacts/{cid}/photo")).await;
    assert_eq!((status, ct.as_str()), (200, "image/jpeg"));
    let img = image::load_from_memory(&body).unwrap();
    assert_eq!((img.width(), img.height()), (512, 512));
    let req = Request::get(format!("/api/contacts/{cid}/photo"))
        .header("authorization", format!("Bearer {t}"))
        .header("if-none-match", format!("\"{etag}\""))
        .body(Body::empty())
        .unwrap();
    assert_eq!(send_raw(&app, req).await.0, 304);
    let (status, _) = upload(
        &app,
        &t,
        "PUT",
        &format!("/api/contacts/{cid}/photo"),
        "image/png",
        b"nope",
    )
    .await;
    assert_eq!(status, 400);

    // One contact as a vCard, photo included; it imports back with every field.
    let (status, ct, body) = get_raw(&app, &t, &format!("/api/contacts/{cid}/vcard")).await;
    assert_eq!(status, 200);
    assert!(ct.starts_with("text/vcard"));
    let vcf = String::from_utf8(body).unwrap();
    assert!(vcf.contains("PHOTO;ENCODING=b;TYPE=JPEG:"), "{vcf}");
    assert!(vcf.contains("X-ABLabel:Cabinet"), "{vcf}");
    let other = send(
        &app,
        "POST",
        "/api/contact-books",
        Some(&t),
        Some(json!({"name": "Copy"})),
    )
    .await;
    let copy_book = id(&other.json);
    let (status, r) = upload(
        &app,
        &t,
        "POST",
        &format!("/api/contacts/import?address_book_id={copy_book}"),
        "text/vcard",
        vcf.as_bytes(),
    )
    .await;
    assert_eq!(status, 200, "{r:?}");
    assert_eq!(r, json!({"created": 1, "updated": 0}));
    let r = send(
        &app,
        "GET",
        &format!("/api/contacts?address_book_id={copy_book}"),
        Some(&t),
        None,
    )
    .await;
    let back = &r.json[0];
    for f in [
        "name",
        "prefix",
        "given_name",
        "family_name",
        "nickname",
        "organization",
        "department",
        "job_title",
        "emails",
        "phones",
        "addresses",
        "urls",
        "profiles",
        "related",
        "dates",
        "tags",
    ] {
        assert_eq!(back[f], c[f], "{f}");
    }
    assert!(back["photo_etag"].is_string());

    let r = send(
        &app,
        "DELETE",
        &format!("/api/contacts/{cid}/photo"),
        Some(&t),
        None,
    )
    .await;
    assert!(r.json["photo_etag"].is_null());
    let (status, _, _) = get_raw(&app, &t, &format!("/api/contacts/{cid}/photo")).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn duplicates_merge_copy_move_and_member_link(db: PgPool) {
    let app = test_app(db);
    let (t, ana) = pair(&app).await;
    let a = contact(
        &app,
        &t,
        json!({"name": "Anne Favre", "space": "family", "emails": ["anne@favre.ch"], "phones": ["+41 79 123 45 67"]}),
    )
    .await;
    let b = contact(
        &app,
        &t,
        json!({"name": "A. Favre", "space": "family", "emails": ["ANNE@favre.ch"], "phones": ["021 555 00 00"],
               "job_title": "Dentiste", "tags": ["santé"]}),
    )
    .await;
    let c = contact(
        &app,
        &t,
        json!({"name": "Paul Muster", "space": "family", "phones": ["079 123 45 67"]}),
    )
    .await;
    contact(&app, &t, json!({"name": "Someone Else", "space": "family"})).await;
    upload(
        &app,
        &t,
        "PUT",
        &format!("/api/contacts/{}/photo", id(&b)),
        "image/png",
        &png(10, 10),
    )
    .await;

    // Same email (a, b) and same phone (a, c) make one group.
    let r = send(&app, "GET", "/api/contacts/duplicates", Some(&t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json.as_array().unwrap().len(), 1);
    let mut group = names(&r.json[0]["contacts"]);
    group.sort();
    assert_eq!(group, ["A. Favre", "Anne Favre", "Paul Muster"]);

    let r = send(
        &app,
        "POST",
        "/api/contacts/merge",
        Some(&t),
        Some(json!({"keep": id(&a), "merge": [id(&b)]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["name"], "Anne Favre");
    assert_eq!(r.json["job_title"], "Dentiste");
    assert_eq!(r.json["phones"].as_array().unwrap().len(), 2);
    assert_eq!(r.json["emails"].as_array().unwrap().len(), 1);
    assert_eq!(r.json["tags"], json!(["santé"]));
    assert!(r.json["photo_etag"].is_string());
    let r = send(
        &app,
        "GET",
        &format!("/api/contacts/{}", id(&b)),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    // Ana moves Paul to her own book: the owner no longer sees him. She copies Anne there.
    let books = send(&app, "GET", "/api/contact-books", Some(&ana), None).await;
    let personal = id(&books.json[1]);
    let r = send(
        &app,
        "POST",
        &format!("/api/contacts/{}/move", id(&c)),
        Some(&ana),
        Some(json!({"address_book_id": personal})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(
        &app,
        "GET",
        &format!("/api/contacts/{}", id(&c)),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "POST",
        &format!("/api/contacts/{}/copy", id(&a)),
        Some(&ana),
        Some(json!({"address_book_id": personal})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_ne!(r.json["id"], a["id"]);
    assert!(r.json["photo_etag"].is_string());
    // Not into a book she can't see.
    let owner_books = send(&app, "GET", "/api/contact-books", Some(&t), None).await;
    let owner_personal = id(&owner_books.json[1]);
    let r = send(
        &app,
        "POST",
        &format!("/api/contacts/{}/copy", id(&a)),
        Some(&ana),
        Some(json!({"address_book_id": owner_personal})),
    )
    .await;
    assert_eq!(r.status, 404);

    // Link a contact to Ana; a second link in the same book is refused.
    let me = send(&app, "GET", "/api/me", Some(&ana), None).await;
    let ana_id = me.json["user"]["id"]
        .as_str()
        .or(me.json["id"].as_str())
        .unwrap()
        .to_string();
    let r = send(
        &app,
        "PATCH",
        &format!("/api/contacts/{}", id(&a)),
        Some(&t),
        Some(json!({"user_id": ana_id})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["user_id"].as_str(), Some(ana_id.as_str()));
    let r = send(
        &app,
        "POST",
        "/api/contacts",
        Some(&t),
        Some(json!({"name": "Ana bis", "space": "family", "user_id": ana_id})),
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "POST",
        "/api/contacts",
        Some(&t),
        Some(json!({"name": "Stranger", "user_id": uuid::Uuid::now_v7()})),
    )
    .await;
    assert_eq!(r.status, 400);
}

#[sqlx::test(migrations = false)]
async fn migration_moves_contacts_to_the_family_book(db: PgPool) {
    let migrations: Vec<_> = homy_db::MIGRATOR.iter().collect();
    for m in migrations.iter().filter(|m| m.version < 80) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    let h = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO households (id, name) VALUES ($1, 'Home')")
        .bind(h)
        .execute(&db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO contacts (id, household_id, uid, name, emails, phones, address, tags)
         VALUES ($1, $2, 'u1', 'Anne', ARRAY['anne@favre.ch', 'a@b.ch'], ARRAY['+41 79'],
                 'Rue 1\n1003 Lausanne', ARRAY['santé'])",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(h)
    .execute(&db)
    .await
    .unwrap();
    for m in migrations.iter().filter(|m| m.version >= 80) {
        sqlx::raw_sql(&m.sql).execute(&db).await.unwrap();
    }
    let (book, access, default, owner, emails, phones, addresses): (
        String,
        String,
        bool,
        Option<uuid::Uuid>,
        Value,
        Value,
        Value,
    ) = sqlx::query_as(
        "SELECT b.name, b.agent_access, b.is_default, (SELECT owner_user_id FROM spaces WHERE id = c.space_id), c.emails, c.phones, c.addresses
         FROM contacts c JOIN address_books b ON b.id = c.address_book_id",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(
        (book.as_str(), access.as_str(), default),
        ("Family", "read", true)
    );
    assert!(owner.is_none());
    assert_eq!(
        emails,
        json!([{"label": "", "value": "anne@favre.ch"}, {"label": "", "value": "a@b.ch"}])
    );
    assert_eq!(phones, json!([{"label": "", "value": "+41 79"}]));
    assert_eq!(addresses[0]["street"], "Rue 1\n1003 Lausanne");
}
