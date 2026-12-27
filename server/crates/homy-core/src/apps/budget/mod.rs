//! Category budgets: a monthly amount (or one month's), planned yearly and one-off costs, and
//! rollover; plan vs spending per month, suggestions and history.

pub mod tools;

use crate::accounts;
use crate::error::{Error, Result};
use crate::spaces::Viewer;
use crate::{money, new_id};
use chrono::{Datelike, Months, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

// ---------------------------------------------------------------- the plan

/// How much a category plans for one month: its monthly amount (or that month's), its planned
/// items, and, with rollover, what is left from the months before.
#[derive(Debug, Default, Clone)]
struct Plan {
    base: Option<i64>,
    rollover_since: Option<NaiveDate>,
    overrides: HashMap<NaiveDate, i64>,
    items: Vec<ItemPlan>,
}

#[derive(Debug, Clone, FromRow)]
struct ItemPlan {
    category_id: Uuid,
    amount_minor: i64,
    month: NaiveDate,
    repeat: String,
    spread: bool,
    starts: NaiveDate,
}

/// Months from `a` to `b`, both first days (0 when the same).
fn months_between(a: NaiveDate, b: NaiveDate) -> i64 {
    (b.year() as i64 - a.year() as i64) * 12 + b.month() as i64 - a.month() as i64
}

/// `amount` split in `n` parts, the last one taking what rounding leaves.
fn share(amount: i64, n: i64, index: i64) -> i64 {
    let part = amount / n;
    if index == n - 1 {
        amount - part * (n - 1)
    } else {
        part
    }
}

impl ItemPlan {
    /// What it adds to `month`.
    fn in_month(&self, month: NaiveDate) -> i64 {
        if month < self.starts {
            return 0;
        }
        match (self.repeat.as_str(), self.spread) {
            ("yearly", false) => {
                if month >= self.month && month.month() == self.month.month() {
                    self.amount_minor
                } else {
                    0
                }
            }
            // A twelfth each month, the due month taking the rounding.
            ("yearly", true) => {
                let index = (months_between(self.month, month).rem_euclid(12) + 11) % 12;
                share(self.amount_minor, 12, index)
            }
            (_, false) => {
                if month == self.month {
                    self.amount_minor
                } else {
                    0
                }
            }
            // Equal parts from the month it was planned to the month it is due.
            (_, true) => {
                let n = months_between(self.starts, self.month) + 1;
                let i = months_between(self.starts, month);
                if n <= 0 || i >= n {
                    0
                } else {
                    share(self.amount_minor, n, i)
                }
            }
        }
    }
}

impl Plan {
    /// The month's planned amount; `None` when nothing is planned for the category.
    fn planned(&self, month: NaiveDate) -> Option<i64> {
        let monthly = self.overrides.get(&month).copied().or(self.base);
        let items: i64 = self.items.iter().map(|i| i.in_month(month)).sum();
        if monthly.is_none() && items == 0 {
            None
        } else {
            Some(monthly.unwrap_or(0) + items)
        }
    }

    /// With rollover, what the months since it started (12 at most) left over (negative when
    /// overspent) before `month`.
    fn carried(&self, month: NaiveDate, spent: impl Fn(NaiveDate) -> i64) -> i64 {
        let Some(since) = self.rollover_since else {
            return 0;
        };
        let first = since.max(month - Months::new(ROLLOVER_MONTHS));
        let mut m = first;
        let mut left = 0;
        while m < month {
            left += self.planned(m).unwrap_or(0) - spent(m);
            m = m + Months::new(1);
        }
        left
    }
}

/// Months a rollover looks back.
const ROLLOVER_MONTHS: u32 = 12;

// ---------------------------------------------------------------- the month

/// What one space's budget brings to a line.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BudgetPart {
    pub space_id: Uuid,
    pub planned_minor: Option<i64>,
    pub monthly_minor: Option<i64>,
    pub override_minor: Option<i64>,
    pub rollover: bool,
    pub spent_minor: i64,
}

