//! Errors grouped into issues: counting, fixing and reopening, who sees what, comparing, alerts.
use crate::common;
use common::fake_smtp;
use common::*;
use homy_core::logs::issues;
use homy_logs::{Ctx, Data, Entry, Level};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Record `times` errors as the action of `household`.
async fn fail(s: &homy_api::state::AppState, household: Option<Uuid>, what: &str, times: usize) {
    let data = Data {
        household_id: household,
        route: Some("mail.sync".into()),
        ..Default::default()
    };
    homy_logs::scope(Ctx::new(&s.logs, data), async {
        for i in 0..times {
            Entry::new(Level::Error, "job.failed", format!("{what} after {i} s"))
                .code("internal")
                .record();
        }
    })
    .await;
    s.logs.flush().await;
}

async fn get(app: &axum::Router, token: &str, uri: &str) -> Value {
    let r = send(app, "GET", uri, Some(token), None).await;
    assert_eq!(r.status, 200, "{uri}: {:?}", r.json);
    r.json
}

async fn household_of(app: &axum::Router, token: &str) -> Uuid {
    get(app, token, "/api/me").await["current_household_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_same_error_is_one_issue(db: PgPool) {
    let (app, s) = test_app_with_logs(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let admin = owner(&app).await;
    let r = register(&app, "olga@example.com", None).await;
    let olga = r.json["token"].as_str().unwrap().to_string();
    let theirs = household_of(&app, &olga).await;
    let mine = household_of(&app, &admin).await;
    fail(&s, Some(mine), "the server hung up", 3).await;
    fail(&s, Some(theirs), "the server hung up", 2).await;
    fail(&s, Some(mine), "no such folder", 1).await;

    let all = get(&app, &admin, "/api/instance/issues").await;
    assert_eq!(all.as_array().unwrap().len(), 2, "{all}");
    let hung = all
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["message"].as_str().unwrap().contains("hung up"))
        .unwrap();
    assert_eq!(
        (&hung["count"], &hung["households"]),
        (&json!(5), &json!(2))
    );
    let id = hung["id"].as_str().unwrap();

    // An owner sees what affects them, without what may come from others.
    let seen = get(&app, &olga, "/api/logs/issues").await;
    assert_eq!(seen.as_array().unwrap().len(), 1, "{seen}");
    assert_eq!(seen[0]["count"], 2);
    assert_eq!(seen[0]["message"], Value::Null);
    assert_eq!(seen[0]["households"], Value::Null);
    let d = get(&app, &olga, &format!("/api/logs/issues/{id}")).await;
    assert_eq!(d["examples"].as_array().unwrap().len(), 2);
    let other = all
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] != id)
        .unwrap();
    let uri = format!("/api/logs/issues/{}", other["id"].as_str().unwrap());
    let r = send(&app, "GET", &uri, Some(&olga), None).await;
    assert_eq!(r.status, 404);

    // Read-only for them.
    let uri = format!("/api/instance/issues/{id}");
    let ignore = json!({"status": "ignored"});
    let r = send(&app, "PATCH", &uri, Some(&olga), Some(ignore.clone())).await;
    assert_eq!(r.status, 403);

    let r = send(
        &app,
        "PATCH",
        &uri,
        Some(&admin),
        Some(json!({"status": "ignored", "note": "their server restarts at night"})),
    )
    .await;
    assert_eq!(r.json["status"], "ignored", "{:?}", r.json);
    let d = get(&app, &admin, &uri).await;
    assert_eq!(d["notes"][0]["text"], "their server restarts at night");
    assert_eq!(d["notes"][0]["by_agent"], false);
    // Ignored stays ignored.
    fail(&s, Some(mine), "the server hung up", 1).await;
    let d = get(&app, &admin, &uri).await;
    assert_eq!(
        (&d["issue"]["status"], &d["issue"]["count"]),
        (&json!("ignored"), &json!(6))
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_fixed_issue_opens_again_only_where_the_fix_is(db: PgPool) {
    let (app, s) = test_app_with_logs(db, &[]);
    let admin = owner(&app).await;
    fail(&s, None, "broken", 1).await;
    let all = get(&app, &admin, "/api/instance/issues").await;
    let uri = format!("/api/instance/issues/{}", all[0]["id"].as_str().unwrap());
    let fixed = |v: &str| json!({"status": "fixed", "fixed_in": v});
    // A later version has the fix: this one failing means nothing.
    let r = send(&app, "PATCH", &uri, Some(&admin), Some(fixed("99.0.0"))).await;
    assert_eq!(r.json["fixed_in"], "99.0.0", "{:?}", r.json);
    fail(&s, None, "broken", 1).await;
    let d = get(&app, &admin, &uri).await;
    assert_eq!(d["issue"]["status"], "fixed");
    // This version was said to have it.
    send(
        &app,
        "PATCH",
        &uri,
        Some(&admin),
        Some(fixed(homy_logs::VERSION)),
    )
    .await;
    fail(&s, None, "broken", 1).await;
    let d = get(&app, &admin, &uri).await;
    assert_eq!(d["issue"]["status"], "open");
    assert!(d["issue"]["returned_at"].is_string());
    assert_eq!(d["issue"]["count"], 3);
    for bad in [
        json!({"status": "done"}),
        json!({"fixed_in": "1.0.0"}),
        json!({"status": "fixed", "fixed_in": "soon"}),
    ] {
        let r = send(&app, "PATCH", &uri, Some(&admin), Some(bad)).await;
        assert_eq!(r.status, 400, "{:?}", r.json);
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn agents_follow_issues(db: PgPool) {
    let (app, s) = test_app_with_logs(db, &[("HOMY_ALLOW_SIGNUP", "true")]);
    let admin = owner(&app).await;
    let r = register(&app, "olga@example.com", None).await;
    let olga = r.json["token"].as_str().unwrap().to_string();
    let home = household_of(&app, &olga).await;
    let before = chrono::Utc::now();
    fail(&s, Some(home), "broken", 2).await;

    let mut tokens = vec![];
    for who in [&admin, &olga] {
        let body = json!({"name": "agent", "can_logs": true});
        let r = send(&app, "POST", "/api/tokens", Some(who), Some(body)).await;
        tokens.push(r.json["secret"].as_str().unwrap().to_string());
    }
    let call = |token: String, name: &'static str, args: Value| {
        let app = app.clone();
        async move {
            let body = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": name, "arguments": args}});
            let r = send(&app, "POST", "/mcp", Some(&token), Some(body))
                .await
                .json;
            if r["error"].is_object() {
                return Err(r["error"].to_string());
            }
            let text = r["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            if r["result"]["isError"] == true {
                return Err(text);
            }
            Ok(serde_json::from_str::<Value>(&text).unwrap())
        }
    };
    let (a, o) = (tokens[0].clone(), tokens[1].clone());

    let list = call(o.clone(), "logs_issues", json!({})).await.unwrap();
    assert_eq!(list["issues"][0]["count"], 2, "{list}");
    let id = list["issues"][0]["id"].clone();
    let one = call(o.clone(), "logs_issue", json!({"issue": id}))
        .await
        .unwrap();
    assert_eq!(one["examples"].as_array().unwrap().len(), 2, "{one}");
    // An owner's agent has no tool to change it.
    let args = json!({"issue": id, "note": "the password changed"});
    assert!(
        call(o.clone(), "logs_update_issue", args.clone())
            .await
            .is_err()
    );
    let i = call(a.clone(), "logs_update_issue", args).await.unwrap();
    assert_eq!(i["status"], "open");
    let args = json!({"issue": id, "scope": "installation"});
    let one = call(a, "logs_issue", args).await.unwrap();
    assert_eq!(one["notes"][0]["by_agent"], true, "{one}");

    let c = call(
        o,
        "logs_compare",
        json!({
            "before": {"from": before - chrono::Duration::hours(2), "to": before},
            "after": {"from": before},
        }),
    )
    .await
    .unwrap();
    assert_eq!(c["issues"][0]["change"], "new", "{c}");
    assert_eq!(
        (&c["issues"][0]["before"], &c["issues"][0]["after"]),
        (&json!(0), &json!(2))
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn admins_hear_once_about_an_issue(db: PgPool) {
    let (app, s) = test_app_with_logs(db.clone(), &[]);
    let admin = owner(&app).await;
    let smtp = fake_smtp::start().await;
    let env = smtp.env().map(|(k, v)| (k.to_string(), v.to_string()));
    let mailer = homy_core::mail::Mailer::from_env(|k| {
        env.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone())
    })
    .unwrap()
    .unwrap();
    let public = Some("https://homy.example.ch");
    let alert = || issues::alert(&db, &s.config.channels, Some(&mailer), public);
    assert_eq!(alert().await.unwrap(), 0);
    fail(&s, None, "broken", 1).await;
    assert_eq!(alert().await.unwrap(), 1);
    assert_eq!(alert().await.unwrap(), 0);
    let mails = smtp.messages();
    assert_eq!(mails.len(), 1);
    assert!(mails[0].data.contains("job.failed"), "{}", mails[0].data);
    assert_eq!(
        get(&app, &admin, "/api/instance/issues/fresh").await["count"],
        1
    );

    // Much more often than usual, but told today already; then tomorrow.
    fail(&s, None, "broken", 25).await;
    assert_eq!(alert().await.unwrap(), 0);
    let day = "UPDATE log_issues SET alerted_at = now() - interval '25 hours'";
    sqlx::query(day).execute(&db).await.unwrap();
    assert_eq!(alert().await.unwrap(), 1);

    // An ignored one is never told.
    sqlx::query(day).execute(&db).await.unwrap();
    sqlx::query("UPDATE log_issues SET status = 'ignored'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(alert().await.unwrap(), 0);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn an_alert_that_fails_raises_none(db: PgPool) {
    let (app, s) = test_app_with_logs(db.clone(), &[]);
    owner(&app).await;
    let away = homy_core::mail::Mailer::from_env(|k| match k {
        "HOMY_SMTP_URL" => Some("smtp://127.0.0.1:1".into()),
        "HOMY_SMTP_FROM" => Some("Homy <homy@example.org>".into()),
        _ => None,
    })
    .unwrap()
    .unwrap();
    fail(&s, None, "broken", 1).await;
    let told = homy_logs::new_trace(
        &s.logs,
        homy_logs::quietly(issues::alert(&db, &s.config.channels, Some(&away), None)),
    )
    .await;
    assert_eq!(told.unwrap(), 1);
    s.logs.flush().await;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM log_issues")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(n, 1);
}
