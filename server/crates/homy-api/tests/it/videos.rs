use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A short test clip made with ffmpeg, or `None` (and the test is skipped) without it.
fn clip(ext: &str, codec: &[&str]) -> Option<Vec<u8>> {
    if !homy_core::video::available() {
        assert!(std::env::var_os("CI").is_none(), "CI needs ffmpeg");
        eprintln!("skipped: no ffmpeg");
        return None;
    }
    let out = std::env::temp_dir().join(format!("homy-clip-{}.{ext}", uuid::Uuid::now_v7()));
    let ok = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg("testsrc=size=320x240:rate=10:duration=2")
        .args(codec)
        .args(["-metadata", "creation_time=2025-05-12T08:00:00Z"])
        .arg(&out)
        .status()
        .is_ok_and(|s| s.success());
    let bytes = std::fs::read(&out).ok();
    let _ = std::fs::remove_file(&out);
    if !ok {
        eprintln!("skipped: ffmpeg can't encode {codec:?}");
    }
    bytes.filter(|_| ok)
}

fn mp4() -> Option<Vec<u8>> {
    clip("mp4", &["-c:v", "libx264", "-pix_fmt", "yuv420p"])
}

fn hevc_mov() -> Option<Vec<u8>> {
    clip("mov", &["-c:v", "libx265", "-tag:v", "hvc1"])
}

