use crate::common;
use axum::{Router, body::Body, http::Request, routing::post};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// A fake Ollama that answers every chat with `extraction` and every embed with a fixed vector.
async fn fake_ollama(extraction: Value) -> String {
    let content = extraction.to_string();
    let app = Router::new()
        .route(
            "/api/chat",
            post(move || {
                let content = content.clone();
                async move {
                    axum::Json(json!({ "message": { "content": content }, "done_reason": "stop" }))
                }
            }),
        )
        .route(
            "/api/embed",
            post(|| async { axum::Json(json!({ "embeddings": [[0.1, 0.2, 0.3]] })) }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

fn extraction(kind: &str, issuer: &str, people: &[&str]) -> Value {
    json!({
        "kind": kind, "title": format!("{issuer} – 2026"), "issuer": issuer, "date": "2026-03-01",
        "tags": ["health"], "summary": "", "text": "Une longue lettre de l'assurance maladie au sujet de la prime.",
        "confidence": 0.9, "people": people, "folder": "",
        "money": { "payee": "", "amount": 0, "currency": "", "due_date": "", "reference": "", "iban": "" }
    })
}

async fn upload(
    app: &Router,
    token: &str,
    name: &str,
    bytes: &[u8],
    fields: &[(&str, &str)],
) -> Value {
    let b = "homyboundary";
    let mut body = Vec::new();
    for (k, v) in fields {
        body.extend_from_slice(
            format!("--{b}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: text/plain\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post("/api/documents")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, 201, "{v:?}");
    v
}

/// The path of a document's folder, from the folder list.
async fn folder_path(app: &Router, token: &str, doc_id: &str) -> Option<String> {
    let doc = send(
        app,
        "GET",
        &format!("/api/documents/{doc_id}"),
        Some(token),
        None,
    )
    .await;
    let folders = send(app, "GET", "/api/folders", Some(token), None)
        .await
        .json;
    let mut id = doc.json["folder_id"].as_str().map(str::to_string)?;
    let mut parts = Vec::new();
    loop {
        let f = folders
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == id.as_str())?;
        parts.push(f["name"].as_str().unwrap().to_string());
        match f["parent_id"].as_str() {
            Some(p) => id = p.to_string(),
            None => break,
        }
    }
    parts.reverse();
    Some(parts.join("/"))
}

const LETTER: &[u8] = b"Madame, Monsieur, veuillez trouver ci-joint votre decompte annuel et les informations utiles.";

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn documents_file_themselves_by_kind_and_can_be_unfiled(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let year = 2026;

    let tax = upload(&app, &t, "impots.txt", LETTER, &[("kind", "tax")]).await;
    let chosen = send(
        &app,
        "POST",
        "/api/folders",
        Some(&t),
        Some(json!({"name": "Mine"})),
    )
    .await;
    let folder = chosen.json["id"].as_str().unwrap();
    let kept = upload(
        &app,
        &t,
        "kept.txt",
        b"another letter, kept where it was put by its member",
        &[("kind", "tax"), ("folder_id", folder)],
    )
    .await;
    drain(&state, 100).await;

    let id = tax["id"].as_str().unwrap();
    assert_eq!(
        folder_path(&app, &t, id).await.as_deref(),
        Some(format!("Finance/Taxes/{year}").as_str())
    );
    let doc = send(&app, "GET", &format!("/api/documents/{id}"), Some(&t), None).await;
    assert_eq!(doc.json["auto_filed"], true);
    // A folder a member chose stays.
    let kept = kept["id"].as_str().unwrap();
    assert_eq!(folder_path(&app, &t, kept).await.as_deref(), Some("Mine"));

    // Undo: out of the folder, and it isn't filed again.
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{id}/unfile"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["folder_id"], Value::Null);
    assert_eq!(r.json["auto_filed"], false);
    let r = send(
        &app,
        "POST",
        &format!("/api/documents/{id}/unfile"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 409);
    let r = send(&app, "POST", "/api/documents/organize", Some(&t), None).await;
    assert_eq!(r.json["moved"], 0);
    assert_eq!(folder_path(&app, &t, id).await, None);

    // The same folders are reused, not created twice.
    let again = upload(
        &app,
        &t,
        "impots-2.txt",
        b"second tax letter with enough words to be read",
        &[("kind", "tax")],
    )
    .await;
    drain(&state, 100).await;
    assert_eq!(
        folder_path(&app, &t, again["id"].as_str().unwrap())
            .await
            .as_deref(),
        Some(format!("Finance/Taxes/{year}").as_str())
    );
    let folders = send(&app, "GET", "/api/folders", Some(&t), None).await.json;
    let taxes = folders
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["name"] == "Taxes")
        .count();
    assert_eq!(taxes, 1);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_ai_names_the_issuer_and_the_member_for_folders_and_tags(db: PgPool) {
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
    register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let url = fake_ollama(extraction("medical", "Assura", &["ana"])).await;
    use_ollama(&app, &t, &url).await;

    let doc = upload(&app, &t, "scan.txt", LETTER, &[]).await;
    let tagged = upload(
        &app,
        &t,
        "tagged.txt",
        b"a letter its member tagged, with enough text in it",
        &[("tags", "perso")],
    )
    .await;
    drain(&state, 100).await;

    let id = doc["id"].as_str().unwrap();
    assert_eq!(
        folder_path(&app, &t, id).await.as_deref(),
        Some("Health/ana")
    );
    let d = send(&app, "GET", &format!("/api/documents/{id}"), Some(&t), None).await;
    // "insurance": Money tags a document with its company's category.
    assert_eq!(d.json["tags"], json!(["assura", "health", "insurance"]));
    // Tags a member chose are left alone.
    let d = send(
        &app,
        "GET",
        &format!("/api/documents/{}", tagged["id"].as_str().unwrap()),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(d.json["tags"], json!(["perso"]));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn household_settings_change_the_rules_and_only_admins_change_them(db: PgPool) {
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
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let ana = ana.json["token"].as_str().unwrap().to_string();
    let year = 2026;

    let s = send(&app, "GET", "/api/documents/settings", Some(&ana), None).await;
    assert_eq!(s.json["filing"]["preset"], "standard");
    assert_eq!(s.json["warn_duplicates"], true);
    let mut new = s.json.clone();
    new["filing"]["language"] = json!("fr");
    new["filing"]["rules"] = json!({"letter": "Courrier/{issuer}/{year}", "tax": ""});
    let r = send(
        &app,
        "PUT",
        "/api/documents/settings",
        Some(&ana),
        Some(new.clone()),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "PUT",
        "/api/documents/settings",
        Some(&t),
        Some(new.clone()),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let mut bad = new.clone();
    bad["filing"]["rules"] = json!({"letter": "Courrier/{mois}"});
    let r = send(&app, "PUT", "/api/documents/settings", Some(&t), Some(bad)).await;
    assert_eq!(r.status, 400);

    let bill = upload(&app, &t, "facture.txt", LETTER, &[("kind", "invoice")]).await;
    let letter = upload(
        &app,
        &t,
        "lettre.txt",
        b"une lettre, avec assez de texte pour la lire",
        &[("kind", "letter")],
    )
    .await;
    let tax = upload(
        &app,
        &t,
        "impots.txt",
        b"les impots, avec assez de texte pour les lire",
        &[("kind", "tax")],
    )
    .await;
    drain(&state, 100).await;
    assert_eq!(
        folder_path(&app, &t, bill["id"].as_str().unwrap())
            .await
            .as_deref(),
        Some(format!("Factures/{year}").as_str())
    );
    // No issuer without AI: that folder is left out.
    assert_eq!(
        folder_path(&app, &t, letter["id"].as_str().unwrap())
            .await
            .as_deref(),
        Some(format!("Courrier/{year}").as_str())
    );
    // An empty rule leaves the kind where it is.
    assert_eq!(
        folder_path(&app, &t, tax["id"].as_str().unwrap()).await,
        None
    );

    // Off, then organising what is there once the rules are back on.
    new["filing"]["preset"] = json!("off");
    send(
        &app,
        "PUT",
        "/api/documents/settings",
        Some(&t),
        Some(new.clone()),
    )
    .await;
    let later = upload(
        &app,
        &t,
        "later.txt",
        b"a bill sent while filing was off, long enough",
        &[("kind", "invoice")],
    )
    .await;
    drain(&state, 100).await;
    assert_eq!(
        folder_path(&app, &t, later["id"].as_str().unwrap()).await,
        None
    );
    new["filing"]["preset"] = json!("minimal");
    send(
        &app,
        "PUT",
        "/api/documents/settings",
        Some(&t),
        Some(new.clone()),
    )
    .await;
    let r = send(&app, "POST", "/api/documents/organize", Some(&t), None).await;
    // Only the bill sent while off: the empty tax rule still leaves taxes alone.
    assert_eq!(r.json["moved"], 1, "{:?}", r.json);
    assert_eq!(
        folder_path(&app, &t, later["id"].as_str().unwrap())
            .await
            .as_deref(),
        Some(year.to_string().as_str())
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn private_documents_are_filed_in_their_members_own_folders(db: PgPool) {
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
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let ana = ana.json["token"].as_str().unwrap().to_string();
    let year = 2026;

    let doc = upload(
        &app,
        &ana,
        "fiche.txt",
        LETTER,
        &[("kind", "tax"), ("space", "mine")],
    )
    .await;
    drain(&state, 100).await;
    assert_eq!(
        folder_path(&app, &ana, doc["id"].as_str().unwrap())
            .await
            .as_deref(),
        Some(format!("Finance/Taxes/{year}").as_str())
    );
    let mine = send(&app, "GET", "/api/folders", Some(&ana), None)
        .await
        .json;
    for f in mine.as_array().unwrap() {
        assert!(owner_of(&app, &ana, f).await.is_string(), "{f:?}");
    }
    // Someone else in the household sees none of those folders.
    let theirs = send(&app, "GET", "/api/folders", Some(&t), None).await.json;
    assert_eq!(theirs.as_array().unwrap().len(), 0, "{theirs:?}");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn uploads_say_when_the_file_is_already_there(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let first = upload(&app, &t, "bail.txt", LETTER, &[]).await;
    assert_eq!(first["duplicate_of"], Value::Null);
    let second = upload(&app, &t, "bail-copie.txt", LETTER, &[]).await;
    assert_eq!(second["duplicate_of"]["id"], first["id"]);
    assert_eq!(second["duplicate_of"]["title"], "bail");

    let mut s = send(&app, "GET", "/api/documents/settings", Some(&t), None)
        .await
        .json;
    s["warn_duplicates"] = json!(false);
    send(&app, "PUT", "/api/documents/settings", Some(&t), Some(s)).await;
    let third = upload(&app, &t, "bail-3.txt", LETTER, &[]).await;
    assert_eq!(third["duplicate_of"], Value::Null);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn member_preferences_are_their_own(db: PgPool) {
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
    let ana = register(&app, "ana@example.com", inv.json["code"].as_str()).await;
    let ana = ana.json["token"].as_str().unwrap().to_string();

    let p = send(&app, "GET", "/api/documents/preferences", Some(&ana), None).await;
    assert_eq!(p.json["sort"], "date");
    let r = send(
        &app,
        "PUT",
        "/api/documents/preferences",
        Some(&ana),
        Some(json!({
            "scan_mode": "bw", "auto_crop": false, "sort": "title", "show_folders": false
        })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["scan_mode"], "bw");
    let mine = send(&app, "GET", "/api/documents/preferences", Some(&t), None).await;
    assert_eq!(mine.json["sort"], "date");

    // A new scanned page takes the member's mode and isn't cropped.
    let scan = send(&app, "POST", "/api/scans", Some(&ana), None).await;
    let id = scan.json["id"].as_str().unwrap();
    let img = {
        let i = image::RgbImage::from_pixel(60, 80, image::Rgb([240, 240, 240]));
        let mut out = std::io::Cursor::new(Vec::new());
        i.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    };
    let b = "homyboundary";
    let mut body = format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"p.png\"\r\nContent-Type: image/png\r\n\r\n").into_bytes();
    body.extend_from_slice(&img);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post(format!("/api/scans/{id}/pages"))
        .header("authorization", format!("Bearer {ana}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(&app, req).await;
    assert_eq!(status, 201);
    let page: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(page["mode"], "bw");
    assert_eq!(page["detected"], false);

    // The threshold is each member's own: the owner's accepts nothing for Ana.
    accept_from(&app, &t, Some(50)).await;
    let mut contract = extraction("contract", "Swisscom", &[]);
    contract["confidence"] = json!(0.97);
    let url = fake_ollama(contract).await;
    use_ollama(&app, &t, &url).await;
    let b = "homyboundary";
    let mut body = format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"c.txt\"\r\nContent-Type: text/plain\r\n\r\n").into_bytes();
    body.extend_from_slice(LETTER);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post("/api/inbox")
        .header("authorization", format!("Bearer {ana}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(&app, req).await;
    assert_eq!(status, 201);
    let item: Value = serde_json::from_slice(&bytes).unwrap();
    drain(&state, 100).await;
    let r = send(
        &app,
        "GET",
        &format!("/api/inbox/{}", item["id"].as_str().unwrap()),
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.json["status"], "review", "{:?}", r.json);
}
