//! Assistant tools of the Contacts app.

use crate::assistant::{ToolCtx, amount, obj, parse, parse_id, spec};
use crate::contacts;
use crate::error::{Error, Result};
use crate::vcard::NO_YEAR;
use chrono::Datelike;
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &[];

pub fn tools() -> Vec<ToolSpec> {
    vec![
        spec(
            "search_contacts",
            "Find people and organisations in the address book (name, email, phone, tag).",
            obj(json!({"query": {"type": "string"}}), &["query"]),
        ),
        spec(
            "contact_details",
            "A contact's details with the bills, subscriptions, documents and upcoming events \
             that mention it (for the apps that are on).",
            obj(json!({"id": {"type": "string"}}), &["id"]),
        ),
    ]
}

#[derive(Deserialize)]
struct QueryInput {
    query: String,
}

#[derive(Deserialize)]
struct IdInput {
    id: String,
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "search_contacts" => {
            let i: QueryInput = parse(input)?;
            let list = contacts::list(
                ctx.db,
                ctx.household_id,
                contacts::ContactQuery {
                    q: Some(i.query),
                    favorite: None,
                },
            )
            .await?;
            Ok(json!({"contacts": list.iter().take(10).map(|c| json!({
                "id": c.id, "name": c.name, "kind": c.kind, "organization": c.organization,
                "emails": c.emails, "phones": c.phones,
                "birthday": c.birthday.map(|b| if b.year() == NO_YEAR { b.format("--%m-%d").to_string() } else { b.to_string() }),
            })).collect::<Vec<_>>()}))
        }
        "contact_details" => {
            let i: IdInput = parse(input)?;
            let id = parse_id(&i.id)?;
            let c = contacts::get(ctx.db, ctx.household_id, id).await?;
            let a = contacts::activity(ctx.db, &ctx.viewer, ctx.apps, id, ctx.today()).await?;
            Ok(json!({
                "contact": {
                    "id": c.id, "name": c.name, "kind": c.kind, "organization": c.organization,
                    "emails": c.emails, "phones": c.phones, "address": c.address,
                    "birthday": c.birthday, "notes": c.notes, "tags": c.tags,
                },
                "paid_last_12_months": a.paid_last_year.iter().map(|(cur, v)| amount(*v, cur)).collect::<Vec<_>>(),
                "bills": a.invoices.iter().take(10).map(|b| json!({"payee": b.payee, "amount": amount(b.amount_minor, &b.currency), "due_date": b.due_date, "status": b.status})).collect::<Vec<_>>(),
                "subscriptions": a.subscriptions.iter().map(|s| json!({"name": s.name, "amount": amount(s.amount_minor, &s.currency), "status": s.status})).collect::<Vec<_>>(),
                "documents": a.documents.iter().take(10).map(|d| json!({"title": d.title, "date": d.doc_date})).collect::<Vec<_>>(),
                "upcoming_events": a.events.iter().take(10).map(|e| json!({"title": e.title, "starts_at": e.starts_at.with_timezone(&ctx.tz).format("%Y-%m-%d %H:%M").to_string()})).collect::<Vec<_>>(),
            }))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}
