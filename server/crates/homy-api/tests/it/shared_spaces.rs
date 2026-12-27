//! Shared spaces: items only some members see, roles, moves, and the same space for the same
//! people.
use crate::common;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Mom (the owner), Dad and Léa, all adults; returns tokens and ids.
async fn household(app: &Router) -> [(String, String); 3] {
    let t = owner(app).await;
    let me = send(app, "GET", "/api/me", Some(&t), None).await;
    let mom = (
        t.clone(),
        me.json["user"]["id"].as_str().unwrap().to_string(),
    );
    let mut others = vec![];
    for email in ["dad@example.com", "lea@example.com"] {
        let inv = send(
            app,
            "POST",
            "/api/households/current/invites",
            Some(&t),
            Some(json!({"role": "member"})),
        )
        .await;
        let r = register(app, email, inv.json["code"].as_str()).await;
        assert_eq!(r.status, 201, "{:?}", r.json);
        others.push((
            r.json["token"].as_str().unwrap().to_string(),
            r.json["user"]["id"].as_str().unwrap().to_string(),
        ));
    }
    let lea = others.pop().unwrap();
    let dad = others.pop().unwrap();
    [mom, dad, lea]
}

fn items(v: &Value) -> Vec<Value> {
    v.get("items")
        .unwrap_or(v)
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn ids(v: &Value) -> Vec<String> {
    items(v)
        .iter()
        .map(|i| i["id"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_gift_list_for_two_of_three(db: PgPool) {
    let app = test_app(db);
    let [(mom, _mom_id), (dad, dad_id), (lea, lea_id)] = household(&app).await;

    // Mom asks for the space she shares with Léa; Léa asking for it gets the same one.
    let r = send(
        &app,
        "POST",
        "/api/spaces/for",
        Some(&mom),
        Some(json!({"members": [lea_id]})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["kind"], "shared");
    let space = r.json["id"].as_str().unwrap().to_string();
    let name = r.json["name"].as_str().unwrap();
    assert!(name.contains("lea") || name.contains("Lea"), "{name}");
    let r = send(
        &app,
        "POST",
        "/api/spaces/for",
        Some(&lea),
        Some(json!({"members": [_mom_id]})),
    )
    .await;
    assert_eq!(r.json["id"], json!(space), "same people, same space");
    // Only the caller is everyone's own space, not a new one.
    let r = send(
        &app,
        "POST",
        "/api/spaces/for",
        Some(&mom),
        Some(json!({"members": []})),
    )
    .await;
    assert_eq!(r.json["kind"], "personal", "{:?}", r.json);
    let r = send(
        &app,
        "PATCH",
        &format!("/api/spaces/{space}"),
        Some(&mom),
        Some(json!({"name": "Gift ideas for Dad"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["name"], "Gift ideas for Dad");

    // The list lives in it.
    let r = send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&mom),
        Some(json!({"name": "Gifts", "space": space})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["space_id"], json!(space));
    let list = r.json["id"].as_str().unwrap().to_string();
    let items_url = format!("/api/shopping/lists/{list}/items");
    let r = send(
        &app,
        "POST",
        &items_url,
        Some(&mom),
        Some(json!({"text": "watch"})),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);

    // Dad sees neither the space nor the list.
    let r = send(&app, "GET", "/api/spaces", Some(&dad), None).await;
    assert!(!ids(&r.json).contains(&space), "{:?}", r.json);
    let r = send(&app, "GET", "/api/shopping/lists", Some(&dad), None).await;
    assert!(!ids(&r.json).contains(&list), "{:?}", r.json);
    let r = send(&app, "GET", &items_url, Some(&dad), None).await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "POST",
        &items_url,
        Some(&dad),
        Some(json!({"text": "socks"})),
    )
    .await;
    assert_eq!(r.status, 404);
    // Nor can he put something into it.
    let r = send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&dad),
        Some(json!({"name": "Sneaky", "space": space})),
    )
    .await;
    assert_eq!(r.status, 404, "{:?}", r.json);

    // Léa sees it once she selects its space, and adds to it.
    select(&app, &lea, &space).await;
    let r = send(&app, "GET", "/api/shopping/lists", Some(&lea), None).await;
    assert!(ids(&r.json).contains(&list), "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        &items_url,
        Some(&lea),
        Some(json!({"text": "book"})),
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    let r = send(&app, "GET", &items_url, Some(&mom), None).await;
    assert_eq!(items(&r.json).len(), 2, "{:?}", r.json);

    // Read only: Léa still sees the list but can't change it.
    let r = send(
        &app,
        "PUT",
        &format!("/api/spaces/{space}/members/{lea_id}"),
        Some(&mom),
        Some(json!({"role": "read"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", &items_url, Some(&lea), None).await;
    assert_eq!(r.status, 200);
    let r = send(
        &app,
        "POST",
        &items_url,
        Some(&lea),
        Some(json!({"text": "pen"})),
    )
    .await;
    assert_eq!(r.status, 403, "{:?}", r.json);
    let r = send(&app, "GET", "/api/spaces", Some(&lea), None).await;
    let mine = items(&r.json)
        .into_iter()
        .find(|s| s["id"] == json!(space))
        .unwrap();
    assert_eq!(mine["role"], "read");

    // A private invoice of Mom's stays hers; a Family one is everyone's.
    let r = send(
        &app,
        "POST",
        "/api/invoices",
        Some(&mom),
        Some(json!({"payee": "Jeweller", "amount_minor": 12000, "space": "mine"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let private = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/invoices",
        Some(&mom),
        Some(json!({"payee": "Electricity", "amount_minor": 9000, "space": "family"})),
    )
    .await;
    let shared = r.json["id"].as_str().unwrap().to_string();
    let r = send(&app, "GET", "/api/invoices", Some(&dad), None).await;
    let seen = ids(&r.json);
    assert!(
        seen.contains(&shared) && !seen.contains(&private),
        "{seen:?}"
    );
    let r = send(
        &app,
        "GET",
        &format!("/api/invoices/{private}"),
        Some(&dad),
        None,
    )
    .await;
    assert_eq!(r.status, 404);

    // After the birthday, the list moves to Family and Dad sees it; and back.
    let r = send(
        &app,
        "POST",
        "/api/spaces/share",
        Some(&mom),
        Some(json!({"kind": "shopping_list", "id": list, "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", &items_url, Some(&dad), None).await;
    assert_eq!(r.status, 200);
    let r = send(
        &app,
        "POST",
        "/api/spaces/share",
        Some(&mom),
        Some(json!({"kind": "shopping_list", "id": list, "space": space})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let r = send(&app, "GET", &items_url, Some(&dad), None).await;
    assert_eq!(r.status, 404);
    // Dad can't move what he can't see.
    let r = send(
        &app,
        "POST",
        "/api/spaces/share",
        Some(&dad),
        Some(json!({"kind": "shopping_list", "id": list, "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 404);

    // A space with items can't be deleted; Léa may leave it, and then sees nothing.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/spaces/{space}"),
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.status, 409, "{:?}", r.json);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/spaces/{space}/members/{lea_id}"),
        Some(&lea),
        None,
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    let r = send(&app, "GET", &items_url, Some(&lea), None).await;
    assert_eq!(r.status, 404);
    // Dad isn't in it, so he can't add himself.
    let r = send(
        &app,
        "PUT",
        &format!("/api/spaces/{space}/members/{dad_id}"),
        Some(&dad),
        Some(json!({"role": "edit"})),
    )
    .await;
    assert_eq!(r.status, 404, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_list_shared_later_and_a_member_who_leaves(db: PgPool) {
    let app = test_app(db);
    let [(mom, _), (dad, dad_id), (lea, lea_id)] = household(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/spaces/for",
        Some(&mom),
        Some(json!({"members": [dad_id]})),
    )
    .await;
    let parents = r.json["id"].as_str().unwrap().to_string();

    // A note in Mom's own space, then shared with Dad.
    let r = send(
        &app,
        "POST",
        "/api/shopping/lists",
        Some(&mom),
        Some(json!({"name": "Holiday plans", "space": "mine"})),
    )
    .await;
    let list = r.json["id"].as_str().unwrap().to_string();
    let url = format!("/api/shopping/lists/{list}/items");
    assert_eq!(send(&app, "GET", &url, Some(&dad), None).await.status, 404);
    let r = send(
        &app,
        "POST",
        "/api/spaces/share",
        Some(&mom),
        Some(json!({"kind": "shopping_list", "id": list, "space": parents})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["space_id"], json!(parents));
    assert_eq!(send(&app, "GET", &url, Some(&dad), None).await.status, 200);
    assert_eq!(send(&app, "GET", &url, Some(&lea), None).await.status, 404);

    // Dad leaves the household: the parents' space stays Mom's, with its list.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/households/current/members/{dad_id}"),
        Some(&mom),
        None,
    )
    .await;
    assert!(r.status < 300, "{:?}", r.json);
    assert_eq!(send(&app, "GET", &url, Some(&mom), None).await.status, 200);
    let r = send(&app, "GET", "/api/spaces", Some(&mom), None).await;
    let space = items(&r.json)
        .into_iter()
        .find(|s| s["id"] == json!(parents))
        .unwrap();
    let members: Vec<&str> = space["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["user_id"].as_str().unwrap())
        .collect();
    assert!(!members.contains(&dad_id.as_str()), "{members:?}");
    let _ = lea_id;
}

/// Call an assistant tool over MCP with a member's token; returns the tool's text and whether
/// it failed.
async fn tool(app: &Router, token: &str, name: &str, args: Value) -> (String, bool) {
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
    let result = &r.json["result"];
    (
        result["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        result["isError"] == true,
    )
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_assistant_keeps_to_the_members_spaces(db: PgPool) {
    let app = test_app(db);
    let [(mom, _), (dad, _), (lea, lea_id)] = household(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/spaces/for",
        Some(&mom),
        Some(json!({"members": [lea_id]})),
    )
    .await;
    let space = r.json["id"].as_str().unwrap().to_string();
    send(
        &app,
        "PATCH",
        &format!("/api/spaces/{space}"),
        Some(&mom),
        Some(json!({"name": "Gifts for Dad"})),
    )
    .await;

    // Mom's assistant knows the space and files a bill into it by name.
    let (text, err) = tool(&app, &mom, "list_spaces", json!({})).await;
    assert!(!err && text.contains("Gifts for Dad"), "{text}");
    let (text, err) = tool(
        &app,
        &mom,
        "add_bill",
        json!({"payee": "Watchmaker", "amount": 250, "space": "gifts for dad"}),
    )
    .await;
    assert!(!err, "{text}");
    let bill: Value = serde_json::from_str(&text).unwrap();
    let bill_id = bill["created"]["id"].as_str().unwrap().to_string();

    // Dad's assistant sees neither the space nor the bill, and can't move it.
    let (text, _) = tool(&app, &dad, "list_spaces", json!({})).await;
    assert!(!text.contains("Gifts for Dad"), "{text}");
    let (text, _) = tool(&app, &dad, "list_bills", json!({})).await;
    assert!(!text.contains("Watchmaker"), "{text}");
    let (text, err) = tool(
        &app,
        &dad,
        "share_item",
        json!({"kind": "invoice", "id": bill_id, "space": "family"}),
    )
    .await;
    assert!(err, "{text}");
    let (_, err) = tool(
        &app,
        &dad,
        "add_bill",
        json!({"payee": "Sneaky", "amount": 1, "space": space}),
    )
    .await;
    assert!(err);

    // Léa's does once she selects the space; Mom's moves it to Family afterwards, and Dad's then sees it.
    select(&app, &lea, &space).await;
    let (text, _) = tool(&app, &lea, "list_bills", json!({})).await;
    assert!(text.contains("Watchmaker"), "{text}");
    let (text, err) = tool(
        &app,
        &mom,
        "share_item",
        json!({"kind": "invoice", "id": bill_id, "space": "family"}),
    )
    .await;
    assert!(!err, "{text}");
    let (text, _) = tool(&app, &dad, "list_bills", json!({})).await;
    assert!(text.contains("Watchmaker"), "{text}");
}

/// Add `space` to the spaces the member selected.
async fn select(app: &Router, t: &str, space: &str) {
    let mut view = send(app, "GET", "/api/spaces/view", Some(t), None)
        .await
        .json;
    view["selected"].as_array_mut().unwrap().push(json!(space));
    let r = send(app, "PUT", "/api/spaces/view", Some(t), Some(view)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

async fn category(app: &Router, t: &str, key: &str) -> String {
    let c = send(app, "GET", "/api/categories", Some(t), None).await;
    items(&c.json).iter().find(|c| c["key"] == key).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn spend(app: &Router, t: &str, space: &str, name: &str, amount: i64, cat: &str) {
    let r = send(
        app,
        "POST",
        "/api/accounts",
        Some(t),
        Some(json!({"name": name, "space": space})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let acc = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        app,
        "POST",
        "/api/transactions",
        Some(t),
        Some(json!({
            "account_id": acc, "booked_on": "2026-12-05", "amount_minor": amount,
            "description": "x", "category_id": cat
        })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn named_spaces_created_up_front(db: PgPool) {
    let app = test_app(db);
    let [(mom, _), (_dad, dad_id), (_lea, _)] = household(&app).await;

    let r = send(
        &app,
        "POST",
        "/api/spaces",
        Some(&mom),
        Some(json!({"name": " Parents ", "members": [{"user_id": dad_id, "role": "read"}]})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["kind"], "shared");
    assert_eq!(r.json["name"], "Parents");
    assert_eq!(r.json["role"], "edit");
    let roles: Vec<_> = r.json["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["role"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(roles.len(), 2);
    assert!(roles.contains(&"read".to_string()));
    let parents = r.json["id"].as_str().unwrap().to_string();

    // A second space for the same people is its own space; sharing with Dad keeps the oldest.
    let r = send(
        &app,
        "POST",
        "/api/spaces",
        Some(&mom),
        Some(json!({"name": "Taxes", "members": [{"user_id": dad_id}]})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_ne!(r.json["id"], parents.as_str());
    let r = send(
        &app,
        "POST",
        "/api/spaces/for",
        Some(&mom),
        Some(json!({"members": [dad_id]})),
    )
    .await;
    assert_eq!(r.json["id"], parents.as_str());

    for bad in [
        json!({"name": "Alone", "members": []}),
        json!({"name": "  ", "members": [{"user_id": dad_id}]}),
        json!({"name": "Odd", "members": [{"user_id": dad_id, "role": "owner"}]}),
        json!({"name": "Stranger", "members": [{"user_id": uuid::Uuid::new_v4()}]}),
    ] {
        let r = send(&app, "POST", "/api/spaces", Some(&mom), Some(bad.clone())).await;
        assert_eq!(r.status, 400, "{bad} {:?}", r.json);
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn each_space_has_its_own_budget(db: PgPool) {
    let app = test_app(db);
    let [(mom, _), (dad, dad_id), (lea, _)] = household(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/spaces",
        Some(&mom),
        Some(json!({"name": "Parents", "members": [{"user_id": dad_id, "role": "read"}]})),
    )
    .await;
    let parents = r.json["id"].as_str().unwrap().to_string();
    let groceries = category(&app, &mom, "groceries").await;
    spend(&app, &mom, &parents, "Parents' account", -500, &groceries).await;
    spend(&app, &mom, "family", "Joint", -300, &groceries).await;
    spend(&app, &lea, "mine", "Léa's", -40, &groceries).await;

    let r = send(
        &app,
        "PUT",
        &format!("/api/budget/{groceries}?space={parents}"),
        Some(&mom),
        Some(json!({"amount_minor": 1000})),
    )
    .await;
    assert_eq!(r.status, 204, "{:?}", r.json);

    // Mom and Dad see the same Parents budget, counted on the Parents account only.
    let url = format!("/api/budget?month=2026-12&space={parents}");
    for t in [&mom, &dad] {
        let b = send(&app, "GET", &url, Some(t), None).await;
        assert_eq!(b.status, 200, "{:?}", b.json);
        assert_eq!(b.json["space_ids"], json!([parents]));
        assert_eq!(b.json["spent_minor"], 500);
        assert_eq!(b.json["planned_minor"], 1000);
    }
    // Léa isn't in it; Dad only reads it.
    assert_eq!(send(&app, "GET", &url, Some(&lea), None).await.status, 404);
    let r = send(
        &app,
        "PUT",
        &format!("/api/budget/{groceries}?space={parents}"),
        Some(&dad),
        Some(json!({"amount_minor": 1})),
    )
    .await;
    assert_eq!(r.status, 403);

    // The Family budget is the same for everyone, and has no Parents plan.
    for t in [&mom, &dad, &lea] {
        let b = send(
            &app,
            "GET",
            "/api/budget?month=2026-12&space=family",
            Some(t),
            None,
        )
        .await;
        assert_eq!(b.json["spent_minor"], 300, "{:?}", b.json);
        assert_eq!(b.json["planned_minor"], 0);
    }
    let b = send(
        &app,
        "GET",
        "/api/budget?month=2026-12&space=mine",
        Some(&lea),
        None,
    )
    .await;
    assert_eq!(b.json["spent_minor"], 40);

    // Planned costs belong to the space too.
    let r = send(
        &app,
        "POST",
        &format!("/api/budget/items?space={parents}"),
        Some(&mom),
        Some(json!({"category_id": groceries, "name": "Party", "amount_minor": 9000, "month": "2027-01-01"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["space_id"], parents.as_str());
    let item = r.json["id"].as_str().unwrap().to_string();
    let path = format!("/api/budget/items/{item}");
    let r = send(
        &app,
        "PATCH",
        &path,
        Some(&dad),
        Some(json!({"amount_minor": 1})),
    )
    .await;
    assert_eq!(r.status, 403);
    assert_eq!(
        send(&app, "DELETE", &path, Some(&lea), None).await.status,
        404
    );
    let r = send(
        &app,
        "GET",
        "/api/budget/items?space=family",
        Some(&mom),
        None,
    )
    .await;
    assert!(items(&r.json).is_empty(), "Family has no planned costs");

    // Totals follow the space; lists can be filtered by one.
    let nw = format!("/api/money/net-worth?space={parents}");
    assert_eq!(send(&app, "GET", &nw, Some(&lea), None).await.status, 404);
    assert_eq!(send(&app, "GET", &nw, Some(&dad), None).await.status, 200);
    let f = send(
        &app,
        "GET",
        &format!("/api/money/forecast?space={parents}"),
        Some(&dad),
        None,
    )
    .await;
    assert_eq!(f.status, 200, "{:?}", f.json);
}
