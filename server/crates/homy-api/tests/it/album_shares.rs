//! Links to albums: what visitors see, download and send.

use crate::common;
use crate::files_view::{get_raw, member, png, zip_entries};
use crate::guests::join;
use axum::{Router, body::Body, http::Request};
use common::*;
use image::{ExtendedColorType, ImageEncoder};
use serde_json::{Value, json};
use sqlx::PgPool;

/// EXIF as phones write it: turned on its side, taken somewhere.
fn exif() -> Vec<u8> {
    let mut t = b"II*\0\x08\0\0\0".to_vec();
    let entry = |t: &mut Vec<u8>, tag: u16, kind: u16, count: u32, value: [u8; 4]| {
        t.extend(tag.to_le_bytes());
        t.extend(kind.to_le_bytes());
        t.extend(count.to_le_bytes());
        t.extend(value);
    };
    t.extend(2u16.to_le_bytes());
    entry(&mut t, 0x0112, 3, 1, [6, 0, 0, 0]);
    // The GPS fields follow this directory, 38 bytes in.
    entry(&mut t, 0x8825, 4, 1, 38u32.to_le_bytes());
    t.extend(0u32.to_le_bytes());
    t.extend(1u16.to_le_bytes());
    // Where the camera says it is, in a text easy to look for.
    entry(&mut t, 0x001d, 2, 8, 56u32.to_le_bytes());
    t.extend(0u32.to_le_bytes());
    t.extend(b"GPSHOME\0");
    t
}

fn jpeg(shade: u8) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = image::codecs::jpeg::JpegEncoder::new(&mut out);
    e.set_exif_metadata(exif()).unwrap();
    e.write_image(&[shade; 64 * 48 * 3], 64, 48, ExtendedColorType::Rgb8)
        .unwrap();
    out
}

const HOME: &[u8] = b"GPSHOME";

fn has(bytes: &[u8], what: &[u8]) -> bool {
    bytes.windows(what.len()).any(|w| w == what)
}

