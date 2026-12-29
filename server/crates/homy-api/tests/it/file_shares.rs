use crate::common;
use crate::files_ops::put;
use crate::files_view::{get_raw, member, png, zip_entries};
use crate::guests::join;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn share(app: &Router, token: &str, body: Value) -> (u16, Value) {
    let r = send(app, "POST", "/api/files/shares", Some(token), Some(body)).await;
    (r.status, r.json)
}

/// A visitor's request: no account.
async fn visit(app: &Router, uri: &str) -> (u16, Value) {
    let r = send(app, "GET", uri, None, None).await;
    (r.status, r.json)
}

async fn mkdir(app: &Router, token: &str, parent: &str, name: &str) {
    let r = send(
        app,
        "POST",
        "/api/files/folders",
        Some(token),
        Some(json!({"parent": parent, "name": name})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_link_shows_its_folder_and_nothing_else(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    mkdir(&app, &mom, "shared/Files", "Plans").await;
    mkdir(&app, &mom, "shared/Files/Plans", "Kitchen").await;
    mkdir(&app, &mom, "shared/Files", "Private").await;
    put(
        &app,
        &mom,
        "shared/Files/Plans",
        "floor.txt",
        b"the floor",
        "ask",
    )
    .await;
    put(
        &app,
        &mom,
        "shared/Files/Plans/Kitchen",
        "oven.png",
        &png(),
        "ask",
    )
    .await;
    put(
        &app,
        &mom,
        "shared/Files/Private",
        "secret.txt",
        b"no",
        "ask",
    )
    .await;

    // Spaces and apps can't be shared.
    let (s, _) = share(&app, &mom, json!({"path": "shared/Files"})).await;
    assert_eq!(s, 400);
    let (s, _) = share(&app, &mom, json!({"path": "shared/Files/Nope"})).await;
    assert_eq!(s, 404);
    let (s, link) = share(&app, &mom, json!({"path": "shared/Files/Plans"})).await;
    assert_eq!(s, 201, "{link:?}");
    assert_eq!(link["status"], "active");
    assert_eq!(link["folder"], true);
    let token = link["token"].as_str().unwrap().to_string();
    assert!(token.starts_with("hs_"));

    let (s, info) = visit(&app, &format!("/api/s/{token}")).await;
    assert_eq!(s, 200, "{info:?}");
    assert_eq!(info["name"], "Plans");
    assert_eq!(info["locked"], false);
    let (s, tree) = visit(&app, &format!("/api/s/{token}/tree")).await;
    assert_eq!(s, 200, "{tree:?}");
    assert_eq!(tree["folders"][0]["name"], "Kitchen");
    assert_eq!(tree["folders"][0]["path"], "Kitchen");
    assert_eq!(tree["files"][0]["path"], "floor.txt");
    let (s, sub) = visit(&app, &format!("/api/s/{token}/tree?path=Kitchen")).await;
    assert_eq!(s, 200);
    assert_eq!(sub["files"][0]["path"], "Kitchen/oven.png");
    assert_eq!(sub["files"][0]["has_thumb"], true);

    // Bytes, a thumbnail and the folder as a ZIP.
    let (s, _, bytes) = get_raw(&app, "", &format!("/api/s/{token}/content?path=floor.txt")).await;
    assert_eq!((s, bytes.as_slice()), (200, b"the floor".as_slice()));
    let (s, ct, _) = get_raw(
        &app,
        "",
        &format!("/api/s/{token}/thumbnail?path=Kitchen/oven.png"),
    )
    .await;
    assert_eq!((s, ct.as_str()), (200, "image/jpeg"));
    let (s, _, zip) = get_raw(&app, "", &format!("/api/s/{token}/zip")).await;
    assert_eq!(s, 200);
    let mut names: Vec<String> = zip_entries(&zip).into_iter().map(|(n, _)| n).collect();
    names.sort();
    assert_eq!(names, vec!["Plans/Kitchen/oven.png", "Plans/floor.txt"]);

    // Nothing outside the folder.
    for bad in [
        "../Private/secret.txt",
        "..",
        "Kitchen/../../Private",
        "/Private/secret.txt",
    ] {
        let (s, _) = visit(
            &app,
            &format!(
                "/api/s/{token}/content?path={}",
                crate::files_view::urlencoding(bad)
            ),
        )
        .await;
        assert!(s == 400 || s == 404, "{bad}: {s}");
    }
    let (s, _) = visit(&app, "/api/s/hs_nope").await;
    assert_eq!(s, 404);

    // Its creator sees it, with its views; moved, it still works.
    let r = send(
        &app,
        "GET",
        "/api/files/shares?path=shared/Files/Plans",
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.json[0]["views"], 1);
    assert_eq!(r.json[0]["token"], token.as_str());
    let r = send(
        &app,
        "POST",
        "/api/files/transfer",
        Some(&mom),
        Some(json!({"paths": ["shared/Files/Plans"], "target": "shared/Files/Private", "copy": false})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let (s, tree) = visit(&app, &format!("/api/s/{token}/tree")).await;
    assert_eq!(s, 200);
    assert_eq!(tree["files"][0]["path"], "floor.txt");
    // Still only the shared folder, not its new parent.
    let (s, _) = visit(
        &app,
        &format!("/api/s/{token}/content?path=..%2Fsecret.txt"),
    )
    .await;
    assert!(s == 400 || s == 404);

    // In the Trash it stops; restored, it works again; revoked, it is gone.
    let r = send(
        &app,
        "POST",
        "/api/files/delete",
        Some(&mom),
        Some(json!({"paths": ["shared/Files/Private/Plans"]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let (s, _) = visit(&app, &format!("/api/s/{token}")).await;
    assert_eq!(s, 404);
    let all = send(&app, "GET", "/api/files/shares", Some(&mom), None).await;
    assert_eq!(all.json[0]["status"], "gone");
    let trash = send(&app, "GET", "/api/files/trash", Some(&mom), None).await;
    let id = trash.json[0]["id"].clone();
    let r = send(
        &app,
        "POST",
        "/api/files/trash/restore",
        Some(&mom),
        Some(json!({"ids": [id]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let (s, _) = visit(&app, &format!("/api/s/{token}")).await;
    assert_eq!(s, 200);
    let id = link["id"].as_str().unwrap();
    let r = send(
        &app,
        "DELETE",
        &format!("/api/files/shares/{id}"),
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
    let (s, _) = visit(&app, &format!("/api/s/{token}")).await;
    assert_eq!(s, 404);
    let all = send(&app, "GET", "/api/files/shares", Some(&mom), None).await;
    assert_eq!(all.json[0]["status"], "revoked");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn passwords_expiry_and_downloads(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    put(&app, &mom, "shared/Files", "plan.txt", b"the plan", "ask").await;

    let (s, _) = share(
        &app,
        &mom,
        json!({"path": "shared/Files/plan.txt", "expires_at": "2000-01-01T00:00:00Z"}),
    )
    .await;
    assert_eq!(s, 400);
    let (s, _) = share(
        &app,
        &mom,
        json!({"path": "shared/Files/plan.txt", "password": "ab"}),
    )
    .await;
    assert_eq!(s, 400);
    let (s, link) = share(
        &app,
        &mom,
        json!({"path": "shared/Files/plan.txt", "password": "open sesame", "allow_download": false}),
    )
    .await;
    assert_eq!(s, 201, "{link:?}");
    assert_eq!(link["has_password"], true);
    assert_eq!(link["folder"], false);
    let token = link["token"].as_str().unwrap().to_string();

    // Locked until the password is given; it is not counted as a view.
    let (s, info) = visit(&app, &format!("/api/s/{token}")).await;
    assert_eq!(s, 200);
    assert_eq!(info["locked"], true);
    assert_eq!(info["file"], Value::Null);
    let (s, _) = visit(&app, &format!("/api/s/{token}/content")).await;
    assert_eq!(s, 401);
    let r = send(
        &app,
        "POST",
        &format!("/api/s/{token}/unlock"),
        None,
        Some(json!({"password": "wrong"})),
    )
    .await;
    assert_eq!(r.status, 401);
    let r = send(
        &app,
        "POST",
        &format!("/api/s/{token}/unlock"),
        None,
        Some(json!({"password": "open sesame"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let grant = r.json["grant"].as_str().unwrap().to_string();
    let (s, info) = visit(&app, &format!("/api/s/{token}?grant={grant}")).await;
    assert_eq!(s, 200);
    assert_eq!(info["locked"], false);
    assert_eq!(info["file"]["name"], "plan.txt");
    assert_eq!(info["allow_download"], false);
    // Shown, but not downloaded.
    let (s, _, bytes) = get_raw(&app, "", &format!("/api/s/{token}/content?grant={grant}")).await;
    assert_eq!((s, bytes.as_slice()), (200, b"the plan".as_slice()));
    let (s, _) = visit(
        &app,
        &format!("/api/s/{token}/content?grant={grant}&download=true"),
    )
    .await;
    assert_eq!(s, 403);
    let (s, _) = visit(&app, &format!("/api/s/{token}/tree?grant={grant}")).await;
    assert_eq!(s, 404);

    // Expired, it stops.
    sqlx::query("UPDATE file_shares SET expires_at = now() - interval '1 minute'")
        .execute(&db)
        .await
        .unwrap();
    let (s, _) = visit(&app, &format!("/api/s/{token}?grant={grant}")).await;
    assert_eq!(s, 404);
    let all = send(&app, "GET", "/api/files/shares", Some(&mom), None).await;
    assert_eq!(all.json[0]["status"], "expired");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn members_manage_their_links_and_childrens_links_wait(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let ana = member(&app, &mom, "ana@example.com").await;
    let (leo, _) = join(
        &app,
        &mom,
        "leo@example.com",
        json!({"role": "member", "profile": "child"}),
    )
    .await;
    let me = send(&app, "GET", "/api/me", Some(&ana), None).await;
    let ana_space = me.json["user"]["name"].as_str().unwrap().to_string();
    put(
        &app,
        &ana,
        &format!("{ana_space}/Files"),
        "diary.txt",
        b"dear diary",
        "ask",
    )
    .await;
    put(&app, &mom, "shared/Files", "chores.txt", b"chores", "ask").await;

    // Mom can't share what she can't see.
    let (s, _) = share(
        &app,
        &mom,
        json!({"path": format!("{ana_space}/Files/diary.txt")}),
    )
    .await;
    assert_eq!(s, 404);
    let (s, link) = share(
        &app,
        &ana,
        json!({"path": format!("{ana_space}/Files/diary.txt")}),
    )
    .await;
    assert_eq!(s, 201, "{link:?}");
    let id = link["id"].as_str().unwrap().to_string();

    // Members see their own links; managers see everyone's with `all`, and may revoke them.
    let r = send(&app, "GET", "/api/files/shares", Some(&mom), None).await;
    assert_eq!(r.json, json!([]));
    let r = send(&app, "GET", "/api/files/shares?all=true", Some(&mom), None).await;
    assert_eq!(r.json[0]["id"], id.as_str());
    assert_eq!(
        r.json[0]["path"],
        Value::Null,
        "Mom doesn't see where it is"
    );
    assert_eq!(r.json[0]["mine"], false);
    let r = send(&app, "GET", "/api/files/shares?all=true", Some(&ana), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);

    // A child's link waits for a guardian.
    let (s, kid_link) = share(&app, &leo, json!({"path": "shared/Files/chores.txt"})).await;
    assert_eq!(s, 201, "{kid_link:?}");
    assert_eq!(kid_link["status"], "pending");
    let kid_token = kid_link["token"].as_str().unwrap();
    let (s, _) = visit(&app, &format!("/api/s/{kid_token}")).await;
    assert_eq!(s, 404);
    let kid_id = kid_link["id"].as_str().unwrap();
    let decide = |who: String| {
        let app = app.clone();
        let uri = format!("/api/files/shares/{kid_id}/decision");
        async move {
            send(
                &app,
                "POST",
                &uri,
                Some(&who),
                Some(json!({"approve": true})),
            )
            .await
        }
    };
    assert_eq!(decide(ana.clone()).await.status, 403);
    assert_eq!(decide(leo.clone()).await.status, 403);
    assert_eq!(decide(mom.clone()).await.status, 204);
    let (s, _) = visit(&app, &format!("/api/s/{kid_token}")).await;
    assert_eq!(s, 200);

    // Ana can't revoke Mom's links, nor Leo's; Mom revokes Ana's.
    let (_, moms) = share(&app, &mom, json!({"path": "shared/Files/chores.txt"})).await;
    let r = send(
        &app,
        "DELETE",
        &format!("/api/files/shares/{}", moms["id"].as_str().unwrap()),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/files/shares/{id}"),
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_link_has_a_name_visitors_see(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    mkdir(&app, &mom, "shared/Files", "Plans").await;
    let path = "shared/Files/Plans";
    let (s, link) = share(&app, &mom, json!({"path": path, "name": "  Architect "})).await;
    assert_eq!(s, 201, "{link:?}");
    assert_eq!(link["name"], "Architect");
    assert_eq!(link["item_name"], "Plans");
    let (_, bare) = share(&app, &mom, json!({"path": path, "name": " "})).await;
    assert_eq!(bare["name"], "Plans");
    let long = "é".repeat(101);
    let (s, _) = share(&app, &mom, json!({"path": path, "name": long})).await;
    assert_eq!(s, 400);

    let token = link["token"].as_str().unwrap();
    let (s, info) = visit(&app, &format!("/api/s/{token}")).await;
    assert_eq!(s, 200);
    assert_eq!(info["name"], "Architect");

    // Left out, it stays; null takes it away. The address is the same.
    let uri = format!("/api/files/shares/{}", link["id"].as_str().unwrap());
    for (change, want) in [
        (json!({"name": "Builder"}), json!("Builder")),
        (json!({"allow_download": false}), json!("Builder")),
        (json!({"name": null}), json!("Plans")),
    ] {
        let r = send(&app, "PATCH", &uri, Some(&mom), Some(change)).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
        assert_eq!(r.json["name"], want);
        assert_eq!(r.json["token"], token);
    }

    // A name written before visitors saw it stays the members'.
    sqlx::query("UPDATE file_shares SET label = 'Private', title = NULL")
        .execute(&db)
        .await
        .unwrap();
    let list = send(&app, "GET", "/api/files/shares", Some(&mom), None).await;
    assert_eq!(list.json[0]["name"], "Private");
    let (_, info) = visit(&app, &format!("/api/s/{token}")).await;
    assert_eq!(info["name"], "Plans");
    let r = send(
        &app,
        "PATCH",
        &uri,
        Some(&mom),
        Some(json!({"name": "Shown"})),
    )
    .await;
    assert_eq!(r.json["name"], "Shown");
    let (_, info) = visit(&app, &format!("/api/s/{token}")).await;
    assert_eq!(info["name"], "Shown");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_link_that_is_over_can_be_deleted(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let ana = member(&app, &mom, "ana@example.com").await;
    put(&app, &ana, "shared/Files", "note.txt", b"note", "ask").await;
    let forget = |who: &str, id: &Value| {
        let uri = format!("/api/files/shares/{}?forever=true", id.as_str().unwrap());
        let (app, who) = (app.clone(), who.to_string());
        async move { send(&app, "DELETE", &uri, Some(&who), None).await.status }
    };
    let file = json!({"path": "shared/Files/note.txt"});
    let (_, moms) = share(&app, &mom, file.clone()).await;
    let (_, old) = share(&app, &ana, file.clone()).await;
    let (_, late) = share(&app, &ana, file).await;
    assert_eq!(forget(&ana, &old["id"]).await, 409, "it still works");
    let uri = format!("/api/files/shares/{}", old["id"].as_str().unwrap());
    send(&app, "DELETE", &uri, Some(&ana), None).await;
    assert_eq!(forget(&ana, &old["id"]).await, 204);
    assert_eq!(forget(&ana, &old["id"]).await, 404);
    assert_eq!(forget(&ana, &moms["id"]).await, 404, "not hers");
    // Expired: over too, and a manager may delete it.
    sqlx::query("UPDATE file_shares SET expires_at = now() - interval '1 day' WHERE id = $1::uuid")
        .bind(late["id"].as_str().unwrap())
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(forget(&mom, &late["id"]).await, 204);
    let r = send(&app, "GET", "/api/files/shares", Some(&ana), None).await;
    assert_eq!(r.json, json!([]));
}
