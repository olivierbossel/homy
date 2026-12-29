//! Invitations that arrive by email: they wait in the Inbox of the member whose address got them, a
//! later version takes the place of the one before, and the answer goes back when Homy can send it.

use crate::common;
use axum::Router;
use chrono::{DateTime, Duration, Utc};
use common::{fake_imap::*, *};
use homy_api::state::AppState;
use serde_json::{Value, json};
use sqlx::PgPool;

/// An iTIP message of Ana's about a lunch, `days` from now.
fn lunch(method: &str, sequence: i32, days: i64) -> String {
    let at = |t: DateTime<Utc>| t.format("%Y%m%dT%H%M%SZ").to_string();
    let start = Utc::now() + Duration::days(days);
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:{method}\r\nBEGIN:VEVENT\r\nUID:lunch-1@example.org\r\n\
         SEQUENCE:{sequence}\r\nDTSTAMP:{}\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Lunch\r\n\
         LOCATION:Café du Lac\r\nORGANIZER;CN=Ana Keller:mailto:ana@example.org\r\n\
         ATTENDEE;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:me@example.com\r\n\
         ATTENDEE;PARTSTAT=ACCEPTED:mailto:other@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        at(Utc::now()),
        at(start),
        at(start + Duration::hours(1)),
    )
}

struct Setup {
    app: Router,
    state: AppState,
    token: String,
    imap: FakeImap,
    connection: String,
}

impl Setup {
    /// A member whose address picks up invitations and documents; it can send mail with `smtp`.
    async fn new(db: PgPool, smtp: Option<&fake_smtp::FakeSmtp>) -> Self {
        let (app, state) = test_app_with_state(db, &[]);
        let token = owner(&app).await;
        let imap = FakeImap::start("me@example.com", "app-pass").await;
        let mut servers = json!({"imap": {"host": "127.0.0.1", "port": imap.port, "tls": false}});
        if let Some(s) = smtp {
            let port: u16 = s.url.rsplit(':').next().unwrap().parse().unwrap();
            servers["smtp"] = json!({"host": "127.0.0.1", "port": port, "tls": false});
        }
        let body = json!({
            "provider": "other", "account": imap.user, "password": imap.password,
            "services": ["mail"], "mail_agent_access": "none", "servers": servers,
            "mail": {"monitors": [{"kind": "invitations"}, {"kind": "documents"}], "lookback_days": 0},
        });
        let r = send(&app, "POST", "/api/connections", Some(&token), Some(body)).await;
        assert_eq!(r.status, 201, "{:?}", r.json);
        let connection = r.json["id"].as_str().unwrap().to_string();
        drain(&state, 50).await;
        Setup {
            app,
            state,
            token,
            imap,
            connection,
        }
    }

    async fn call(&self, method: &str, uri: &str, body: Option<Value>) -> TestResponse {
        send(&self.app, method, uri, Some(&self.token), body).await
    }

    /// A mail with this calendar part arrives and is read.
    async fn arrives(&self, id: &str, ics: &str) {
        let part = [("invite.ics", "text/calendar", ics.as_bytes())];
        let from = "Ana Keller <ana@example.org>";
        let raw = mail_with(id, from, "Invitation: Lunch", &part);
        self.imap.deliver(raw, Utc::now().date_naive());
        let uri = format!("/api/connections/{}/check", self.connection);
        assert_eq!(self.call("POST", &uri, None).await.status, 200);
        drain(&self.state, 50).await;
    }

    async fn waiting(&self) -> Vec<Value> {
        let r = self.call("GET", "/api/inbox/feed", None).await;
        assert_eq!(r.status, 200, "{:?}", r.json);
        let all = r.json["entries"].as_array().unwrap().clone();
        all.into_iter()
            .map(|e| e["thing"].clone())
            .filter(|t| t["kind"] == "mail_invitation")
            .map(|t| t["invitation"].clone())
            .collect()
    }

    async fn only(&self) -> Value {
        let mut all = self.waiting().await;
        assert_eq!(all.len(), 1, "{all:?}");
        all.remove(0)
    }

    async fn answer(&self, id: &Value, answer: &str) -> Value {
        let uri = format!("/api/inbox/invitations/{}/answer", id.as_str().unwrap());
        let r = self
            .call("POST", &uri, Some(json!({"answer": answer})))
            .await;
        assert_eq!(r.status, 200, "{:?}", r.json);
        r.json
    }

