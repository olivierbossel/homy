//! Recurring charges: renewals, notice deadlines, true monthly cost and detection from bills.

pub mod tools;

use crate::error::{Error, Result};
use crate::invoices::double_option;
use crate::spaces::{self, Space, Viewer};
use crate::{money, new_id};
use chrono::{DateTime, Days, Months, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::BTreeMap;
use utoipa::ToSchema;
use uuid::Uuid;

pub const INTERVALS: [&str; 4] = ["week", "month", "quarter", "year"];
const STATUSES: [&str; 3] = ["active", "paused", "cancelled"];
/// How far ahead the summary looks for renewals and deadlines.
const HORIZON_DAYS: u64 = 30;

// ---------------------------------------------------------------- date & money maths

/// Billing periods per year for one unit of `interval`.
fn periods_per_year(interval: &str) -> i128 {
    match interval {
        "week" => 52,
        "month" => 12,
        "quarter" => 4,
        _ => 1,
    }
}

/// The `k`-th billing date after the anchor (k = 0 is the anchor itself).
/// Month-based steps are always computed from the anchor so month-end dates don't drift.
pub(crate) fn occurrence(
    anchor: NaiveDate,
    interval: &str,
    count: u32,
    k: u32,
) -> Option<NaiveDate> {
    match interval {
        "week" => anchor.checked_add_days(Days::new(7 * u64::from(count) * u64::from(k))),
        _ => {
            let unit = match interval {
                "month" => 1,
                "quarter" => 3,
                _ => 12,
            };
            anchor.checked_add_months(Months::new(unit * count * k))
        }
    }
}

/// Index of the first occurrence on or after `day`.
pub(crate) fn first_index_on_or_after(
    anchor: NaiveDate,
    interval: &str,
    count: u32,
    day: NaiveDate,
) -> u32 {
    if day <= anchor {
        return 0;
    }
    let days = (day - anchor).num_days() as u64;
    // Lower-bound estimate, then walk forward (at most a couple of steps).
    let approx_period_days = match interval {
        "week" => 7,
        "month" => 31,
        "quarter" => 92,
        _ => 366,
    } * u64::from(count);
    let mut k = (days / approx_period_days).saturating_sub(1) as u32;
    while occurrence(anchor, interval, count, k).is_some_and(|d| d < day) {
        k += 1;
    }
    k
}

/// The first billing date on or after `today`.
pub fn next_renewal(
    anchor: NaiveDate,
    interval: &str,
    count: u32,
    today: NaiveDate,
) -> Option<NaiveDate> {
    occurrence(
        anchor,
        interval,
        count,
        first_index_on_or_after(anchor, interval, count, today),
    )
}

/// The last day to cancel before a renewal: the first `renewal − notice` that is not in the past.
pub fn cancel_by(
    anchor: NaiveDate,
    interval: &str,
    count: u32,
    notice_days: u32,
    today: NaiveDate,
) -> Option<NaiveDate> {
    let start = today.checked_add_days(Days::new(u64::from(notice_days)))?;
    let r = next_renewal(anchor, interval, count, start)?;
    r.checked_sub_days(Days::new(u64::from(notice_days)))
}

/// Cost per month in minor units, rounded half up.
pub fn monthly_minor(amount_minor: i64, interval: &str, count: u32) -> i64 {
    let num = i128::from(amount_minor) * periods_per_year(interval);
    let den = 12 * i128::from(count.max(1));
    ((2 * num + den) / (2 * den)) as i64
}

/// Cost per year in minor units, rounded half up.
pub fn yearly_minor(amount_minor: i64, interval: &str, count: u32) -> i64 {
    let num = i128::from(amount_minor) * periods_per_year(interval);
    let den = i128::from(count.max(1));
    ((2 * num + den) / (2 * den)) as i64
}

// ---------------------------------------------------------------- types

#[derive(Debug, Clone, FromRow)]
struct Row {
    id: Uuid,
    name: String,
    amount_minor: i64,
    currency: String,
    interval: String,
    interval_count: i32,
    anchor_date: NaiveDate,
    status: String,
    notice_days: Option<i32>,
    ends_on: Option<NaiveDate>,
    category: String,
    category_id: Option<Uuid>,
    merchant_id: Option<Uuid>,
    url: String,
    notes: String,
    space_id: Uuid,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Subscription {
    pub id: Uuid,
    pub name: String,
    pub amount_minor: i64,
    pub currency: String,
    /// `week`, `month`, `quarter` or `year`.
    pub interval: String,
    pub interval_count: i32,
    pub anchor_date: NaiveDate,
    /// `active`, `paused` or `cancelled`.
    pub status: String,
    pub notice_days: Option<i32>,
    pub ends_on: Option<NaiveDate>,
    /// Free text from before categories; `category_id` replaces it.
    pub category: String,
    /// A Money category (the same as transactions and the budget).
    pub category_id: Option<Uuid>,
    /// The company it is paid to.
    pub merchant_id: Option<Uuid>,
    pub url: String,
    pub notes: String,
    /// Next billing date on or after the requested day (active subscriptions only).
    pub next_renewal: Option<NaiveDate>,
    /// Last day to cancel before a renewal, from `notice_days`.
    pub cancel_by: Option<NaiveDate>,
    pub monthly_minor: i64,
    /// The space it is in.
    pub space_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Row {
    fn into_api(self, today: NaiveDate) -> Subscription {
        let count = self.interval_count.max(1) as u32;
        let active = self.status == "active";
        let next = active
            .then(|| next_renewal(self.anchor_date, &self.interval, count, today))
            .flatten()
            .filter(|n| self.ends_on.is_none_or(|e| *n <= e));
        let cancel = match (next, self.notice_days) {
            (Some(_), Some(days)) => cancel_by(
                self.anchor_date,
                &self.interval,
                count,
                days.max(0) as u32,
                today,
            )
            .filter(|_| self.ends_on.is_none()),
            _ => None,
        };
        Subscription {
            monthly_minor: monthly_minor(self.amount_minor, &self.interval, count),
            next_renewal: next,
            cancel_by: cancel,
            id: self.id,
            space_id: self.space_id,
            name: self.name,
            amount_minor: self.amount_minor,
            currency: self.currency,
            interval: self.interval,
            interval_count: self.interval_count,
            anchor_date: self.anchor_date,
            status: self.status,
            notice_days: self.notice_days,
            ends_on: self.ends_on,
            category: self.category,
            category_id: self.category_id,
            merchant_id: self.merchant_id,
            url: self.url,
            notes: self.notes,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NewSubscription {
    pub name: String,
    pub amount_minor: i64,
    /// Defaults to the household currency.
    pub currency: Option<String>,
    /// `week`, `month` (default), `quarter` or `year`.
    pub interval: Option<String>,
    /// Every N intervals (default 1).
    pub interval_count: Option<i32>,
    /// A known billing date. Defaults to today.
    pub anchor_date: Option<NaiveDate>,
    pub status: Option<String>,
    pub notice_days: Option<i32>,
    pub ends_on: Option<NaiveDate>,
    #[serde(default)]
    pub category: String,
    pub category_id: Option<Uuid>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub notes: String,
    /// Defaults to where the member's new items go: their own space unless they chose Family.
    #[serde(default)]
    pub space: Option<Space>,
}

/// Partial update; `null` clears `notice_days` and `ends_on`.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateSubscription {
    pub name: Option<String>,
    pub amount_minor: Option<i64>,
    pub currency: Option<String>,
    pub interval: Option<String>,
    pub interval_count: Option<i32>,
    pub anchor_date: Option<NaiveDate>,
    pub status: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<i32>)]
    pub notice_days: Option<Option<i32>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<NaiveDate>)]
    pub ends_on: Option<Option<NaiveDate>>,
    pub category: Option<String>,
    /// `null` clears the category.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<Uuid>)]
    pub category_id: Option<Option<Uuid>>,
    pub url: Option<String>,
    pub notes: Option<String>,
    /// Move it to another space.
    pub space: Option<Space>,
}

#[derive(Debug, Default, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SubscriptionQuery {
    /// `current` (active and paused, default), `active`, `paused`, `cancelled` or `all`.
    pub status: Option<String>,
    /// The client's local date (defaults to today in UTC).
    pub today: Option<NaiveDate>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SubscriptionSummary {
    /// Monthly cost of active subscriptions per currency, in minor units.
    pub monthly_total: BTreeMap<String, i64>,
    /// Yearly cost of active subscriptions per currency, in minor units.
    pub yearly_total: BTreeMap<String, i64>,
    pub active_count: i64,
    /// Active subscriptions renewing in the next 30 days, soonest first.
    pub renewals: Vec<Subscription>,
    /// Active subscriptions whose cancel-by date falls in the next 30 days, soonest first.
    pub deadlines: Vec<Subscription>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SubscriptionSuggestion {
    pub name: String,
    /// Median amount, in minor units.
    pub amount_minor: i64,
    pub currency: String,
    pub interval: String,
    /// Latest bill date; use it as the anchor.
    pub anchor_date: NaiveDate,
    /// How many bills matched.
    pub occurrences: i64,
    /// Every payment was of this very amount, as subscriptions are; otherwise they only come close.
    pub same_amount: bool,
}

/// A suggestion the member doesn't want: the same payee isn't suggested to them again.
#[derive(Debug, Deserialize, ToSchema)]
pub struct IgnoreSuggestion {
    pub name: String,
    pub currency: String,
}

// ---------------------------------------------------------------- validation

fn clean_name(n: &str) -> Result<String> {
    let n = n.trim();
    if n.is_empty() || n.chars().count() > 200 {
        return Err(Error::validation("name must be 1–200 characters"));
    }
    Ok(n.to_string())
}

fn check_interval(i: &str) -> Result<()> {
    if !INTERVALS.contains(&i) {
        return Err(Error::validation(
            "interval must be week, month, quarter or year",
        ));
    }
    Ok(())
}

fn check_count(c: i32) -> Result<()> {
    if !(1..=52).contains(&c) {
        return Err(Error::validation("interval_count must be between 1 and 52"));
    }
    Ok(())
}

fn check_status(s: &str) -> Result<()> {
    if !STATUSES.contains(&s) {
        return Err(Error::validation(
            "status must be active, paused or cancelled",
        ));
    }
    Ok(())
}

fn check_notice(n: i32) -> Result<()> {
    if !(0..=730).contains(&n) {
        return Err(Error::validation("notice_days must be between 0 and 730"));
    }
    Ok(())
}

fn check_amount(a: i64) -> Result<()> {
    if a < 0 {
        return Err(Error::validation("amount cannot be negative"));
    }
    Ok(())
}

// ---------------------------------------------------------------- queries

const COLUMNS: &str = "id, name, amount_minor, currency, interval, interval_count, anchor_date, status, \
     notice_days, ends_on, category, category_id, merchant_id, url, notes, space_id, created_at, \
     updated_at";

async fn row(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Row> {
    sqlx::query_as::<_, Row>(&format!(
        "SELECT {COLUMNS} FROM subscriptions WHERE id = $1 AND household_id = $2 AND {}",
        Viewer::sql("space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("subscription"))
}

pub async fn get(db: &PgPool, v: &Viewer, id: Uuid, today: NaiveDate) -> Result<Subscription> {
    Ok(row(db, v, id).await?.into_api(today))
}

pub async fn create(
    db: &PgPool,
    v: &Viewer,
    input: NewSubscription,
    today: NaiveDate,
) -> Result<Subscription> {
    let household_id = v.household_id;
    let space = v.resolve_new(db, input.space).await?;
    let name = clean_name(&input.name)?;
    check_amount(input.amount_minor)?;
    let interval = input.interval.unwrap_or_else(|| "month".into());
    check_interval(&interval)?;
    let count = input.interval_count.unwrap_or(1);
    check_count(count)?;
    let status = input.status.unwrap_or_else(|| "active".into());
    check_status(&status)?;
    if let Some(n) = input.notice_days {
        check_notice(n)?;
    }
    let currency = match &input.currency {
        Some(c) => money::currency(c)?,
        None => {
            let (c,): (String,) = sqlx::query_as("SELECT currency FROM households WHERE id = $1")
                .bind(household_id)
                .fetch_one(db)
                .await?;
            c
        }
    };
    if let Some(c) = input.category_id {
        crate::accounts::check_category(db, household_id, c).await?;
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO subscriptions (id, household_id, name, amount_minor, currency, interval,
            interval_count, anchor_date, status, notice_days, ends_on, category, url, notes, created_by,
            category_id, space_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)",
    )
    .bind(id)
    .bind(household_id)
    .bind(name)
    .bind(input.amount_minor)
    .bind(currency)
    .bind(interval)
    .bind(count)
    .bind(input.anchor_date.unwrap_or(today))
    .bind(status)
    .bind(input.notice_days)
    .bind(input.ends_on)
    .bind(input.category.trim())
    .bind(input.url.trim())
    .bind(input.notes.trim())
    .bind(v.user_id)
    .bind(input.category_id)
    .bind(space)
    .execute(db)
    .await?;
    crate::apps::money::merchants::after_change(db, household_id).await;
    get(db, v, id, today).await
}

pub async fn list(db: &PgPool, v: &Viewer, q: SubscriptionQuery) -> Result<Vec<Subscription>> {
    let today = q.today.unwrap_or_else(|| Utc::now().date_naive());
    let status = q.status.unwrap_or_else(|| "current".into());
    let filter = match status.as_str() {
        "all" => "TRUE",
        "current" => "status <> 'cancelled'",
        s => {
            check_status(s)?;
            "status = $2"
        }
    };
    let rows = sqlx::query_as::<_, Row>(&format!(
        "SELECT {COLUMNS} FROM subscriptions WHERE household_id = $1 AND {filter} AND $2::text IS NOT NULL
           AND {}
         ORDER BY lower(name)",
        Viewer::sql("space_id", 3)
    ))
    .bind(v.household_id)
    .bind(&status)
    .bind(v.bind_list())
    .fetch_all(db)
    .await?;
    let mut items: Vec<_> = rows.into_iter().map(|r| r.into_api(today)).collect();
    // Active first by next renewal, then paused, then cancelled.
    items.sort_by_key(|s| {
        (
            STATUSES.iter().position(|x| *x == s.status),
            s.next_renewal.is_none(),
            s.next_renewal,
        )
    });
    Ok(items)
}

pub async fn update(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: UpdateSubscription,
    today: NaiveDate,
) -> Result<Subscription> {
    let household_id = v.household_id;
    let cur = row(db, v, id).await?;
    v.require_edit(cur.space_id)?;
    if let Some(space) = input.space {
        spaces::move_item(db, v, "subscriptions", id, space).await?;
    }
    let name = input.name.as_deref().map(clean_name).transpose()?;
    if let Some(a) = input.amount_minor {
        check_amount(a)?;
    }
    if let Some(i) = &input.interval {
        check_interval(i)?;
    }
    if let Some(c) = input.interval_count {
        check_count(c)?;
    }
    if let Some(s) = &input.status {
        check_status(s)?;
    }
    if let Some(Some(n)) = input.notice_days {
        check_notice(n)?;
    }
    if let Some(Some(c)) = input.category_id {
        crate::accounts::check_category(db, household_id, c).await?;
    }
    let currency = input.currency.as_deref().map(money::currency).transpose()?;
    sqlx::query(
        "UPDATE subscriptions SET
            name = coalesce($3, name),
            merchant_id = CASE WHEN $3 IS DISTINCT FROM name AND $3 IS NOT NULL THEN NULL
                               ELSE merchant_id END,
            amount_minor = coalesce($4, amount_minor),
            currency = coalesce($5, currency),
            interval = coalesce($6, interval),
            interval_count = coalesce($7, interval_count),
            anchor_date = coalesce($8, anchor_date),
            status = coalesce($9, status),
            notice_days = CASE WHEN $10 THEN $11 ELSE notice_days END,
            ends_on = CASE WHEN $12 THEN $13 ELSE ends_on END,
            category = coalesce($14, category),
            url = coalesce($15, url),
            notes = coalesce($16, notes),
            category_id = CASE WHEN $17 THEN $18 ELSE category_id END
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .bind(name)
    .bind(input.amount_minor)
    .bind(currency)
    .bind(input.interval)
    .bind(input.interval_count)
    .bind(input.anchor_date)
    .bind(input.status)
    .bind(input.notice_days.is_some())
    .bind(input.notice_days.flatten())
    .bind(input.ends_on.is_some())
    .bind(input.ends_on.flatten())
    .bind(input.category.map(|s| s.trim().to_string()))
    .bind(input.url.map(|s| s.trim().to_string()))
    .bind(input.notes.map(|s| s.trim().to_string()))
    .bind(input.category_id.is_some())
    .bind(input.category_id.flatten())
    .execute(db)
    .await?;
    crate::apps::money::merchants::after_change(db, household_id).await;
    get(db, v, id, today).await
}

pub async fn delete(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    let cur = row(db, v, id).await?;
    v.require_edit(cur.space_id)?;
    let r = sqlx::query("DELETE FROM subscriptions WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(v.household_id)
        .execute(db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("subscription"));
    }
    Ok(())
}

/// Cost and renewals, over the subscriptions the viewer sees.
pub async fn summary(db: &PgPool, v: &Viewer, today: NaiveDate) -> Result<SubscriptionSummary> {
    let active = list(
        db,
        v,
        SubscriptionQuery {
            status: Some("active".into()),
            today: Some(today),
        },
    )
    .await?;
    let horizon = today
        .checked_add_days(Days::new(HORIZON_DAYS))
        .unwrap_or(today);
    let mut monthly_total = BTreeMap::new();
    let mut yearly_total = BTreeMap::new();
    for s in &active {
        *monthly_total.entry(s.currency.clone()).or_insert(0) += s.monthly_minor;
        *yearly_total.entry(s.currency.clone()).or_insert(0) +=
            yearly_minor(s.amount_minor, &s.interval, s.interval_count.max(1) as u32);
    }
    let renewals: Vec<_> = active
        .iter()
        .filter(|s| s.next_renewal.is_some_and(|d| d <= horizon))
        .cloned()
        .collect();
    let mut deadlines: Vec<_> = active
        .iter()
        .filter(|s| s.cancel_by.is_some_and(|d| d <= horizon))
        .cloned()
        .collect();
    deadlines.sort_by_key(|s| s.cancel_by);
    Ok(SubscriptionSummary {
        monthly_total,
        yearly_total,
        active_count: active.len() as i64,
        renewals,
        deadlines,
    })
}

// ---------------------------------------------------------------- detection

#[derive(FromRow)]
struct BillRow {
    src: String,
    payee: String,
    amount_minor: i64,
    currency: String,
    day: NaiveDate,
}

fn median(v: &mut [i64]) -> i64 {
    v.sort_unstable();
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2
    }
}

fn classify_gap(days: i64) -> Option<&'static str> {
    match days {
        6..=8 => Some("week"),
        26..=35 => Some("month"),
        85..=95 => Some("quarter"),
        350..=380 => Some("year"),
        _ => None,
    }
}

/// Untracked payees whose bills or bank charges (of the accounts the viewer sees) recur at a
/// regular interval with stable amounts, but for those the member ignored.
pub async fn suggestions(
    db: &PgPool,
    v: &Viewer,
    today: NaiveDate,
) -> Result<Vec<SubscriptionSuggestion>> {
    let household_id = v.household_id;
    let since = today.checked_sub_months(Months::new(18)).unwrap_or(today);
    let bills = sqlx::query_as::<_, BillRow>(&format!(
        "WITH charges AS (
           SELECT 'invoice' AS src, trim(payee) AS payee, amount_minor, currency,
                  coalesce(issue_date, due_date, created_at::date) AS day
           FROM invoices WHERE household_id = $1 AND status <> 'cancelled' AND {}
           UNION ALL
           SELECT 'transaction', trim(coalesce(nullif(payee, ''), description)), -amount_minor,
                  currency, booked_on
           FROM transactions
           WHERE household_id = $1 AND amount_minor < 0 AND transfer_id IS NULL AND {}
         )
         SELECT c.src, c.payee, c.amount_minor, c.currency, c.day FROM charges c
         WHERE c.day >= $2 AND c.payee <> ''
           AND NOT EXISTS (
             SELECT 1 FROM subscriptions s
             WHERE s.household_id = $1 AND s.status <> 'cancelled' AND {}
               AND (lower(s.name) = lower(c.payee)
                    OR lower(c.payee) LIKE lower(s.name) || '%'
                    OR similarity(s.name, c.payee) > 0.5))
         ORDER BY lower(c.payee), c.currency, c.src, c.day",
        Viewer::sql("space_id", 3),
        crate::accounts::visible_accounts(3),
        Viewer::sql("s.space_id", 3)
    ))
    .bind(household_id)
    .bind(since)
    .bind(v.bind_list())
    .fetch_all(db)
    .await?;

    let ignored: Vec<(String, String)> = match v.user_id {
        Some(user) => {
            sqlx::query_as(
                "SELECT payee, currency FROM ignored_suggestions
                 WHERE household_id = $1 AND user_id = $2",
            )
            .bind(household_id)
            .bind(user)
            .fetch_all(db)
            .await?
        }
        None => vec![],
    };
    let mut seen: std::collections::HashSet<(String, String)> = ignored.into_iter().collect();

    // Bills and their bank payments are analysed separately so their dates don't interleave.
    let mut groups: BTreeMap<(String, String, String), Vec<BillRow>> = BTreeMap::new();
    for b in bills {
        groups
            .entry((b.payee.to_lowercase(), b.currency.clone(), b.src.clone()))
            .or_default()
            .push(b);
    }
    let mut out = Vec::new();
    for ((key, currency, _), bills) in groups {
        if seen.contains(&(key.clone(), currency.clone())) {
            continue;
        }
        if bills.len() < 2 {
            continue;
        }
        let mut gaps: Vec<i64> = bills
            .windows(2)
            .map(|w| (w[1].day - w[0].day).num_days())
            .collect();
        let Some(interval) = classify_gap(median(&mut gaps)) else {
            continue;
        };
        let mut amounts: Vec<i64> = bills.iter().map(|b| b.amount_minor).collect();
        let mid = median(&mut amounts);
        let stable = amounts.iter().all(|a| (a - mid).abs() * 100 <= mid * 15);
        if !stable || mid == 0 {
            continue;
        }
        let last = bills.last().expect("non-empty");
        seen.insert((key, currency.clone()));
        out.push(SubscriptionSuggestion {
            name: last.payee.clone(),
            amount_minor: mid,
            currency,
            interval: interval.into(),
            anchor_date: last.day,
            occurrences: bills.len() as i64,
            same_amount: amounts.iter().all(|a| *a == mid),
        });
    }
    out.sort_by(|a, b| b.occurrences.cmp(&a.occurrences).then(a.name.cmp(&b.name)));
    Ok(out)
}

/// Never suggest this payee to the member again.
pub async fn ignore(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    input: IgnoreSuggestion,
) -> Result<()> {
    let payee = clean_name(&input.name)?.to_lowercase();
    let currency = crate::money::currency(&input.currency)?;
    sqlx::query(
        "INSERT INTO ignored_suggestions (household_id, user_id, payee, currency)
         VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(payee)
    .bind(currency)
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn monthly_next_renewal() {
        assert_eq!(
            next_renewal(d("2026-01-15"), "month", 1, d("2026-12-22")),
            Some(d("2027-01-15"))
        );
        assert_eq!(
            next_renewal(d("2026-01-15"), "month", 1, d("2026-12-15")),
            Some(d("2026-12-15"))
        );
        assert_eq!(
            next_renewal(d("2027-03-01"), "month", 1, d("2026-12-22")),
            Some(d("2027-03-01"))
        );
    }

    #[test]
    fn month_end_anchor_clamps_without_drift() {
        assert_eq!(
            next_renewal(d("2026-01-31"), "month", 1, d("2026-02-10")),
            Some(d("2026-02-28"))
        );
        assert_eq!(
            next_renewal(d("2026-01-31"), "month", 1, d("2026-03-01")),
            Some(d("2026-03-31"))
        );
    }

    #[test]
    fn other_intervals() {
        assert_eq!(
            next_renewal(d("2026-12-01"), "week", 2, d("2026-12-22")),
            Some(d("2026-12-29"))
        );
        assert_eq!(
            next_renewal(d("2025-03-01"), "year", 1, d("2026-12-22")),
            Some(d("2027-03-01"))
        );
        assert_eq!(
            next_renewal(d("2026-01-10"), "quarter", 1, d("2026-12-22")),
            Some(d("2027-01-10"))
        );
        assert_eq!(
            next_renewal(d("2020-02-29"), "year", 1, d("2026-12-22")),
            Some(d("2027-02-28"))
        );
    }

    #[test]
    fn notice_deadline() {
        assert_eq!(
            cancel_by(d("2026-03-01"), "year", 1, 30, d("2026-12-22")),
            Some(d("2027-01-30"))
        );
        // Deadline for the March renewal has passed: next one is a year later.
        assert_eq!(
            cancel_by(d("2026-03-01"), "year", 1, 90, d("2026-12-22")),
            Some(d("2027-12-02"))
        );
    }

    #[test]
    fn monthly_cost() {
        assert_eq!(monthly_minor(1200, "month", 1), 1200);
        assert_eq!(monthly_minor(12000, "year", 1), 1000);
        assert_eq!(monthly_minor(1000, "week", 1), 4333);
        assert_eq!(monthly_minor(3000, "quarter", 1), 1000);
        assert_eq!(monthly_minor(2000, "month", 2), 1000);
        assert_eq!(yearly_minor(1000, "week", 1), 52000);
    }

    #[test]
    fn gaps() {
        assert_eq!(classify_gap(30), Some("month"));
        assert_eq!(classify_gap(91), Some("quarter"));
        assert_eq!(classify_gap(60), None);
    }
}
