//! Assistant tools of the Accounts app.

use crate::accounts;
use crate::assistant::{ToolCtx, amount, date_schema, obj, parse, spec};
use crate::error::{Error, Result};
use chrono::NaiveDate;
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use uuid::Uuid;

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &[];

pub fn tools() -> Vec<ToolSpec> {
    vec![spec(
        "search_transactions",
        "Search bank transactions by payee or description and date range. Negative amounts \
         are spending.",
        obj(
            json!({
                "query": {"type": "string"},
                "from": date_schema(),
                "to": date_schema(),
                "limit": {"type": "integer", "minimum": 1, "maximum": 100}
            }),
            &[],
        ),
    )]
}

#[derive(Deserialize)]
struct TxInput {
    query: Option<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    limit: Option<i64>,
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "search_transactions" => {
            let i: TxInput = parse(input)?;
            let names: HashMap<Uuid, String> = accounts::list_categories(ctx.db, ctx.household_id)
                .await?
                .into_iter()
                .map(|c| (c.id, c.name))
                .collect();
            let page = accounts::list_transactions(
                ctx.db,
                ctx.household_id,
                accounts::TransactionQuery {
                    q: i.query,
                    from: i.from,
                    to: i.to,
                    limit: Some(i.limit.unwrap_or(30).clamp(1, 100)),
                    ..Default::default()
                },
            )
            .await?;
            let sum: HashMap<String, i64> = page.items.iter().fold(HashMap::new(), |mut m, t| {
                *m.entry(t.currency.clone()).or_default() += t.amount_minor;
                m
            });
            Ok(json!({
                "total_matching": page.total,
                "sum_of_listed": sum.iter().map(|(c, v)| amount(*v, c)).collect::<Vec<_>>(),
                "transactions": page.items.iter().map(|t| json!({
                    "date": t.booked_on,
                    "amount": amount(t.amount_minor, &t.currency),
                    "payee": t.payee,
                    "description": t.description,
                    "category": t.category_id.and_then(|c| names.get(&c).cloned()),
                })).collect::<Vec<_>>(),
            }))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}
