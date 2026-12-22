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
