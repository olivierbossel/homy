use crate::common;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

fn rows(v: &Value) -> Vec<(String, String, String, bool)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["name"].as_str().unwrap().to_string(),
                i["quantity"].as_str().unwrap().to_string(),
                i["aisle"].as_str().unwrap().to_string(),
                i["checked"].as_bool().unwrap(),
            )
        })
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn quick_add_aisles_clear_staples(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let t = owner(&app).await;
    let r = send(
        &app,
        "GET",
        "/api/shopping/lists?default_name=Courses",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json.as_array().unwrap().len(), 1);
    assert_eq!(r.json[0]["name"], "Courses");
    let list = r.json[0]["id"].as_str().unwrap().to_string();
    // Not created twice.
    let r = send(&app, "GET", "/api/shopping/lists", Some(&t), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);

    let items_url = format!("/api/shopping/lists/{list}/items");
    let r = send(
        &app,
        "POST",
        &items_url,
        Some(&t),
        Some(json!({"text": "lait, 2 kg pommes, oeufs x6"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["added"].as_array().unwrap().len(), 3);
    let r = send(
        &app,
        "POST",
        &items_url,
        Some(&t),
        Some(json!({"text": "Lait\ntofu"})),
    )
    .await;
    assert_eq!(r.json["skipped"], json!(["Lait"]));
    let r = send(&app, "GET", &items_url, Some(&t), None).await;
    // Store order: produce, dairy (by insertion), meat, ...
    assert_eq!(
        rows(&r.json),
        [
            ("Pommes".into(), "2 kg".into(), "produce".into(), false),
            ("Lait".into(), "".into(), "dairy".into(), false),
            ("Oeufs".into(), "6".into(), "dairy".into(), false),
            ("Tofu".into(), "".into(), "meat".into(), false),
        ]
    );
    let id = |name: &str| {
        r.json
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["name"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let tofu = id("Tofu");
    let lait = id("Lait");
    let pommes = id("Pommes");

    // Move tofu to pantry; it is remembered for next time.
    let r = send(
        &app,
        "PATCH",
        &format!("/api/shopping/items/{tofu}"),
        Some(&t),
        Some(json!({"aisle": "pantry"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/shopping/items/{tofu}"),
        Some(&t),
        Some(json!({"aisle": "nowhere"})),
    )
    .await;
    assert_eq!(r.status, 400);
    send(
        &app,
        "DELETE",
        &format!("/api/shopping/items/{tofu}"),
        Some(&t),
        None,
    )
    .await;
    let r = send(
        &app,
        "POST",
        &items_url,
        Some(&t),
        Some(json!({"text": "Tofus"})),
    )
    .await;
    assert_eq!(r.json["added"][0]["aisle"], "pantry");

    // Check, clear, staples.
    for i in [&lait, &pommes] {
        let r = send(
            &app,
            "PATCH",
            &format!("/api/shopping/items/{i}"),
            Some(&t),
            Some(json!({"checked": true})),
        )
        .await;
        assert_eq!(r.json["checked"], true);
        assert!(r.json["checked_at"].is_string());
    }
    let r = send(&app, "GET", &items_url, Some(&t), None).await;
    let last = rows(&r.json);
    assert!(
        last[last.len() - 1].3 && last[last.len() - 2].3,
        "checked items last"
    );
    let r = send(&app, "GET", "/api/shopping/lists", Some(&t), None).await;
    assert_eq!(r.json[0]["open_count"], 2);

    let r = send(
        &app,
        "POST",
        &format!("/api/shopping/lists/{list}/clear"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json["cleared"], 2);
    // Buy lait twice more.
    for _ in 0..2 {
        let r = send(
            &app,
            "POST",
            &items_url,
            Some(&t),
            Some(json!({"text": "lait"})),
        )
        .await;
        let i = r.json["added"][0]["id"].as_str().unwrap().to_string();
        send(
            &app,
            "PATCH",
            &format!("/api/shopping/items/{i}"),
            Some(&t),
            Some(json!({"checked": true})),
        )
        .await;
        send(
            &app,
            "POST",
            &format!("/api/shopping/lists/{list}/clear"),
            Some(&t),
            None,
        )
        .await;
    }
    let r = send(
        &app,
        "GET",
        &format!("/api/shopping/lists/{list}/suggestions"),
        Some(&t),
        None,
    )
    .await;
    let names: Vec<_> = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Lait", "Pommes"]);
    assert_eq!(r.json[0]["times"], 3);
    // On the list again → not suggested.
    send(
        &app,
        "POST",
        &items_url,
        Some(&t),
        Some(json!({"text": "lait"})),
    )
    .await;
    let r = send(
        &app,
        "GET",
        &format!("/api/shopping/lists/{list}/suggestions"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.json.as_array().unwrap().len(), 1);

    // Second list, rename, scope.
    let r = send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&t),
        Some(json!({"name": "Brico"})),
    )
    .await;
    assert_eq!(r.status, 201);
    assert_eq!(r.json["position"], 1);
    let other = register(&app, "other@example.com", None).await.json["token"]
        .as_str()
        .unwrap()
        .to_string();
    let r = send(&app, "GET", &items_url, Some(&other), None).await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/shopping/items/{lait}"),
        Some(&other),
        Some(json!({"checked": false})),
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "POST",
        &items_url,
        Some(&t),
        Some(json!({"text": " , "})),
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/shopping/lists/{list}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);
}