async fn form(
    app: &Router,
    uri: &str,
    token: &str,
    fields: &[(&str, &str)],
    (name, mime, bytes): (&str, &str, &[u8]),
) -> (u16, Value) {
    let b = "homyboundary";
    let mut body = Vec::new();
    for (k, v) in fields {
        body.extend(
            format!("--{b}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    body.extend(
        format!(
            "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
             Content-Type: {mime}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend(bytes);
    body.extend(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post(uri)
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

async fn photo(app: &Router, t: &str, name: &str, bytes: &[u8], space: &str) -> String {
    let file = (name, "image/jpeg", bytes);
    let (s, v) = form(app, "/api/photos", t, &[("space", space)], file).await;
    assert_eq!(s, 201, "{v:?}");
    v["id"].as_str().unwrap().into()
}

async fn album(app: &Router, t: &str, name: &str, parent: Option<&str>, space: &str) -> String {
    let body = json!({"name": name, "parent_id": parent, "space": space});
    let r = send(app, "POST", "/api/albums", Some(t), Some(body)).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["id"].as_str().unwrap().into()
}

async fn put_in(app: &Router, t: &str, album: &str, photos: &[&str]) {
    let uri = format!("/api/albums/{album}/photos");
    let r = send(
        app,
        "POST",
        &uri,
        Some(t),
        Some(json!({"photo_ids": photos})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

async fn share(app: &Router, t: &str, body: Value) -> (u16, Value) {
    let r = send(app, "POST", "/api/files/shares", Some(t), Some(body)).await;
    (r.status, r.json)
}

async fn change(app: &Router, t: &str, link: &Value, body: Value) -> (u16, Value) {
    let uri = format!("/api/files/shares/{}", link["id"].as_str().unwrap());
    let r = send(app, "PATCH", &uri, Some(t), Some(body)).await;
    (r.status, r.json)
}

fn at(link: &Value, rest: &str) -> String {
    format!("/api/s/{}{rest}", link["token"].as_str().unwrap())
}

async fn visit(app: &Router, uri: &str) -> (u16, Value) {
    let r = send(app, "GET", uri, None, None).await;
    (r.status, r.json)
}

fn ids(v: &Value) -> Vec<&str> {
    let all = v["photos"].as_array().unwrap();
    all.iter().map(|p| p["id"].as_str().unwrap()).collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_visitor_sees_the_album_and_nothing_else(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let mom = owner(&app).await;
    let ana = member(&app, &mom, "ana@example.com").await;
    let trip = album(&app, &mom, "Trip", None, "family").await;
    let day = album(&app, &mom, "Day 1", Some(&trip), "family").await;
    let best = album(&app, &mom, "Best", None, "family").await;
    let hidden = album(&app, &ana, "Ana's", Some(&trip), "mine").await;
    let both = photo(&app, &mom, "both.jpg", &jpeg(10), "family").await;
    let deep = photo(&app, &mom, "deep.jpg", &jpeg(20), "family").await;
    let mine = photo(&app, &mom, "mine.jpg", &jpeg(30), "mine").await;
    let other = photo(&app, &mom, "other.jpg", &jpeg(40), "family").await;
    let anas = photo(&app, &ana, "anas.jpg", &jpeg(50), "mine").await;
    // Its home is Best, and it is in Trip too.
    let r = send(
        &app,
        "POST",
        "/api/photos/file",
        Some(&mom),
        Some(json!({"photo_ids": [both], "album_id": best})),
    )
    .await;
    assert_eq!(r.status, 200);
    put_in(&app, &mom, &trip, &[&both, &mine]).await;
    put_in(&app, &mom, &day, &[&deep]).await;
    put_in(&app, &ana, &trip, &[&anas]).await;
    put_in(&app, &ana, &hidden, &[&anas]).await;
    drain(&state, 50).await;

    let uri = format!("/api/albums/{trip}/reach");
    let r = send(&app, "GET", &uri, Some(&mom), None).await;
    assert_eq!(r.json, json!({"photos": 3, "albums": 1, "private": 1}));

    let (s, link) = share(&app, &mom, json!({"album_id": trip})).await;
    assert_eq!(s, 201, "{link:?}");
    assert_eq!(link["album_id"], trip.as_str());
    assert_eq!(link["allow_uploads"], false);
    assert_eq!(link["strip_location"], false);
    let (s, info) = visit(&app, &at(&link, "")).await;
    assert_eq!(s, 200);
    assert_eq!(
        (&info["album"], &info["folder"]),
        (&json!(true), &json!(false))
    );

    let (s, top) = visit(&app, &at(&link, "/album")).await;
    assert_eq!(s, 200, "{top:?}");
    let mut seen = ids(&top);
    seen.sort();
    let mut want = vec![both.as_str(), mine.as_str()];
    want.sort();
    assert_eq!(seen, want, "in two albums, in both; Ana's own isn't there");
    let subs = top["albums"].as_array().unwrap();
    assert_eq!(subs.len(), 1, "Ana's own album isn't there");
    assert_eq!(subs[0]["name"], "Day 1");
    let keys: Vec<_> = top["photos"][0].as_object().unwrap().keys().collect();
    assert_eq!(keys.len(), 7, "nothing more is told: {keys:?}");
    let (s, sub) = visit(&app, &at(&link, &format!("/album?album={day}"))).await;
    assert_eq!(s, 200);
    assert_eq!(ids(&sub), [deep.as_str()]);
    assert_eq!(sub["trail"][0]["name"], "Trip");

    for id in [&both, &deep, &mine] {
        for what in ["thumbnail", "file", "file?download=true"] {
            let uri = at(&link, &format!("/photos/{id}/{what}"));
            assert_eq!(get_raw(&app, "", &uri).await.0, 200, "{uri}");
        }
    }
    for id in [&other, &anas] {
        for what in ["thumbnail", "file", "video"] {
            let uri = at(&link, &format!("/photos/{id}/{what}"));
            assert_eq!(get_raw(&app, "", &uri).await.0, 404, "{uri}");
        }
    }
    for id in [&best, &hidden] {
        let (s, _) = visit(&app, &at(&link, &format!("/album?album={id}"))).await;
        assert_eq!(s, 404);
        let uri = at(&link, &format!("/zip?album={id}"));
        assert_eq!(get_raw(&app, "", &uri).await.0, 404);
    }
    // By paths, an album would be another set of photos, with their location.
    for what in ["tree", "content", "thumbnail"] {
        assert_eq!(visit(&app, &at(&link, &format!("/{what}"))).await.0, 404);
    }

    let (s, _, zip) = get_raw(&app, "", &at(&link, "/zip")).await;
    assert_eq!(s, 200);
    let mut names: Vec<_> = zip_entries(&zip).into_iter().map(|e| e.0).collect();
    names.sort();
    assert_eq!(
        names,
        ["Trip/Day 1/deep.jpg", "Trip/both.jpg", "Trip/mine.jpg"]
    );

    // Listed by album; without downloads, only shown; Photos off, gone.
    let uri = format!("/api/files/shares?album_id={trip}");
    let r = send(&app, "GET", &uri, Some(&mom), None).await;
    assert_eq!(r.json[0]["views"], 1);
    let (s, _) = change(&app, &mom, &link, json!({"allow_download": false})).await;
    assert_eq!(s, 200);
    let file = at(&link, &format!("/photos/{both}/file"));
    assert_eq!(get_raw(&app, "", &file).await.0, 200);
    let down = format!("{file}?download=true");
    assert_eq!(get_raw(&app, "", &down).await.0, 403);
    assert_eq!(get_raw(&app, "", &at(&link, "/zip")).await.0, 403);
    let r = send(
        &app,
        "PUT",
        "/api/households/current/apps",
        Some(&mom),
        Some(json!({"enabled": ["documents"]})),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    assert_eq!(visit(&app, &at(&link, "")).await.0, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_location_stays_home_when_asked(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let mom = owner(&app).await;
    let trip = album(&app, &mom, "Trip", None, "mine").await;
    let p = photo(&app, &mom, "home.jpg", &jpeg(90), "mine").await;
    put_in(&app, &mom, &trip, &[&p]).await;
    let (_, open) = share(&app, &mom, json!({"album_id": trip})).await;
    let (_, shut) = share(
        &app,
        &mom,
        json!({"album_id": trip, "strip_location": true}),
    )
    .await;
    // Before its thumbnail is made, the thumbnail is the photo itself.
    for ready in [false, true] {
        if ready {
            drain(&state, 50).await;
        }
        for what in ["thumbnail", "file", "file?download=true"] {
            let uri = at(&shut, &format!("/photos/{p}/{what}"));
            let (s, _, bytes) = get_raw(&app, "", &uri).await;
            assert_eq!(s, 200, "{what}");
            assert!(!has(&bytes, HOME), "{what}, ready: {ready}");
        }
    }
    let uri = format!("/photos/{p}/file?download=true");
    let (_, _, clean) = get_raw(&app, "", &at(&shut, &uri)).await;
    assert!(has(&clean, b"Exif"), "it is still turned upright");
    let (_, _, whole) = get_raw(&app, "", &at(&open, &uri)).await;
    assert_eq!(whole, jpeg(90), "without the option, the file as it is");
    for (link, there) in [(&shut, false), (&open, true)] {
        let (s, _, zip) = get_raw(&app, "", &at(link, "/zip")).await;
        assert_eq!(s, 200);
        let files = zip_entries(&zip);
        assert_eq!(files[0].0, "Trip/home.jpg");
        assert_eq!(has(&files[0].1, HOME), there);
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_shared_video_plays_without_its_location(db: PgPool) {
    if !homy_core::video::available() {
        eprintln!("no ffmpeg: skipped");
        return;
    }
    let (app, state) = test_app_with_state(db, &[]);
    let mom = owner(&app).await;
    let src = std::env::temp_dir().join(format!("homy-{}.mov", uuid::Uuid::now_v7()));
    let made = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=5:duration=1",
        ])
        .args(["-metadata", "location=+46.2044+006.1432/"])
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p"])
        .arg(&src)
        .status()
        .unwrap();
    assert!(made.success());
    let bytes = std::fs::read(&src).unwrap();
    std::fs::remove_file(&src).unwrap();
    let trip = album(&app, &mom, "Trip", None, "mine").await;
    let file = ("clip.mov", "video/quicktime", bytes.as_slice());
    let (s, v) = form(&app, "/api/photos", &mom, &[("space", "mine")], file).await;
    assert_eq!(s, 201, "{v:?}");
    let id = v["id"].as_str().unwrap();
    put_in(&app, &mom, &trip, &[id]).await;
    drain(&state, 50).await;
    let (_, link) = share(
        &app,
        &mom,
        json!({"album_id": trip, "strip_location": true}),
    )
    .await;
    // Twice: made, then kept.
    for _ in 0..2 {
        let req = Request::get(at(&link, &format!("/photos/{id}/video")))
            .header("range", "bytes=0-")
            .body(Body::empty())
            .unwrap();
        let (s, _, part) = send_raw(&app, req).await;
        assert_eq!(s, 206);
        assert!(part.len() > 100 && !has(&part, b"+46.2044"));
    }
    let uri = at(&link, &format!("/photos/{id}/file?download=true"));
    let (s, _, down) = get_raw(&app, "", &uri).await;
    assert_eq!(s, 200);
    assert!(!has(&down, b"+46.2044"));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn visitors_photos_wait_to_be_accepted(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let mom = owner(&app).await;
    let ana = member(&app, &mom, "ana@example.com").await;
    let party = album(&app, &mom, "Party", None, "family").await;
    let (_, link) = share(&app, &mom, json!({"album_id": party})).await;
    let send_to = at(&link, "/photos");
    let good = ("cake.jpg", "image/jpeg", &*jpeg(10));
    let (s, _) = form(&app, &send_to, "", &[], good).await;
    assert_eq!(s, 403, "only when the link takes photos");
    let (s, l) = change(&app, &mom, &link, json!({"allow_uploads": true})).await;
    assert_eq!((s, &l["allow_uploads"]), (200, &json!(true)));
    assert_eq!(l["token"], link["token"], "the same address");

    let (s, v) = form(&app, &send_to, "", &[("name", " Zoé ")], good).await;
    assert_eq!(s, 202, "{v:?}");
    let (s, _) = form(&app, &send_to, "", &[], ("b.png", "image/png", &png())).await;
    assert_eq!(s, 202);
    for bad in [
        ("notes.txt", "text/plain", b"hello".as_slice()),
        ("fake.jpg", "image/jpeg", b"not a photo".as_slice()),
        ("fake.mp4", "video/mp4", b"not a video".as_slice()),
    ] {
        assert_eq!(form(&app, &send_to, "", &[], bad).await.0, 400, "{}", bad.0);
    }

    // Nowhere yet: not in the album, the timeline or Files.
    drain(&state, 50).await;
    let r = send(&app, "GET", "/api/photos", Some(&mom), None).await;
    assert_eq!(r.json["total"], 0);
    let r = send(
        &app,
        "GET",
        "/api/files/tree?path=shared/Photos",
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.json["files"], json!([]));
    assert_eq!(ids(&visit(&app, &at(&link, "/album")).await.1).len(), 0);

    // Any member who can edit the album answers.
    let r = send(&app, "GET", "/api/visitor-photos", Some(&ana), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 2, "{:?}", r.json);
    assert_eq!(r.json[0]["visitor_name"], "Zoé");
    assert_eq!(r.json[0]["album_name"], "Party");
    let (cake, b) = (&r.json[0]["id"], &r.json[1]["id"]);
    let thumb = format!("/api/visitor-photos/{}/thumbnail", cake.as_str().unwrap());
    let (s, ct, _) = get_raw(&app, &ana, &thumb).await;
    assert_eq!((s, ct.as_str()), (200, "image/jpeg"));
    assert_eq!(get_raw(&app, "", &thumb).await.0, 401);
    let answer = async |t: &str, id: &Value, accept: bool| {
        let body = json!({"ids": [id], "accept": accept});
        let r = send(
            &app,
            "POST",
            "/api/visitor-photos/decision",
            Some(t),
            Some(body),
        )
        .await;
        assert_eq!(r.status, 200, "{:?}", r.json);
        r.json["count"].as_i64().unwrap()
    };
    // Not a child whose own uploads need a guardian.
    let child = json!({"role": "member", "profile": "child"});
    let (leo, _) = join(&app, &mom, "leo@example.com", child).await;
    assert_eq!(answer(&leo, cake, true).await, 0);
    assert_eq!(answer(&ana, cake, true).await, 1);
    assert_eq!(answer(&mom, cake, false).await, 0, "answered already");
    assert_eq!(answer(&mom, b, false).await, 1);
    drain(&state, 50).await;
    let (_, now) = visit(&app, &at(&link, "/album")).await;
    assert_eq!(ids(&now).len(), 1);
    let files: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM files WHERE filename IN ('b.png') OR filename LIKE 'visitor-%'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(
        files, 0,
        "what was declined, and the stand-ins, are deleted"
    );

    // A link takes so many; deleting the album deletes what waits.
    let (s, _) = form(&app, &send_to, "", &[], good).await;
    assert_eq!(s, 202);
    sqlx::query(
        "UPDATE files SET size_bytes = 6000000000 WHERE id = (SELECT file_id FROM share_uploads)",
    )
    .execute(&db)
    .await
    .unwrap();
    assert_eq!(form(&app, &send_to, "", &[], good).await.0, 409);
    let uri = format!("/api/albums/{party}");
    assert_eq!(
        send(&app, "DELETE", &uri, Some(&mom), None).await.status,
        204
    );
    homy_core::photos::shared::sweep(&db, &state.storage)
        .await
        .unwrap();
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM share_uploads)
              + (SELECT count(*) FROM files WHERE filename LIKE 'visitor-%')",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(left, 0);
    assert_eq!(visit(&app, &at(&link, "")).await.0, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn passwords_changes_and_permissions(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let ana = member(&app, &mom, "ana@example.com").await;
    let trip = album(&app, &mom, "Trip", None, "family").await;
    let private = album(&app, &mom, "Private", None, "mine").await;
    let (s, _) = share(&app, &ana, json!({"album_id": private})).await;
    assert_eq!(s, 404);
    let r = send(
        &app,
        "GET",
        &format!("/api/albums/{private}/reach"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    let (_, link) = share(
        &app,
        &mom,
        json!({"album_id": trip, "password": "cake4all"}),
    )
    .await;
    let uri = at(&link, "/unlock");
    let unlock = async |pw: &str| {
        let r = send(&app, "POST", &uri, None, Some(json!({"password": pw}))).await;
        (r.status, r.json["grant"].as_str().unwrap_or("").to_string())
    };
    assert_eq!(visit(&app, &at(&link, "")).await.1["locked"], true);
    assert_eq!(visit(&app, &at(&link, "/album")).await.0, 401);
    assert_eq!(get_raw(&app, "", &at(&link, "/zip")).await.0, 401);
    let (s, grant) = unlock("cake4all").await;
    assert_eq!(s, 200);
    let inside = at(&link, &format!("/album?grant={grant}"));
    assert_eq!(visit(&app, &inside).await.0, 200);
    // Another password: the former grant is worth nothing.
    let (s, _) = change(&app, &mom, &link, json!({"password": "pie4all"})).await;
    assert_eq!(s, 200);
    assert_eq!(visit(&app, &inside).await.0, 401);
    for _ in 0..10 {
        assert_eq!(unlock("nope").await.0, 401);
    }
    assert_eq!(unlock("pie4all").await.0, 429, "no guessing on and on");
    let (_, l) = change(&app, &mom, &link, json!({"password": null})).await;
    assert_eq!(l["has_password"], false);
    assert_eq!(visit(&app, &at(&link, "/album")).await.0, 200);

    // Only the creator or a manager changes it; not into the past; not once stopped.
    let (s, _) = change(&app, &ana, &link, json!({"allow_download": false})).await;
    assert_eq!(s, 404);
    let past = json!({"expires_at": "2020-01-01T00:00:00Z"});
    assert_eq!(change(&app, &mom, &link, past).await.0, 400);
    let id = link["id"].as_str().unwrap();
    let uri = format!("/api/files/shares/{id}");
    send(&app, "DELETE", &uri, Some(&mom), None).await;
    let (s, _) = change(&app, &mom, &link, json!({"allow_download": true})).await;
    assert_eq!(s, 404);
    assert_eq!(visit(&app, &at(&link, "/album")).await.0, 404);

    // A child's link waits; opened wider once approved, it waits again; narrower, it doesn't.
    let child = json!({"role": "member", "profile": "child"});
    let (leo, _) = join(&app, &mom, "leo@example.com", child).await;
    let body = json!({"album_id": trip, "strip_location": true});
    let (_, kid) = share(&app, &leo, body).await;
    assert_eq!(kid["status"], "pending");
    let decision = format!("/api/files/shares/{}/decision", kid["id"].as_str().unwrap());
    let yes = Some(json!({"approve": true}));
    let r = send(&app, "POST", &decision, Some(&mom), yes).await;
    assert_eq!(r.status, 204);
    let (_, l) = change(&app, &leo, &kid, json!({"allow_download": false})).await;
    assert_eq!(l["status"], "active");
    let (_, l) = change(&app, &leo, &kid, json!({"strip_location": false})).await;
    assert_eq!(l["status"], "pending");
    assert_eq!(visit(&app, &at(&kid, "")).await.0, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn only_who_edits_an_album_lets_others_add_to_it(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let ana = member(&app, &mom, "ana@example.com").await;
    let trip = album(&app, &mom, "Trip", None, "family").await;
    let body = json!({"album_id": trip, "allow_uploads": true});
    let (s, link) = share(&app, &ana, body.clone()).await;
    assert_eq!(s, 201, "{link:?}");
    // Ana may only read the album from now on: her link stops taking photos, not showing them.
    let r = send(&app, "GET", "/api/me", Some(&ana), None).await;
    let me = r.json["user"]["id"].as_str().unwrap().to_string();
    let users = json!([{"user_id": me, "role": "read"}]);
    let r = send(
        &app,
        "POST",
        "/api/spaces",
        Some(&mom),
        Some(json!({"name": "Readers", "members": users})),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    let space = r.json["id"].as_str().unwrap();
    let uri = format!("/api/albums/{trip}");
    let r = send(
        &app,
        "PATCH",
        &uri,
        Some(&mom),
        Some(json!({"space": space})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let (s, info) = visit(&app, &at(&link, "")).await;
    assert_eq!((s, &info["allow_uploads"]), (200, &json!(false)));
    let good = ("cake.jpg", "image/jpeg", &*jpeg(10));
    let (s, _) = form(&app, &at(&link, "/photos"), "", &[], good).await;
    assert_eq!(s, 403);
    assert_eq!(share(&app, &ana, body).await.0, 403);
    // Files and folders have neither option.
    crate::files_ops::put(&app, &mom, "shared/Files", "a.txt", b"a", "ask").await;
    for option in ["allow_uploads", "strip_location"] {
        let mut b = json!({"path": "shared/Files/a.txt"});
        b[option] = json!(true);
        assert_eq!(share(&app, &mom, b).await.0, 400);
    }
}