/// A category over the spaces of the budget: each amount is the sum of theirs.
#[derive(Debug, Serialize, ToSchema)]
pub struct BudgetLine {
    pub category_id: Uuid,
    /// What each space brings, for the spaces with something planned or spent.
    pub parts: Vec<BudgetPart>,
    /// Planned for the month: its monthly amount (or this month's) plus planned items. `null`
    /// when the category has spending but nothing planned.
    pub planned_minor: Option<i64>,
    /// The category's usual monthly amount.
    pub monthly_minor: Option<i64>,
    /// A different amount set for this month only.
    pub override_minor: Option<i64>,
    /// From planned items (yearly or one-off costs) in this month.
    pub items_minor: i64,
    /// Rollover is on for the category, in one of the spaces at least.
    pub rollover: bool,
    /// Left over from the months before (negative when overspent); 0 without rollover.
    pub carried_minor: i64,
    /// What can be spent this month: planned plus carried.
    pub available_minor: Option<i64>,
    /// Spending this month (refunds subtract; may be negative).
    pub spent_minor: i64,
    pub last_month_minor: i64,
    /// For the current month, where spending ends at this pace; the spending itself for a past
    /// month; `null` for a future one.
    pub projected_minor: Option<i64>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct UncategorizedSpending {
    pub id: Uuid,
    pub booked_on: NaiveDate,
    pub payee: String,
    pub amount_minor: i64,
    pub account_name: String,
    pub space_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BudgetMonth {
    /// The spaces whose budgets are added up.
    pub space_ids: Vec<Uuid>,
    /// First day of the month.
    pub month: NaiveDate,
    pub currency: String,
    pub lines: Vec<BudgetLine>,
    /// What can be spent in planned categories (planned plus carried).
    pub planned_minor: i64,
    /// Spending in planned categories.
    pub spent_planned_minor: i64,
    /// All spending (planned, unplanned and uncategorised).
    pub spent_minor: i64,
    pub uncategorized_minor: i64,
    /// The month's uncategorised spending, newest first (50 at most), to sort.
    pub uncategorized: Vec<UncategorizedSpending>,
    pub income_minor: i64,
    pub days_in_month: u32,
    /// Days elapsed, counting `today` (0 for future months, all for past ones).
    pub days_elapsed: u32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetBudget {
    pub amount_minor: i64,
    /// Carry what is left (or overspent) into the next months; unchanged when absent.
    pub rollover: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetBudgetMonth {
    pub amount_minor: i64,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct BudgetSuggestion {
    /// The space whose accounts spent it.
    pub space_id: Uuid,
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

/// Every category's plan in `space`.
async fn plans(db: &PgPool, space: Uuid) -> Result<HashMap<Uuid, Plan>> {
    let mut plans: HashMap<Uuid, Plan> = HashMap::new();
    let base: Vec<(Uuid, i64, Option<NaiveDate>)> = sqlx::query_as(
        "SELECT category_id, amount_minor, rollover_since FROM budgets WHERE space_id = $1",
    )
    .bind(space)
    .fetch_all(db)
    .await?;
    for (c, amount, since) in base {
        let p = plans.entry(c).or_default();
        p.base = Some(amount);
        p.rollover_since = since;
    }
    let overrides: Vec<(Uuid, NaiveDate, i64)> = sqlx::query_as(
        "SELECT category_id, month, amount_minor FROM budget_months WHERE space_id = $1",
    )
    .bind(space)
    .fetch_all(db)
    .await?;
    for (c, m, amount) in overrides {
        plans.entry(c).or_default().overrides.insert(m, amount);
    }
    let items: Vec<ItemPlan> = sqlx::query_as(
        "SELECT category_id, amount_minor, month, repeat, spread, starts
         FROM budget_items WHERE space_id = $1",
    )
    .bind(space)
    .fetch_all(db)
    .await?;
    for i in items {
        plans.entry(i.category_id).or_default().items.push(i);
    }
    Ok(plans)
}

/// Add the values that are there; `None` when none is.
fn add(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
    }
}

/// The month of `spaces` added up: each space's plan (with its own rollover and one-month
/// amounts) and the spending on its accounts. The caller checked that the viewer sees them
/// ([`Viewer::view_spaces`]).
pub async fn month(
    db: &PgPool,
    v: &Viewer,
    spaces: &[Uuid],
    month: NaiveDate,
    today: NaiveDate,
) -> Result<BudgetMonth> {
    let mut all: Option<BudgetMonth> = None;
    for space in spaces {
        let one = month_of(db, v, *space, month, today).await?;
        match all.as_mut() {
            Some(sum) => sum.add(one),
            None => all = Some(one),
        }
    }
    all.ok_or_else(|| Error::not_found("space"))
}

impl BudgetMonth {
    /// Add another space's budget of the same month.
    fn add(&mut self, other: BudgetMonth) {
        self.space_ids.extend(other.space_ids);
        for l in other.lines {
            match self
                .lines
                .iter_mut()
                .find(|s| s.category_id == l.category_id)
            {
                Some(s) => s.add(l),
                None => self.lines.push(l),
            }
        }
        self.uncategorized_minor += other.uncategorized_minor;
        self.uncategorized.extend(other.uncategorized);
        self.uncategorized
            .sort_by_key(|t| std::cmp::Reverse(t.booked_on));
        self.uncategorized.truncate(UNCATEGORIZED_SHOWN);
        self.income_minor += other.income_minor;
        self.total();
    }

    /// Order the lines and count the totals over them.
    fn total(&mut self) {
        self.lines
            .sort_by_key(|l| (l.available_minor.is_none(), -l.spent_minor));
        self.planned_minor = self.lines.iter().filter_map(|l| l.available_minor).sum();
        self.spent_planned_minor = self
            .lines
            .iter()
            .filter(|l| l.available_minor.is_some())
            .map(|l| l.spent_minor)
            .sum();
        self.spent_minor =
            self.lines.iter().map(|l| l.spent_minor).sum::<i64>() + self.uncategorized_minor;
    }
}

impl BudgetLine {
    /// Add another space's line of the same category.
    fn add(&mut self, other: BudgetLine) {
        self.parts.extend(other.parts);
        self.planned_minor = add(self.planned_minor, other.planned_minor);
        self.monthly_minor = add(self.monthly_minor, other.monthly_minor);
        self.override_minor = add(self.override_minor, other.override_minor);
        self.items_minor += other.items_minor;
        self.rollover |= other.rollover;
        self.carried_minor += other.carried_minor;
        self.available_minor = add(self.available_minor, other.available_minor);
        self.spent_minor += other.spent_minor;
        self.last_month_minor += other.last_month_minor;
        self.projected_minor = add(self.projected_minor, other.projected_minor);
    }
}

/// How many uncategorised payments a month lists.
const UNCATEGORIZED_SHOWN: usize = 50;

/// The month of one space.
async fn month_of(
    db: &PgPool,
    v: &Viewer,
    space: Uuid,
    month: NaiveDate,
    today: NaiveDate,
) -> Result<BudgetMonth> {
    let v = &v.narrow(&[space]);
    let household_id = v.household_id;
    accounts::ensure_categories(db, household_id).await?;
    let start = month_start(month);
    let end = next_month(start);
    let from = start - Months::new(ROLLOVER_MONTHS);
    let currency = currency(db, household_id).await?;
    let plans = plans(db, space).await?;

    // Spending per expense category and month, from a year back (for rollover and last month).
    let rows: Vec<(Uuid, NaiveDate, i64)> = sqlx::query_as(&format!(
        "SELECT t.category_id, date_trunc('month', t.booked_on)::date,
                (-sum(t.amount_minor))::bigint
         FROM transactions t JOIN categories c ON c.id = t.category_id AND c.kind = 'expense'
         WHERE t.household_id = $1 AND t.currency = $2 AND t.transfer_id IS NULL
           AND t.booked_on >= $3 AND t.booked_on < $4 AND t.{}
         GROUP BY 1, 2",
        accounts::visible_accounts(5)
    ))
    .bind(household_id)
    .bind(&currency)
    .bind(from)
    .bind(end)
    .bind(v.bind())
    .fetch_all(db)
    .await?;
    let spent: HashMap<(Uuid, NaiveDate), i64> =
        rows.into_iter().map(|(c, m, s)| ((c, m), s)).collect();
    let spent_in = |c: Uuid, m: NaiveDate| spent.get(&(c, m)).copied().unwrap_or(0);

    let days_in_month = (end - start).num_days() as u32;
    let days_elapsed = if today < start {
        0
    } else if today >= end {
        days_in_month
    } else {
        today.day()
    };
    let last = start - Months::new(1);
    let mut categories: Vec<Uuid> = plans.keys().copied().collect();
    for (c, m) in spent.keys() {
        if *m == start && !categories.contains(c) {
            categories.push(*c);
        }
    }
    let lines: Vec<BudgetLine> = categories
        .into_iter()
        .filter_map(|c| {
            let plan = plans.get(&c).cloned().unwrap_or_default();
            let planned = plan.planned(start);
            let carried = plan.carried(start, |m| spent_in(c, m));
            let spent_now = spent_in(c, start);
            // A plan with nothing this month and nothing spent isn't worth a line.
            if planned.is_none() && spent_now == 0 && carried == 0 {
                return None;
            }
            let projected = if days_elapsed == 0 {
                None
            } else if days_elapsed >= days_in_month {
                Some(spent_now)
            } else {
                Some(spent_now * days_in_month as i64 / days_elapsed as i64)
            };
            let part = BudgetPart {
                space_id: space,
                planned_minor: planned,
                monthly_minor: plan.base,
                override_minor: plan.overrides.get(&start).copied(),
                rollover: plan.rollover_since.is_some(),
                spent_minor: spent_now,
            };
            Some(BudgetLine {
                category_id: c,
                parts: vec![part],
                planned_minor: planned,
                monthly_minor: plan.base,
                override_minor: plan.overrides.get(&start).copied(),
                items_minor: plan.items.iter().map(|i| i.in_month(start)).sum(),
                rollover: plan.rollover_since.is_some(),
                carried_minor: carried,
                available_minor: planned.map(|p| p + carried).or(
                    // Only a carry: it is still what can be spent.
                    (carried != 0).then_some(carried),
                ),
                spent_minor: spent_now,
                last_month_minor: spent_in(c, last),
                projected_minor: projected,
            })
        })
        .collect();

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
    let to_sort = sqlx::query_as::<_, UncategorizedSpending>(&format!(
        "SELECT t.id, t.booked_on, coalesce(nullif(t.payee, ''), t.description) AS payee,
                t.amount_minor, a.name AS account_name, a.space_id
         FROM transactions t JOIN accounts a ON a.id = t.account_id
         WHERE t.household_id = $1 AND t.currency = $2 AND t.transfer_id IS NULL
           AND t.category_id IS NULL AND t.amount_minor < 0
           AND t.booked_on >= $3 AND t.booked_on < $4 AND t.{}
         ORDER BY t.booked_on DESC, t.created_at DESC LIMIT {UNCATEGORIZED_SHOWN}",
        accounts::visible_accounts(5)
    ))
    .bind(household_id)
    .bind(&currency)
    .bind(start)
    .bind(end)
    .bind(v.bind())
    .fetch_all(db)
    .await?;

    let mut month = BudgetMonth {
        space_ids: vec![space],
        month: start,
        currency,
        lines,
        planned_minor: 0,
        spent_planned_minor: 0,
        spent_minor: 0,
        uncategorized_minor: uncategorized,
        uncategorized: to_sort,
        income_minor: income,
        days_in_month,
        days_elapsed,
    };
    month.total();
    Ok(month)
}

async fn expense_category(db: &PgPool, household_id: Uuid, category_id: Uuid) -> Result<()> {
    let kind: Option<(String,)> =
        sqlx::query_as("SELECT kind FROM categories WHERE id = $1 AND household_id = $2")
            .bind(category_id)
            .bind(household_id)
            .fetch_optional(db)
            .await?;
    match kind {
        None => Err(Error::not_found("category")),
        Some((k,)) if k != "expense" => Err(Error::validation(
            "budgets apply to expense categories only",
        )),
        _ => Ok(()),
    }
}

/// Set a category's monthly amount, and turn rollover on (from `today`'s month) or off.
pub async fn set(
    db: &PgPool,
    v: &Viewer,
    space: Uuid,
    category_id: Uuid,
    input: SetBudget,
    today: NaiveDate,
) -> Result<()> {
    if input.amount_minor < 0 {
        return Err(Error::validation("amount cannot be negative"));
    }
    v.require_edit(space)?;
    let household_id = v.household_id;
    expense_category(db, household_id, category_id).await?;
    sqlx::query(
        "INSERT INTO budgets (id, household_id, category_id, amount_minor, rollover_since, space_id,
                              created_by)
         VALUES ($1, $2, $3, $4, CASE WHEN $5 THEN $6::date END, $8, $9)
         ON CONFLICT (space_id, category_id) DO UPDATE SET amount_minor = EXCLUDED.amount_minor,
             rollover_since = CASE
                 WHEN $7::bool IS NULL THEN budgets.rollover_since
                 WHEN $7 THEN coalesce(budgets.rollover_since, $6::date)
                 ELSE NULL END",
    )
    .bind(new_id())
    .bind(household_id)
    .bind(category_id)
    .bind(input.amount_minor)
    .bind(input.rollover.unwrap_or(false))
    .bind(month_start(today))
    .bind(input.rollover)
    .bind(space)
    .bind(v.user_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Stop planning a category monthly: its amount, month amounts and rollover go (planned items
/// stay).
pub async fn remove(db: &PgPool, v: &Viewer, space: Uuid, category_id: Uuid) -> Result<()> {
    v.require_edit(space)?;
    sqlx::query("DELETE FROM budgets WHERE space_id = $1 AND category_id = $2")
        .bind(space)
        .bind(category_id)
        .execute(db)
        .await?;
    sqlx::query("DELETE FROM budget_months WHERE space_id = $1 AND category_id = $2")
        .bind(space)
        .bind(category_id)
        .execute(db)
        .await?;
    Ok(())
}

/// A different amount for one month.
pub async fn set_month(
    db: &PgPool,
    v: &Viewer,
    space: Uuid,
    category_id: Uuid,
    month: NaiveDate,
    amount_minor: i64,
) -> Result<()> {
    if amount_minor < 0 {
        return Err(Error::validation("amount cannot be negative"));
    }
    v.require_edit(space)?;
    expense_category(db, v.household_id, category_id).await?;
    sqlx::query(
        "INSERT INTO budget_months (id, household_id, category_id, month, amount_minor, space_id,
                                    created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (space_id, category_id, month)
         DO UPDATE SET amount_minor = EXCLUDED.amount_minor",
    )
    .bind(new_id())
    .bind(v.household_id)
    .bind(category_id)
    .bind(month_start(month))
    .bind(amount_minor)
    .bind(space)
    .bind(v.user_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Back to the monthly amount for that month.
pub async fn clear_month(
    db: &PgPool,
    v: &Viewer,
    space: Uuid,
    category_id: Uuid,
    month: NaiveDate,
) -> Result<()> {
    v.require_edit(space)?;
    sqlx::query(
        "DELETE FROM budget_months WHERE space_id = $1 AND category_id = $2 AND month = $3",
    )
    .bind(space)
    .bind(category_id)
    .bind(month_start(month))
    .execute(db)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------- planned items

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct BudgetItem {
    pub id: Uuid,
    /// The space whose budget plans it.
    pub space_id: Uuid,
    pub category_id: Uuid,
    pub name: String,
    pub amount_minor: i64,
    /// The month it is due (first day); for a yearly one, its first time.
    pub month: NaiveDate,
    /// `once` or `yearly`.
    pub repeat: String,
    /// Spread over the months before it is due instead of planned in that month.
    pub spread: bool,
    /// The first month it counts in.
    pub starts: NaiveDate,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewBudgetItem {
    pub category_id: Uuid,
    pub name: String,
    pub amount_minor: i64,
    /// Any day of the month it is due.
    pub month: NaiveDate,
    /// `once` (default) or `yearly`.
    pub repeat: Option<String>,
    #[serde(default)]
    pub spread: bool,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateBudgetItem {
    pub category_id: Option<Uuid>,
    pub name: Option<String>,
    pub amount_minor: Option<i64>,
    pub month: Option<NaiveDate>,
    pub repeat: Option<String>,
    pub spread: Option<bool>,
}

const ITEM_COLUMNS: &str =
    "id, space_id, category_id, name, amount_minor, month, repeat, spread, starts";

fn clean_item(name: &str, amount: i64, repeat: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::validation("a planned cost needs a name"));
    }
    if amount <= 0 {
        return Err(Error::validation("amount must be positive"));
    }
    if repeat != "once" && repeat != "yearly" {
        return Err(Error::validation("repeat is once or yearly"));
    }
    Ok(name.chars().take(120).collect())
}

/// The first month an item counts in: when spread, the month it is planned (or its due month,
/// if that is earlier); else the month it is due.
fn starts(month: NaiveDate, spread: bool, today: NaiveDate) -> NaiveDate {
    let due = month_start(month);
    let now = month_start(today);
    if spread { now.min(due) } else { due }
}

/// The planned costs of `spaces` (the caller checked the viewer sees them).
pub async fn list_items(db: &PgPool, spaces: &[Uuid]) -> Result<Vec<BudgetItem>> {
    Ok(sqlx::query_as::<_, BudgetItem>(&format!(
        "SELECT {ITEM_COLUMNS} FROM budget_items WHERE space_id = ANY($1) ORDER BY month, name"
    ))
    .bind(spaces)
    .fetch_all(db)
    .await?)
}

/// A planned cost in a space the viewer sees (404 otherwise).
async fn get_item(db: &PgPool, v: &Viewer, id: Uuid) -> Result<BudgetItem> {
    sqlx::query_as::<_, BudgetItem>(&format!(
        "SELECT {ITEM_COLUMNS} FROM budget_items WHERE id = $1 AND household_id = $2 AND {}",
        Viewer::sql("space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("planned cost"))
}

pub async fn add_item(
    db: &PgPool,
    v: &Viewer,
    space: Uuid,
    input: NewBudgetItem,
    today: NaiveDate,
) -> Result<BudgetItem> {
    v.require_edit(space)?;
    let household_id = v.household_id;
    let repeat = input.repeat.unwrap_or_else(|| "once".into());
    let name = clean_item(&input.name, input.amount_minor, &repeat)?;
    expense_category(db, household_id, input.category_id).await?;
    let id = new_id();
    sqlx::query(
        "INSERT INTO budget_items (id, household_id, category_id, name, amount_minor, month,
                                   repeat, spread, starts, created_by, space_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(id)
    .bind(household_id)
    .bind(input.category_id)
    .bind(name)
    .bind(input.amount_minor)
    .bind(month_start(input.month))
    .bind(&repeat)
    .bind(input.spread)
    .bind(starts(input.month, input.spread, today))
    .bind(v.user_id)
    .bind(space)
    .execute(db)
    .await?;
    get_item(db, v, id).await
}

pub async fn update_item(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: UpdateBudgetItem,
    today: NaiveDate,
) -> Result<BudgetItem> {
    let household_id = v.household_id;
    let cur = get_item(db, v, id).await?;
    v.require_edit(cur.space_id)?;
    let repeat = input.repeat.unwrap_or(cur.repeat.clone());
    let amount = input.amount_minor.unwrap_or(cur.amount_minor);
    let name = clean_item(input.name.as_deref().unwrap_or(&cur.name), amount, &repeat)?;
    let category = input.category_id.unwrap_or(cur.category_id);
    if category != cur.category_id {
        expense_category(db, household_id, category).await?;
    }
    let month = input.month.map(month_start).unwrap_or(cur.month);
    let spread = input.spread.unwrap_or(cur.spread);
    // Keep the month it started counting in, unless how it counts changed.
    let start = if month == cur.month && repeat == cur.repeat && spread == cur.spread {
        cur.starts
    } else {
        starts(month, spread, today)
    };
    sqlx::query(
        "UPDATE budget_items SET category_id = $3, name = $4, amount_minor = $5, month = $6,
                repeat = $7, spread = $8, starts = $9
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .bind(category)
    .bind(name)
    .bind(amount)
    .bind(month)
    .bind(&repeat)
    .bind(spread)
    .bind(start)
    .execute(db)
    .await?;
    get_item(db, v, id).await
}

pub async fn delete_item(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    let cur = get_item(db, v, id).await?;
    v.require_edit(cur.space_id)?;
    sqlx::query("DELETE FROM budget_items WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// From the spending on the accounts of `spaces`: one per space and category.
pub async fn suggestions(
    db: &PgPool,
    v: &Viewer,
    spaces: &[Uuid],
    today: NaiveDate,
) -> Result<Vec<BudgetSuggestion>> {
    let v = &v.narrow(spaces);
    let household_id = v.household_id;
    let currency = currency(db, household_id).await?;
    let unit = 10_i64.pow(money::currency_digits(&currency));
    let end = month_start(today);
    let start = end - Months::new(3);
    Ok(sqlx::query_as::<_, BudgetSuggestion>(&format!(
        "SELECT a.space_id, t.category_id,
                (ceil((-sum(t.amount_minor))::numeric / 3 / $5) * $5)::bigint AS amount_minor
         FROM transactions t JOIN categories c ON c.id = t.category_id AND c.kind = 'expense'
              JOIN accounts a ON a.id = t.account_id
         WHERE t.household_id = $1 AND t.currency = $2 AND t.transfer_id IS NULL
           AND t.booked_on >= $3 AND t.booked_on < $4 AND t.{}
         GROUP BY a.space_id, t.category_id HAVING sum(t.amount_minor) < 0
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

/// Spending and income on the accounts of `spaces`.
pub async fn history(
    db: &PgPool,
    v: &Viewer,
    spaces: &[Uuid],
    until: NaiveDate,
    months: u32,
) -> Result<Vec<MonthTotals>> {
    let v = &v.narrow(spaces);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        format!("{s}-01").parse().unwrap()
    }

    fn item(amount: i64, month: &str, repeat: &str, spread: bool, starts: &str) -> ItemPlan {
        ItemPlan {
            category_id: Uuid::nil(),
            amount_minor: amount,
            month: d(month),
            repeat: repeat.into(),
            spread,
            starts: d(starts),
        }
    }

    #[test]
    fn items_by_month() {
        let once = item(60000, "2027-03", "once", false, "2027-03");
        assert_eq!(once.in_month(d("2027-03")), 60000);
        assert_eq!(once.in_month(d("2027-02")), 0);
        assert_eq!(once.in_month(d("2028-03")), 0);

        // Saved for from December to March: four parts, the last takes the rounding.
        let saved = item(1000, "2027-03", "once", true, "2026-12");
        let parts: Vec<i64> = [
            "2026-11", "2026-12", "2027-01", "2027-02", "2027-03", "2027-04",
        ]
        .iter()
        .map(|m| saved.in_month(d(m)))
        .collect();
        assert_eq!(parts, vec![0, 250, 250, 250, 250, 0]);

        let yearly = item(120000, "2027-03", "yearly", false, "2027-03");
        assert_eq!(yearly.in_month(d("2027-03")), 120000);
        assert_eq!(yearly.in_month(d("2028-03")), 120000);
        assert_eq!(yearly.in_month(d("2027-04")), 0);
        assert_eq!(yearly.in_month(d("2026-03")), 0);

        // 1000.01 a year: 83.33 a month, March taking the rest.
        let spread = item(100001, "2027-03", "yearly", true, "2026-12");
        assert_eq!(spread.in_month(d("2026-11")), 0);
        assert_eq!(spread.in_month(d("2026-12")), 8333);
        assert_eq!(spread.in_month(d("2027-03")), 100001 - 8333 * 11);
        let year: i64 = (0..12)
            .map(|i| spread.in_month(d("2027-04") + Months::new(i)))
            .sum();
        assert_eq!(year, 100001);
    }

    #[test]
    fn plan_and_rollover() {
        let mut p = Plan {
            base: Some(50000),
            rollover_since: Some(d("2026-10")),
            ..Default::default()
        };
        p.overrides.insert(d("2026-12"), 80000);
        p.items
            .push(item(30000, "2026-12", "once", false, "2026-12"));
        assert_eq!(p.planned(d("2026-11")), Some(50000));
        assert_eq!(p.planned(d("2026-12")), Some(110000));

        // October: 100 left; November: 300 over. December starts 200 short.
        let spent = |m: NaiveDate| match m.month() {
            10 => 40000,
            11 => 80000,
            _ => 0,
        };
        assert_eq!(p.carried(d("2026-12"), spent), 10000 - 30000);
        // Nothing before rollover started.
        assert_eq!(p.carried(d("2026-10"), spent), 0);
        p.rollover_since = None;
        assert_eq!(p.carried(d("2026-12"), spent), 0);

        let nothing = Plan::default();
        assert_eq!(nothing.planned(d("2026-12")), None);
    }
}
