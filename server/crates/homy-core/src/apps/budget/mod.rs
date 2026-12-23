//! Monthly category budgets: plan vs spending, suggestions and history.

pub mod tools;

use crate::accounts;
use crate::error::{Error, Result};
use crate::spaces::Viewer;
use crate::{money, new_id};
use chrono::{Datelike, Months, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct BudgetLine {
    pub category_id: Uuid,
    /// `null` when the category has spending but no budget.
    pub planned_minor: Option<i64>,
    /// Spending this month (refunds subtract; may be negative).
    pub spent_minor: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BudgetMonth {
    /// First day of the month.
    pub month: NaiveDate,
    pub currency: String,
    pub lines: Vec<BudgetLine>,
    pub planned_minor: i64,
    /// Spending in budgeted categories.
    pub spent_planned_minor: i64,
    /// All spending (budgeted, unbudgeted and uncategorised).
    pub spent_minor: i64,
    pub uncategorized_minor: i64,
    pub income_minor: i64,
    pub days_in_month: u32,
    /// Days elapsed, counting `today` (0 for future months, all for past ones).
    pub days_elapsed: u32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetBudget {
    pub amount_minor: i64,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct BudgetSuggestion {
    pub category_id: Uuid,
    /// Average monthly spending over the last 3 full months, rounded up to a major unit.
    pub amount_minor: i64,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct MonthTotals {
    pub month: NaiveDate,
    pub spent_minor: i64,
    pub income_minor: i64,
}

pub fn month_start(d: NaiveDate) -> NaiveDate {
    d.with_day(1).expect("day 1 exists")
}

fn next_month(d: NaiveDate) -> NaiveDate {
    month_start(d) + Months::new(1)
}

async fn currency(db: &PgPool, household_id: Uuid) -> Result<String> {
    let (c,): (String,) = sqlx::query_as("SELECT currency FROM households WHERE id = $1")
        .bind(household_id)
        .fetch_one(db)
        .await?;
    Ok(c)
}

/// The month's plan and spending, over the accounts the viewer sees.
pub async fn month(
    db: &PgPool,
    v: &Viewer,
    month: NaiveDate,
    today: NaiveDate,
) -> Result<BudgetMonth> {
    let household_id = v.household_id;
    accounts::ensure_categories(db, household_id).await?;
    let start = month_start(month);
    let end = next_month(start);
    let currency = currency(db, household_id).await?;
    let lines = sqlx::query_as::<_, BudgetLine>(&format!(
        "WITH spent AS (
           SELECT t.category_id, (-sum(t.amount_minor))::bigint AS spent
           FROM transactions t JOIN categories c ON c.id = t.category_id AND c.kind = 'expense'
           WHERE t.household_id = $1 AND t.currency = $2 AND t.transfer_id IS NULL
             AND t.booked_on >= $3 AND t.booked_on < $4 AND t.{}
           GROUP BY t.category_id
         )
         SELECT coalesce(b.category_id, s.category_id) AS category_id,
                b.amount_minor AS planned_minor, coalesce(s.spent, 0)::bigint AS spent_minor
         FROM (SELECT category_id, amount_minor FROM budgets WHERE household_id = $1) b
         FULL JOIN spent s ON s.category_id = b.category_id
         ORDER BY b.amount_minor IS NULL, coalesce(s.spent, 0) DESC",
        accounts::visible_accounts(5)
    ))
    .bind(household_id)
    .bind(&currency)
    .bind(start)
    .bind(end)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let (uncategorized, income): (i64, i64) = sqlx::query_as(&format!(
        "SELECT coalesce(-sum(amount_minor) FILTER (WHERE amount_minor < 0 AND t.category_id IS NULL), 0)::bigint,
                coalesce(sum(amount_minor) FILTER (WHERE amount_minor > 0
                    AND (t.category_id IS NULL OR c.kind = 'income')), 0)::bigint
         FROM transactions t LEFT JOIN categories c ON c.id = t.category_id
         WHERE t.household_id = $1 AND t.currency = $2 AND t.transfer_id IS NULL
           AND t.booked_on >= $3 AND t.booked_on < $4 AND t.{}",
        accounts::visible_accounts(5)
    ))
    .bind(household_id)
    .bind(&currency)
    .bind(start)
    .bind(end)
    .bind(v.bind())
    .fetch_one(db)
    .await?;
    let planned: i64 = lines.iter().filter_map(|l| l.planned_minor).sum();
    let spent_planned: i64 = lines
        .iter()
        .filter(|l| l.planned_minor.is_some())
        .map(|l| l.spent_minor)
        .sum();
    let spent: i64 = lines.iter().map(|l| l.spent_minor).sum::<i64>() + uncategorized;
    let days_in_month = (end - start).num_days() as u32;
    let days_elapsed = if today < start {
        0
    } else if today >= end {
        days_in_month
    } else {
        today.day()
    };
    Ok(BudgetMonth {
        month: start,
        currency,
        lines,
        planned_minor: planned,
        spent_planned_minor: spent_planned,
        spent_minor: spent,
        uncategorized_minor: uncategorized,
        income_minor: income,
        days_in_month,
        days_elapsed,
    })
}

pub async fn set(
    db: &PgPool,
    household_id: Uuid,
    category_id: Uuid,
    amount_minor: i64,
) -> Result<()> {
    if amount_minor < 0 {
        return Err(Error::validation("amount cannot be negative"));
    }
    let kind: Option<(String,)> =
        sqlx::query_as("SELECT kind FROM categories WHERE id = $1 AND household_id = $2")
            .bind(category_id)
            .bind(household_id)
            .fetch_optional(db)
            .await?;
    match kind {
        None => return Err(Error::not_found("category")),
        Some((k,)) if k != "expense" => {
            return Err(Error::validation(
                "budgets apply to expense categories only",
            ));
        }
        _ => {}
    }
    sqlx::query(
        "INSERT INTO budgets (id, household_id, category_id, amount_minor) VALUES ($1, $2, $3, $4)
         ON CONFLICT (category_id) DO UPDATE SET amount_minor = EXCLUDED.amount_minor",
    )
    .bind(new_id())
    .bind(household_id)
    .bind(category_id)
    .bind(amount_minor)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove(db: &PgPool, household_id: Uuid, category_id: Uuid) -> Result<()> {
    sqlx::query("DELETE FROM budgets WHERE household_id = $1 AND category_id = $2")
        .bind(household_id)
        .bind(category_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn suggestions(
    db: &PgPool,
    v: &Viewer,
    today: NaiveDate,
) -> Result<Vec<BudgetSuggestion>> {
    let household_id = v.household_id;
    let currency = currency(db, household_id).await?;
    let unit = 10_i64.pow(money::currency_digits(&currency));
    let end = month_start(today);
    let start = end - Months::new(3);
    Ok(sqlx::query_as::<_, BudgetSuggestion>(&format!(
        "SELECT t.category_id,
                (ceil((-sum(t.amount_minor))::numeric / 3 / $5) * $5)::bigint AS amount_minor
         FROM transactions t JOIN categories c ON c.id = t.category_id AND c.kind = 'expense'
         WHERE t.household_id = $1 AND t.currency = $2 AND t.transfer_id IS NULL
           AND t.booked_on >= $3 AND t.booked_on < $4 AND t.{}
         GROUP BY t.category_id HAVING sum(t.amount_minor) < 0
         ORDER BY amount_minor DESC",
        accounts::visible_accounts(6)
    ))
    .bind(household_id)
    .bind(&currency)
    .bind(start)
    .bind(end)
    .bind(unit)
    .bind(v.bind())
    .fetch_all(db)
    .await?)
}

pub async fn history(
    db: &PgPool,
    v: &Viewer,
    until: NaiveDate,
    months: u32,
) -> Result<Vec<MonthTotals>> {
    let household_id = v.household_id;
    let currency = currency(db, household_id).await?;
    let last = month_start(until);
    let first = last - Months::new(months.clamp(1, 24) - 1);
    Ok(sqlx::query_as::<_, MonthTotals>(&format!(
        "SELECT m::date AS month,
                coalesce(-sum(t.amount_minor) FILTER (WHERE t.amount_minor < 0 AND t.category_id IS NULL
                    OR c.kind = 'expense'), 0)::bigint AS spent_minor,
                coalesce(sum(t.amount_minor) FILTER (WHERE t.amount_minor > 0
                    AND (t.category_id IS NULL OR c.kind = 'income')), 0)::bigint AS income_minor
         FROM generate_series($3::date, $4::date, interval '1 month') m
         LEFT JOIN transactions t ON t.household_id = $1 AND t.currency = $2 AND t.transfer_id IS NULL
              AND t.booked_on >= m::date AND t.booked_on < (m + interval '1 month')::date
              AND t.{}
         LEFT JOIN categories c ON c.id = t.category_id
         GROUP BY m ORDER BY m",
        accounts::visible_accounts(5)
    ))
    .bind(household_id)
    .bind(&currency)
    .bind(first)
    .bind(last)
    .bind(v.bind())
    .fetch_all(db)
    .await?)
}
