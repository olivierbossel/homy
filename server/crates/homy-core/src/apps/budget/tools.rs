//! Assistant tools of the Budget app.

use crate::assistant::{ToolCtx, amount, obj, parse, space_schema, spec, tool_space};
use crate::error::{Error, Result};
use crate::{accounts, budget};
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
        "budget",
        "Monthly budget: planned and spent per category, income, and days elapsed. Each \
         space (mine, family, a shared space) has its own budget, counted over its own accounts; \
         without a space, the budgets of the spaces the member selected are added up.",
        obj(
            json!({
                "month": {"type": "string", "description": "YYYY-MM; default this month"},
                "space": space_schema()
            }),
            &[],
        ),
    )]
}

#[derive(Deserialize)]
struct BudgetInput {
    month: Option<String>,
    space: Option<String>,
}

/// The spaces a budget tool adds up: the one the member named, or the ones they selected.
pub(crate) async fn budget_spaces(ctx: &ToolCtx<'_>, word: Option<&str>) -> Result<Vec<Uuid>> {
    let space = match word.map(str::trim).filter(|w| !w.is_empty()) {
        Some(w) => Some(tool_space(ctx, w).await?),
        None => None,
    };
    ctx.viewer.view_spaces(ctx.db, space).await
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match name {
        "budget" => {
            let today = ctx.today();
            let i: BudgetInput = parse(input)?;
            let month = match i.month.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
                Some(m) => NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d")
                    .map_err(|_| Error::validation("month must be YYYY-MM"))?,
                None => budget::month_start(today),
            };
            let spaces = budget_spaces(ctx, i.space.as_deref()).await?;
            let b = budget::month(ctx.db, &ctx.viewer, &spaces, month, today).await?;
            let names: HashMap<Uuid, String> = accounts::list_categories(ctx.db, ctx.household_id)
                .await?
                .into_iter()
                .map(|c| (c.id, c.name))
                .collect();
            let c = &b.currency;
            Ok(json!({
                "spaces": spaces.iter().map(|s| ctx.viewer.word(*s)).collect::<Vec<_>>(),
                "month": b.month.format("%Y-%m").to_string(),
                "planned": amount(b.planned_minor, c),
                "spent_in_budgeted_categories": amount(b.spent_planned_minor, c),
                "spent_total": amount(b.spent_minor, c),
                "uncategorized": amount(b.uncategorized_minor, c),
                "income": amount(b.income_minor, c),
                "days_elapsed": b.days_elapsed,
                "days_in_month": b.days_in_month,
                "categories": b.lines.iter().map(|l| json!({
                    "category": names.get(&l.category_id).cloned().unwrap_or_default(),
                    "planned": l.planned_minor.map(|p| amount(p, c)),
                    "spent": amount(l.spent_minor, c),
                })).collect::<Vec<_>>(),
            }))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}

/// This month's budget for the assistant's overview.
pub async fn overview(ctx: &ToolCtx<'_>) -> Result<Value> {
    let today = ctx.today();
    let spaces = budget_spaces(ctx, None).await?;
    let month = budget::month(
        ctx.db,
        &ctx.viewer,
        &spaces,
        budget::month_start(today),
        today,
    )
    .await?;
    Ok(json!({
        "spaces": spaces.iter().map(|s| ctx.viewer.word(*s)).collect::<Vec<_>>(),
        "planned": amount(month.planned_minor, &month.currency),
        "spent": amount(month.spent_minor, &month.currency),
        "income": amount(month.income_minor, &month.currency),
        "days_elapsed": month.days_elapsed,
        "days_in_month": month.days_in_month,
    }))
}
