//! Bank statements that arrive by email: the account is found (or added) by its IBAN, and the
//! balance the bank states becomes the account's balance.

use crate::common;
use axum::{Router, body::Body, http::Request};
use common::{fake_imap::*, *};
use serde_json::{Value, json};
use sqlx::PgPool;

const IBAN: &str = "CH9300762011623852957";

const CAMT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.08"><BkToCstmrStmt><Stmt>
<Acct><Id><IBAN>CH9300762011623852957</IBAN></Id><Ccy>CHF</Ccy></Acct>
<Bal><Tp><CdOrPrtry><Cd>CLBD</Cd></CdOrPrtry></Tp><Amt Ccy="CHF">2500.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-12-10</Dt></Dt></Bal>
<Ntry><Amt Ccy="CHF">80.00</Amt><CdtDbtInd>DBIT</CdtDbtInd><BookgDt><Dt>2026-12-09</Dt></BookgDt><AcctSvcrRef>R1</AcctSvcrRef></Ntry>
</Stmt></BkToCstmrStmt></Document>"#;

/// A one-page PDF with one line of text per entry.
fn pdf(lines: &[&str]) -> Vec<u8> {
    let mut content = String::from("BT /F1 12 Tf 72 720 Td 16 TL");
    for l in lines {
        content.push_str(&format!(" ({l}) Tj T*"));
    }
    content.push_str(" ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn postfinance_pdf(balance: &str) -> Vec<u8> {
    pdf(&[
        "PostFinance AG",
        "Kontoauszug 01.12.2026 - 22.12.2026",
        "IBAN CH93 0076 2011 6238 5295 7",
        "22.12.2026 Migros Basel 45.10",
        &format!("Neuer Saldo per 22.12.2026 CHF {balance}"),
    ])
}

async fn member(app: &Router, owner: &str, email: &str) -> String {
    let inv = send(
        app,
        "POST",
        "/api/households/current/invites",
        Some(owner),
        Some(json!({"role": "member"})),
    )
    .await;
    let r = register(app, email, inv.json["code"].as_str()).await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["token"].as_str().unwrap().to_string()
}

/// An address with these monitors, added as a connected account; its mailbox id.
async fn connect_with(app: &Router, token: &str, imap: &FakeImap, monitors: Value) -> String {
    let r = send(
        app,
        "POST",
        "/api/connections",
        Some(token),
        Some(json!({
            "provider": "other", "account": imap.user, "password": imap.password,
            "services": ["mail"], "mail_agent_access": "none",
            "servers": {"imap": {"host": "127.0.0.1", "port": imap.port, "tls": false}},
            "mail": {"lookback_days": 0, "monitors": monitors},
        })),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    r.json["mailbox_id"].as_str().unwrap().to_string()
}

async fn connect(app: &Router, token: &str, imap: &FakeImap) -> String {
    connect_with(
        app,
        token,
        imap,
        json!([{"kind": "bank_statements", "from": "postfinance"}]),
    )
    .await
}

/// "Check now" on the connected account of mailbox `id`.
async fn check(app: &Router, state: &homy_api::state::AppState, token: &str, id: &str) {
    let r = send(app, "GET", "/api/connections", Some(token), None).await;
    let c = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["mailbox_id"] == id)
        .unwrap_or_else(|| panic!("no connection for {id}: {:?}", r.json))["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = send(
        app,
        "POST",
        &format!("/api/connections/{c}/check"),
        Some(token),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    drain(state, 50).await;
}

async fn messages(app: &Router, token: &str, id: &str) -> Vec<Value> {
    let r = send(
        app,
        "GET",
        &format!("/api/mailboxes/{id}/messages"),
        Some(token),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json.as_array().unwrap().clone()
}

async fn accounts(app: &Router, token: &str) -> Vec<Value> {
    let r = send(app, "GET", "/api/accounts", Some(token), None).await;
    assert_eq!(r.status, 200, "{:?}", r.json);
    r.json.as_array().unwrap().clone()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn statements_by_email_set_the_balance(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    ai_off(&app, &t).await;
    let lea = member(&app, &t, "lea@example.com").await;
    let imap = FakeImap::start("me@example.com", "app-pass").await;
    let id = connect(&app, &t, &imap).await;
    drain(&state, 50).await;
    let today = chrono::Utc::now().date_naive();

    // A camt.053 from the bank: a new account in the member's own space, with the bank's balance.
    imap.deliver(
        mail_with(
            "s1",
            "PostFinance <notifications@postfinance.ch>",
            "Kontoauszug",
            &[("statement.xml", "application/xml", CAMT.as_bytes())],
        ),
        today,
    );
    // Not from the bank: left alone.
    imap.deliver(
        mail_with(
            "x1",
            "Shop <hello@shop.example>",
            "Your receipt",
            &[("statement.xml", "application/xml", CAMT.as_bytes())],
        ),
        today,
    );
    check(&app, &state, &t, &id).await;
    let mine = accounts(&app, &t).await;
    assert_eq!(mine.len(), 1, "{mine:?}");
    let acc = &mine[0];
    assert_eq!(acc["iban"], "CH93 0076 2011 6238 5295 7");
    // The bank's name comes from the email when the IBAN doesn't say.
    assert_eq!(acc["name"], "PostFinance ···2957");
    assert_eq!(acc["institution"], "PostFinance");
    assert!(
        !owner_of(&app, &t, acc).await.is_null(),
        "private to the member"
    );
    assert_eq!(acc["balance_minor"], 250000);
    assert_eq!(acc["balance_as_of"], "2026-12-10");
    assert_eq!(acc["balance_source"], "statement");
    let acc_id = acc["id"].as_str().unwrap().to_string();
    let m = messages(&app, &t, &id).await;
    assert_eq!(m.len(), 1, "{m:?}");
    assert_eq!(m[0]["status"], "handled");
    assert_eq!(m[0]["statements"][0]["account_created"], true);
    assert_eq!(m[0]["statements"][0]["imported"], 1);
    assert_eq!(m[0]["statements"][0]["balance_minor"], 250000);

    // Another member doesn't see a private account.
    assert!(accounts(&app, &lea).await.is_empty());

    // A PDF statement for the same IBAN: same account, the balance it states, the PDF kept.
    imap.deliver(
        mail_with(
            "s2",
            "PostFinance <notifications@postfinance.ch>",
            "Kontoauszug Dezember",
            &[(
                "auszug.pdf",
                "application/pdf",
                &postfinance_pdf("1'954.90"),
            )],
        ),
        today,
    );
    check(&app, &state, &t, &id).await;
    let mine = accounts(&app, &t).await;
    assert_eq!(mine.len(), 1, "{mine:?}");
    assert_eq!(mine[0]["balance_minor"], 195490);
    assert_eq!(mine[0]["balance_as_of"], "2026-12-22");
    let m = messages(&app, &t, &id).await;
    assert_eq!(m[0]["status"], "handled", "{:?}", m[0]);
    let got = &m[0]["statements"][0];
    assert_eq!(got["account_id"], acc_id);
    assert_eq!(got["account_created"], false);
    let doc = got["document_id"].as_str().expect("the PDF is kept");
    let d = send(
        &app,
        "GET",
        &format!("/api/documents/{doc}"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(d.status, 200, "{:?}", d.json);
    assert_eq!(d.json["kind"], "statement");
    let b = send(
        &app,
        "GET",
        &format!("/api/accounts/{acc_id}/balances"),
        Some(&t),
        None,
    )
    .await;
    assert_eq!(b.json[0]["source_document_id"], doc, "{:?}", b.json);

    // A PDF without a balance or movements fails, and says why.
    imap.deliver(
        mail_with(
            "s3",
            "PostFinance <notifications@postfinance.ch>",
            "Werbung",
            &[(
                "news.pdf",
                "application/pdf",
                &pdf(&["Unsere neuen Angebote"]),
            )],
        ),
        today,
    );
    check(&app, &state, &t, &id).await;
    let m = messages(&app, &t, &id).await;
    assert_eq!(m[0]["status"], "failed", "{:?}", m[0]);
    assert!(!m[0]["error"].as_str().unwrap_or_default().is_empty());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_pdf_statement_can_be_imported_by_hand(db: PgPool) {
    let app = test_app(db);
    let t = owner(&app).await;
    ai_off(&app, &t).await;
    let r = send(
        &app,
        "POST",
        "/api/accounts",
        Some(&t),
        Some(json!({"name": "PostFinance", "kind": "checking", "iban": IBAN, "space": "family"})),
    )
    .await;
    assert_eq!(r.status, 201, "{:?}", r.json);
    let acc = r.json["id"].as_str().unwrap().to_string();

    let b = "homyboundary";
    let mut body = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"auszug.pdf\"\r\nContent-Type: application/pdf\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(&postfinance_pdf("-120.50"));
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let req = Request::post(format!("/api/accounts/{acc}/import"))
        .header("authorization", format!("Bearer {t}"))
        .header("content-type", format!("multipart/form-data; boundary={b}"))
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(&app, req).await;
    let r: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, 200, "{r:?}");
    assert_eq!(r["format"], "pdf");
    assert_eq!(r["balance"]["balance_minor"], -12050);
    assert_eq!(r["balance"]["source"], "statement");
    assert!(!r["balance"]["source_document_id"].is_null());
}

const N26_CAMT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.08"><BkToCstmrStmt><Stmt>
<Acct><Id><IBAN>DE12100110012345678901</IBAN></Id><Ccy>EUR</Ccy></Acct>
<Bal><Tp><CdOrPrtry><Cd>CLBD</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">812.40</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-12-10</Dt></Dt></Bal>
<Ntry><Amt Ccy="EUR">12.00</Amt><CdtDbtInd>DBIT</CdtDbtInd><BookgDt><Dt>2026-12-09</Dt></BookgDt><AcctSvcrRef>N1</AcctSvcrRef></Ntry>
</Stmt></BkToCstmrStmt></Document>"#;

const REVOLUT_CSV: &str =
    "Type,Product,Started Date,Completed Date,Description,Amount,Fee,Currency,State,Balance
CARD_PAYMENT,Current,2026-12-02 10:01:22,2026-12-03 09:00:00,Coop,-23.40,0.00,CHF,COMPLETED,976.60
CARD_PAYMENT,Current,2026-12-04 11:00:00,,Amazon,-99.00,0.00,CHF,REVERTED,976.60
";

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn statements_from_any_bank(db: PgPool) {
    let (app, state) = test_app_with_state(db, &[]);
    let t = owner(&app).await;
    ai_off(&app, &t).await;
    let imap = FakeImap::start("me@example.com", "app-pass").await;
    let id = connect_with(&app, &t, &imap, json!([{"kind": "bank_statements"}])).await;
    drain(&state, 50).await;
    let today = chrono::Utc::now().date_naive();

    // A German bank's camt: named from its IBAN, in euros.
    imap.deliver(
        mail_with(
            "n1",
            "N26 <no-reply@n26.com>",
            "Kontoauszug",
            &[("statement.xml", "application/xml", N26_CAMT.as_bytes())],
        ),
        today,
    );
    // A CSV export without any account number: an account named after the sender's bank.
    imap.deliver(
        mail_with(
            "r1",
            "no-reply@revolut.com",
            "Your statement",
            &[("statement.csv", "text/csv", REVOLUT_CSV.as_bytes())],
        ),
        today,
    );
    check(&app, &state, &t, &id).await;
    let mut mine = accounts(&app, &t).await;
    mine.sort_by_key(|a| a["name"].as_str().unwrap().to_string());
    assert_eq!(mine.len(), 2, "{mine:?}");
    assert_eq!(mine[0]["name"], "N26 ···8901");
    assert_eq!(mine[0]["currency"], "EUR");
    assert_eq!(mine[0]["balance_minor"], 81240);
    assert_eq!(mine[1]["name"], "Revolut");
    assert_eq!(mine[1]["institution"], "Revolut");
    // The reverted payment never moved money.
    assert_eq!(mine[1]["transaction_count"], 1);

    // The next export from the same bank goes to the same account.
    let next = REVOLUT_CSV.replace("2026-12-02 10:01:22", "2026-12-12 10:01:22");
    imap.deliver(
        mail_with(
            "r2",
            "Revolut <no-reply@revolut.com>",
            "Your statement",
            &[("statement.csv", "text/csv", next.as_bytes())],
        ),
        today,
    );
    check(&app, &state, &t, &id).await;
    let mine = accounts(&app, &t).await;
    assert_eq!(mine.len(), 2, "{mine:?}");
    let revolut = mine.iter().find(|a| a["name"] == "Revolut").unwrap();
    assert_eq!(revolut["transaction_count"], 2);
}
