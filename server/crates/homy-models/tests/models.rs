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

/// How well each face model tells people apart, with the rule Homy groups photos by: the numbers of
/// `tests` in the catalog. Needs `HOMY_TEST_LFW`, a folder with `pairs.txt` and the photos of "Labeled
/// Faces in the Wild" (`lfw/<name>/<name>_0001.jpg`). The models are downloaded beside them.
/// `cargo test --release -p homy-models --test models -- --ignored --nocapture face_models_compared`
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn face_models_compared() {
    // `FACE_MIN_SCORE`, `FACE_MIN_PX` and `SAME_PERSON` of homy-core.
    const MIN_SCORE: f32 = 0.6;
    const MIN_PX: f32 = 20.0;
    const SAME: f32 = 0.5;
    let dir = PathBuf::from(std::env::var("HOMY_TEST_LFW").expect("set HOMY_TEST_LFW"));
    let photo = |name: &str, n: &str| {
        let n: u32 = n.parse().unwrap();
        dir.join("lfw")
            .join(name)
            .join(format!("{name}_{n:04}.jpg"))
    };
    let pairs: Vec<(PathBuf, PathBuf, bool)> = std::fs::read_to_string(dir.join("pairs.txt"))
        .unwrap()
        .lines()
        .filter_map(|l| match l.split('\t').collect::<Vec<_>>()[..] {
            [a, i, j] => Some((photo(a, i), photo(a, j), true)),
            [a, i, b, j] => Some((photo(a, i), photo(b, j), false)),
            _ => None,
        })
        // One in five, 600 of each kind: enough to tell within about two points.
        .step_by(5)
        .collect();
    let mut photos: Vec<PathBuf> = pairs
        .iter()
        .flat_map(|(a, b, _)| [a.clone(), b.clone()])
        .collect();
    photos.sort();
    photos.dedup();

    let data = std::sync::Arc::new((pairs, photos));
    let compare = |id: &'static str| {
        let (data, dir) = (data.clone(), dir.join("models"));
        tokio::spawn(async move {
            let (pairs, photos) = &*data;
            let c = Catalog::builtin();
            let store = Store::new(dir);
            let spec = c.get(id).unwrap();
            download(&reqwest::Client::new(), &store, spec, |_| {})
                .await
                .unwrap();
            let rt = Runtime::new(store, 1, 4);
            let mut seen = std::collections::HashMap::new();
            for path in photos {
                let img = image::open(path).unwrap();
                let found = rt.faces(spec, &img, MIN_SCORE).await.unwrap();
                // The person the photo is named after is the one in the middle.
                let middle = (img.width() as f32 / 2.0, img.height() as f32 / 2.0);
                let off = |b: &[f32; 4]| {
                    ((b[0] + b[2]) / 2.0 - middle.0).hypot((b[1] + b[3]) / 2.0 - middle.1)
                };
                let face = found
                    .into_iter()
                    .filter(|f| {
                        let b = f.detection.bbox;
                        b[2] - b[0] >= MIN_PX && b[3] - b[1] >= MIN_PX
                    })
                    .min_by(|a, b| off(&a.detection.bbox).total_cmp(&off(&b.detection.bbox)));
                if let Some(f) = face {
                    seen.insert(path.clone(), f.embedding);
                }
            }
            // [same person recognised, of, different people kept apart, of]
            let mut n = [0; 4];
            for (a, b, same) in pairs {
                let close = matches!((seen.get(a), seen.get(b)), (Some(a), Some(b))
                    if 1.0 - homy_models::vision::dot(a, b) < SAME);
                let i = if *same { 0 } else { 2 };
                n[i] += usize::from(close == *same);
                n[i + 1] += 1;
            }
            eprintln!(
                "{id}: faces {}/{}, same {}/{}, apart {}/{}",
                seen.len(),
                photos.len(),
                n[0],
                n[1],
                n[2],
                n[3],
            );
        })
    };
    let (small, large) = (compare("faces-buffalo-s"), compare("faces-buffalo-l"));
    small.await.unwrap();
    large.await.unwrap();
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

