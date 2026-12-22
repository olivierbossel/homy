//! Assistant tools of the Subscriptions app.

use crate::assistant::{ToolCtx, amount, obj, spec};
use crate::error::{Error, Result};
use crate::subscriptions;
use homy_ai::ToolSpec;
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &[];

pub fn tools() -> Vec<ToolSpec> {
    vec![spec(
        "list_subscriptions",
        "Recurring charges (active and paused) with their next renewal, cancellation \
         deadline and monthly cost, plus the monthly and yearly totals.",
        obj(json!({}), &[]),
    )]
}

fn sub_json(s: &subscriptions::Subscription) -> Value {
    json!({
        "id": s.id,
        "name": s.name,
        "amount": amount(s.amount_minor, &s.currency),
        "every": format!("{} {}", s.interval_count, s.interval),
        "status": s.status,
        "next_renewal": s.next_renewal,
        "cancel_by": s.cancel_by,
        "monthly": amount(s.monthly_minor, &s.currency),
    })
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, _input: Value) -> Result<Value> {
    match name {
        "list_subscriptions" => {
            let today = ctx.today();
            let list = subscriptions::list(
                ctx.db,
                ctx.household_id,
                subscriptions::SubscriptionQuery {
                    status: Some("current".into()),
                    today: Some(today),
                },
            )
            .await?;
            let summary = subscriptions::summary(ctx.db, ctx.household_id, today).await?;
            Ok(json!({
                "monthly_total": summary.monthly_total.iter().map(|(c, v)| amount(*v, c)).collect::<Vec<_>>(),
                "yearly_total": summary.yearly_total.iter().map(|(c, v)| amount(*v, c)).collect::<Vec<_>>(),
                "subscriptions": list.iter().map(sub_json).collect::<Vec<_>>(),
            }))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}

/// Renewals and deadlines for the assistant's overview.
pub async fn overview(ctx: &ToolCtx<'_>) -> Result<Value> {
    let subs = subscriptions::summary(ctx.db, ctx.household_id, ctx.today()).await?;
    Ok(json!({
        "monthly_total": subs.monthly_total.iter().map(|(c, v)| amount(*v, c)).collect::<Vec<_>>(),
        "renewals_next_30_days": subs.renewals.iter().map(|s| json!({"name": s.name, "on": s.next_renewal, "amount": amount(s.amount_minor, &s.currency)})).collect::<Vec<_>>(),
        "cancellation_deadlines": subs.deadlines.iter().map(|s| json!({"name": s.name, "cancel_by": s.cancel_by})).collect::<Vec<_>>(),
    }))
}
