use crate::common;
use crate::guests::join;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn ok(app: &Router, method: &str, uri: &str, token: &str, body: Option<Value>) -> Value {
    let r = send(app, method, uri, Some(token), body).await;
    assert!(r.status < 300, "{method} {uri}: {} {:?}", r.status, r.json);
    r.json
}

async fn book(app: &Router, token: &str, name: &str, space: &str) -> String {
    let body = json!({"name": name, "space": space});
    let b = ok(app, "POST", "/api/contact-books", token, Some(body)).await;
    b["id"].as_str().unwrap().to_string()
}

async fn contact(app: &Router, token: &str, body: Value) -> Value {
    ok(app, "POST", "/api/contacts", token, Some(body)).await
}

async fn share(app: &Router, token: &str, body: Value) -> (u16, Value) {
    let r = send(app, "POST", "/api/contact-shares", Some(token), Some(body)).await;
    (r.status, r.json)
}

/// A visitor's request: no account.
async fn visit(app: &Router, uri: &str) -> (u16, Value) {
    let r = send(app, "GET", uri, None, None).await;
    (r.status, r.json)
}

async fn vcf(app: &Router, uri: &str) -> (u16, String) {
    let req = axum::http::Request::get(uri)
        .body(axum::body::Body::empty())
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    (status, String::from_utf8(bytes).unwrap())
}

