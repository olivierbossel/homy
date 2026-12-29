//! What waits in the Inbox beside files: each source only for who may answer, and gone once answered.

use crate::common;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn join(app: &Router, owner: &str, email: &str, invite: Value) -> String {
    let uri = "/api/households/current/invites";
    let inv = send(app, "POST", uri, Some(owner), Some(invite)).await;
    let r = register(app, email, inv.json["code"].as_str()).await;
    r.json["token"].as_str().unwrap().to_string()
}

/// The entries of one kind that wait for this member.
async fn waiting(app: &Router, t: &str, kind: &str) -> Vec<Value> {
    let r = send(app, "GET", "/api/inbox/feed", Some(t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let all = r.json["entries"].as_array().unwrap().clone();
    all.into_iter()
        .map(|e| e["thing"].clone())
        .filter(|t| t["kind"] == kind)
        .collect()
}

async fn apps_on(app: &Router, t: &str, enabled: Value) {
    let uri = "/api/households/current/apps";
    let r = send(
        app,
        "PUT",
        uri,
        Some(t),
        Some(json!({ "enabled": enabled })),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn what_a_child_asks_waits_for_a_guardian(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let ana = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let child = json!({"role": "member", "profile": "child"});
    let leo = join(&app, &mom, "leo@example.com", child).await;

    // A chore ticked.
    let new = json!({"title": "Feed the cat", "reward_minor": 200});
    let r = send(&app, "POST", "/api/chores", Some(&mom), Some(new)).await;
    let tick = format!("/api/chores/{}/done", r.json["id"].as_str().unwrap());
    assert!(send(&app, "POST", &tick, Some(&leo), None).await.status < 300);
    // A link to their calendar.
    let mine = json!({"name": "Football", "space": "mine"});
    let cal = send(&app, "POST", "/api/calendars", Some(&leo), Some(mine)).await;
    let ask = json!({"calendar_ids": [cal.json["id"]]});
    let link = send(&app, "POST", "/api/calendar-shares", Some(&leo), Some(ask)).await;
    assert_eq!(link.json["status"], "pending", "{:?}", link.json);

    for who in [&ana, &leo] {
        assert!(waiting(&app, who, "chore").await.is_empty());
        assert!(waiting(&app, who, "link").await.is_empty());
    }
    let chores = waiting(&app, &mom, "chore").await;
    assert_eq!(chores.len(), 1);
    assert_eq!(chores[0]["chore"]["title"], "Feed the cat");
    let links = waiting(&app, &mom, "link").await;
    assert_eq!(links.len(), 1);
    assert_eq!(links[0]["link"]["of"], "calendar");
    assert_eq!(links[0]["link"]["name"], "Football");
    assert_eq!(links[0]["link"]["owner_name"], "leo");

    // With the app off, nothing of it waits; on again, it is still there to answer.
    apps_on(&app, &mom, json!(["documents"])).await;
    assert!(waiting(&app, &mom, "chore").await.is_empty());
    assert!(waiting(&app, &mom, "link").await.is_empty());
    apps_on(&app, &mom, json!(["documents", "chores", "calendar"])).await;

    let yes = || Some(json!({"approve": true}));
    let id = chores[0]["chore"]["completion_id"].as_str().unwrap();
    let uri = format!("/api/chores/completions/{id}");
    assert_eq!(
        send(&app, "POST", &uri, Some(&mom), yes()).await.status,
        204
    );
    let id = links[0]["link"]["id"].as_str().unwrap();
    let uri = format!("/api/calendar-shares/{id}/decision");
    assert_eq!(
        send(&app, "POST", &uri, Some(&mom), yes()).await.status,
        204
    );
    assert!(waiting(&app, &mom, "chore").await.is_empty());
    assert!(waiting(&app, &mom, "link").await.is_empty());

    // A link the child stops before the answer has nothing left to answer.
    let ask = json!({"calendar_ids": [cal.json["id"]]});
    let link = send(&app, "POST", "/api/calendar-shares", Some(&leo), Some(ask)).await;
    assert_eq!(waiting(&app, &mom, "link").await.len(), 1);
    let uri = format!("/api/calendar-shares/{}", link.json["id"].as_str().unwrap());
    assert_eq!(
        send(&app, "DELETE", &uri, Some(&leo), None).await.status,
        204
    );
    assert!(waiting(&app, &mom, "link").await.is_empty());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_regular_payment_is_suggested_until_the_member_ignores_it(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let ana = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let today = chrono::Utc::now().date_naive();
    for months in 1..=3 {
        let day = today - chrono::Months::new(months);
        let bill = json!({"payee": "Swisscom", "amount_minor": 8450, "issue_date": day, "space": "family"});
        let r = send(&app, "POST", "/api/invoices", Some(&mom), Some(bill)).await;
        assert_eq!(r.status, 201, "{:?}", r.json);
    }
    // Fuel comes back too, but never at the same price: the page of subscriptions suggests it, not the Inbox.
    for (months, amount) in [(1, 8500), (2, 8800), (3, 8300)] {
        let day = today - chrono::Months::new(months);
        let bill =
            json!({"payee": "Shell", "amount_minor": amount, "issue_date": day, "space": "family"});
        send(&app, "POST", "/api/invoices", Some(&mom), Some(bill)).await;
    }
    let r = send(
        &app,
        "GET",
        "/api/subscriptions/suggestions",
        Some(&mom),
        None,
    )
    .await;
    assert_eq!(r.json.as_array().unwrap().len(), 2, "{:?}", r.json);
    let found = waiting(&app, &mom, "subscription").await;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["suggestion"]["name"], "Swisscom");

    // Ignored by one member, whatever the case; the other still sees it.
    let uri = "/api/subscriptions/suggestions/ignore";
    let it = json!({"name": "SWISSCOM", "currency": "CHF"});
    assert_eq!(
        send(&app, "POST", uri, Some(&mom), Some(it)).await.status,
        204
    );
    assert!(waiting(&app, &mom, "subscription").await.is_empty());
    assert_eq!(waiting(&app, &ana, "subscription").await.len(), 1);
    // Followed, it leaves for everyone.
    let sub = json!({"name": "Swisscom", "amount_minor": 8450, "space": "family"});
    send(&app, "POST", "/api/subscriptions", Some(&ana), Some(sub)).await;
    assert!(waiting(&app, &ana, "subscription").await.is_empty());
}

async fn id_of(app: &Router, t: &str) -> Value {
    send(app, "GET", "/api/me", Some(t), None).await.json["user"]["id"].clone()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn who_an_item_is_shared_with_is_told_once(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let ana = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let max = join(&app, &mom, "max@example.com", json!({"role": "member"})).await;
    let guest = json!({"role": "member", "profile": "guest"});
    join(&app, &mom, "gast@example.com", guest).await;
    let list = async |name: &str, space: &str| {
        let body = json!({"name": name, "space": space});
        let r = send(&app, "POST", "/api/shopping/lists", Some(&mom), Some(body)).await;
        assert_eq!(r.status, 201, "{:?}", r.json);
        r.json["id"].clone()
    };
    let share = async |id: &Value, space: Value| {
        let body = json!({"kind": "shopping_list", "id": id, "space": space});
        let r = send(&app, "POST", "/api/spaces/share", Some(&mom), Some(body)).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
    };

    // Added to Family from the start: nobody is told.
    list("Groceries", "family").await;
    assert!(waiting(&app, &ana, "shared").await.is_empty());

    // Shared with Ana: she is told, not Max, nor who did it.
    let party = list("Party", "mine").await;
    let camping = list("Camping", "mine").await;
    let us = json!({"members": [id_of(&app, &ana).await]});
    let us = send(&app, "POST", "/api/spaces/for", Some(&mom), Some(us))
        .await
        .json["id"]
        .clone();
    share(&party, us.clone()).await;
    share(&camping, us.clone()).await;
    let told = waiting(&app, &ana, "shared").await;
    assert_eq!(told.len(), 1, "both in one entry: {told:?}");
    assert_eq!(told[0]["items"].as_array().unwrap().len(), 2);
    assert_eq!(told[0]["space_id"], us);
    for who in [&mom, &max] {
        assert!(waiting(&app, who, "shared").await.is_empty());
    }
    // A space made by sharing isn't told besides what is in it.
    assert!(waiting(&app, &ana, "space").await.is_empty());

    // Then with everyone: Max is told, Ana already saw it.
    let read = json!({"ids": told[0]["notices"]});
    let uri = "/api/inbox/notices/read";
    assert_eq!(
        send(&app, "POST", uri, Some(&max), Some(read.clone()))
            .await
            .status,
        204
    );
    assert_eq!(
        waiting(&app, &ana, "shared").await.len(),
        1,
        "only their own"
    );
    assert_eq!(
        send(&app, "POST", uri, Some(&ana), Some(read)).await.status,
        204
    );
    share(&party, json!("family")).await;
    assert!(waiting(&app, &ana, "shared").await.is_empty());
    let told = waiting(&app, &max, "shared").await;
    assert_eq!(told[0]["items"][0]["name"], "Party", "{told:?}");
    // Taken back before he read it: it isn't there any more.
    share(&party, json!("mine")).await;
    assert!(waiting(&app, &max, "shared").await.is_empty());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_member_added_to_a_space_is_told_until_they_leave(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let ana = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let max = join(&app, &mom, "max@example.com", json!({"role": "member"})).await;
    let (ana_id, max_id) = (id_of(&app, &ana).await, id_of(&app, &max).await);
    let new = json!({"name": "Book club", "members": [{"user_id": ana_id, "role": "edit"}]});
    let r = send(&app, "POST", "/api/spaces", Some(&mom), Some(new)).await;
    assert!(r.status < 300, "{:?}", r.json);
    let space = r.json["id"].as_str().unwrap().to_string();
    let told = waiting(&app, &ana, "space").await;
    assert_eq!(told[0]["space"]["name"], "Book club", "{told:?}");
    assert!(waiting(&app, &mom, "space").await.is_empty());

    // Added later; a change of role says nothing more.
    let uri = format!("/api/spaces/{space}/members/{}", max_id.as_str().unwrap());
    let role = |r: &str| Some(json!({ "role": r }));
    send(&app, "PUT", &uri, Some(&mom), role("read")).await;
    let told = waiting(&app, &max, "space").await;
    assert_eq!(told.len(), 1);
    let read = Some(json!({"ids": told[0]["notices"]}));
    send(&app, "POST", "/api/inbox/notices/read", Some(&max), read).await;
    send(&app, "PUT", &uri, Some(&mom), role("edit")).await;
    assert!(waiting(&app, &max, "space").await.is_empty());

    // Ana leaves: nothing about it is left.
    let uri = format!("/api/spaces/{space}/members/{}", ana_id.as_str().unwrap());
    assert!(send(&app, "DELETE", &uri, Some(&ana), None).await.status < 300);
    assert!(waiting(&app, &ana, "space").await.is_empty());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_task_given_to_a_member_is_told_while_it_is_theirs(db: PgPool) {
    let app = test_app(db);
    let mom = owner(&app).await;
    let ana = join(&app, &mom, "ana@example.com", json!({"role": "member"})).await;
    let ana_id = id_of(&app, &ana).await;
    let body = json!({"name": "House", "space": "family"});
    let list = send(&app, "POST", "/api/todo/lists", Some(&mom), Some(body)).await;
    let list = list.json["id"].as_str().unwrap().to_string();
    // The task's own address once it is made for `who`.
    let give = async |by: &str, title: &str, who: &Value| {
        let body = json!({"tasks": [{"title": title, "assignee_id": who}]});
        let uri = format!("/api/todo/lists/{list}/tasks");
        let r = send(&app, "POST", &uri, Some(by), Some(body)).await;
        assert!(r.status < 300, "{:?}", r.json);
        format!("/api/todo/tasks/{}", r.json[0]["id"].as_str().unwrap())
    };
    let cake = give(&mom, "Cake", &ana_id).await;
    let bins = give(&mom, "Bins", &ana_id).await;
    let lamp = give(&mom, "Lamp", &ana_id).await;
    // Taken by themselves: nothing to tell.
    give(&ana, "Plants", &ana_id).await;
    let told = waiting(&app, &ana, "task").await;
    assert_eq!(told.len(), 3, "{told:?}");
    assert_eq!(told[0]["task"]["list_name"], "House");
    assert!(waiting(&app, &mom, "task").await.is_empty());

    // Done, taken back, read: each leaves.
    let done = json!({"done": true});
    let r = send(&app, "PUT", &format!("{cake}/done"), Some(&ana), Some(done)).await;
    assert!(r.status < 300, "{:?}", r.json);
    let nobody = json!({"assignee_id": null});
    let r = send(&app, "PATCH", &bins, Some(&mom), Some(nobody)).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let told = waiting(&app, &ana, "task").await;
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(lamp.ends_with(told[0]["task"]["id"].as_str().unwrap()));
    let read = Some(json!({"ids": told[0]["notices"]}));
    send(&app, "POST", "/api/inbox/notices/read", Some(&ana), read).await;
    assert!(waiting(&app, &ana, "task").await.is_empty());
}
