//! Assistant tools of the Invoices app.

use crate::assistant::{
    ToolCtx, amount, date_schema, household_currency, new_item_space_schema, obj, parse, parse_id,
    spec, tool_space,
};
use crate::error::{Error, Result};
use crate::{invoices, money};
use chrono::NaiveDate;
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &["add_bill", "mark_bill_paid"];

pub fn tools() -> Vec<ToolSpec> {
    vec![
        spec(
            "list_bills",
            "List bills (invoices). Open bills come by due date; paid ones most recent first.",
            obj(
                json!({
                    "status": {"type": "string", "enum": ["open", "paid", "all"], "description": "Default open"},
                    "query": {"type": "string", "description": "Search payee, reference and notes"},
                    "limit": {"type": "integer", "minimum": 1, "maximum": 50}
                }),
                &[],
            ),
        ),
        spec(
            "add_bill",
            "Record a bill to pay.",
            obj(
                json!({
                    "payee": {"type": "string"},
                    "amount": {"type": "number", "description": "In major units, e.g. 84.50"},
                    "currency": {"type": "string", "description": "ISO code; defaults to the household currency"},
                    "due_date": date_schema(),
                    "reference": {"type": "string"},
                    "notes": {"type": "string"},
                    "space": new_item_space_schema()
                }),
                &["payee", "amount"],
            ),
        ),
        spec(
            "mark_bill_paid",
            "Mark a bill as paid. Get its id from list_bills first.",
            obj(
                json!({"id": {"type": "string"}, "paid_on": date_schema()}),
                &["id"],
            ),
        ),
    ]
}

pub(crate) fn bill_json(i: &invoices::Invoice) -> Value {
    json!({
        "id": i.id,
        "payee": i.payee,
        "amount": amount(i.amount_minor, &i.currency),
        "due_date": i.due_date,
        "status": i.status,
        "paid_on": i.paid_on,
        "reference": i.reference,
    })
}

#[derive(Deserialize)]
struct ListBills {
    status: Option<String>,
    query: Option<String>,
    limit: Option<i64>,
}

#[derive(Deserialize)]
struct AddBill {
    payee: String,
    amount: f64,
    currency: Option<String>,
    due_date: Option<NaiveDate>,
    #[serde(default)]
    reference: String,
    #[serde(default)]
    notes: String,
    space: Option<String>,
}

#[derive(Deserialize)]
struct PayInput {
    id: String,
    paid_on: Option<NaiveDate>,
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "list_bills" => {
            let i: ListBills = parse(input)?;
            let page = invoices::list(
                ctx.db,
                &ctx.viewer,
                invoices::InvoiceQuery {
                    status: i.status,
                    q: i.query,
                    limit: Some(i.limit.unwrap_or(20).clamp(1, 50)),
                    offset: None,
                },
            )
            .await?;
            Ok(
                json!({"total": page.total, "bills": page.items.iter().map(bill_json).collect::<Vec<_>>()}),
            )
        }
        "add_bill" => {
            let i: AddBill = parse(input)?;
            let space = match i.space.as_deref().filter(|s| !s.trim().is_empty()) {
                Some(s) => Some(tool_space(ctx, s).await?),
                None => None,
            };
            let currency = match i.currency.filter(|c| !c.trim().is_empty()) {
                Some(c) => money::currency(&c)?,
                None => household_currency(ctx.db, ctx.household_id).await?,
            };
            let inv = invoices::create(
                ctx.db,
                &ctx.viewer,
                invoices::NewInvoice {
                    payee: i.payee,
                    amount_minor: money::from_major(i.amount, &currency),
                    currency: Some(currency),
                    due_date: i.due_date,
                    reference: i.reference,
                    notes: i.notes,
                    space,
                    ..Default::default()
                },
            )
            .await?;
            Ok(json!({"created": bill_json(&inv)}))
        }
        "mark_bill_paid" => {
            let i: PayInput = parse(input)?;
            let inv = invoices::pay(
                ctx.db,
                &ctx.viewer,
                parse_id(&i.id)?,
                Some(i.paid_on.unwrap_or(ctx.today())),
            )
            .await?;
            Ok(json!({"paid": bill_json(&inv)}))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}

/// Bills for the assistant's overview.
pub async fn overview(ctx: &ToolCtx<'_>) -> Result<Value> {
    let bills = invoices::summary(ctx.db, &ctx.viewer, ctx.today()).await?;
    Ok(json!({
        "open_count": bills.open_count,
        "overdue_count": bills.overdue,
        "due_within_7_days": bills.due_soon,
        "open_total": bills.open_total.iter().map(|(c, v)| amount(*v, c)).collect::<Vec<_>>(),
        "next": bills.next.iter().take(5).map(bill_json).collect::<Vec<_>>(),
    }))
}
