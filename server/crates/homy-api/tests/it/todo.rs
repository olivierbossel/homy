//! Todo: lists and sections, tasks with sub-tasks, who may do what, and my tasks.
use crate::common;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

pub(crate) struct Person {
    pub token: String,
    pub id: String,
}

pub(crate) async fn call(
    app: &Router,
    p: &Person,
    method: &str,
    path: &str,
    body: Value,
) -> TestResponse {
    let body = (!body.is_null()).then_some(body);
    send(app, method, &format!("/api{path}"), Some(&p.token), body).await
}

/// The answer, which must have this status.
pub(crate) async fn ok(
    app: &Router,
    p: &Person,
    status: u16,
    method: &str,
    path: &str,
    body: Value,
) -> Value {
    let r = call(app, p, method, path, body).await;
    assert_eq!(r.status, status, "{method} {path}: {:?}", r.json);
    r.json
}

/// Mom (the owner), Dad and Léa.
pub(crate) async fn household(app: &Router) -> [Person; 3] {
    let token = owner(app).await;
    let me = send(app, "GET", "/api/me", Some(&token), None).await;
    let mom = Person {
        id: id(&me.json["user"]),
        token,
    };
    let mut others = vec![];
    for email in ["dad@example.com", "lea@example.com"] {
        let role = json!({"role": "member"});
        let inv = ok(app, &mom, 201, "POST", "/households/current/invites", role).await;
        let r = register(app, email, inv["code"].as_str()).await;
        assert_eq!(r.status, 201, "{:?}", r.json);
        others.push(Person {
            token: r.json["token"].as_str().unwrap().into(),
            id: id(&r.json["user"]),
        });
    }
    let lea = others.pop().unwrap();
    [mom, others.pop().unwrap(), lea]
}

pub(crate) fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_string()
}

pub(crate) fn titles(v: &Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].as_str().unwrap())
        .collect()
}

pub(crate) async fn list(app: &Router, p: &Person, name: &str, space: &str) -> String {
    let body = json!({"name": name, "space": space});
    id(&ok(app, p, 201, "POST", "/todo/lists", body).await)
}

pub(crate) async fn task(app: &Router, p: &Person, list: &str, task: Value) -> String {
    let path = format!("/todo/lists/{list}/tasks");
    id(&ok(app, p, 201, "POST", &path, json!({"tasks": [task]})).await[0])
}

