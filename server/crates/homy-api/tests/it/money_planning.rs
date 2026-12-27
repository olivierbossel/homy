//! Money planning: savings goals, shared expenses, net worth and the tax year.

use crate::common;
use axum::Router;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn join(app: &Router, t: &str, email: &str, role: &str) -> (String, String) {
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(t),
        Some(json!({"role": role})),
    )
    .await;
    let r = register(app, email, inv.json["code"].as_str()).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    (
        r.json["token"].as_str().unwrap().to_string(),
        r.json["user"]["id"].as_str().unwrap().to_string(),
    )
}

async fn me(app: &Router, t: &str) -> String {
    let r = send(app, "GET", "/api/me", Some(t), None).await;
    r.json["user"]["id"].as_str().unwrap().to_string()
}

async fn account(app: &Router, t: &str, body: Value) -> String {
    let r = send(app, "POST", "/api/accounts", Some(t), Some(body)).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["id"].as_str().unwrap().to_string()
}

async fn balance(app: &Router, t: &str, acc: &str, amount: i64, day: &str) {
    let r = send(
        app,
        "POST",
        &format!("/api/accounts/{acc}/balances"),
        Some(t),
        Some(json!({"balance_minor": amount, "as_of": day})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
}

async fn cat(app: &Router, t: &str, key: &str) -> String {
    let r = send(app, "GET", "/api/categories", Some(t), None).await;
    r.json
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == key)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn tx(
    app: &Router,
    t: &str,
    acc: &str,
    day: &str,
    amount: i64,
    payee: &str,
    cat: Option<&str>,
) -> String {
    let r = send(
        app,
        "POST",
        "/api/transactions",
        Some(t),
        Some(
            json!({"account_id": acc, "booked_on": day, "amount_minor": amount,
                    "payee": payee, "category_id": cat}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["id"].as_str().unwrap().to_string()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn goals_follow_their_account_and_stay_private(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let (ana, _) = join(&app, &t, "ana@example.com", "member").await;
    let savings = account(
        &app,
        &t,
        json!({"name": "Épargne", "kind": "savings", "space": "family"}),
    )
    .await;
    balance(&app, &t, &savings, 150_000, "2026-12-01").await;

    let r = send(
        &app,
        "POST",
        "/api/money/goals?today=2026-12-15",
        Some(&t),
        Some(
            json!({"name": "Holidays", "space": "family", "target_minor": 600_000, "target_date": "2027-05-31",
                    "account_id": savings}),
        ),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let g = r.json.clone();
    assert_eq!(g["saved_minor"], 150_000);
    assert_eq!(g["saved_as_of"], "2026-12-01");
    assert_eq!(g["percent"], 25);
    // December to May: six months for 4500.
    assert_eq!(g["monthly_needed_minor"], 75_000);
    assert_eq!(g["currency"], "CHF");

    // A new statement moves the goal; nothing is added up from transactions.
    balance(&app, &t, &savings, 300_000, "2026-12-14").await;
    let list = send(
        &app,
        "GET",
        "/api/money/goals?today=2026-12-15",
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(list.json[0]["saved_minor"], 300_000);

    // A goal without an account: what is saved by hand.
    let id = g["id"].as_str().unwrap();
    let r = send(
        &app,
        "PATCH",
        &format!("/api/money/goals/{id}?today=2026-12-15"),
        Some(&ana),
        Some(json!({"account_id": null, "saved_minor": 50_000})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["saved_minor"], 50_000);
    assert_eq!(r.json["account_id"], Value::Null);

    // Ana's own goal and account: the owner does not see them, and a Family goal cannot
    // follow a private account.
    let mine = account(&app, &ana, json!({"name": "Ana", "space": "mine"})).await;
    let r = send(
        &app,
        "POST",
        "/api/money/goals",
        Some(&ana),
        Some(json!({"name": "Shared bike", "space": "family", "target_minor": 1000, "account_id": mine})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);
    let r = send(
        &app,
        "POST",
        "/api/money/goals",
        Some(&ana),
        Some(json!({"name": "My bike", "target_minor": 1000, "account_id": mine, "space": "mine"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let private = r.json["id"].as_str().unwrap().to_string();
    let list = send(&app, "GET", "/api/money/goals", Some(&t), None).await;
    assert_eq!(list.json.as_array().unwrap().len(), 1);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/money/goals/{private}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 404);
    let r = send(
        &app,
        "POST",
        "/api/money/goals",
        Some(&t),
        Some(json!({"name": "Bad", "target_minor": 0})),
    )
    .await;
    assert_eq!(r.status, 400);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn shared_expenses_balance_and_settle(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let owner_id = me(&app, &t).await;
    let (ana, ana_id) = join(&app, &t, "ana@example.com", "member").await;
    let (leo, leo_id) = join(&app, &t, "leo@example.com", "member").await;

    // The owner pays 90 for the three of them; Ana pays 30 for the three.
    let r = send(
        &app,
        "POST",
        "/api/money/shared?today=2026-12-10",
        Some(&t),
        Some(json!({"description": "Groceries", "amount_minor": 9000})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["shares"].as_array().unwrap().len(), 3);
    assert_eq!(r.json["paid_by"], owner_id.as_str());
    let groceries = r.json["id"].as_str().unwrap().to_string();
    let r = send(
        &app,
        "POST",
        "/api/money/shared",
        Some(&ana),
        Some(json!({"description": "Pizza", "amount_minor": 3000,
                    "members": [owner_id, ana_id, leo_id]})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);

    // Exact shares must add up.
    let r = send(
        &app,
        "POST",
        "/api/money/shared",
        Some(&ana),
        Some(json!({"amount_minor": 1000, "shares": [{"user_id": leo_id, "share_minor": 900}]})),
    )
    .await;
    assert_eq!(r.status, 400, "{:?}", r.json);

    let s = send(&app, "GET", "/api/money/shared", Some(&leo), None).await;
    assert_eq!(s.status, 200);
    let net = |id: &str| {
        s.json["balances"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["user_id"] == id)
            .map(|b| b["net_minor"].as_i64().unwrap())
            .unwrap_or(0)
    };
    assert_eq!(net(&owner_id), 5000);
    assert_eq!(net(&ana_id), -1000);
    assert_eq!(net(&leo_id), -4000);
    let settle = s.json["settle"].as_array().unwrap();
    assert_eq!(settle.len(), 2);
    assert_eq!(settle[0]["from"], leo_id.as_str());
    assert_eq!(settle[0]["amount_minor"], 4000);

    // Leo pays the owner back; Ana cannot record a payment between two others.
    let r = send(
        &app,
        "POST",
        "/api/money/shared/settle",
        Some(&ana),
        Some(json!({"from": leo_id, "to": owner_id, "amount_minor": 4000})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "POST",
        "/api/money/shared/settle",
        Some(&leo),
        Some(json!({"to": owner_id, "amount_minor": 4000})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["kind"], "settlement");
    let s = send(&app, "GET", "/api/money/shared", Some(&t), None).await;
    assert_eq!(s.json["settle"].as_array().unwrap().len(), 1);
    assert_eq!(s.json["settle"][0]["from"], ana_id.as_str());

    // Only who recorded or paid it, or the owner and admins, delete it.
    let r = send(
        &app,
        "DELETE",
        &format!("/api/money/shared/{groceries}"),
        Some(&leo),
        None,
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "DELETE",
        &format!("/api/money/shared/{groceries}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 204);

    // From a bank transaction: its amount, payee and date.
    let acc = account(&app, &t, json!({"name": "Joint"})).await;
    let txid = tx(&app, &t, &acc, "2026-12-05", -12_000, "Migros", None).await;
    let r = send(
        &app,
        "POST",
        "/api/money/shared",
        Some(&t),
        Some(json!({"transaction_id": txid, "members": [owner_id, ana_id]})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    assert_eq!(r.json["amount_minor"], 12_000);
    assert_eq!(r.json["description"], "Migros");
    assert_eq!(r.json["booked_on"], "2026-12-05");
    assert_eq!(r.json["transaction_id"], txid.as_str());
    // Someone outside the household cannot be in a split.
    let r = send(
        &app,
        "POST",
        "/api/money/shared",
        Some(&t),
        Some(json!({"amount_minor": 100, "members": [uuid::Uuid::now_v7()]})),
    )
    .await;
    assert_eq!(r.status, 400);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn net_worth_comes_from_stated_balances(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let (ana, _) = join(&app, &t, "ana@example.com", "member").await;
    let checking = account(&app, &t, json!({"name": "Compte", "space": "family"})).await;
    let loan = account(
        &app,
        &t,
        json!({"name": "Hypothèque", "kind": "loan", "space": "family"}),
    )
    .await;
    let mine = account(&app, &ana, json!({"name": "Ana", "space": "mine"})).await;
    balance(&app, &t, &checking, 500_000, "2026-10-31").await;
    balance(&app, &t, &checking, 450_000, "2026-11-30").await;
    balance(&app, &t, &loan, 300_000, "2026-11-30").await;
    balance(&app, &ana, &mine, 99_900, "2026-11-30").await;
    // Transactions never change it.
    tx(&app, &t, &checking, "2026-12-03", -50_000, "Rent", None).await;

    let r = send(
        &app,
        "GET",
        "/api/money/net-worth?months=3&today=2026-12-15",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    let s = &r.json["series"][0];
    assert_eq!(s["currency"], "CHF");
    let points: Vec<(String, i64)> = s["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["month"].as_str().unwrap().into(),
                p["total_minor"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        points,
        vec![
            ("2026-10".into(), 500_000),
            ("2026-11".into(), 150_000),
            ("2026-12".into(), 150_000)
        ]
    );
    assert_eq!(s["points"][1]["debts_minor"], -300_000);
    assert_eq!(s["change_minor"], -350_000);
    let loan_row = r.json["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["kind"] == "loan")
        .cloned()
        .unwrap();
    assert_eq!(loan_row["balance_minor"], -300_000);
    // Ana's adds up the Family's and her own, and each can be asked for apart.
    let r = send(
        &app,
        "GET",
        "/api/money/net-worth?months=1&today=2026-12-15",
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.json["series"][0]["total_minor"], 249_900);
    let r = send(
        &app,
        "GET",
        "/api/money/net-worth?months=1&today=2026-12-15&space=family",
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.json["series"][0]["total_minor"], 150_000);
    let r = send(
        &app,
        "GET",
        "/api/money/net-worth?months=1&today=2026-12-15&space=mine",
        Some(&ana),
        None,
    )
    .await;
    assert_eq!(r.json["series"][0]["total_minor"], 99_900);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_tax_year_groups_payments_and_carries_the_notice(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    let (ana, _) = join(&app, &t, "ana@example.com", "member").await;

    // Without a country the report is empty and the export asks for one.
    let r = send(
        &app,
        "GET",
        "/api/money/tax?year=2025&lang=fr",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert!(r.json["groups"].as_array().unwrap().is_empty());
    assert!(
        r.json["notice"]
            .as_str()
            .unwrap()
            .starts_with("À titre indicatif")
    );
    let r = send(
        &app,
        "GET",
        "/api/money/tax/export?year=2025",
        Some(&t),
        None,
    )
    .await;
    assert_eq!(r.status, 400);

    // Only the owner and admins set the country; the canton must be Swiss.
    let r = send(
        &app,
        "PUT",
        "/api/money/tax/settings",
        Some(&ana),
        Some(json!({"country": "CH", "region": "VD"})),
    )
    .await;
    assert_eq!(r.status, 403);
    let r = send(
        &app,
        "PUT",
        "/api/money/tax/settings",
        Some(&t),
        Some(json!({"country": "ch", "region": "TX"})),
    )
    .await;
    assert_eq!(r.status, 400);
    let r = send(
        &app,
        "PUT",
        "/api/money/tax/settings",
        Some(&t),
        Some(json!({"country": "ch", "region": "vd"})),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json, json!({"country": "CH", "region": "VD"}));

    let acc = account(
        &app,
        &t,
        json!({"name": "PostFinance", "iban": "CH9300762011623852957"}),
    )
    .await;
    balance(&app, &t, &acc, 812_345, "2025-12-31").await;
    let insurance = cat(&app, &t, "insurance").await;
    let health = cat(&app, &t, "health").await;
    let salary = cat(&app, &t, "salary").await;
    let dining = cat(&app, &t, "dining").await;
    tx(
        &app,
        &t,
        &acc,
        "2025-03-01",
        -45_000,
        "Assura SA",
        Some(&insurance),
    )
    .await;
    tx(
        &app,
        &t,
        &acc,
        "2025-04-02",
        -12_000,
        "Pharmacie Sun Store",
        Some(&health),
    )
    .await;
    tx(
        &app,
        &t,
        &acc,
        "2025-06-30",
        -705_600,
        "VIAC 3a Einzahlung",
        None,
    )
    .await;
    tx(
        &app,
        &t,
        &acc,
        "2025-07-01",
        -5_000,
        "Croix-Rouge suisse",
        None,
    )
    .await;
    tx(
        &app,
        &t,
        &acc,
        "2025-01-25",
        650_000,
        "Employer AG",
        Some(&salary),
    )
    .await;
    tx(
        &app,
        &t,
        &acc,
        "2025-02-01",
        -8_000,
        "Donner Bar",
        Some(&dining),
    )
    .await;
    tx(
        &app,
        &t,
        &acc,
        "2024-12-20",
        -9_999,
        "Assura SA",
        Some(&insurance),
    )
    .await;
    // Ana's own account stays out of the owner's report.
    let mine = account(&app, &ana, json!({"name": "Ana", "space": "mine"})).await;
    tx(&app, &ana, &mine, "2025-05-01", -7_000, "UNICEF", None).await;

    let r = send(&app, "GET", "/api/money/tax?year=2025", Some(&t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    assert_eq!(r.json["country"], "CH");
    assert_eq!(
        r.json["notice"],
        "Indicative only. Check every figure and the current rules before you file anything."
    );
    let total = |key: &str| {
        r.json["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["key"] == key)
            .and_then(|g| g["totals"][0]["total_minor"].as_i64())
            .unwrap_or(0)
    };
    assert_eq!(total("insurance"), 45_000);
    assert_eq!(total("health"), 12_000);
    assert_eq!(total("pension"), 705_600);
    assert_eq!(total("donations"), 5_000);
    assert_eq!(total("income"), 650_000);
    assert_eq!(r.json["year_end"][0]["balance_minor"], 812_345);

    let csv = send_raw(
        &app,
        axum::http::Request::get("/api/money/tax/export?year=2025&format=csv&lang=fr")
            .header("authorization", format!("Bearer {t}"))
            .body(axum::body::Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(csv.0, 200);
    let body = String::from_utf8(csv.2).unwrap();
    assert!(body.starts_with("# À titre indicatif."), "{body}");
    assert!(body.contains("VIAC 3a Einzahlung"));
    assert!(!body.contains("UNICEF"));
    let pdf = send_raw(
        &app,
        axum::http::Request::get("/api/money/tax/export?year=2025&format=pdf")
            .header("authorization", format!("Bearer {t}"))
            .body(axum::body::Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(pdf.0, 200);
    assert!(pdf.1.starts_with("application/pdf"), "{}", pdf.1);
    // The text sits uncompressed in the page streams.
    let text = String::from_utf8_lossy(&pdf.2);
    assert!(
        text.contains("(Indicative only. Check every figure"),
        "{text}"
    );
    assert!(text.contains("Switzerland \\(VD\\)"));

    let r = send(&app, "GET", "/api/money/tax/countries", Some(&ana), None).await;
    assert_eq!(r.json.as_array().unwrap().len(), 9);
}
