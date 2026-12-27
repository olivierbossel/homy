//! The space lens: the spaces a member hides from every list, and the focus space that scoped
//! views read and new items go to.
use crate::common;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Mom (the owner) and Dad, with a "Parents" space they share; returns the tokens, Mom's id and
/// the space's id.
async fn parents(app: &Router) -> (String, String, String) {
    let mom = owner(app).await;
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(&mom),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(app, "dad@example.com", inv.json["code"].as_str()).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let dad = r.json["token"].as_str().unwrap().to_string();
    let dad_id = r.json["user"]["id"].as_str().unwrap().to_string();
    let r = send(
        app,
        "POST",
        "/api/spaces",
        Some(&mom),
        Some(json!({"name": "Parents", "members": [{"user_id": dad_id}]})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    (mom, dad, r.json["id"].as_str().unwrap().to_string())
}

async fn set_view(app: &Router, t: &str, view: Value) -> Value {
    let r = send(app, "PUT", "/api/spaces/view", Some(t), Some(view)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json
}

fn space_id(spaces: &Value, kind: &str) -> String {
    spaces
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["kind"] == kind)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_hidden_space_leaves_the_lists_but_its_items_still_open(db: PgPool) {
    let app = test_app(db);
    let (mom, dad, parents) = parents(&app).await;

    // Nothing hidden until the member changes it.
    let r = send(&app, "GET", "/api/spaces/view", Some(&mom), None).await;
    assert_eq!(r.json, json!({"hidden": [], "focus": null}));

    let r = send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&mom),
        Some(json!({"name": "Anniversary", "space": parents})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let list = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/events",
        Some(&mom),
        Some(
            json!({"title": "Dinner for two", "starts_at": "2026-12-28T19:00:00Z",
                    "ends_at": "2026-12-28T21:00:00Z", "tz": "Europe/Zurich",
                    "space": parents}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let event = r.json["id"].as_str().unwrap().to_string();
    let events = "/api/events?from=2026-12-01&to=2027-01-01";

    let r = send(&app, "GET", "/api/shopping/lists", Some(&mom), None).await;
    assert!(r.json.to_string().contains("Anniversary"));

    // Mom hides "Parents": its list and its events leave her lists…
    let view = set_view(&app, &mom, json!({"hidden": [parents], "focus": null})).await;
    assert_eq!(view["hidden"], json!([parents]));
    let r = send(&app, "GET", "/api/shopping/lists", Some(&mom), None).await;
    assert!(!r.json.to_string().contains("Anniversary"), "{:?}", r.json);
    let r = send(&app, "GET", events, Some(&mom), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(
        !r.json.to_string().contains("Dinner for two"),
        "{:?}",
        r.json
    );

    // …but they still open by id, and asking for the space by name still lists it.
    let r = send(
        &app,
        "GET",
        &format!("/api/shopping/lists/{list}/items"),
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(
        &app,
        "GET",
        &format!("/api/events/{event}"),
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(
        &app,
        "GET",
        &format!("{events}&space={parents}"),
        Some(&mom),
        None,
    )
    .await;
    assert!(
        r.json.to_string().contains("Dinner for two"),
        "{:?}",
        r.json
    );

    // Dad's lens is his own.
    let r = send(&app, "GET", "/api/shopping/lists", Some(&dad), None).await;
    assert!(r.json.to_string().contains("Anniversary"), "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_lens_keeps_to_spaces_the_member_sees(db: PgPool) {
    let app = test_app(db);
    let (mom, dad, parents) = parents(&app).await;
    let spaces = send(&app, "GET", "/api/spaces", Some(&mom), None)
        .await
        .json;
    let family = space_id(&spaces, "family");
    let unknown = "0190a3b4-0000-7000-8000-000000000000";

    // An unknown space is dropped, and a focus that is hidden is dropped too.
    let view = set_view(
        &app,
        &mom,
        json!({"hidden": [unknown, parents], "focus": parents}),
    )
    .await;
    assert_eq!(view, json!({"hidden": [parents], "focus": null}));

    // Hiding every space hides none.
    let all: Vec<Value> = spaces
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].clone())
        .collect();
    let view = set_view(&app, &mom, json!({"hidden": all, "focus": null})).await;
    assert_eq!(view["hidden"], json!([]));

    // A space created after the lens was set shows.
    set_view(&app, &mom, json!({"hidden": [family], "focus": null})).await;
    let dad_id = send(&app, "GET", "/api/me", Some(&dad), None).await.json["user"]["id"].clone();
    let r = send(
        &app,
        "POST",
        "/api/spaces",
        Some(&mom),
        Some(json!({"name": "Taxes", "members": [{"user_id": dad_id}]})),
    )
    .await;
    let taxes = r.json["id"].as_str().unwrap().to_string();
    send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&mom),
        Some(json!({"name": "Receipts", "space": taxes})),
    )
    .await;
    let r = send(&app, "GET", "/api/shopping/lists", Some(&mom), None).await;
    assert!(r.json.to_string().contains("Receipts"), "{:?}", r.json);

    // A member who leaves a space loses it from their lens.
    set_view(&app, &dad, json!({"hidden": [], "focus": parents})).await;
    let dad_id = dad_id.as_str().unwrap();
    let r = send(
        &app,
        "DELETE",
        &format!("/api/spaces/{parents}/members/{dad_id}"),
        Some(&dad),
        None,
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    let r = send(&app, "GET", "/api/spaces/view", Some(&dad), None).await;
    assert_eq!(r.json["focus"], Value::Null, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_focus_space_drives_scoped_views_and_new_items(db: PgPool) {
    let app = test_app(db);
    let (mom, _dad, parents) = parents(&app).await;
    let spaces = send(&app, "GET", "/api/spaces", Some(&mom), None)
        .await
        .json;
    let family = space_id(&spaces, "family");

    // Without a focus, the budget is the default space's (Family).
    let r = send(&app, "GET", "/api/budget?month=2026-12", Some(&mom), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["space_id"], json!(family));

    set_view(&app, &mom, json!({"hidden": [], "focus": parents})).await;
    let r = send(&app, "GET", "/api/budget?month=2026-12", Some(&mom), None).await;
    assert_eq!(r.json["space_id"], json!(parents));
    // Naming a space still wins.
    let r = send(
        &app,
        "GET",
        "/api/budget?month=2026-12&space=family",
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.json["space_id"], json!(family));

    // A new account with no space goes to the focus space.
    let r = send(
        &app,
        "POST",
        "/api/accounts",
        Some(&mom),
        Some(json!({"name": "Joint savings", "kind": "savings",
                    "balance_minor": 0, "balance_as_of": "2026-12-01"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["space_id"], json!(parents));
}

/// Call an assistant tool over MCP with a member's token; returns the tool's text.
async fn tool(app: &Router, token: &str, name: &str, args: Value) -> String {
    let tok = send(
        app,
        "POST",
        "/api/tokens",
        Some(token),
        Some(json!({"name": "agent"})),
    )
    .await;
    let agent = tok.json["secret"].as_str().unwrap().to_string();
    let r = send(
        app,
        "POST",
        "/mcp?tz=Europe/Zurich",
        Some(&agent),
        Some(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": {"name": name, "arguments": args}})),
    )
    .await;
    r.json["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_assistant_lists_only_the_shown_spaces(db: PgPool) {
    let app = test_app(db);
    let (mom, _dad, parents) = parents(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/invoices",
        Some(&mom),
        Some(
            json!({"payee": "Notary", "amount_minor": 90000, "currency": "CHF",
                    "space": parents}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert!(
        tool(&app, &mom, "list_bills", json!({}))
            .await
            .contains("Notary")
    );

    set_view(&app, &mom, json!({"hidden": [parents], "focus": null})).await;
    let text = tool(&app, &mom, "list_bills", json!({})).await;
    assert!(!text.contains("Notary"), "{text}");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn hiding_family_hides_its_calendars_bills_and_contacts(db: PgPool) {
    let app = test_app(db);
    let (mom, _dad, parents) = parents(&app).await;
    let spaces = send(&app, "GET", "/api/spaces", Some(&mom), None)
        .await
        .json;
    let family = space_id(&spaces, "family");
    for (title, space) in [("School play", "family"), ("Date night", parents.as_str())] {
        let r = send(
            &app,
            "POST",
            "/api/events",
            Some(&mom),
            Some(json!({"title": title, "starts_at": "2026-12-18T18:00:00Z",
                        "ends_at": "2026-12-18T20:00:00Z", "tz": "Europe/Zurich",
                        "space": space})),
        )
        .await;
        assert_eq!(r.status, 201, "{:?}", r.json);
    }
    let r = send(
        &app,
        "POST",
        "/api/invoices",
        Some(&mom),
        Some(
            json!({"payee": "Electricity", "amount_minor": 12000, "currency": "CHF",
                    "due_date": "2026-12-20", "space": "family"}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/contacts",
        Some(&mom),
        Some(json!({"name": "Plumber Rossi", "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["space_id"], json!(family), "{:?}", r.json);
    let events = "/api/events?from=2026-12-01&to=2026-12-31";

    let r = send(&app, "GET", events, Some(&mom), None).await;
    let all = r.json.to_string();
    assert!(
        all.contains("School play") && all.contains("Electricity"),
        "{all}"
    );

    set_view(&app, &mom, json!({"hidden": [family], "focus": null})).await;
    let shown = send(&app, "GET", events, Some(&mom), None)
        .await
        .json
        .to_string();
    assert!(!shown.contains("School play"), "{shown}");
    assert!(!shown.contains("Electricity"), "{shown}");
    assert!(shown.contains("Date night"), "{shown}");
    let contacts = send(&app, "GET", "/api/contacts", Some(&mom), None).await;
    assert!(
        !contacts.json.to_string().contains("Plumber Rossi"),
        "{:?}",
        contacts.json
    );

    // Asking for the Family space by name still lists it.
    let r = send(
        &app,
        "GET",
        &format!("{events}&space=family"),
        Some(&mom),
        None,
    )
    .await;
    assert!(r.json.to_string().contains("School play"), "{:?}", r.json);
}