/// The space Mom shares with `other`.
pub(crate) async fn space_with(app: &Router, mom: &Person, other: &Person) -> String {
    let body = json!({"members": [other.id]});
    id(&ok(app, mom, 200, "POST", "/spaces/for", body).await)
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn sections_tasks_and_their_order(db: PgPool) {
    let app = test_app(db);
    let [mom, dad, _] = household(&app).await;
    // Without a space it is Mom's own.
    let body = json!({"name": "  House \n work "});
    let l = ok(&app, &mom, 201, "POST", "/todo/lists", body).await;
    assert_eq!(l["name"], "House work");
    let l = id(&l);
    let url = format!("/todo/lists/{l}");
    ok(&app, &dad, 404, "GET", &url, json!(null)).await;
    let add = format!("{url}/tasks");
    ok(
        &app,
        &dad,
        404,
        "POST",
        &add,
        json!({"tasks": [{"title": "x"}]}),
    )
    .await;

    let sections = format!("{url}/sections");
    let garden = id(&ok(
        &app,
        &mom,
        201,
        "POST",
        &sections,
        json!({"name": "Garden"}),
    )
    .await);
    let kitchen = id(&ok(
        &app,
        &mom,
        201,
        "POST",
        &sections,
        json!({"name": "Kitchen"}),
    )
    .await);
    let path = format!("/todo/sections/{kitchen}/move");
    ok(&app, &mom, 200, "POST", &path, json!({"before": garden})).await;

    let many = json!({"tasks": [
        {"title": "A", "section_id": garden}, {"title": "B", "section_id": garden},
        {"title": "C", "due_date": "2030-01-05", "due_time": "14:00", "priority": "high"},
    ]});
    let added = ok(&app, &mom, 201, "POST", &add, many).await;
    assert_eq!(added[2]["due_time"], "14:00:00");
    let [a, b, c] = [&added[0], &added[1], &added[2]].map(id);
    assert_eq!(added[2]["priority"], "high");
    assert_eq!(added[0]["priority"], json!(null));
    // Kept when something else changes, taken away with null.
    let path = format!("/todo/tasks/{c}");
    let r = ok(&app, &mom, 200, "PATCH", &path, json!({"title": "C"})).await;
    assert_eq!(r["priority"], "high");
    let r = ok(&app, &mom, 200, "PATCH", &path, json!({"priority": null})).await;
    assert_eq!(r["priority"], json!(null));
    let path = format!("/todo/tasks/{b}/move");
    let to = json!({"section_id": garden, "before": a});
    ok(&app, &mom, 200, "POST", &path, to).await;
    let d = ok(&app, &mom, 200, "GET", &url, json!(null)).await;
    let names: Vec<_> = d["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["name"])
        .collect();
    assert_eq!(names, ["Kitchen", "Garden"]);
    let in_garden = |d: &Value| -> Vec<String> {
        d["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["section_id"] == json!(garden))
            .map(|t| t["title"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(in_garden(&d), ["B", "A"]);

    // The section goes, its tasks stay in order after those without a section.
    let path = format!("/todo/sections/{garden}");
    ok(&app, &mom, 204, "DELETE", &path, json!(null)).await;
    let d = ok(&app, &mom, 200, "GET", &url, json!(null)).await;
    assert_eq!(titles(&d["tasks"]), ["C", "B", "A"]);

    // Taking the day away takes the time; a time alone, no name and a section of nowhere are refused.
    let path = format!("/todo/tasks/{c}");
    let r = ok(&app, &mom, 200, "PATCH", &path, json!({"title": "C2"})).await;
    assert_eq!(r["due_date"], "2030-01-05");
    let r = ok(&app, &mom, 200, "PATCH", &path, json!({"due_date": null})).await;
    assert_eq!(
        (&r["due_date"], &r["due_time"]),
        (&json!(null), &json!(null))
    );
    ok(
        &app,
        &mom,
        400,
        "PATCH",
        &path,
        json!({"due_time": "10:00"}),
    )
    .await;
    ok(&app, &mom, 400, "PATCH", &path, json!({"title": " "})).await;
    let r = json!({"tasks": [{"title": "x", "section_id": garden}]});
    ok(&app, &mom, 400, "POST", &add, r).await;

    // Another list; the sub-task follows.
    let s = task(&app, &mom, &l, json!({"title": "part", "parent_id": a})).await;
    let other = list(&app, &mom, "Other", "mine").await;
    let path = format!("/todo/tasks/{a}/move");
    ok(&app, &mom, 200, "POST", &path, json!({"list_id": other})).await;
    let r = ok(
        &app,
        &mom,
        200,
        "GET",
        &format!("/todo/tasks/{s}"),
        json!(null),
    )
    .await;
    assert_eq!(
        (&r["list"]["name"], &r["parent"]["title"]),
        (&json!("Other"), &json!("A"))
    );
    let path = format!("/todo/tasks/{s}/move");
    ok(&app, &mom, 400, "POST", &path, json!({"list_id": l})).await;

    ok(
        &app,
        &mom,
        204,
        "DELETE",
        &format!("/todo/lists/{other}"),
        json!(null),
    )
    .await;
    ok(
        &app,
        &mom,
        404,
        "GET",
        &format!("/todo/tasks/{s}"),
        json!(null),
    )
    .await;
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn completing_takes_the_sub_tasks_and_undoing_gives_them_back(db: PgPool) {
    let app = test_app(db);
    let [mom, ..] = household(&app).await;
    let l = list(&app, &mom, "Trip", "mine").await;
    let t = task(&app, &mom, &l, json!({"title": "Pack"})).await;
    let early = task(
        &app,
        &mom,
        &l,
        json!({"title": "Passports", "parent_id": t}),
    )
    .await;
    let open = task(&app, &mom, &l, json!({"title": "Socks", "parent_id": t})).await;
    let deeper = json!({"tasks": [{"title": "x", "parent_id": open}]});
    ok(
        &app,
        &mom,
        400,
        "POST",
        &format!("/todo/lists/{l}/tasks"),
        deeper,
    )
    .await;

    let done = |id: &str| format!("/todo/tasks/{id}/done");
    ok(&app, &mom, 200, "PUT", &done(&early), json!({"done": true})).await;
    let r = ok(&app, &mom, 200, "PUT", &done(&t), json!({"done": true})).await;
    assert!(r["completed_at"].is_string() && r["completed_by_name"].is_string());
    let states = async || {
        let r = ok(
            &app,
            &mom,
            200,
            "GET",
            &format!("/todo/tasks/{t}"),
            json!(null),
        )
        .await;
        let is = |v: &Value| v["completed_at"].is_string();
        (is(&r["task"]), is(&r["subtasks"][0]), is(&r["subtasks"][1]))
    };
    assert_eq!(states().await, (true, true, true));
    let lists = ok(&app, &mom, 200, "GET", "/todo/lists", json!(null)).await;
    assert_eq!(lists[0]["open_count"], 0);
    ok(&app, &mom, 200, "PUT", &done(&t), json!({"done": false})).await;
    assert_eq!(
        states().await,
        (false, true, false),
        "only those done with it"
    );

    // A sub-task that opens again, or a new one, opens its task.
    ok(&app, &mom, 200, "PUT", &done(&t), json!({"done": true})).await;
    ok(
        &app,
        &mom,
        200,
        "PUT",
        &done(&early),
        json!({"done": false}),
    )
    .await;
    assert_eq!(states().await, (false, false, true));
    ok(&app, &mom, 200, "PUT", &done(&t), json!({"done": true})).await;
    task(&app, &mom, &l, json!({"title": "Shoes", "parent_id": t})).await;
    assert_eq!(states().await, (false, true, true));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn given_only_to_those_who_see_it(db: PgPool) {
    let app = test_app(db);
    let [mom, dad, lea] = household(&app).await;
    let space = space_with(&app, &mom, &lea).await;
    let l = list(&app, &mom, "Party", &space).await;
    let d = ok(
        &app,
        &mom,
        200,
        "GET",
        &format!("/todo/lists/{l}"),
        json!(null),
    )
    .await;
    assert_eq!(d["people"].as_array().unwrap().len(), 2, "{d:?}");
    let to_dad = json!({"tasks": [{"title": "Cake", "assignee_id": dad.id}]});
    ok(
        &app,
        &mom,
        400,
        "POST",
        &format!("/todo/lists/{l}/tasks"),
        to_dad,
    )
    .await;
    let t = task(
        &app,
        &mom,
        &l,
        json!({"title": "Cake", "assignee_id": lea.id}),
    )
    .await;
    let url = format!("/todo/tasks/{t}");
    ok(
        &app,
        &mom,
        400,
        "PATCH",
        &url,
        json!({"assignee_id": dad.id}),
    )
    .await;
    let who =
        async || ok(&app, &mom, 200, "GET", &url, json!(null)).await["task"]["assignee_id"].clone();

    // Léa has it in her tasks although she didn't select the space, and not in her lists.
    let r = ok(&app, &lea, 200, "GET", "/todo/mine", json!(null)).await;
    assert_eq!(titles(&r), ["Cake"]);
    assert_eq!(r[0]["list_name"], "Party");
    assert_eq!(
        ok(&app, &lea, 200, "GET", "/todo/lists", json!(null)).await,
        json!([])
    );

    // To Family she keeps it, to Mom's own space she loses it.
    let move_to = json!({"kind": "todo_list", "id": l, "space": "family"});
    ok(&app, &mom, 200, "POST", "/spaces/share", move_to).await;
    assert_eq!(who().await, json!(lea.id));
    ok(
        &app,
        &mom,
        200,
        "PATCH",
        &format!("/todo/lists/{l}"),
        json!({"space": "mine"}),
    )
    .await;
    assert_eq!(who().await, json!(null));

    // Leaving the space.
    ok(
        &app,
        &mom,
        200,
        "PATCH",
        &format!("/todo/lists/{l}"),
        json!({"space": space}),
    )
    .await;
    ok(
        &app,
        &mom,
        200,
        "PATCH",
        &url,
        json!({"assignee_id": lea.id}),
    )
    .await;
    let path = format!("/spaces/{space}/members/{}", lea.id);
    ok(&app, &lea, 204, "DELETE", &path, json!(null)).await;
    assert_eq!(who().await, json!(null));

    // Leaving the household, from a Family list.
    let f = list(&app, &mom, "Family", "family").await;
    let t = task(
        &app,
        &mom,
        &f,
        json!({"title": "Bins", "assignee_id": dad.id}),
    )
    .await;
    let path = format!("/households/current/members/{}", dad.id);
    ok(&app, &mom, 204, "DELETE", &path, json!(null)).await;
    let r = ok(
        &app,
        &mom,
        200,
        "GET",
        &format!("/todo/tasks/{t}"),
        json!(null),
    )
    .await;
    assert_eq!(r["task"]["assignee_id"], json!(null));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_reader_ticks_theirs_and_comments(db: PgPool) {
    let app = test_app(db);
    let [mom, dad, lea] = household(&app).await;
    let space = space_with(&app, &mom, &lea).await;
    let path = format!("/spaces/{space}/members/{}", lea.id);
    ok(&app, &mom, 200, "PUT", &path, json!({"role": "read"})).await;
    let l = list(&app, &mom, "Move", &space).await;
    let hers = task(
        &app,
        &mom,
        &l,
        json!({"title": "Boxes", "assignee_id": lea.id}),
    )
    .await;
    let part = task(&app, &mom, &l, json!({"title": "Tape", "parent_id": hers})).await;
    let other = task(&app, &mom, &l, json!({"title": "Van"})).await;

    let done = json!({"done": true});
    for (t, status) in [(&part, 200), (&hers, 200), (&other, 403)] {
        ok(
            &app,
            &lea,
            status,
            "PUT",
            &format!("/todo/tasks/{t}/done"),
            done.clone(),
        )
        .await;
    }
    let url = format!("/todo/tasks/{hers}");
    ok(&app, &lea, 403, "PATCH", &url, json!({"title": "x"})).await;
    ok(&app, &lea, 403, "DELETE", &url, json!(null)).await;
    ok(&app, &lea, 403, "POST", &format!("{url}/move"), json!({})).await;
    ok(
        &app,
        &lea,
        403,
        "POST",
        &format!("/todo/lists/{l}/sections"),
        json!({"name": "x"}),
    )
    .await;
    let d = ok(&app, &lea, 200, "GET", &url, json!(null)).await;
    assert_eq!(
        (&d["can_complete"], &d["list"]["can_edit"]),
        (&json!(true), &json!(false))
    );

    // Comments: her own to change; Mom may delete it, not rewrite it; Dad doesn't know of it.
    let comments = format!("{url}/comments");
    let c = ok(
        &app,
        &lea,
        201,
        "POST",
        &comments,
        json!({"body": " Ten boxes "}),
    )
    .await;
    assert_eq!(
        (&c["body"], &c["mine"]),
        (&json!("Ten boxes"), &json!(true))
    );
    let one = format!("/todo/comments/{}", id(&c));
    ok(&app, &mom, 403, "PATCH", &one, json!({"body": "Five"})).await;
    let c = ok(&app, &lea, 200, "PATCH", &one, json!({"body": "Twelve"})).await;
    assert!(c["edited_at"].is_string());
    ok(&app, &dad, 404, "DELETE", &one, json!(null)).await;
    ok(&app, &dad, 404, "POST", &comments, json!({"body": "x"})).await;
    let moms = id(&ok(
        &app,
        &mom,
        201,
        "POST",
        &comments,
        json!({"body": "Thanks"}),
    )
    .await);
    ok(
        &app,
        &lea,
        403,
        "DELETE",
        &format!("/todo/comments/{moms}"),
        json!(null),
    )
    .await;
    ok(&app, &mom, 204, "DELETE", &one, json!(null)).await;
    let on_part = format!("/todo/tasks/{part}/comments");
    ok(&app, &mom, 400, "POST", &on_part, json!({"body": "x"})).await;
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn my_tasks(db: PgPool) {
    let app = test_app(db);
    let [mom, dad, _] = household(&app).await;
    let own = list(&app, &mom, "Own", "mine").await;
    let family = list(&app, &mom, "Family", "family").await;
    let t = task(&app, &mom, &own, json!({"title": "Someday"})).await;
    task(&app, &mom, &own, json!({"title": "Step", "parent_id": t})).await;
    let dated = json!({"title": "Dated step", "parent_id": t, "due_date": "2030-01-02"});
    task(&app, &mom, &own, dated).await;
    for (title, who, priority) in [
        ("Plain", json!(mom.id), json!(null)),
        ("Can wait", json!(mom.id), json!("low")),
        ("Soon", json!(mom.id), json!("medium")),
        ("Urgent", json!(mom.id), json!("high")),
        ("Dad's", json!(dad.id), json!(null)),
        ("Nobody's", json!(null), json!(null)),
    ] {
        let t = json!({"title": title, "assignee_id": who, "priority": priority, "due_date": "2030-01-03"});
        task(&app, &mom, &family, t).await;
    }
    let r = ok(&app, &mom, 200, "GET", "/todo/mine", json!(null)).await;
    assert_eq!(
        titles(&r),
        [
            "Dated step",
            "Urgent",
            "Soon",
            "Can wait",
            "Plain",
            "Someday"
        ]
    );
    assert_eq!(r[0]["parent_title"], "Someday");
    assert_eq!(
        (&r[5]["subtasks"], &r[5]["subtasks_done"]),
        (&json!(2), &json!(0))
    );
    let r = ok(&app, &dad, 200, "GET", "/todo/mine", json!(null)).await;
    assert_eq!(titles(&r), ["Dad's"]);

    // Off, there is nothing.
    let apps = json!({"enabled": ["calendar"]});
    ok(&app, &mom, 200, "PUT", "/households/current/apps", apps).await;
    ok(&app, &mom, 404, "GET", "/todo/mine", json!(null)).await;
    ok(&app, &mom, 404, "GET", "/todo/lists", json!(null)).await;
}

/// A child's own list is seen by the parents, who can be given its tasks; the other adult can't.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_childs_list(db: PgPool) {
    let app = test_app(db.clone());
    let [mom, dad, lea] = household(&app).await;
    sqlx::query("UPDATE household_members SET profile = 'child' WHERE user_id = $1::uuid")
        .bind(&lea.id)
        .execute(&db)
        .await
        .unwrap();
    let l = list(&app, &lea, "School", "mine").await;
    let d = ok(
        &app,
        &mom,
        200,
        "GET",
        &format!("/todo/lists/{l}"),
        json!(null),
    )
    .await;
    let people: Vec<_> = d["people"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["user_id"])
        .collect();
    assert_eq!(people.len(), 2);
    assert!(people.contains(&&json!(mom.id)) && people.contains(&&json!(lea.id)));
    ok(
        &app,
        &dad,
        404,
        "GET",
        &format!("/todo/lists/{l}"),
        json!(null),
    )
    .await;
    task(
        &app,
        &lea,
        &l,
        json!({"title": "Sign the form", "assignee_id": mom.id}),
    )
    .await;
    let r = ok(&app, &mom, 200, "GET", "/todo/mine", json!(null)).await;
    assert_eq!(titles(&r), ["Sign the form"]);
}

/// What the assistant and other agents do with lists.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn tools(db: PgPool) {
    let app = test_app(db);
    let [mom, dad, _] = household(&app).await;
    let tool = async |p: &Person, name: &str, arguments: Value| -> Result<Value, String> {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                          "params": {"name": name, "arguments": arguments}});
        let r = send(&app, "POST", "/mcp", Some(&p.token), Some(body)).await;
        let text = r.json["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        if r.json["result"]["isError"] == json!(true) || r.json["error"].is_object() {
            return Err(format!("{:?}", r.json));
        }
        Ok(serde_json::from_str(text).unwrap())
    };
    // Without a list yet, the member gets one of their own.
    let r = tool(&mom, "add_todo", json!({"title": "Renew passports"}))
        .await
        .unwrap();
    assert_eq!(r["added"][0]["title"], "Renew passports");
    let lists = ok(&app, &mom, 200, "GET", "/todo/lists", json!(null)).await;
    assert_eq!(lists.as_array().unwrap().len(), 1);
    let trip = json!({"name": "Trip", "space": "family"});
    tool(&mom, "add_todo_list", trip).await.unwrap();
    let e = tool(&mom, "add_todo", json!({"title": "x"}))
        .await
        .unwrap_err();
    assert!(e.contains("which list"), "{e}");

    let task = json!({"title": "Book train", "list": "trip", "assignee": "dad", "due": "2030-01-01",
        "time": "9:00", "priority": "high"});
    let r = tool(&mom, "add_todo", task).await.unwrap();
    let id = r["added"][0]["id"].clone();
    let r = tool(&dad, "my_todos", json!({})).await.unwrap();
    assert_eq!(r["tasks"][0]["title"], "Book train");
    assert_eq!(r["tasks"][0]["time"], "09:00");
    assert_eq!(r["tasks"][0]["priority"], "high");
    for (to, now) in [("low", json!("low")), ("none", json!(null))] {
        let change = json!({"id": id, "priority": to});
        let r = tool(&mom, "update_todo", change).await.unwrap();
        assert_eq!(r["updated"]["priority"], now);
    }
    let urgent = json!({"id": id, "priority": "urgent"});
    tool(&mom, "update_todo", urgent).await.unwrap_err();
    let part = json!({"title": "Seats", "sub_task_of": id});
    tool(&dad, "add_todo", part).await.unwrap();
    tool(&dad, "comment_todo", json!({"id": id, "comment": "Window"}))
        .await
        .unwrap();
    let r = tool(&mom, "todo_list", json!({"list": "Trip"}))
        .await
        .unwrap();
    assert_eq!(r["tasks"][0]["sub_tasks"][0]["title"], "Seats");
    assert_eq!(r["tasks"][0]["comments"], 1);
    let change = json!({"id": id, "done": true, "due": "none", "assignee": "nobody"});
    let r = tool(&mom, "update_todo", change).await.unwrap();
    assert!(r["updated"]["done"].is_string() && r["updated"]["due"].is_null());
    let r = tool(&mom, "todo_list", json!({"list": "Trip"}))
        .await
        .unwrap();
    assert_eq!(r["tasks"], json!([]));
}
