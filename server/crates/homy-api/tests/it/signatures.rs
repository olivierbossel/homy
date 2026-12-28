//! Saved signatures: private to their member, sealed, five at most.
use crate::common;
use crate::guests::join;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

fn drawing() -> Value {
    json!({"width": 300.0, "height": 100.0, "strokes": [[10.0, 20.0, 30.5, 42.0], [50.0, 60.0]]})
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_member_keeps_their_own_signatures(db: PgPool) {
    let app = test_app(db.clone());
    let mom = owner(&app).await;
    let (dad, dad_id) = join(&app, &mom, "dad@example.com", json!({"role": "member"})).await;
    let uri = "/api/me/signatures";
    let made = send(&app, "POST", uri, Some(&dad), Some(drawing())).await;
    assert_eq!(made.status, 201, "{:?}", made.json);
    assert_eq!(made.json["drawing"], drawing());
    let own = send(&app, "GET", uri, Some(&dad), None).await;
    assert_eq!(own.json.as_array().unwrap().len(), 1);
    assert_eq!(own.json[0]["drawing"], drawing());

    // Nobody else's, the household's owner included.
    let hers = send(&app, "GET", uri, Some(&mom), None).await;
    assert_eq!(hers.json, json!([]));
    let one = format!("{uri}/{}", made.json["id"].as_str().unwrap());
    let r = send(&app, "DELETE", &one, Some(&mom), None).await;
    assert_eq!(r.status, 404);
    // Not readable in the database either.
    let sealed: Vec<u8> = sqlx::query_scalar("SELECT sealed FROM signatures")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&sealed).contains("strokes"));

    // Five at most, and only drawings.
    for _ in 0..4 {
        let r = send(&app, "POST", uri, Some(&dad), Some(drawing())).await;
        assert_eq!(r.status, 201);
    }
    let r = send(&app, "POST", uri, Some(&dad), Some(drawing())).await;
    assert_eq!(r.status, 409);
    let r = send(&app, "DELETE", &one, Some(&dad), None).await;
    assert_eq!(r.status, 204);
    for bad in [
        json!({"width": 300.0, "height": 100.0, "strokes": []}),
        json!({"width": 300.0, "height": 100.0, "strokes": [[1.0, 2.0, 3.0]]}),
        json!({"width": 0.0, "height": 100.0, "strokes": [[1.0, 2.0]]}),
    ] {
        let r = send(&app, "POST", uri, Some(&dad), Some(bad)).await;
        assert_eq!(r.status, 400, "{:?}", r.json);
    }

    // They leave with the member.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/households/current/members/{dad_id}"),
        Some(&mom),
        None,
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM signatures")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(left, 0);
}