fn names(list: &Value) -> Vec<&str> {
    let list = list.as_array().unwrap().iter();
    list.map(|c| c["name"].as_str().unwrap()).collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_link_shows_its_books_and_nothing_else(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let school = book(&app, &mom, "School", "family").await;
    let club = book(&app, &mom, "Club", "mine").await;
    let private = book(&app, &mom, "Private", "mine").await;
    let doctor = contact(
        &app,
        &mom,
        json!({"name": "Doctor", "address_book_id": private}),
    )
    .await;
    let bea = contact(
        &app,
        &mom,
        json!({"name": "Bea", "address_book_id": school, "notes": "owes us money",
               "tags": ["parents"], "favorite": true,
               "phones": [{"label": "mobile", "value": "+41 79 000 11 22"}],
               "related": [{"label": "friend", "name": "Doctor", "contact_id": doctor["id"]}]}),
    )
    .await;
    contact(&app, &mom, json!({"name": "Alex", "address_book_id": club})).await;

    // At least one book, and only books the member sees.
    let (s, _) = share(&app, &mom, json!({"address_book_ids": []})).await;
    assert_eq!(s, 400);
    let unknown = "00000000-0000-0000-0000-000000000001";
    let (s, _) = share(&app, &mom, json!({"address_book_ids": [school, unknown]})).await;
    assert_eq!(s, 404);

    let body = json!({"address_book_ids": [school, club, school]});
    let (s, link) = share(&app, &mom, body).await;
    assert_eq!(s, 201, "{link:?}");
    assert_eq!(link["name"], "School, Club");
    assert_eq!(link["status"], "active");
    assert_eq!(link["address_book_ids"], json!([school, club]));
    let token = link["token"].as_str().unwrap();
    let base = format!("/api/c/{token}");

    let (s, info) = visit(&app, &base).await;
    assert_eq!(s, 200, "{info:?}");
    assert_eq!(names(&info["books"]), ["School", "Club"]);
    let (s, list) = visit(&app, &format!("{base}/contacts")).await;
    assert_eq!(s, 200, "{list:?}");
    assert_eq!(names(&list), ["Alex", "Bea"]);
    let shown = &list[1];
    assert_eq!(shown["phones"][0]["value"], "+41 79 000 11 22");
    // What the household keeps for itself.
    assert_eq!(shown["notes"], "");
    assert_eq!(shown["related"][0]["contact_id"], Value::Null);
    for key in ["tags", "favorite", "user_id", "space_id"] {
        assert!(shown.get(key).is_none(), "{key}");
    }
    let (s, text) = vcf(&app, &format!("{base}/contacts.vcf")).await;
    assert_eq!(s, 200);
    assert!(
        text.contains("FN:Bea") && text.contains("FN:Alex"),
        "{text}"
    );
    for hidden in ["owes us money", "parents", "FN:Doctor"] {
        assert!(!text.contains(hidden), "{hidden}: {text}");
    }
    let one = format!(
        "{base}/contacts.vcf?contact={}",
        bea["id"].as_str().unwrap()
    );
    let (s, text) = vcf(&app, &one).await;
    assert!(s == 200 && text.contains("FN:Bea") && !text.contains("FN:Alex"));

    // Nothing of another book, even by its id.
    let id = doctor["id"].as_str().unwrap();
    let (s, _) = vcf(&app, &format!("{base}/contacts.vcf?contact={id}")).await;
    assert_eq!(s, 404);
    let (s, _) = vcf(&app, &format!("{base}/contacts.vcf?book={private}")).await;
    assert_eq!(s, 404);
    let (s, _) = visit(&app, &format!("{base}/contacts/{id}/photo")).await;
    assert_eq!(s, 404);

    // It follows its books: a new contact shows, a deleted book leaves, the last one ends it.
    contact(
        &app,
        &mom,
        json!({"name": "Carl", "address_book_id": school}),
    )
    .await;
    ok(
        &app,
        "DELETE",
        &format!("/api/contact-books/{club}"),
        &mom,
        None,
    )
    .await;
    let (_, list) = visit(&app, &format!("{base}/contacts")).await;
    assert_eq!(names(&list), ["Bea", "Carl"]);
    ok(
        &app,
        "DELETE",
        &format!("/api/contact-books/{school}"),
        &mom,
        None,
    )
    .await;
    let (s, _) = visit(&app, &base).await;
    assert_eq!(s, 404);
    let mine = ok(&app, "GET", "/api/contact-shares", &mom, None).await;
    assert_eq!(mine[0]["status"], "gone");
    assert_eq!(mine[0]["name"], "School, Club");
    assert_eq!(mine[0]["views"], 1);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_link_with_a_password_notes_and_no_downloads(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let school = book(&app, &mom, "School", "family").await;
    let bea = json!({"name": "Bea", "address_book_id": school, "notes": "Room 12"});
    contact(&app, &mom, bea).await;
    let short = json!({"address_book_ids": [school], "password": "abc"});
    assert_eq!(share(&app, &mom, short).await.0, 400);
    let past = json!({"address_book_ids": [school], "expires_at": "2020-01-01T00:00:00Z"});
    assert_eq!(share(&app, &mom, past).await.0, 400);

    let (s, link) = share(
        &app,
        &mom,
        json!({"address_book_ids": [school], "name": " Class 4B ", "password": "cake4all", "allow_download": false,
               "include_notes": true}),
    )
    .await;
    assert_eq!(s, 201, "{link:?}");
    assert_eq!(
        (&link["name"], &link["lists"]),
        (&json!("Class 4B"), &json!("School"))
    );
    let token = link["token"].as_str().unwrap();
    let base = format!("/api/c/{token}");
    let (s, info) = visit(&app, &base).await;
    assert_eq!((s, &info["locked"]), (200, &json!(true)));
    assert_eq!(info["books"], json!([]), "not even the names");
    assert_eq!(info["name"], "");
    for uri in ["contacts", "contacts?grant=nope", "contacts.vcf"] {
        assert_eq!(visit(&app, &format!("{base}/{uri}")).await.0, 401, "{uri}");
    }
    let unlock = |password: &'static str| {
        let (app, uri) = (app.clone(), format!("{base}/unlock"));
        async move {
            send(
                &app,
                "POST",
                &uri,
                None,
                Some(json!({"password": password})),
            )
            .await
        }
    };
    assert_eq!(unlock("wrong").await.status, 401);
    let grant = unlock("cake4all").await.json["grant"]
        .as_str()
        .unwrap()
        .to_string();
    let (s, list) = visit(&app, &format!("{base}/contacts?grant={grant}")).await;
    assert_eq!(s, 200, "{list:?}");
    assert_eq!(list[0]["notes"], "Room 12");
    let (s, _) = vcf(&app, &format!("{base}/contacts.vcf?grant={grant}")).await;
    assert_eq!(s, 403);

    // Expired, then stopped.
    sqlx::query("UPDATE contact_shares SET expires_at = now() - interval '1 minute'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(visit(&app, &base).await.0, 404);
    sqlx::query("UPDATE contact_shares SET expires_at = NULL")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(visit(&app, &base).await.0, 200);
    let uri = format!("/api/contact-shares/{}", link["id"].as_str().unwrap());
    ok(&app, "DELETE", &uri, &mom, None).await;
    assert_eq!(visit(&app, &base).await.0, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn who_makes_sees_and_stops_links(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let (ana, _) = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let child = json!({"role": "member", "profile": "child"});
    let (leo, _) = join(&app, &mom, "leo@example.com", child).await;
    let guest = json!({"role": "member", "profile": "guest"});
    let (gus, _) = join(&app, &mom, "gus@example.com", guest).await;
    let work = book(&app, &ana, "Work", "mine").await;
    let school = book(&app, &mom, "School", "family").await;

    // Nobody shares a book they can't see, and guests share none.
    assert_eq!(
        share(&app, &mom, json!({"address_book_ids": [work]}))
            .await
            .0,
        404
    );
    let r = share(&app, &gus, json!({"address_book_ids": [school]})).await;
    assert!(r.0 == 403 || r.0 == 404, "{r:?}");

    let (s, link) = share(&app, &ana, json!({"address_book_ids": [work, school]})).await;
    assert_eq!(s, 201, "{link:?}");
    let base = format!("/api/c/{}", link["token"].as_str().unwrap());
    assert_eq!(visit(&app, &base).await.0, 200);

    // Members see their own links; managers see everyone's with `all`, and may stop them.
    let none = ok(&app, "GET", "/api/contact-shares", &mom, None).await;
    assert_eq!(none, json!([]));
    let theirs = ok(&app, "GET", "/api/contact-shares?all=true", &leo, None).await;
    assert_eq!(theirs, json!([]));
    let all = ok(&app, "GET", "/api/contact-shares?all=true", &mom, None).await;
    assert_eq!(all[0]["id"], link["id"]);
    assert_eq!(all[0]["mine"], false);
    assert_eq!(all[0]["address_book_ids"], json!([school]));
    let uri = format!("/api/contact-shares/{}", link["id"].as_str().unwrap());
    assert_eq!(
        send(&app, "DELETE", &uri, Some(&leo), None).await.status,
        404
    );

    // A household without Contacts shares none.
    let apps = "/api/households/current/apps";
    ok(&app, "PUT", apps, &mom, Some(json!({"enabled": ["money"]}))).await;
    assert_eq!(visit(&app, &base).await.0, 404);
    let on = json!({"enabled": ["money", "contacts"]});
    ok(&app, "PUT", apps, &mom, Some(on)).await;
    assert_eq!(visit(&app, &base).await.0, 200);
    ok(&app, "DELETE", &uri, &mom, None).await;
    assert_eq!(visit(&app, &base).await.0, 404);

    // A child's link waits for a guardian.
    let (s, kid) = share(&app, &leo, json!({"address_book_ids": [school]})).await;
    assert_eq!((s, &kid["status"]), (201, &json!("pending")));
    let base = format!("/api/c/{}", kid["token"].as_str().unwrap());
    assert_eq!(visit(&app, &base).await.0, 404);
    let uri = format!(
        "/api/contact-shares/{}/decision",
        kid["id"].as_str().unwrap()
    );
    let yes = json!({"approve": true});
    assert_eq!(
        send(&app, "POST", &uri, Some(&leo), Some(yes.clone()))
            .await
            .status,
        403
    );
    ok(&app, "POST", &uri, &mom, Some(yes)).await;
    assert_eq!(visit(&app, &base).await.0, 200);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn visitors_change_contacts_only_where_a_link_lets_them(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let school = book(&app, &mom, "School", "family").await;
    let club = book(&app, &mom, "Club", "mine").await;
    let private = book(&app, &mom, "Private", "mine").await;
    let secret = contact(
        &app,
        &mom,
        json!({"name": "Doctor", "address_book_id": private}),
    )
    .await;
    let secret = secret["id"].as_str().unwrap();
    let bea = contact(
        &app,
        &mom,
        json!({"given_name": "Bea", "family_name": "Morel", "address_book_id": school,
               "notes": "owes us money", "tags": ["parents"], "favorite": true,
               "related": [{"label": "friend", "name": "Doctor", "contact_id": secret}]}),
    )
    .await;
    let bea = bea["id"].as_str().unwrap();
    let call = |method: &'static str, uri: String, body: Option<Value>| {
        let app = app.clone();
        async move {
            let r = send(&app, method, &uri, None, body).await;
            (r.status, r.json)
        }
    };

    // Off by default: a link only shows.
    let both = json!({"address_book_ids": [school, club]});
    let (_, link) = share(&app, &mom, both).await;
    assert_eq!(link["allow_edit"], false);
    let base = format!("/api/c/{}", link["token"].as_str().unwrap());
    let (_, info) = visit(&app, &base).await;
    assert_eq!(info["books"][0]["can_edit"], false);
    let one = format!("{base}/contacts/{bea}");
    let zed = json!({"name": "Zed"});
    let r = call("POST", format!("{base}/contacts"), Some(zed.clone())).await;
    assert_eq!(r.0, 403, "{r:?}");
    let r = call("PATCH", one.clone(), Some(zed.clone())).await;
    assert_eq!(r.0, 403, "{r:?}");
    assert_eq!(call("DELETE", one.clone(), None).await.0, 403);
    assert_eq!(call("DELETE", format!("{one}/photo"), None).await.0, 403);

    // On: change, without losing what the visitor doesn't see or being able to set it.
    let body = json!({"address_book_ids": [school, club], "allow_edit": true});
    let (s, link) = share(&app, &mom, body).await;
    assert_eq!((s, &link["allow_edit"]), (201, &json!(true)));
    let base = format!("/api/c/{}", link["token"].as_str().unwrap());
    let one = format!("{base}/contacts/{bea}");
    let (_, info) = visit(&app, &base).await;
    assert_eq!(info["books"][1]["can_edit"], true);
    let (s, shown) = call(
        "PATCH",
        one.clone(),
        Some(
            json!({"given_name": "Béa", "phones": [{"label": "mobile", "value": "079"}],
                    "notes": "hacked", "tags": [], "favorite": false,
                    "related": [{"label": "friend", "name": "Doctor"},
                                {"label": "", "name": "Eve", "contact_id": secret}]}),
        ),
    )
    .await;
    assert_eq!(s, 200, "{shown:?}");
    assert_eq!(shown["name"], "Béa Morel");
    assert_eq!(shown["notes"], "");
    assert!(shown.get("tags").is_none());
    let real = ok(&app, "GET", &format!("/api/contacts/{bea}"), &mom, None).await;
    assert_eq!(real["name"], "Béa Morel");
    assert_eq!(real["phones"][0]["value"], "079");
    assert_eq!(real["notes"], "owes us money");
    assert_eq!(real["tags"], json!(["parents"]));
    assert_eq!(real["favorite"], true);
    assert_eq!(real["related"][0]["contact_id"], json!(secret));
    assert_eq!(real["related"][1]["contact_id"], Value::Null);

    // Add, to a book of the link only.
    let add = format!("{base}/contacts");
    let (s, new) = call(
        "POST",
        add.clone(),
        Some(json!({"name": "Zed", "address_book_id": club})),
    )
    .await;
    assert_eq!(s, 201, "{new:?}");
    assert_eq!(new["address_book_id"], json!(club));
    let other = json!({"name": "Zed", "address_book_id": private});
    assert_eq!(call("POST", add.clone(), Some(other)).await.0, 404);
    assert_eq!(call("POST", add.clone(), Some(json!({}))).await.0, 400);

    // Nothing of another book, even by its id; a contact can't leave its book.
    let out = format!("{base}/contacts/{secret}");
    assert_eq!(call("PATCH", out.clone(), Some(zed.clone())).await.0, 404);
    assert_eq!(call("DELETE", out.clone(), None).await.0, 404);
    assert_eq!(call("DELETE", format!("{out}/photo"), None).await.0, 404);
    let moved = json!({"name": "Zed", "address_book_id": private});
    let new = format!("{base}/contacts/{}", new["id"].as_str().unwrap());
    let (_, kept) = call("PATCH", new.clone(), Some(moved)).await;
    assert_eq!(kept["address_book_id"], json!(club));

    // Delete.
    assert_eq!(call("DELETE", new.clone(), None).await.0, 204);
    assert_eq!(call("DELETE", new, None).await.0, 404);
    let (_, list) = visit(&app, &add).await;
    assert_eq!(names(&list), ["Béa Morel"]);

    // A read-only book stays so, and can't be the only one of a link that lets people change it.
    sqlx::query("UPDATE address_books SET read_only = true WHERE id = $1::uuid")
        .bind(&school)
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(call("DELETE", one.clone(), None).await.0, 403);
    let (_, info) = visit(&app, &base).await;
    assert_eq!(info["books"][0]["can_edit"], false);
    assert_eq!(info["books"][1]["can_edit"], true);
    let body = json!({"address_book_ids": [school], "allow_edit": true});
    assert_eq!(share(&app, &mom, body).await.0, 400);
    sqlx::query("UPDATE address_books SET read_only = false")
        .execute(&db)
        .await
        .unwrap();

    // A stopped link changes nothing any more.
    let uri = format!("/api/contact-shares/{}", link["id"].as_str().unwrap());
    ok(&app, "DELETE", &uri, &mom, None).await;
    assert_eq!(call("DELETE", one, None).await.0, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_password_and_the_creators_rights_guard_changes(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let (ana, ana_id) = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let people = json!({"name": "Parents", "members": [{"user_id": ana_id, "role": "edit"}]});
    let space = ok(&app, "POST", "/api/spaces", &mom, Some(people)).await;
    let school = book(&app, &mom, "School", space["id"].as_str().unwrap()).await;
    let (s, link) = share(
        &app,
        &ana,
        json!({"address_book_ids": [school], "allow_edit": true, "include_notes": true,
               "password": "cake4all"}),
    )
    .await;
    assert_eq!(s, 201, "{link:?}");
    let base = format!("/api/c/{}", link["token"].as_str().unwrap());
    let zed = json!({"name": "Zed", "notes": "Room 12"});
    let uri = format!("{base}/contacts");
    let r = send(&app, "POST", &uri, None, Some(zed.clone())).await;
    assert_eq!(r.status, 401);
    let pw = json!({"password": "cake4all"});
    let r = send(&app, "POST", &format!("{base}/unlock"), None, Some(pw)).await;
    let grant = r.json["grant"].as_str().unwrap().to_string();
    let uri = format!("{uri}?grant={grant}");
    let r = send(&app, "POST", &uri, None, Some(zed.clone())).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    // Notes go with the link that includes them.
    assert_eq!(r.json["notes"], "Room 12");

    // The creator can only read the space now: so can the visitors.
    sqlx::query(
        "UPDATE space_members m SET role = 'read' FROM users u
         WHERE u.id = m.user_id AND u.email = 'ana@example.com'",
    )
    .execute(&db)
    .await
    .unwrap();
    let (_, info) = visit(&app, &format!("{base}?grant={grant}")).await;
    assert_eq!(info["books"][0]["can_edit"], false, "{info:?}");
    let r = send(&app, "POST", &uri, None, Some(zed)).await;
    assert_eq!(r.status, 403);
}
