//! Money's own assistant tools: an overview of the member's money, spending with one company,
//! and the forecast.

use super::{insights, merchants};
use crate::apps::accounts;
use crate::apps::budget;
use crate::assistant::{ToolCtx, amount, obj, parse, spec};
use crate::error::{Error, Result};
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

pub fn tools() -> Vec<ToolSpec> {
    vec![
        spec(
            "money_overview",
            "The member's money at a glance: account balances (as the bank stated them), this \
             month's spending against the budget, and alerts (unusual spending, new or dearer \
             recurring charges, double charges, large payments, low balances).",
            obj(json!({}), &[]),
        ),
        spec(
            "merchant_spending",
            "What the household spends with one company: the last 12 months, recent payments, \
             bills and recurring charges.",
            obj(
                json!({"company": {"type": "string", "description": "The company's name, or part of it"}}),
                &["company"],
            ),
        ),
        spec(
            "forecast",
            "Where each account is heading until the end of the month: today's balance, open \
             bills, renewals, salary and other payments that come every month, and the lowest \
             point.",
            obj(json!({}), &[]),
        ),
    ]
}

#[derive(Deserialize)]
struct CompanyInput {
    company: String,
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    let today = ctx.today();
    match name {
        "money_overview" => {
            let accounts = accounts::list_accounts(ctx.db, &ctx.viewer).await?;
            let spaces = budget::tools::budget_spaces(ctx, None).await?;
            let month = budget::month(
                ctx.db,
                &ctx.viewer,
                &spaces,
                budget::month_start(today),
                today,
            )
            .await?;
            let settings = insights::settings(ctx.db, ctx.household_id, ctx.user_id).await?;
            let alerts = insights::alerts(ctx.db, &ctx.viewer, today, &settings).await?;
            let lang = crate::digests::locale(ctx.db, ctx.household_id, ctx.user_id)
                .await?
                .1;
            Ok(json!({
                "accounts": accounts.iter().filter(|a| !a.archived).map(|a| json!({
                    "name": a.name,
                    "balance": a.balance_minor.map(|b| amount(b, &a.currency)),
                    "balance_as_of": a.balance_as_of,
                    "booked_since_balance": amount(a.since_balance_minor, &a.currency),
                })).collect::<Vec<_>>(),
                "this_month": {
                    "spent": amount(month.spent_minor, &month.currency),
                    "planned": amount(month.planned_minor, &month.currency),
                    "income": amount(month.income_minor, &month.currency),
                    "uncategorized": amount(month.uncategorized_minor, &month.currency),
                    "days_elapsed": month.days_elapsed,
                    "days_in_month": month.days_in_month,
                },
                "alerts": alerts.iter().take(10).map(|a| insights::describe(a, &lang))
                    .collect::<Vec<_>>(),
            }))
        }
        "merchant_spending" => {
            let i: CompanyInput = parse(input)?;
            let found = merchants::list(
                ctx.db,
                &ctx.viewer,
                ctx.apps,
                merchants::MerchantQuery {
                    q: Some(i.company.trim().to_string()),
                },
            )
            .await?;
            let Some(m) = found.first() else {
                return Ok(json!({"found": false}));
            };
            let d = merchants::detail(ctx.db, &ctx.viewer, ctx.apps, m.id).await?;
            let c = &d.merchant.currency;
            Ok(json!({
                "found": true,
                "company": d.merchant.name,
                "spent_last_12_months": amount(d.merchant.spent_minor, c),
                "months": d.months.iter().map(|x| json!({
                    "month": x.month.format("%Y-%m").to_string(),
                    "spent": amount(x.spent_minor, c),
                })).collect::<Vec<_>>(),
                "recent_payments": d.transactions.iter().take(10).map(|t| json!({
                    "date": t.booked_on,
                    "amount": amount(t.amount_minor, &t.currency),
                    "account": t.account_name,
                })).collect::<Vec<_>>(),
                "bills": d.bills.iter().take(10).map(|b| json!({
                    "amount": amount(b.amount_minor, &b.currency),
                    "due": b.due_date,
                    "status": b.status,
                })).collect::<Vec<_>>(),
                "recurring": d.subscriptions.iter().map(|s| json!({
                    "name": s.name,
                    "amount": amount(s.amount_minor, &s.currency),
                    "interval": s.interval,
                })).collect::<Vec<_>>(),
                "other_matches": found.iter().skip(1).take(5).map(|m| m.name.clone())
                    .collect::<Vec<_>>(),
            }))
        }
        "forecast" => {
            let f = insights::forecast(ctx.db, &ctx.viewer, today).await?;
            Ok(json!({
                "until": f.until,
                "accounts": f.accounts.iter().map(|a| {
                    let c = &a.currency;
                    json!({
                        "account": a.name,
                        "today": amount(a.start_minor, c),
                        "end": amount(a.end_minor, c),
                        "lowest": amount(a.low_minor, c),
                        "lowest_on": a.low_on,
                        "below_warning": a.below,
                        "expected": a.events.iter().map(|e| json!({
                            "date": e.on,
                            "what": e.label,
                            "kind": e.kind,
                            "amount": amount(e.amount_minor, c),
                        })).collect::<Vec<_>>(),
                    })
                }).collect::<Vec<_>>(),
            }))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}