fn png() -> Vec<u8> {
    let img: image::ImageBuffer<image::Rgb<u8>, _> =
        image::ImageBuffer::from_pixel(64, 48, image::Rgb([200, 120, 40]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

async fn post_file(
    app: &Router,
    token: &str,
    uri: &str,
    name: &str,
    mime: &str,
    bytes: &[u8],
    space: &str,
) -> (u16, Value) {
    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"space\"\r\n\r\n{space}\r\n--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: {mime}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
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

/// GET without a session, with an optional Range header: (status, headers, body).
async fn get(
    app: &Router,
    uri: &str,
    range: Option<&str>,
) -> (u16, Vec<(String, String)>, Vec<u8>) {
    let mut req = Request::get(uri);
    if let Some(r) = range {
        req = req.header("range", r);
    }
    let resp = tower::ServiceExt::oneshot(app.clone(), req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let headers = resp
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap()
        .to_vec();
    (status, headers, body)
}

fn header<'a>(h: &'a [(String, String)], name: &str) -> &'a str {
    h.iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
        .unwrap_or("")
}

async fn stream_url(app: &Router, t: &str, id: &str) -> String {
    let r = send(
        app,
        "POST",
        &format!("/api/photos/{id}/stream"),
        Some(t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json["url"].as_str().unwrap().to_string()
}

fn files_under(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p.strip_prefix(dir).unwrap().display().to_string());
            }
        }
    }
    out.sort();
    out
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn videos_get_a_poster_and_play_in_ranges(db: PgPool) {
    let Some(video) = mp4() else { return };
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let support = send(&app, "GET", "/api/photos/support", Some(&t), None).await;
    assert_eq!(support.json["video"], true);

    let (s, p) = post_file(
        &app,
        &t,
        "/api/photos",
        "walk.mp4",
        "video/mp4",
        &video,
        "family",
    )
    .await;
    assert_eq!(s, 201, "{p:?}");
    assert_eq!(p["kind"], "video");
    let id = p["id"].as_str().unwrap().to_string();
    drain(&state, 20).await;

    let p = send(&app, "GET", &format!("/api/photos/{id}"), Some(&t), None)
        .await
        .json;
    assert_eq!(p["status"], "ready");
    assert_eq!(p["duration_ms"], 2000);
    assert_eq!(
        (p["width"].as_i64(), p["height"].as_i64()),
        (Some(320), Some(240))
    );
    assert_eq!(p["taken_at"], "2025-05-12T08:00:00Z");
    // The poster is the thumbnail; the download is the video itself.
    let req = Request::get(format!("/api/photos/{id}/thumbnail"))
        .header("authorization", format!("Bearer {t}"))
        .body(Body::empty())
        .unwrap();
    let (status, mime, _) = send_raw(&app, req).await;
    assert_eq!((status, mime.as_str()), (200, "image/jpeg"));

    // An H.264 MP4 plays as it is, in ranges, without a session.
    let url = stream_url(&app, &t, &id).await;
    let (status, h, body) = get(&app, &url, Some("bytes=0-99")).await;
    assert_eq!(status, 206);
    assert_eq!(body, video[..100]);
    assert_eq!(
        header(&h, "content-range"),
        format!("bytes 0-99/{}", video.len())
    );
    assert_eq!(header(&h, "content-type"), "video/mp4");
    let (status, _, body) = get(&app, &url, Some("bytes=100-")).await;
    assert_eq!(status, 206);
    assert_eq!(body, video[100..]);
    let (status, _, body) = get(&app, &url, None).await;
    assert_eq!((status, body.len()), (200, video.len()));
    let (status, h, _) = get(&app, &url, Some(&format!("bytes={}-", video.len()))).await;
    assert_eq!(status, 416);
    assert_eq!(
        header(&h, "content-range"),
        format!("bytes */{}", video.len())
    );

    // A tampered or expired link doesn't play.
    let (status, _, _) = get(&app, &url.replace("&s=", "&s=00"), Some("bytes=0-9")).await;
    assert_eq!(status, 403);
    let expired = url
        .split('&')
        .map(|p| {
            if p.starts_with("e=") {
                "e=1".to_string()
            } else {
                p.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("&");
    let (status, _, _) = get(&app, &expired, Some("bytes=0-9")).await;
    assert_eq!(status, 403);

    // A still has nothing to play.
    let (_, still) = post_file(
        &app,
        &t,
        "/api/photos",
        "a.png",
        "image/png",
        &png(),
        "family",
    )
    .await;
    let r = send(
        &app,
        "POST",
        &format!("/api/photos/{}/stream", still["id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    // Deleting the video deletes its poster and thumbnail too.
    let r = send(&app, "DELETE", &format!("/api/photos/{id}"), Some(&t), None).await;
    assert_eq!(r.status, 204);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM files WHERE mime <> 'image/png'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn hevc_gets_a_copy_browsers_play(db: PgPool) {
    let Some(video) = hevc_mov() else { return };
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let inv = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&t),
        Some(json!({"role": "member"})),
    )
    .await;
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str())
        .await
        .json["token"]
        .as_str()
        .unwrap()
        .to_string();

    let (s, p) = post_file(
        &app,
        &t,
        "/api/photos",
        "IMG_0001.MOV",
        "video/quicktime",
        &video,
        "mine",
    )
    .await;
    assert_eq!(s, 201, "{p:?}");
    let id = p["id"].as_str().unwrap().to_string();
    drain(&state, 20).await;
    let url = stream_url(&app, &t, &id).await;
    let (status, h, body) = get(&app, &url, None).await;
    assert_eq!(status, 200);
    assert_eq!(header(&h, "content-type"), "video/mp4");
    let copy = homy_core::video::Temp::with(&body, "mp4").unwrap();
    assert_eq!(homy_core::video::probe(&copy.0).unwrap().codec, "h264");

    // Ana can't play the owner's private video.
    let r = send(
        &app,
        "POST",
        &format!("/api/photos/{id}/stream"),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn live_photos_keep_their_motion_next_to_the_still(db: PgPool) {
    let Some(motion) = hevc_mov() else { return };
    let dir: PathBuf = std::env::temp_dir().join(format!("homy-live-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    let roots = dir.display().to_string();
    let (app, state) = test_app_with_state(db, &[("HOMY_STORAGE_ROOTS", &roots)]);
    let t = owner(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/storage/locations",
        Some(&t),
        Some(json!({"name": "NAS", "settings": {"kind": "folder", "path": roots}})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let nas = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "PUT",
        "/api/storage/routes",
        Some(&t),
        Some(json!({"routes": [{"target": "photos", "location_id": nas}], "move_existing": true})),
    )
    .await;
    assert_eq!(r.status, 200);

    let (_, still) = post_file(
        &app,
        &t,
        "/api/photos",
        "IMG_0002.png",
        "image/png",
        &png(),
        "family",
    )
    .await;
    let id = still["id"].as_str().unwrap().to_string();
    // The motion is a video: not a still's.
    let (s, _) = post_file(
        &app,
        &t,
        &format!("/api/photos/{id}/motion"),
        "x.png",
        "image/png",
        &png(),
        "family",
    )
    .await;
    assert_eq!(s, 400);
    let (s, live) = post_file(
        &app,
        &t,
        &format!("/api/photos/{id}/motion"),
        "IMG_0002.MOV",
        "video/quicktime",
        &motion,
        "family",
    )
    .await;
    assert_eq!(s, 200, "{live:?}");
    assert_eq!(live["kind"], "live");
    drain(&state, 40).await;

    let p = send(&app, "GET", &format!("/api/photos/{id}"), Some(&t), None)
        .await
        .json;
    assert_eq!(p["duration_ms"], 2000);
    let url = stream_url(&app, &t, &id).await;
    let (status, h, _) = get(&app, &url, Some("bytes=0-9")).await;
    assert_eq!(status, 206);
    assert_eq!(header(&h, "content-type"), "video/mp4");

    // On the storage, the motion sits next to its still.
    let files = files_under(&dir);
    let month = files
        .iter()
        .find(|f| f.ends_with("/IMG_0002.png"))
        .unwrap_or_else(|| panic!("{files:?}"))
        .trim_end_matches("IMG_0002.png")
        .to_string();
    assert!(files.contains(&format!("{month}IMG_0002.MOV")), "{files:?}");
    // The copy browsers play is kept with the thumbnails, on the Homy server here.
    assert!(!files.iter().any(|f| f.contains(".homy")), "{files:?}");
    let folder = month.trim_start_matches("Homy/").trim_end_matches('/');
    let tree = send(
        &app,
        "GET",
        &format!("/api/files/tree?path={folder}"),
        Some(&t),
        None,
    )
    .await;
    let names: Vec<_> = tree.json["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["IMG_0002.MOV", "IMG_0002.png"]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_live_photos_motion_is_compressed_too(db: PgPool) {
    // Lossless: re-encoding it at the default quality makes it much smaller.
    let Some(motion) = clip(
        "mov",
        &["-c:v", "libx264", "-qp", "0", "-pix_fmt", "yuv444p"],
    ) else {
        return;
    };
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let (_, still) = post_file(
        &app,
        &t,
        "/api/photos",
        "IMG_0003.png",
        "image/png",
        &png(),
        "family",
    )
    .await;
    let id = still["id"].as_str().unwrap().to_string();
    let (s, live) = post_file(
        &app,
        &t,
        &format!("/api/photos/{id}/motion"),
        "IMG_0003.MOV",
        "video/quicktime",
        &motion,
        "family",
    )
    .await;
    assert_eq!(s, 200, "{live:?}");
    drain(&state, 40).await;
    let before: (uuid::Uuid, i64) = sqlx::query_as(
        "SELECT f.id, f.size_bytes FROM photos p JOIN files f ON f.id = p.motion_file_id
         WHERE p.id = $1::uuid",
    )
    .bind(&id)
    .fetch_one(&state.db)
    .await
    .unwrap();

    let r = send(
        &app,
        "POST",
        &format!("/api/photos/{id}/compress"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 202, "{:?}", r.json);
    drain(&state, 40).await;

    let (motion_id, size, video, compression): (uuid::Uuid, i64, Option<uuid::Uuid>, Value) =
        sqlx::query_as(
            "SELECT f.id, f.size_bytes, p.video_file_id, p.compression
             FROM photos p JOIN files f ON f.id = p.motion_file_id WHERE p.id = $1::uuid",
        )
        .bind(&id)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_ne!(motion_id, before.0);
    assert!(size < before.1 / 2, "{size} vs {}", before.1);
    assert_eq!(compression["motion_sha256"], json!(sha256_hex(&motion)));
    assert!(compression["saved"].as_i64().unwrap() >= before.1 - size);
    // H.264 plays in browsers: no separate copy is kept.
    assert_eq!(video, None);
    let url = stream_url(&app, &t, &id).await;
    let (status, h, _) = get(&app, &url, Some("bytes=0-9")).await;
    assert_eq!(status, 206);
    assert!(header(&h, "content-type").starts_with("video/"));

    // A phone sending the original motion again is told the photo already has it.
    let r = send(
        &app,
        "POST",
        "/api/devices",
        Some(&t),
        Some(json!({"name": "iPhone", "platform": "ios", "app_version": "1.0"})),
    )
    .await;
    let dev = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        &format!("/api/devices/{dev}/assets/check"),
        Some(&t),
        Some(json!({"assets": [{
            "local_id": "L3/motion", "version": "motion", "sha256": sha256_hex(&motion)
        }]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["items"][0]["status"], "duplicate", "{:?}", r.json);
    assert_eq!(r.json["items"][0]["photo_id"], json!(id));
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    format!("{:x}", sha2::Sha256::digest(bytes))
}
