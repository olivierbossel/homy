//! Assistant tools of the Chores app.

use super::{board, pockets};
use crate::assistant::{ToolCtx, amount, obj, spec};
use crate::error::{Error, Result};
use serde_json::{Value, json};

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &[];

pub fn tools() -> Vec<homy_ai::ToolSpec> {
    vec![spec(
        "chores",
        "This period's chores (who does them, the reward, and whether they are done or waiting for a \
         parent's OK), and the children's pocket money the member may see.",
        obj(json!({}), &[]),
    )]
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, _input: Value) -> Result<Value> {
    match name {
        "chores" => overview(ctx).await,
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}

pub async fn overview(ctx: &ToolCtx<'_>) -> Result<Value> {
    let auth = crate::members::context(ctx.db, ctx.household_id, ctx.user_id).await?;
    let today = ctx.today();
    let b = board(ctx.db, &auth, today).await?;
    let p = pockets(ctx.db, &auth, today).await?;
    Ok(json!({
        "chores": b.chores.iter().map(|c| json!({
            "title": c.title,
            "who": c.assignee_name.clone().unwrap_or_else(|| "anyone".into()),
            "repeats": c.repeats,
            "reward": (c.reward_minor > 0).then(|| amount(c.reward_minor, &c.currency)),
            "status": c.done.as_ref().map(|d| format!("{} by {}", d.status, d.done_by_name))
                .unwrap_or_else(|| "to do".into()),
        })).collect::<Vec<_>>(),
        "waiting_for_ok": b.pending.iter().map(|p| json!({"title": p.title, "by": p.done_by_name})).collect::<Vec<_>>(),
        "pocket_money": p.iter().map(|p| json!({
            "name": p.name,
            "balance": amount(p.balance_minor, &p.currency),
            "allowance": p.allowance.as_ref().map(|a| format!("{} every {}", amount(a.amount_minor, &p.currency), a.every)),
        })).collect::<Vec<_>>(),
    }))
}