#[tokio::test]
async fn a_download_goes_on_from_where_it_stopped() {
    use axum::http::{HeaderMap, StatusCode, header::RANGE};
    use std::sync::{Arc, Mutex};
    let bytes = std::fs::read(fixture()).unwrap();
    let asked: Arc<Mutex<Vec<Option<String>>>> = Arc::default();
    let (b, seen) = (bytes.clone(), asked.clone());
    let app = axum::Router::new().route(
        "/tiny.onnx",
        axum::routing::get(move |h: HeaderMap| {
            let range = h.get(RANGE).map(|v| v.to_str().unwrap().to_string());
            seen.lock().unwrap().push(range.clone());
            let from = range
                .and_then(|r| r[6..r.len() - 1].parse::<usize>().ok())
                .unwrap_or(0);
            let status = if from > 0 {
                StatusCode::PARTIAL_CONTENT
            } else {
                StatusCode::OK
            };
            let body = b[from..].to_vec();
            async move { (status, body) }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/tiny.onnx", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let dir = tmp("resume");
    let store = Store::new(dir.join("models"));
    let client = reqwest::Client::new();
    let c = catalog(&dir, &url, TINY_SHA);
    let spec = c.get("tiny").unwrap();
    let part = store.dir("tiny").join("tiny.onnx.part");
    std::fs::create_dir_all(store.dir("tiny")).unwrap();

    std::fs::write(&part, &bytes[..40]).unwrap();
    assert_eq!(
        homy_models::missing_bytes(&store, spec).await,
        spec.size() - 40
    );
    download(&client, &store, spec, |_| {}).await.unwrap();
    assert_eq!(*asked.lock().unwrap(), [Some("bytes=40-".to_string())]);
    assert!(store.installed(spec) && !part.exists());

    // A partial file with something else in it is thrown away, and the whole file comes.
    store.remove("tiny").unwrap();
    std::fs::create_dir_all(store.dir("tiny")).unwrap();
    std::fs::write(&part, [7u8; 40]).unwrap();
    asked.lock().unwrap().clear();
    download(&client, &store, spec, |_| {}).await.unwrap();
    assert_eq!(
        *asked.lock().unwrap(),
        [Some("bytes=40-".to_string()), None]
    );
    assert_eq!(
        std::fs::read(store.path("tiny", "tiny.onnx")).unwrap(),
        bytes
    );
}

mod llm {
    use super::*;
    use homy_models::llm::{Llm, Priority, Session};
    use homy_models::{LlmSpec, ModelSpec};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    fn spec(store: &Store, id: &str) -> ModelSpec {
        let mut s = Catalog::builtin().models.remove(0);
        s.id = id.into();
        s.files.truncate(1);
        s.files[0].name = homy_models::llm::WEIGHTS.into();
        s.files[0].size = 4;
        s.llm = Some(LlmSpec {
            memory: 1,
            active: 1,
            context: 4096,
            quality: 1,
        });
        std::fs::create_dir_all(store.dir(id)).unwrap();
        std::fs::write(store.path(id, homy_models::llm::WEIGHTS), "gguf").unwrap();
        s
    }

    fn runner(store: &Store, idle: Duration) -> Arc<Llm> {
        let fake = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../scripts/fakes/llama-server.mjs")
            .canonicalize()
            .unwrap();
        Arc::new(Llm::new(store.clone(), Default::default(), Some(fake)).with_idle(idle))
    }

    async fn ask(s: &Session, text: &str) -> Result<String, reqwest::Error> {
        let v: serde_json::Value = reqwest::Client::new()
            .post(format!("{}/chat/completions", s.access.url))
            .bearer_auth(&s.access.key)
            .json(&serde_json::json!({ "messages": [{ "role": "user", "content": text }] }))
            .send()
            .await?
            .json()
            .await?;
        Ok(v["choices"][0]["message"]["content"]
            .as_str()
            .unwrap()
            .to_string())
    }

    const LONG: Duration = Duration::from_secs(60);

    #[tokio::test]
    async fn starts_swaps_and_recovers() {
        let store = Store::new(tmp("llm").join("models"));
        let (a, b) = (spec(&store, "model-a"), spec(&store, "model-b"));
        let llm = runner(&store, LONG);
        assert_eq!(llm.loaded().await, None);

        let s = llm.session(&a, Priority::Work).await.unwrap();
        assert_eq!(ask(&s, "hello").await.unwrap(), "Answered by model-a");
        let first = s.access.url.clone();
        drop(s);
        // The same model stays loaded; another takes its place.
        let s = llm.session(&a, Priority::Work).await.unwrap();
        assert_eq!(s.access.url, first);
        drop(s);
        let s = llm.session(&b, Priority::Work).await.unwrap();
        assert_eq!(ask(&s, "hello").await.unwrap(), "Answered by model-b");
        assert_eq!(llm.loaded().await.as_deref(), Some("model-b"));

        // A crash is one failed request, with the reason; the next one starts it again.
        assert!(ask(&s, "CRASH").await.is_err());
        let why = llm.crashed().await.unwrap();
        assert!(why.contains("the test asked for a crash"), "{why}");
        drop(s);
        let s = llm.session(&b, Priority::Work).await.unwrap();
        assert_eq!(ask(&s, "SAY:back").await.unwrap(), "back");
        let url = s.access.url.clone();
        drop(s);

        llm.stop().await;
        assert_eq!(llm.loaded().await, None);
        assert!(reqwest::get(url.replace("/v1", "/health")).await.is_err());
    }

    #[tokio::test]
    async fn frees_the_memory_when_idle() {
        let store = Store::new(tmp("llm-idle").join("models"));
        let a = spec(&store, "model-a");
        let llm = runner(&store, Duration::from_millis(400));
        let s = llm.session(&a, Priority::Work).await.unwrap();
        // Not while something uses it, however long that takes.
        tokio::time::sleep(Duration::from_millis(900)).await;
        assert_eq!(llm.loaded().await.as_deref(), Some("model-a"));
        assert!(ask(&s, "hello").await.is_ok());
        drop(s);
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if llm.loaded().await.is_none() {
                return;
            }
        }
        panic!("the model is still in memory");
    }

    #[tokio::test]
    async fn people_go_first() {
        let store = Store::new(tmp("llm-queue").join("models"));
        let a = spec(&store, "model-a");
        let llm = runner(&store, LONG);
        let first = llm.session(&a, Priority::Work).await.unwrap();
        let order: Arc<Mutex<Vec<&str>>> = Arc::default();
        let mut tasks = Vec::new();
        for (name, p) in [
            ("photo", Priority::Background),
            ("bill", Priority::Work),
            ("bill 2", Priority::Work),
            ("chat", Priority::Person),
        ] {
            let (llm, a, order) = (llm.clone(), a.clone(), order.clone());
            tasks.push(tokio::spawn(async move {
                let _s = llm.session(&a, p).await.unwrap();
                order.lock().unwrap().push(name);
            }));
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        // Someone who stops waiting doesn't block the others.
        tasks.remove(1).abort();
        tokio::time::sleep(Duration::from_millis(20)).await;
        drop(first);
        for t in tasks {
            t.await.unwrap();
        }
        assert_eq!(*order.lock().unwrap(), ["chat", "bill 2", "photo"]);
        llm.stop().await;
    }

    #[tokio::test]
    async fn stops_what_a_killed_server_left() {
        let store = Store::new(tmp("llm-left").join("models"));
        let a = spec(&store, "model-a");
        let llm = runner(&store, LONG);
        let s = llm.session(&a, Priority::Work).await.unwrap();
        let health = s.access.url.replace("/v1", "/health");
        // Killed: nothing is dropped.
        std::mem::forget(s);
        std::mem::forget(llm);
        assert!(reqwest::get(&health).await.is_ok());
        let _next = Llm::new(store.clone(), Default::default(), None);
        for _ in 0..50 {
            if reqwest::get(&health).await.is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("it is still running");
    }

    /// Downloads llama.cpp for this machine and runs a model with it. Needs `HOMY_TEST_LLM`, a
    /// folder with a `model.gguf`.
    /// `cargo test -p homy-models -- --ignored real_llama`
    #[tokio::test]
    #[ignore]
    async fn real_llama_server_answers() {
        let from = std::env::var("HOMY_TEST_LLM").expect("set HOMY_TEST_LLM");
        let store = Store::new(tmp("llm-real").join("models"));
        let mut a = spec(&store, "model-a");
        let to = store.path("model-a", homy_models::llm::WEIGHTS);
        std::fs::remove_file(&to).unwrap();
        std::fs::hard_link(Path::new(&from).join("model.gguf"), &to).unwrap();
        a.files[0].size = std::fs::metadata(&to).unwrap().len();
        let llm = Arc::new(Llm::new(store, Catalog::builtin().runner, None));
        assert!(llm.missing_bytes() > 0);
        let s = llm.session(&a, Priority::Person).await.unwrap();
        assert_eq!(llm.missing_bytes(), 0);
        let answer = ask(&s, "What is the capital of France? One word.")
            .await
            .unwrap();
        assert!(answer.contains("Paris"), "{answer}");
        llm.stop().await;
    }
}
