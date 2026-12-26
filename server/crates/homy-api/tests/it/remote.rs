use crate::common;
use common::*;
use homy_tunnel::{Relay, Ticket};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn admins_set_the_public_address(db: PgPool) {
    let (app, _) = test_app_with_state(
        db,
        &[
            ("HOMY_ALLOW_SIGNUP", "true"),
            ("HOMY_GOOGLE_CLIENT_ID", "g-client"),
            ("HOMY_GOOGLE_CLIENT_SECRET", "g-secret"),
        ],
    );
    let admin = owner(&app).await;
    let sam = register(&app, "sam@example.com", None).await.json["token"]
        .as_str()
        .unwrap()
        .to_string();

    // Members don't see the settings.
    for (m, uri) in [
        ("GET", "/api/instance/remote"),
        ("PATCH", "/api/instance/remote"),
        ("POST", "/api/instance/remote/check"),
    ] {
        let body = (m == "PATCH").then(|| json!({"public_url": "https://x.example.org"}));
        assert_eq!(
            send(&app, m, uri, Some(&sam), body).await.status,
            403,
            "{uri}"
        );
    }

    let r = send(&app, "GET", "/api/instance/remote", Some(&admin), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["settings"]["public_url"], json!(null));
    assert_eq!(r.json["settings"]["tunnel_enabled"], false);
    assert_eq!(r.json["settings"]["relay_mode"], "default");
    assert_eq!(r.json["tunnel"]["running"], false);
    assert_eq!(r.json["port"], 8787);

    // Bad addresses are refused.
    for bad in [
        "http://home.example.net",
        "https://home.example.net/homy",
        "ftp://x",
    ] {
        let r = send(
            &app,
            "PATCH",
            "/api/instance/remote",
            Some(&admin),
            Some(json!({"public_url": bad})),
        )
        .await;
        assert_eq!(r.status, 400, "{bad}: {:?}", r.json);
    }
    // A custom relay needs its address.
    let r = send(
        &app,
        "PATCH",
        "/api/instance/remote",
        Some(&admin),
        Some(json!({"relay_mode": "custom"})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);

    // A bare domain becomes an https address.
    let r = send(
        &app,
        "PATCH",
        "/api/instance/remote",
        Some(&admin),
        Some(json!({"public_url": "Home.Example.net/"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["settings"]["public_url"], "https://home.example.net");
    assert_eq!(r.json["settings"]["public_url_from_env"], false);

    // Members learn it, so their apps can use it away from home; no tunnel yet.
    let r = send(&app, "GET", "/api/remote/connect-info", Some(&sam), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["public_url"], "https://home.example.net");
    assert_eq!(r.json["ticket"], json!(null));
    assert_eq!(
        send(&app, "GET", "/api/remote/connect-info", None, None)
            .await
            .status,
        401
    );

    // Caddy gets a certificate for that domain only.
    let ask = |d: &str| format!("/api/remote/tls-ask?domain={d}");
    assert_eq!(
        send(&app, "GET", &ask("home.example.net"), None, None)
            .await
            .status,
        200
    );
    assert_eq!(
        send(&app, "GET", &ask("HOME.example.net"), None, None)
            .await
            .status,
        200
    );
    assert_eq!(
        send(&app, "GET", &ask("evil.example.net"), None, None)
            .await
            .status,
        404
    );

    // Sign-in redirects registered with Google use it, whatever the app says.
    let r = send(
        &app,
        "POST",
        "/api/calendar/oauth/google/start",
        Some(&admin),
        Some(json!({"server_url": "http://192.168.1.20:8787",
                    "return_to": "http://192.168.1.20:8787/calendar"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let url = reqwest::Url::parse(r.json["url"].as_str().unwrap()).unwrap();
    let q: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(
        q["redirect_uri"],
        "https://home.example.net/api/calendar/oauth/callback"
    );

    // An echo answers only for a check in progress.
    assert_eq!(
        send(&app, "GET", "/api/remote/echo/nope", None, None)
            .await
            .status,
        404
    );

    // Clearing it goes back to nothing (no HOMY_PUBLIC_URL here).
    let r = send(
        &app,
        "PATCH",
        "/api/instance/remote",
        Some(&admin),
        Some(json!({"public_url": null})),
    )
    .await;
    assert_eq!(r.json["settings"]["public_url"], json!(null));
    assert_eq!(
        send(&app, "GET", &ask("home.example.net"), None, None)
            .await
            .status,
        404
    );
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_environment_gives_the_defaults(db: PgPool) {
    let (app, _) = test_app_with_state(
        db,
        &[
            ("HOMY_PUBLIC_URL", "https://env.example.org/"),
            ("HOMY_IROH_RELAY", "https://relay.example.org"),
        ],
    );
    let admin = owner(&app).await;
    let r = send(&app, "GET", "/api/instance/remote", Some(&admin), None).await;
    assert_eq!(r.json["settings"]["public_url"], "https://env.example.org");
    assert_eq!(r.json["settings"]["public_url_from_env"], true);
    assert_eq!(r.json["settings"]["relay_mode"], "custom");
    assert_eq!(r.json["settings"]["relay_url"], "https://relay.example.org");

    // The admin's choice wins.
    let r = send(
        &app,
        "PATCH",
        "/api/instance/remote",
        Some(&admin),
        Some(json!({"public_url": "https://mine.example.org", "relay_mode": "default"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["settings"]["public_url"], "https://mine.example.org");
    assert_eq!(r.json["settings"]["public_url_from_env"], false);
    assert_eq!(r.json["settings"]["relay_mode"], "default");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_check_reports_an_unreachable_domain(db: PgPool) {
    let (app, _) = test_app_with_state(db, &[]);
    let admin = owner(&app).await;
    let r = send(
        &app,
        "POST",
        "/api/instance/remote/check",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json["steps"], json!([]));

    send(
        &app,
        "PATCH",
        "/api/instance/remote",
        Some(&admin),
        Some(json!({"public_url": "https://homy-check.invalid"})),
    )
    .await;
    let r = send(
        &app,
        "POST",
        "/api/instance/remote/check",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let steps = r.json["steps"].as_array().unwrap();
    assert_eq!(steps[0]["id"], "dns");
    assert_eq!(steps[0]["status"], "failed");
    assert_eq!(steps[1]["status"], "skipped");
    assert_eq!(steps[2]["status"], "skipped");
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_apps_reach_homy_through_the_tunnel(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let admin = owner(&app).await;

    // Direct connections only, so the test needs no relay.
    let r = send(
        &app,
        "PATCH",
        "/api/instance/remote",
        Some(&admin),
        Some(json!({"tunnel_enabled": true, "relay_mode": "disabled"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let tunnel = &r.json["tunnel"];
    assert_eq!(tunnel["running"], true, "{tunnel:?}");
    assert!(tunnel["endpoint_id"].is_string());
    let code = tunnel["ticket"].as_str().unwrap().to_string();

    // Members get the same pairing code.
    let r = send(&app, "GET", "/api/remote/connect-info", Some(&admin), None).await;
    assert_eq!(r.json["ticket"], code);

    let ticket: Ticket = code.parse().unwrap();
    let pasted = format!(" {}\n{} ", &code[..12], &code[12..]);
    assert_eq!(pasted.parse::<Ticket>().unwrap(), ticket);
    assert_eq!(ticket.id(), tunnel["endpoint_id"].as_str().unwrap());
    let dialer = homy_tunnel::dial(&ticket, &Relay::Disabled, 0)
        .await
        .expect("dial the tunnel");
    let http = reqwest::Client::new();
    let health = http
        .get(format!("{}/api/health", dialer.url()))
        .send()
        .await
        .unwrap();
    assert_eq!(health.status(), 200);
    // Signed in, over the same tunnel (several requests on one connection).
    for _ in 0..3 {
        let me: serde_json::Value = http
            .get(format!("{}/api/me", dialer.url()))
            .bearer_auth(&admin)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(me["role"], "owner", "{me:?}");
    }

    // The key is kept: turning it off and on gives the same endpoint.
    let off = send(
        &app,
        "PATCH",
        "/api/instance/remote",
        Some(&admin),
        Some(json!({"tunnel_enabled": false})),
    )
    .await;
    assert_eq!(off.json["tunnel"]["running"], false);
    assert_eq!(state.remote.ticket().await, None);
    let on = send(
        &app,
        "PATCH",
        "/api/instance/remote",
        Some(&admin),
        Some(json!({"tunnel_enabled": true})),
    )
    .await;
    assert_eq!(on.json["tunnel"]["endpoint_id"], tunnel["endpoint_id"]);
    dialer.close().await;
    state
        .remote
        .apply(
            &state,
            &homy_core::remote::RemoteSettings {
                public_url: None,
                public_url_from_env: false,
                tunnel_enabled: false,
                relay_mode: homy_core::remote::RelayMode::Disabled,
                relay_url: None,
            },
        )
        .await;
}

/// An app that keeps itself alive keeps its database pool too: the tests of this binary share
/// their connections, and soon wait for one in vain.
#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_dropped_app_frees_its_state(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let remote = std::sync::Arc::downgrade(&state.remote);
    drop((app, state));
    assert!(remote.upgrade().is_none());
}

#[test]
fn pairing_codes_roundtrip() {
    assert!("homyxxxx".parse::<Ticket>().is_err());
    assert!("other".parse::<Ticket>().is_err());
    assert!(homy_tunnel::check_relay_url("https://relay.example.org").is_ok());
    assert!(homy_tunnel::check_relay_url("not a url").is_err());
}
