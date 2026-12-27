//! The spaces a member selects: what every list shows and what budgets and totals add up.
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

fn sorted(ids: &[&str]) -> Vec<String> {
    let mut ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
    ids.sort();
    ids
}

fn view_ids(view: &Value) -> Vec<String> {
    let ids: Vec<&str> = view["selected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    sorted(&ids)
}

/// Select `spaces`; gives what the server kept.
async fn set_view(app: &Router, t: &str, spaces: &[&str]) -> Vec<String> {
    let body = json!({"selected": spaces});
    let r = send(app, "PUT", "/api/spaces/view", Some(t), Some(body)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    view_ids(&r.json)
}

async fn selected(app: &Router, t: &str) -> Vec<String> {
    view_ids(
        &send(app, "GET", "/api/spaces/view", Some(t), None)
            .await
            .json,
    )
}

/// The member's own space and Family.
async fn own_and_family(app: &Router, t: &str) -> (String, String) {
    let spaces = send(app, "GET", "/api/spaces", Some(t), None).await.json;
    (space_id(&spaces, "personal"), space_id(&spaces, "family"))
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
async fn an_unselected_space_leaves_the_lists_but_its_items_still_open(db: PgPool) {
    let app = test_app(db);
    let (mom, dad, parents) = parents(&app).await;

    // Their own space and Family until the member changes it; the space Mom made is selected for
    // her, not for Dad.
    let (mom_mine, family) = own_and_family(&app, &mom).await;
    let (dad_mine, _) = own_and_family(&app, &dad).await;
    assert_eq!(
        selected(&app, &mom).await,
        sorted(&[&mom_mine, &family, &parents])
    );
    assert_eq!(selected(&app, &dad).await, sorted(&[&dad_mine, &family]));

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

    // Mom unselects "Parents": its list and its events leave her lists…
    set_view(&app, &mom, &[&mom_mine, &family]).await;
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

    // Dad's selection is his own.
    set_view(&app, &dad, &[&parents]).await;
    let r = send(&app, "GET", "/api/shopping/lists", Some(&dad), None).await;
    assert!(r.json.to_string().contains("Anniversary"), "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_selection_keeps_to_spaces_the_member_sees(db: PgPool) {
    let app = test_app(db);
    let (mom, dad, parents) = parents(&app).await;
    let (mine, family) = own_and_family(&app, &mom).await;
    let unknown = "0190a3b4-0000-7000-8000-000000000000";

    // An unknown space is dropped; selecting none goes back to Mine and Family.
    assert_eq!(
        set_view(&app, &mom, &[unknown, &parents]).await,
        sorted(&[&parents])
    );
    assert_eq!(set_view(&app, &mom, &[]).await, sorted(&[&mine, &family]));
    assert_eq!(
        set_view(&app, &mom, &[unknown]).await,
        sorted(&[&mine, &family])
    );

    // A space made by sharing with someone new is selected for who shares, next to their choice.
    let kid = send(
        &app,
        "POST",
        "/api/households/current/invites",
        Some(&mom),
        Some(json!({"role": "member"})),
    )
    .await;
    let kid = register(&app, "tom@example.com", kid.json["code"].as_str()).await;
    let kid_id = kid.json["user"]["id"].clone();
    set_view(&app, &mom, &[&mine]).await;
    let body = Some(json!({"members": [kid_id]}));
    let r = send(&app, "POST", "/api/spaces/for", Some(&mom), body.clone()).await;
    let shared = r.json["id"].as_str().unwrap().to_string();
    assert_eq!(selected(&app, &mom).await, sorted(&[&mine, &shared]));
    // Finding it again selects nothing.
    set_view(&app, &mom, &[&mine]).await;
    let r = send(&app, "POST", "/api/spaces/for", Some(&mom), body).await;
    assert_eq!(r.json["id"], json!(shared));
    assert_eq!(selected(&app, &mom).await, sorted(&[&mine]));

    // A member who leaves the only space they selected is back to Mine and Family.
    let (dad_mine, _) = own_and_family(&app, &dad).await;
    set_view(&app, &dad, &[&parents]).await;
    let me = send(&app, "GET", "/api/me", Some(&dad), None).await.json;
    let dad_id = me["user"]["id"].as_str().unwrap();
    let path = format!("/api/spaces/{parents}/members/{dad_id}");
    let r = send(&app, "DELETE", &path, Some(&dad), None).await;
    assert!(r.status < 300, "{:?}", r.json);
    assert_eq!(selected(&app, &dad).await, sorted(&[&dad_mine, &family]));
}

/// An account in `space` that spent `amount` on groceries on `day`; gives the category.
async fn spend(app: &Router, t: &str, space: &str, amount: i64, day: &str) -> String {
    let r = send(
        app,
        "POST",
        "/api/accounts",
        Some(t),
        Some(json!({"name": format!("Account {space}"), "space": space})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let account = r.json["id"].clone();
    let cats = send(app, "GET", "/api/categories", Some(t), None)
        .await
        .json;
    let groceries = cats
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == "groceries")
        .unwrap()["id"]
        .clone();
    let r = send(
        app,
        "POST",
        "/api/transactions",
        Some(t),
        Some(
            json!({"account_id": account, "booked_on": day, "amount_minor": -amount,
                    "payee": "Coop", "category_id": groceries}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    groceries.as_str().unwrap().to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn budgets_and_totals_add_up_the_selected_spaces(db: PgPool) {
    let app = test_app(db.clone());
    let (mom, dad, parents) = parents(&app).await;
    let (mine, family) = own_and_family(&app, &mom).await;
    let month = "/api/budget?month=2026-12&today=2026-12-31";
    let cat = spend(&app, &mom, "mine", 1000, "2026-12-05").await;
    spend(&app, &mom, "family", 2000, "2026-12-06").await;
    spend(&app, &mom, &parents, 4000, "2026-12-07").await;
    for (space, amount, rollover) in [("mine", 10_000, true), ("family", 20_000, false)] {
        let r = send(
            &app,
            "PUT",
            &format!("/api/budget/{cat}?space={space}"),
            Some(&mom),
            Some(json!({"amount_minor": amount, "rollover": rollover})),
        )
        .await;
        assert_eq!(r.status, 204, "{:?}", r.json);
    }

    set_view(&app, &mom, &[&mine, &family]).await;
    let b = send(&app, "GET", month, Some(&mom), None).await.json;
    assert_eq!(b["spent_minor"], 3000, "{b:?}");
    assert_eq!(b["planned_minor"], 30_000);
    assert_eq!(b["space_ids"].as_array().unwrap().len(), 2);
    let line = &b["lines"][0];
    assert_eq!(line["monthly_minor"], 30_000);
    let part = |space: &str| {
        let parts = line["parts"].as_array().unwrap();
        parts.iter().find(|p| p["space_id"] == space).unwrap()
    };
    assert_eq!(part(&mine)["monthly_minor"], 10_000);
    assert_eq!(part(&mine)["rollover"], true);
    assert_eq!(part(&family)["spent_minor"], 2000);
    assert_eq!(part(&family)["rollover"], false);

    // Only Mine carries what is left into January: 10000 - 1000 (Family's 18000 stays behind).
    let next = "/api/budget?month=2027-01&today=2027-01-31";
    sqlx::query(
        "UPDATE budgets SET rollover_since = '2026-12-01' WHERE rollover_since IS NOT NULL",
    )
    .execute(&db)
    .await
    .unwrap();
    let b = send(&app, "GET", next, Some(&mom), None).await.json;
    assert_eq!(b["lines"][0]["carried_minor"], 9000, "{b:?}");

    // Every selected space counts, and naming one still gives it alone.
    set_view(&app, &mom, &[&mine, &family, &parents]).await;
    let b = send(&app, "GET", month, Some(&mom), None).await.json;
    assert_eq!(b["spent_minor"], 7000);
    let b = send(
        &app,
        "GET",
        &format!("{month}&space=family"),
        Some(&mom),
        None,
    )
    .await
    .json;
    assert_eq!(b["spent_minor"], 2000);
    assert_eq!(b["space_ids"], json!([family]));
    let h = send(
        &app,
        "GET",
        "/api/budget/history?month=2026-12&months=1",
        Some(&mom),
        None,
    )
    .await
    .json;
    assert_eq!(h[0]["spent_minor"], 7000);
    let r = send(
        &app,
        "GET",
        "/api/money/review?month=2026-12",
        Some(&mom),
        None,
    )
    .await
    .json;
    assert_eq!(r["spent_minor"], 7000, "{r:?}");
    assert_eq!(r["planned_minor"], 30_000);

    // Suggestions say which space spent the money.
    let s = send(
        &app,
        "GET",
        "/api/budget/suggestions?month=2027-01",
        Some(&mom),
        None,
    )
    .await
    .json;
    let mut from: Vec<&str> = s
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["space_id"].as_str().unwrap())
        .collect();
    from.sort();
    assert_eq!(from, sorted(&[&mine, &family, &parents]));

    // Dad's selection leaves "Parents" out, and Mom's own space is never his.
    let b = send(&app, "GET", month, Some(&dad), None).await.json;
    assert_eq!(b["spent_minor"], 2000);
    let r = send(
        &app,
        "GET",
        &format!("{month}&space={mine}"),
        Some(&dad),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn new_items_go_to_mine_whatever_is_selected(db: PgPool) {
    let app = test_app(db);
    let (mom, _dad, parents) = parents(&app).await;
    let (mine, _) = own_and_family(&app, &mom).await;
    set_view(&app, &mom, &[&parents]).await;
    let r = send(
        &app,
        "POST",
        "/api/accounts",
        Some(&mom),
        Some(json!({"name": "Savings", "kind": "savings"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["space_id"], json!(mine));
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
async fn the_assistant_lists_only_the_selected_spaces(db: PgPool) {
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

    let (mine, family) = own_and_family(&app, &mom).await;
    set_view(&app, &mom, &[&mine, &family]).await;
    let text = tool(&app, &mom, "list_bills", json!({})).await;
    assert!(!text.contains("Notary"), "{text}");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn unselecting_family_hides_its_calendars_bills_and_contacts(db: PgPool) {
    let app = test_app(db);
    let (mom, _dad, parents) = parents(&app).await;
    let (mine, family) = own_and_family(&app, &mom).await;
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

    set_view(&app, &mom, &[&mine, &parents]).await;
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
