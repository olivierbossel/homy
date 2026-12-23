//! Money: accounts and their balances, transactions, the budget, bills and recurring charges, as
//! one app. Each part keeps its own module (`apps::accounts`, `apps::budget`, `apps::invoices`,
//! `apps::subscriptions`); this module joins them for the registry.

pub mod bank;
pub mod goals;
pub mod insights;
pub mod merchants;
pub mod networth;
pub mod report_pdf;
pub mod shared;
pub mod tax;
pub mod tools;

use super::{accounts, budget, invoices, subscriptions};
use crate::Result;
use crate::assistant::ToolCtx;
use homy_ai::ToolSpec;
use serde_json::Value;

/// The assistant tools of every part of Money.
pub fn tools() -> Vec<ToolSpec> {
    let mut all = invoices::tools::tools();
    all.extend(subscriptions::tools::tools());
    all.extend(budget::tools::tools());
    all.extend(accounts::tools::tools());
    all.extend(tools::tools());
    all
}

fn has(tools: Vec<ToolSpec>, name: &str) -> bool {
    tools.iter().any(|t| t.name == name)
}

/// Run a Money tool: the part that declares `name` answers.
pub async fn call_tool(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    if has(invoices::tools::tools(), name) {
        invoices::tools::call(ctx, name, input).await
    } else if has(subscriptions::tools::tools(), name) {
        subscriptions::tools::call(ctx, name, input).await
    } else if has(budget::tools::tools(), name) {
        budget::tools::call(ctx, name, input).await
    } else if has(tools::tools(), name) {
        tools::call(ctx, name, input).await
    } else {
        accounts::tools::call(ctx, name, input).await
    }
}

/// What Money adds to the assistant's overview.
pub async fn overview(ctx: &ToolCtx<'_>) -> Result<Vec<(&'static str, Value)>> {
    Ok(vec![
        ("bills", invoices::tools::overview(ctx).await?),
        ("subscriptions", subscriptions::tools::overview(ctx).await?),
        ("budget_this_month", budget::tools::overview(ctx).await?),
    ])
}