    async fn event(&self, id: &Value) -> TestResponse {
        let uri = format!("/api/events/{}", id.as_str().unwrap());
        self.call("GET", &uri, None).await
    }
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn accepting_adds_the_event_and_tells_the_organizer(db: PgPool) {
    let smtp = fake_smtp::start().await;
    let s = Setup::new(db, Some(&smtp)).await;
    s.arrives("i1", &lunch("REQUEST", 0, 3)).await;
    let i = s.only().await;
    assert_eq!(i["title"], "Lunch");
    assert_eq!(i["organizer_name"], "Ana Keller");
    assert_eq!(i["invited_as"], "me@example.com");
    assert_eq!(i["can_tell"], true);
    // Nothing is in the calendar, and nothing is sent, before the member answers.
    assert!(i["event_id"].is_null());
    assert!(smtp.messages().is_empty());

    let done = s.answer(&i["id"], "accepted").await;
    assert_eq!(done["told"], true);
    let event = s.event(&done["event_id"]).await;
    assert_eq!(event.json["title"], "Lunch", "{:?}", event.json);
    assert!(s.waiting().await.is_empty());
    let sent = smtp.messages();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, ["ana@example.org"]);
    assert!(sent[0].data.contains("method=REPLY"), "{}", sent[0].data);

    // The same version again changes nothing; another time asks again, and keeps the event until then.
    s.arrives("i2", &lunch("REQUEST", 0, 3)).await;
    s.arrives("i3", &lunch("REQUEST", 1, 5)).await;
    let changed = s.only().await;
    assert_eq!(changed["id"], i["id"]);
    assert_eq!(changed["event_id"], done["event_id"]);
    let same = s.event(&done["event_id"]).await;
    assert_eq!(same.json["starts_at"], event.json["starts_at"]);
    // An older version that arrives late is left out.
    s.arrives("i4", &lunch("REQUEST", 0, 9)).await;
    assert_eq!(s.only().await["starts_at"], changed["starts_at"]);

    let again = s.answer(&changed["id"], "tentative").await;
    assert_eq!(again["event_id"], done["event_id"], "one event, moved");
    let moved = s.event(&done["event_id"]).await;
    assert_eq!(moved.json["starts_at"], changed["starts_at"]);

    // Cancelled: the member says whether it leaves the calendar.
    s.arrives("i5", &lunch("CANCEL", 2, 5)).await;
    let off = s.only().await;
    assert_eq!(off["status"], "cancelled");
    assert_eq!(s.event(&done["event_id"]).await.status, 200);
    let uri = format!(
        "/api/inbox/invitations/{}/cancelled",
        off["id"].as_str().unwrap()
    );
    let r = s.call("POST", &uri, Some(json!({"remove": true}))).await;
    assert_eq!(r.status, 204, "{:?}", r.json);
    assert_eq!(s.event(&done["event_id"]).await.status, 404);
    assert!(s.waiting().await.is_empty());
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_member_hears_when_the_organizer_was_not_told(db: PgPool) {
    let s = Setup::new(db, None).await;
    s.arrives("i1", &lunch("REQUEST", 0, 3)).await;
    let i = s.only().await;
    assert_eq!(i["can_tell"], false);
    let done = s.answer(&i["id"], "declined").await;
    assert_eq!(done, json!({"event_id": null, "told": false}));
    assert!(s.waiting().await.is_empty());
    // Answered once: there is nothing to answer any more.
    let uri = format!(
        "/api/inbox/invitations/{}/answer",
        i["id"].as_str().unwrap()
    );
    let r = s
        .call("POST", &uri, Some(json!({"answer": "accepted"})))
        .await;
    assert_eq!(r.status, 404);
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn only_what_asks_the_member_waits(db: PgPool) {
    let s = Setup::new(db, None).await;
    // Someone's answer, and a lunch that is over.
    s.arrives("i1", &lunch("REPLY", 0, 3)).await;
    s.arrives("i2", &lunch("REQUEST", 0, -3)).await;
    assert!(s.waiting().await.is_empty());

    // Cancelled before the answer: it leaves by itself.
    s.arrives("i3", &lunch("REQUEST", 0, 3)).await;
    let i = s.only().await;
    s.arrives("i4", &lunch("CANCEL", 1, 3)).await;
    assert!(s.waiting().await.is_empty());
    s.arrives("i5", &lunch("REQUEST", 2, 4)).await;
    assert_eq!(s.only().await["id"], i["id"]);

    // Another member neither sees nor answers it.
    let new = json!({"role": "member"});
    let inv = s
        .call("POST", "/api/households/current/invites", Some(new))
        .await;
    let r = register(&s.app, "max@example.com", inv.json["code"].as_str()).await;
    let max = r.json["token"].as_str().unwrap();
    let uri = format!(
        "/api/inbox/invitations/{}/answer",
        i["id"].as_str().unwrap()
    );
    let yes = Some(json!({"answer": "accepted"}));
    assert_eq!(send(&s.app, "POST", &uri, Some(max), yes).await.status, 404);

    // A calendar that has the event already is where it is answered.
    let (status, r) = crate::calendar::import(&s.app, &s.token, &lunch("REQUEST", 2, 4)).await;
    assert_eq!(status, 200, "{r:?}");
    assert!(s.waiting().await.is_empty());
}
