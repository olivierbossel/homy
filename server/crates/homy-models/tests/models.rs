//! Downloads (file and HTTP sources, checksums, resume) and running a tiny ONNX model.

use homy_models::{Capability, Catalog, Data, Input, ModelError, Runtime, Store, download};
use std::path::{Path, PathBuf};

const TINY_SHA: &str = "edb78e3a7d56850be10819287efd02c563fa9146f138a17b6cb7d0a20c5b1b29";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiny.onnx")
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("homy-models-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn catalog(dir: &Path, url: &str, sha: &str) -> Catalog {
    let size = std::fs::metadata(fixture()).unwrap().len();
    let json = serde_json::json!({ "models": [{
        "id": "tiny", "name": "Tiny", "description": "Doubles its input.",
        "capabilities": ["tags"], "license": "MIT", "license_url": "", "commercial_use": true,
        "source": "", "files": [{ "name": "tiny.onnx", "url": url, "sha256": sha, "size": size,
            "test_shape": [2, 4] }]
    }]});
    let path = dir.join("catalog.json");
    std::fs::write(&path, json.to_string()).unwrap();
    Catalog::from_file(&path).unwrap()
}

#[tokio::test]
async fn downloads_from_a_file_and_runs() {
    let dir = tmp("file");
    std::fs::copy(fixture(), dir.join("tiny.onnx")).unwrap();
    // A relative source resolves against the catalog's folder.
    let c = catalog(&dir, "tiny.onnx", TINY_SHA);
    let spec = c.get("tiny").unwrap();
    assert!(spec.can(Capability::Tags));
    let store = Store::new(dir.join("models"));
    assert!(!store.installed(spec));

    let mut seen = Vec::new();
    download(&reqwest::Client::new(), &store, spec, |n| seen.push(n))
        .await
        .unwrap();
    assert!(store.installed(spec));
    assert_eq!(*seen.last().unwrap(), spec.size());
    assert_eq!(store.disk_usage("tiny"), spec.size());

    let runtime = Runtime::new(store.clone(), 1, 1);
    let out = runtime
        .run(
            spec,
            "tiny.onnx",
            vec![Input {
                shape: vec![1, 4],
                data: Data::F32(vec![1.0, 2.0, 3.0, 4.0]),
            }],
        )
        .await
        .unwrap();
    assert_eq!(out[0].name, "y");
    assert_eq!(out[0].shape, vec![1, 4]);
    assert_eq!(out[0].data, vec![2.0, 4.0, 6.0, 8.0]);
    runtime.self_test(spec).await.unwrap();

    runtime.unload("tiny");
    store.remove("tiny").unwrap();
    assert!(!store.installed(spec));
    assert!(matches!(
        runtime.self_test(spec).await,
        Err(ModelError::NotInstalled(_))
    ));
}

