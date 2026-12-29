use crate::common;
use axum::{Router, body::Body, http::Request};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// A minimal one-page PDF with a text layer.
fn pdf(text: &str) -> Vec<u8> {
    let content = format!("BT /F1 18 Tf 72 720 Td ({text}) Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

async fn upload(
    app: &Router,
    token: &str,
    filename: &str,
    mime: &str,
    bytes: &[u8],
    fields: &[(&str, &str)],
) -> (u16, Value) {
    let boundary = "homyboundary";
    let mut body = Vec::new();
    for (k, v) in fields {
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: {mime}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let req = Request::post("/api/documents")
        .header("authorization", format!("Bearer {token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(app, req).await;
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn download(app: &Router, token: &str, id: &str) -> (u16, String, Vec<u8>) {
    let req = Request::get(format!("/api/documents/{id}/file"))
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    send_raw(app, req).await
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn upload_index_search_download(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let bytes = pdf("Contrat de bail Rue du Lac 12 Lausanne");
    let (status, doc) = upload(
        &app,
        &t,
        "bail_appartement.pdf",
        "application/pdf",
        &bytes,
        &[("tags", "Home, logement")],
    )
    .await;
    assert_eq!(status, 201, "{doc:?}");
    assert_eq!(doc["title"], "bail appartement");
    assert_eq!(doc["status"], "pending");
    assert_eq!(doc["tags"], json!(["home", "logement"]));
    let id = doc["id"].as_str().unwrap().to_string();

    let worker = homy_api::worker::worker(&state);
    assert!(worker.run_once().await.unwrap());
    let detail = send(&app, "GET", &format!("/api/documents/{id}"), Some(&t), None).await;
    assert_eq!(detail.json["status"], "indexed");
    assert!(
        detail.json["content_text"]
            .as_str()
            .unwrap()
            .contains("Lausanne"),
        "{:?}",
        detail.json
    );

    // prefix + content search, and title similarity
    for q in ["lausan", "bail", "apartement"] {
        let r = send(
            &app,
            "GET",
            &format!("/api/documents?q={q}"),
            Some(&t),
            None,
        )
        .await;
        assert_eq!(r.json["total"], 1, "query {q}: {:?}", r.json);
        assert_eq!(r.json["items"][0]["id"], id.as_str());
    }
    let r = send(&app, "GET", "/api/documents?q=voiture", Some(&t), None).await;
    assert_eq!(r.json["total"], 0);

    let (status, ct, body) = download(&app, &t, &id).await;
    assert_eq!(status, 200);
    assert_eq!(ct, "application/pdf");
    assert_eq!(body, bytes);

    let tags = send(&app, "GET", "/api/tags", Some(&t), None).await;
    assert_eq!(
        tags.json,
        json!([{"tag":"home","count":1},{"tag":"logement","count":1}])
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn same_file_shares_blob_until_last_delete(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let (_, a) = upload(&app, &t, "a.txt", "text/plain", b"same bytes", &[]).await;
    let (_, b) = upload(&app, &t, "b.txt", "text/plain", b"same bytes", &[]).await;
    let (keys,): (i64,) = sqlx::query_as("SELECT count(DISTINCT storage_key) FROM files")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(keys, 1);
    let (key,): (String,) = sqlx::query_as("SELECT storage_key FROM files LIMIT 1")
        .fetch_one(&db)
        .await
        .unwrap();

    let a_id = a["id"].as_str().unwrap();
    let b_id = b["id"].as_str().unwrap();
    assert_eq!(
        send(
            &app,
            "DELETE",
            &format!("/api/documents/{a_id}"),
            Some(&t),
            None
        )
        .await
        .status,
        204
    );
    assert!(state.storage.server().get(&key).await.is_ok());
    assert_eq!(download(&app, &t, b_id).await.0, 200);
    assert_eq!(
        send(
            &app,
            "DELETE",
            &format!("/api/documents/{b_id}"),
            Some(&t),
            None
        )
        .await
        .status,
        204
    );
    assert!(state.storage.server().get(&key).await.is_err());
    assert_eq!(
        send(
            &app,
            "GET",
            &format!("/api/documents/{b_id}"),
            Some(&t),
            None
        )
        .await
        .status,
        404
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn other_households_cannot_see_documents(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let (_, doc) = upload(&app, &t, "secret.txt", "text/plain", b"secret", &[]).await;
    let id = doc["id"].as_str().unwrap();
    let other = register(&app, "stranger@example.com", None).await;
    let o = other.json["token"].as_str().unwrap();
    assert_eq!(
        send(&app, "GET", &format!("/api/documents/{id}"), Some(o), None)
            .await
            .status,
        404
    );
    assert_eq!(download(&app, o, id).await.0, 404);
    assert_eq!(
        send(&app, "GET", "/api/documents", Some(o), None)
            .await
            .json["total"],
        0
    );
    let r = send(
        &app,
        "PATCH",
        &format!("/api/documents/{id}"),
        Some(o),
        Some(json!({"title":"x"})),
    )
    .await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn update_and_validation(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let (_, doc) = upload(&app, &t, "x.txt", "text/plain", b"x", &[]).await;
    let id = doc["id"].as_str().unwrap();
    let uri = format!("/api/documents/{id}");
    let r = send(
        &app,
        "PATCH",
        &uri,
        Some(&t),
        Some(json!({
            "title": "Assurance ménage", "kind": "insurance", "doc_date": "2024-03-01",
            "tags": ["Assurance", "assurance", " maison "]
        })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["tags"], json!(["assurance", "maison"]));
    assert_eq!(r.json["doc_date"], "2024-03-01");
    // absent keeps, null clears
    let r = send(
        &app,
        "PATCH",
        &uri,
        Some(&t),
        Some(json!({"notes": "Renews in March"})),
    )
    .await;
    assert_eq!(r.json["doc_date"], "2024-03-01");
    let r = send(
        &app,
        "PATCH",
        &uri,
        Some(&t),
        Some(json!({"doc_date": null})),
    )
    .await;
    assert_eq!(r.json["doc_date"], Value::Null);
    assert_eq!(r.json["notes"], "Renews in March");
    assert_eq!(
        send(
            &app,
            "PATCH",
            &uri,
            Some(&t),
            Some(json!({"kind": "spaceship"}))
        )
        .await
        .status,
        400
    );
    assert_eq!(
        send(&app, "PATCH", &uri, Some(&t), Some(json!({"title": "  "})))
            .await
            .status,
        400
    );
    let r = send(&app, "GET", "/api/documents?kind=insurance", Some(&t), None).await;
    assert_eq!(r.json["total"], 1);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn folders_keep_documents_when_deleted(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    let parent = send(
        &app,
        "POST",
        "/api/folders",
        Some(&t),
        Some(json!({"name":"Maison"})),
    )
    .await;
    assert_eq!(parent.status, 201);
    let pid = parent.json["id"].as_str().unwrap();
    let child = send(
        &app,
        "POST",
        "/api/folders",
        Some(&t),
        Some(json!({"name":"Assurances","parent_id":pid})),
    )
    .await;
    let cid = child.json["id"].as_str().unwrap();

    let (_, doc) = upload(
        &app,
        &t,
        "police.txt",
        "text/plain",
        b"police",
        &[("folder_id", cid)],
    )
    .await;
    assert_eq!(doc["folder_id"], cid);
    let r = send(
        &app,
        "GET",
        &format!("/api/documents?folder_id={cid}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["total"], 1);

    // no cycles
    let r = send(
        &app,
        "PATCH",
        &format!("/api/folders/{pid}"),
        Some(&t),
        Some(json!({"parent_id": cid})),
    )
    .await;
    assert_eq!(r.status, 400);

    assert_eq!(
        send(
            &app,
            "DELETE",
            &format!("/api/folders/{cid}"),
            Some(&t),
            None
        )
        .await
        .status,
        204
    );
    let id = doc["id"].as_str().unwrap();
    let d = send(&app, "GET", &format!("/api/documents/{id}"), Some(&t), None).await;
    assert_eq!(d.json["folder_id"], pid);
    let folders = send(&app, "GET", "/api/folders", Some(&t), None).await;
    assert_eq!(folders.json.as_array().unwrap().len(), 1);
    assert_eq!(folders.json[0]["document_count"], 1);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn rejects_oversized_and_empty_uploads(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_MAX_UPLOAD_MB", "1")]);
    let t = owner(&app).await;
    let big = vec![b'a'; 1024 * 1024 + 1];
    assert_eq!(
        upload(&app, &t, "big.txt", "text/plain", &big, &[]).await.0,
        400
    );
    assert_eq!(
        upload(&app, &t, "empty.txt", "text/plain", b"", &[])
            .await
            .0,
        400
    );
}

/// A long letter: the word `résiliation` only appears in its last paragraph.
fn long_letter() -> String {
    let filler = "Le présent contrat règle la location de l'appartement et de ses annexes. ";
    format!(
        "{}\n\nEn cas de résiliation, le préavis est de trois mois pour la fin d'un trimestre.",
        filler.repeat(40)
    )
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn search_shows_the_passage_that_matched(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let (status, doc) = upload(
        &app,
        &t,
        "bail.txt",
        "text/plain",
        long_letter().as_bytes(),
        &[("tags", "logement")],
    )
    .await;
    assert_eq!(status, 201, "{doc:?}");
    let id = doc["id"].as_str().unwrap().to_string();
    let worker = homy_api::worker::worker(&state);
    while worker.run_once().await.unwrap() {}

    let (passages,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM document_chunks WHERE document_id = $1::uuid")
            .bind(&id)
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(passages >= 3, "{passages} passages");

    let r = send(&app, "GET", "/api/documents?q=resiliation", Some(&t), None).await;
    assert_eq!(r.json["total"], 0, "accents count: {:?}", r.json);
    let r = send(&app, "GET", "/api/documents?q=résiliation", Some(&t), None).await;
    assert_eq!(r.json["total"], 1, "{:?}", r.json);
    let snippet = r.json["items"][0]["snippet"].as_str().unwrap();
    assert!(snippet.contains("résiliation"), "{snippet}");
    assert!(snippet.contains("préavis"), "{snippet}");
    assert!(!snippet.contains('⟦'), "{snippet}");
    assert!(snippet.chars().count() < 400, "{snippet}");
    assert!(r.json["items"][0]["page"].is_null());

    // Without a query there is no snippet.
    let r = send(&app, "GET", "/api/documents", Some(&t), None).await;
    assert!(r.json["items"][0]["snippet"].is_null());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn pdf_passages_know_their_page(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let (_, doc) = upload(
        &app,
        &t,
        "police.pdf",
        "application/pdf",
        &pdf("Police assurance menage Mobiliere"),
        &[],
    )
    .await;
    homy_api::worker::worker(&state).run_once().await.unwrap();
    let r = send(&app, "GET", "/api/documents?q=mobiliere", Some(&t), None).await;
    assert_eq!(r.json["items"][0]["id"], doc["id"]);
    assert_eq!(r.json["items"][0]["page"], 1, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn another_adults_private_passages_stay_hidden(db: PgPool) {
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
    let (status, _) = upload(
        &app,
        &ana,
        "journal.txt",
        "text/plain",
        b"Mon journal: la cachette est sous le parquet.",
        &[("space", "mine")],
    )
    .await;
    assert_eq!(status, 201);
    while homy_api::worker::worker(&state).run_once().await.unwrap() {}

    let r = send(&app, "GET", "/api/documents?q=cachette", Some(&ana), None).await;
    assert_eq!(r.json["total"], 1);
    assert!(
        r.json["items"][0]["snippet"]
            .as_str()
            .unwrap()
            .contains("cachette")
    );
    let r = send(&app, "GET", "/api/documents?q=cachette", Some(&t), None).await;
    assert_eq!(r.json["total"], 0, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn tags_are_renamed_merged_and_removed(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    for (name, tags) in [
        ("a.txt", "impots, 2026"),
        ("b.txt", "impôts"),
        ("c.txt", "impots"),
    ] {
        let (s, _) = upload(&app, &t, name, "text/plain", b"x", &[("tags", tags)]).await;
        assert_eq!(s, 201);
    }
    let tags = |r: &Value| {
        let mut v: Vec<(String, i64)> = r
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                (
                    t["tag"].as_str().unwrap().into(),
                    t["count"].as_i64().unwrap(),
                )
            })
            .collect();
        v.sort();
        v
    };

    // Merge `impots` into `impôts`, keeping each document's other tags and order.
    let r = send(
        &app,
        "PATCH",
        "/api/tags/impots",
        Some(&t),
        Some(json!({"name": "Impôts"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["documents"], 2);
    let r = send(&app, "GET", "/api/tags", Some(&t), None).await;
    assert_eq!(
        tags(&r.json),
        vec![("2026".into(), 1), ("impôts".into(), 3)]
    );
    let r = send(&app, "GET", "/api/documents?tag=2026", Some(&t), None).await;
    assert_eq!(r.json["items"][0]["tags"], json!(["impôts", "2026"]));

    // Several tags: the documents that have all of them, with and without search words.
    for (query, total) in [
        ("tag=imp%C3%B4ts", 3),
        ("tag=2026,%20Imp%C3%B4ts", 1),
        ("tag=2026,imp%C3%B4ts,", 1),
        ("tag=2026,nothing", 0),
        ("tag=2026,imp%C3%B4ts&q=a", 1),
        ("tag=2026,imp%C3%B4ts&q=b", 0),
    ] {
        let r = send(
            &app,
            "GET",
            &format!("/api/documents?{query}"),
            Some(&t),
            None,
        )
        .await;
        assert_eq!(r.json["total"], total, "{query}: {:?}", r.json);
    }

    let r = send(
        &app,
        "PATCH",
        "/api/tags/2026",
        Some(&t),
        Some(json!({"name": "  "})),
    )
    .await;
    assert_eq!(r.status, 400);

    let r = send(&app, "DELETE", "/api/tags/imp%C3%B4ts", Some(&t), None).await;
    assert_eq!(r.json["documents"], 3, "{:?}", r.json);
    let r = send(&app, "GET", "/api/tags", Some(&t), None).await;
    assert_eq!(tags(&r.json), vec![("2026".into(), 1)]);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn reindexing_rebuilds_passages_without_reading(db: PgPool) {
    let (app, state) = test_app_with_state(db.clone(), &[]);
    let t = owner(&app).await;
    let (_, doc) = upload(
        &app,
        &t,
        "note.txt",
        "text/plain",
        b"Code du portail: 4512",
        &[],
    )
    .await;
    let id = doc["id"].as_str().unwrap().to_string();
    let worker = homy_api::worker::worker(&state);
    while worker.run_once().await.unwrap() {}

    // As the migration does for documents read before passages existed.
    sqlx::query("DELETE FROM document_chunks")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE documents SET content_text = 'Texte lu plus tôt: portail 4512'")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO jobs (id, household_id, kind, payload)
         SELECT gen_random_uuid(), household_id, 'document.index',
                jsonb_build_object('document_id', id, 'reindex', true) FROM documents",
    )
    .execute(&db)
    .await
    .unwrap();
    while worker.run_once().await.unwrap() {}
    let (text,): (String,) = sqlx::query_as("SELECT text FROM document_chunks")
        .fetch_one(&db)
        .await
        .unwrap();
    // The text already read is kept: the file is not read again.
    assert_eq!(text, "Texte lu plus tôt: portail 4512");
    let r = send(&app, "GET", "/api/documents?q=portail", Some(&t), None).await;
    assert_eq!(r.json["items"][0]["id"], id.as_str());
}