#[tokio::test]
async fn downloads_over_http_and_checks_the_checksum() {
    let bytes = std::fs::read(fixture()).unwrap();
    let app = axum::Router::new().route(
        "/tiny.onnx",
        axum::routing::get(move || {
            let b = bytes.clone();
            async move { b }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/tiny.onnx", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let dir = tmp("http");
    let store = Store::new(dir.join("models"));
    let client = reqwest::Client::new();

    let wrong = catalog(&dir, &url, &"0".repeat(64));
    let err = download(&client, &store, wrong.get("tiny").unwrap(), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, ModelError::Checksum(_)), "{err}");
    assert!(!store.installed(wrong.get("tiny").unwrap()));
    assert_eq!(store.disk_usage("tiny"), 0, "the partial file is removed");

    let c = catalog(&dir, &url, TINY_SHA);
    download(&client, &store, c.get("tiny").unwrap(), |_| {})
        .await
        .unwrap();
    assert!(store.installed(c.get("tiny").unwrap()));

    // A missing source fails without leaving anything behind.
    let gone = catalog(&dir, &url.replace("tiny.onnx", "gone.onnx"), TINY_SHA);
    store.remove("tiny").unwrap();
    let err = download(&client, &store, gone.get("tiny").unwrap(), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, ModelError::Download(_)), "{err}");
}

/// Downloads the small face model from the built-in catalog and runs it (network, ~16 MB).
/// `cargo test -p homy-models -- --ignored`
#[tokio::test]
#[ignore]
async fn builtin_face_model_downloads_and_runs() {
    let c = Catalog::builtin();
    let spec = c.get("faces-buffalo-s").unwrap();
    let store = Store::new(tmp("builtin").join("models"));
    download(&reqwest::Client::new(), &store, spec, |_| {})
        .await
        .unwrap();
    Runtime::new(store, 1, 2).self_test(spec).await.unwrap();
}

/// The real CLIP and face models on real photos. Needs `HOMY_TEST_MODELS` (a folder holding the
/// downloaded `clip-vit-b-32` and `faces-buffalo-s`) and `HOMY_TEST_FACES` (two photos of one person,
/// `a1.jpg` and `a2.jpg`, and one of someone else, `b.jpg`).
/// `cargo test -p homy-models --test models -- --ignored real_models`
#[tokio::test]
#[ignore]
async fn real_models_understand_photos() {
    use homy_models::vision::dot;
    let (Ok(models), Ok(faces)) = (
        std::env::var("HOMY_TEST_MODELS"),
        std::env::var("HOMY_TEST_FACES"),
    ) else {
        panic!("set HOMY_TEST_MODELS and HOMY_TEST_FACES");
    };
    let c = Catalog::builtin();
    let rt = Runtime::new(Store::new(models), 1, 4);

    // CLIP: a red picture is closer to "red" than to "blue"; a portrait to a man than a receipt.
    let clip = c.get("clip-vit-b-32").unwrap();
    let red = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        300,
        300,
        image::Rgb([220, 20, 20]),
    ));
    let v = rt.clip_image(clip, &red).await.unwrap();
    assert_eq!(v.len(), 512);
    let t_red = rt.clip_text(clip, "a red square").await.unwrap();
    let t_blue = rt.clip_text(clip, "a blue square").await.unwrap();
    assert!(dot(&v, &t_red) > dot(&v, &t_blue));
    let portrait = image::open(Path::new(&faces).join("a1.jpg")).unwrap();
    let p = rt.clip_image(clip, &portrait).await.unwrap();
    let man = rt.clip_text(clip, "a photo of a man").await.unwrap();
    let receipt = rt.clip_text(clip, "a photo of a receipt").await.unwrap();
    assert!(dot(&p, &man) > dot(&p, &receipt));

    // Faces: one per portrait; the same person is closer than someone else.
    let det = c.get("faces-buffalo-s").unwrap();
    let mut emb = Vec::new();
    for f in ["a1.jpg", "a2.jpg", "b.jpg"] {
        let img = image::open(Path::new(&faces).join(f)).unwrap();
        let found = rt.faces(det, &img, 0.5).await.unwrap();
        assert_eq!(
            found.len(),
            1,
            "{f}: {:?}",
            found.iter().map(|f| f.detection.score).collect::<Vec<_>>()
        );
        emb.push(found[0].embedding.clone());
    }
    let same = dot(&emb[0], &emb[1]);
    let other = dot(&emb[0], &emb[2]);
    eprintln!("same person {same:.3}, other person {other:.3}");
    assert!(same > other + 0.1, "same {same}, other {other}");
}

/// The fake face models of the end-to-end tests go through the real pipeline: one face per
/// photo, and the same person for photos of the same colour.
#[tokio::test]
async fn fake_face_models_find_one_person_per_colour() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../e2e/fixtures/models");
    let c = Catalog::from_file(&fixtures.join("catalog.json")).unwrap();
    let spec = c.get("test-faces").unwrap();
    let dir = tmp("fake-faces");
    let store = Store::new(dir.join("models"));
    download(&reqwest::Client::new(), &store, spec, |_| ())
        .await
        .unwrap();
    let runtime = Runtime::new(store, 1, 1);
    runtime.self_test(spec).await.unwrap();
    let photo = |rgb: [u8; 3]| {
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(200, 150, image::Rgb(rgb)))
    };
    let face = |img| {
        let runtime = &runtime;
        async move {
            let mut f = runtime.faces(spec, &img, 0.5).await.unwrap();
            assert_eq!(f.len(), 1);
            f.remove(0)
        }
    };
    let a1 = face(photo([220, 140, 60])).await;
    let a2 = face(photo([221, 141, 61])).await;
    let b = face(photo([60, 140, 220])).await;
    let [x1, y1, x2, y2] = a1.detection.bbox;
    assert!(
        x1 > 40.0 && x2 < 160.0 && y1 > 10.0 && y2 < 140.0,
        "{:?}",
        a1.detection.bbox
    );
    let sim = |x: &[f32], y: &[f32]| homy_models::vision::dot(x, y);
    assert!(sim(&a1.embedding, &a2.embedding) > 0.99);
    assert!(sim(&a1.embedding, &b.embedding) < 0.5);
    let _ = std::fs::remove_dir_all(dir);
}
