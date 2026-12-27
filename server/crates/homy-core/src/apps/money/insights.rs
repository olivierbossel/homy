//! Money insights, from what the member sees:
//! - where each account is heading until the end of the month (forecast);
//! - what stands out: unusual spending, new or dearer recurring charges, double charges, large
//!   payments, a balance about to go too low (alerts);
//! - the month just ended (review).
//!
//! Alerts and reviews go to the member's linked chats once each, when they want them.

use crate::app_settings::{self, AppSettings};
use crate::apps::AppId;
use crate::apps::accounts::{self, Account, visible_accounts};
use crate::apps::budget;
use crate::apps::subscriptions::{self, SubscriptionQuery};
use crate::channels::Apis;
use crate::error::{Error, Result};
use crate::spaces::Viewer;
use crate::{digests, members, money};
use chrono::{DateTime, Datelike, Days, Months, NaiveDate, Timelike, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::{HashMap, HashSet};
use utoipa::ToSchema;
use uuid::Uuid;

// ---------------------------------------------------------------- settings

/// A member's Money settings: which alerts they want, and what goes to their chats.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct MoneySettings {
    /// A category well above its usual monthly spending.
    pub category_spike: bool,
    /// A company charging every month, not yet in Recurring.
    pub new_recurring: bool,
    /// A recurring charge that went up.
    pub price_increase: bool,
    /// The same amount to the same company twice within a few days.
    pub double_charge: bool,
    /// A payment of at least `large_minor`.
    pub large_transaction: bool,
    /// An account below, or heading below, its warning balance.
    pub low_balance: bool,
    /// What counts as a large payment, in minor units of its account's currency.
    pub large_minor: i64,
    /// Send new alerts to the member's linked chats.
    pub push_alerts: bool,
    /// Send a review of the month to the member's linked chats when it ends.
    pub monthly_review: bool,
}

impl Default for MoneySettings {
    fn default() -> Self {
        Self {
            category_spike: true,
            new_recurring: true,
            price_increase: true,
            double_charge: true,
            large_transaction: true,
            low_balance: true,
            large_minor: 100_000,
            push_alerts: true,
            monthly_review: true,
        }
    }
}

impl AppSettings for MoneySettings {
    const APP: AppId = AppId::Money;
    fn validate(&self) -> Result<()> {
        if self.large_minor <= 0 {
            return Err(Error::validation("large_minor must be positive"));
        }
        Ok(())
    }
}

pub async fn settings(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<MoneySettings> {
    app_settings::member(db, household_id, user_id).await
}

pub async fn set_settings(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    s: MoneySettings,
) -> Result<MoneySettings> {
    app_settings::set_member(db, household_id, user_id, &s).await?;
    Ok(s)
}

async fn household_currency(db: &PgPool, household_id: Uuid) -> Result<String> {
    Ok(
        sqlx::query_scalar("SELECT currency FROM households WHERE id = $1")
            .bind(household_id)
            .fetch_one(db)
            .await?,
    )
}

fn month_start(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}

fn month_end(d: NaiveDate) -> NaiveDate {
    month_start(d)
        .checked_add_months(Months::new(1))
        .and_then(|n| n.pred_opt())
        .unwrap_or(d)
}

/// `day` of the month of `month`, or its last day when the month is shorter.
fn day_in(month: NaiveDate, day: u32) -> NaiveDate {
    let end = month_end(month);
    month_start(month)
        .with_day(day.clamp(1, end.day()))
        .unwrap_or(end)
}

// ---------------------------------------------------------------- forecast

/// Something expected to move money before the forecast ends.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ForecastEvent {
    pub on: NaiveDate,
    /// `bill` (an open bill), `subscription` (a renewal), `income` or `regular` (a payment that
    /// comes back every month, like the salary or the rent).
    pub kind: String,
    pub label: String,
    /// Signed: negative for money leaving the account.
    pub amount_minor: i64,
    pub invoice_id: Option<Uuid>,
    pub subscription_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AccountForecast {
    pub account_id: Uuid,
    pub name: String,
    pub currency: String,
    /// The latest balance the bank stated, and its day.
    pub balance_minor: i64,
    pub balance_as_of: NaiveDate,
    /// That balance with the movements booked since: where the account stands today.
    pub start_minor: i64,
    /// The lowest point until the end, and its day.
    pub low_minor: i64,
    pub low_on: NaiveDate,
    pub end_minor: i64,
    /// The member's warning balance for the account.
    pub low_balance_minor: Option<i64>,
    /// The forecast goes below the warning balance.
    pub below: bool,
    pub events: Vec<ForecastEvent>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Forecast {
    pub today: NaiveDate,
    /// The end of the month, or of the next one in the last week of a month.
    pub until: NaiveDate,
    /// Accounts with a stated balance; the others can't be forecast.
    pub accounts: Vec<AccountForecast>,
}

/// How far the forecast looks: the end of the month, or of the next one in its last week.
pub fn horizon(today: NaiveDate) -> NaiveDate {
    let end = month_end(today);
    if (end - today).num_days() < 7 {
        month_end(end + Days::new(1))
    } else {
        end
    }
}

const FORECAST_KINDS: &[&str] = &["checking", "savings", "credit_card", "cash"];

#[derive(FromRow)]
struct OpenBill {
    id: Uuid,
    payee: String,
    amount_minor: i64,
    currency: String,
    due_date: NaiveDate,
    merchant_id: Option<Uuid>,
}

#[derive(FromRow)]
struct Regular {
    account_id: Uuid,
    label: String,
    merchant_id: Option<Uuid>,
    amount: i64,
    day: i32,
    this_month: bool,
}

pub async fn forecast(db: &PgPool, v: &Viewer, today: NaiveDate) -> Result<Forecast> {
    let hid = v.household_id;
    let until = horizon(today);
    let accs: Vec<Account> = accounts::list_accounts(db, v)
        .await?
        .into_iter()
        .filter(|a| {
            !a.archived && a.balance_minor.is_some() && FORECAST_KINDS.contains(&a.kind.as_str())
        })
        .collect();
    if accs.is_empty() {
        return Ok(Forecast {
            today,
            until,
            accounts: vec![],
        });
    }
    let ids: Vec<Uuid> = accs.iter().map(|a| a.id).collect();
    let currency_of: HashMap<Uuid, &str> =
        accs.iter().map(|a| (a.id, a.currency.as_str())).collect();

    // Where each company is usually paid from, and the account most payments leave.
    let by_merchant: HashMap<Uuid, Uuid> = sqlx::query_as::<_, (Uuid, Uuid)>(
        "SELECT DISTINCT ON (merchant_id) merchant_id, account_id FROM transactions
         WHERE household_id = $1 AND account_id = ANY($2) AND merchant_id IS NOT NULL
           AND amount_minor < 0
         ORDER BY merchant_id, booked_on DESC",
    )
    .bind(hid)
    .bind(&ids)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let busiest: Vec<Uuid> = sqlx::query_scalar(
        "SELECT account_id FROM transactions
         WHERE household_id = $1 AND account_id = ANY($2) AND amount_minor < 0 AND booked_on >= $3
         GROUP BY account_id ORDER BY count(*) DESC",
    )
    .bind(hid)
    .bind(&ids)
    .bind(today - Days::new(90))
    .fetch_all(db)
    .await?;
    let pick = |merchant: Option<Uuid>, currency: &str| -> Option<Uuid> {
        merchant
            .and_then(|m| by_merchant.get(&m).copied())
            .filter(|a| currency_of.get(a) == Some(&currency))
            .or_else(|| {
                busiest
                    .iter()
                    .chain(ids.iter())
                    .copied()
                    .find(|a| currency_of.get(a) == Some(&currency))
            })
    };
    let mut events: HashMap<Uuid, Vec<ForecastEvent>> = HashMap::new();

    let bills = sqlx::query_as::<_, OpenBill>(&format!(
        "SELECT id, payee, amount_minor, currency, due_date, merchant_id FROM invoices
         WHERE household_id = $1 AND status = 'open' AND due_date IS NOT NULL AND due_date <= $2
           AND {}",
        Viewer::sql("space_id", 3)
    ))
    .bind(hid)
    .bind(until)
    .bind(v.bind_list())
    .fetch_all(db)
    .await?;
    for b in &bills {
        if let Some(acc) = pick(b.merchant_id, &b.currency) {
            events.entry(acc).or_default().push(ForecastEvent {
                on: b.due_date.max(today),
                kind: "bill".into(),
                label: b.payee.clone(),
                amount_minor: -b.amount_minor,
                invoice_id: Some(b.id),
                subscription_id: None,
            });
        }
    }
    let billed: HashSet<Uuid> = bills.iter().filter_map(|b| b.merchant_id).collect();

    let subs = subscriptions::list(
        db,
        v,
        SubscriptionQuery {
            status: Some("active".into()),
            today: Some(today),
        },
    )
    .await?;
    for s in &subs {
        // An open bill of the same company already stands for the charge.
        if s.merchant_id.is_some_and(|m| billed.contains(&m)) {
            continue;
        }
        let Some(acc) = pick(s.merchant_id, &s.currency) else {
            continue;
        };
        let count = s.interval_count.max(1) as u32;
        let mut from = today + Days::new(1);
        while let Some(d) = subscriptions::next_renewal(s.anchor_date, &s.interval, count, from) {
            if d > until || s.ends_on.is_some_and(|e| d > e) {
                break;
            }
            events.entry(acc).or_default().push(ForecastEvent {
                on: d,
                kind: "subscription".into(),
                label: s.name.clone(),
                amount_minor: -s.amount_minor,
                invoice_id: None,
                subscription_id: Some(s.id),
            });
            from = d + Days::new(1);
        }
    }
    let subscribed: HashSet<Uuid> = subs.iter().filter_map(|s| s.merchant_id).collect();

    // Payments that came in at least two of the last three months, with a steady amount: the
    // salary, the rent, standing orders.
    let this_month = month_start(today);
    let regular = sqlx::query_as::<_, Regular>(
        "SELECT t.account_id, min(coalesce(m.name, t.payee)) AS label,
                (array_agg(t.merchant_id))[1] AS merchant_id,
                (percentile_cont(0.5) WITHIN GROUP (ORDER BY t.amount_minor)
                    FILTER (WHERE t.booked_on < $4))::bigint AS amount,
                (percentile_cont(0.5) WITHIN GROUP (ORDER BY extract(day FROM t.booked_on))
                    FILTER (WHERE t.booked_on < $4))::int AS day,
                bool_or(t.booked_on >= $4) AS this_month
         FROM transactions t LEFT JOIN merchants m ON m.id = t.merchant_id
         WHERE t.household_id = $1 AND t.account_id = ANY($2) AND t.transfer_id IS NULL
           AND t.booked_on >= $3 AND abs(t.amount_minor) >= 5000
           AND coalesce(t.merchant_id::text, nullif(lower(t.payee), '')) IS NOT NULL
         GROUP BY t.account_id, coalesce(t.merchant_id::text, lower(t.payee)), t.amount_minor > 0
         HAVING count(DISTINCT date_trunc('month', t.booked_on)) FILTER (WHERE t.booked_on < $4) >= 2
            AND count(*) FILTER (WHERE t.booked_on < $4)
                <= count(DISTINCT date_trunc('month', t.booked_on)) FILTER (WHERE t.booked_on < $4)
            AND min(abs(t.amount_minor)) FILTER (WHERE t.booked_on < $4) * 125
                >= max(abs(t.amount_minor)) FILTER (WHERE t.booked_on < $4) * 100",
    )
    .bind(hid)
    .bind(&ids)
    .bind(this_month - Months::new(3))
    .bind(this_month)
    .fetch_all(db)
    .await?;
    for r in regular {
        if r.merchant_id
            .is_some_and(|m| subscribed.contains(&m) || billed.contains(&m))
        {
            continue;
        }
        let day = r.day.max(1) as u32;
        let mut month = this_month;
        while month <= until {
            let on = day_in(month, day);
            let done = month == this_month && r.this_month;
            if !done && on >= today && on <= until {
                events.entry(r.account_id).or_default().push(ForecastEvent {
                    on,
                    kind: if r.amount > 0 { "income" } else { "regular" }.into(),
                    label: r.label.clone(),
                    amount_minor: r.amount,
                    invoice_id: None,
                    subscription_id: None,
                });
            }
            month = month + Months::new(1);
        }
    }

    let accounts = accs
        .into_iter()
        .map(|a| {
            let balance = a.balance_minor.unwrap_or(0);
            let start = balance + a.since_balance_minor;
            let mut evs = events.remove(&a.id).unwrap_or_default();
            evs.sort_by_key(|e| (e.on, e.amount_minor));
            let (mut low, mut low_on, mut running) = (start, today, start);
            for e in &evs {
                running += e.amount_minor;
                if running < low {
                    low = running;
                    low_on = e.on;
                }
            }
            AccountForecast {
                account_id: a.id,
                name: a.name,
                currency: a.currency,
                balance_minor: balance,
                balance_as_of: a.balance_as_of.unwrap_or(today),
                start_minor: start,
                low_minor: low,
                low_on,
                end_minor: running,
                low_balance_minor: a.low_balance_minor,
                below: a.low_balance_minor.is_some_and(|t| low < t),
                events: evs,
            }
        })
        .collect();
    Ok(Forecast {
        today,
        until,
        accounts,
    })
}

// ---------------------------------------------------------------- alerts

pub const SPIKE: &str = "category_spike";
pub const NEW_RECURRING: &str = "new_recurring";
pub const PRICE: &str = "price_increase";
pub const DOUBLE: &str = "double_charge";
pub const LARGE: &str = "large_transaction";
pub const LOW: &str = "low_balance";

/// Something in the member's money worth a look.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Alert {
    /// Stable id: the same alert keeps it, so it is sent once and stays dismissed.
    pub key: String,
    /// `category_spike`, `new_recurring`, `price_increase`, `double_charge`,
    /// `large_transaction` or `low_balance`.
    pub kind: String,
    pub on: NaiveDate,
    /// The category, company, payee or account it is about.
    pub label: String,
    /// Spent this month (spike), the charge (recurring, price, double, large), or the lowest
    /// forecast balance (low balance).
    pub amount_minor: i64,
    /// The usual monthly spending (spike), the previous charge (price), or the warning balance
    /// (low balance).
    pub previous_minor: Option<i64>,
    pub currency: String,
    pub account_id: Option<Uuid>,
    pub transaction_id: Option<Uuid>,
    pub merchant_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub subscription_id: Option<Uuid>,
}

impl Alert {
    fn new(key: String, kind: &str, on: NaiveDate, label: String, amount: i64, cur: &str) -> Self {
        Alert {
            key,
            kind: kind.into(),
            on,
            label,
            amount_minor: amount,
            previous_minor: None,
            currency: cur.into(),
            account_id: None,
            transaction_id: None,
            merchant_id: None,
            category_id: None,
            subscription_id: None,
        }
    }
}

#[derive(FromRow)]
struct Spike {
    category_id: Uuid,
    name: String,
    now: i64,
    usual: i64,
}

#[derive(FromRow)]
struct Recurring {
    merchant_id: Uuid,
    name: String,
    currency: String,
    lo: i64,
    hi: i64,
    latest: i64,
    last: NaiveDate,
    months: i64,
    n: i64,
}

#[derive(FromRow)]
struct Raised {
    merchant_id: Uuid,
    name: String,
    currency: String,
    tx: Uuid,
    latest: i64,
    previous: Option<i64>,
    last: NaiveDate,
    before: Option<NaiveDate>,
    months: i64,
    n: i64,
    sub: Option<Uuid>,
}

#[derive(FromRow)]
struct Payment {
    id: Uuid,
    account_id: Uuid,
    label: String,
    amount: i64,
    currency: String,
    booked_on: NaiveDate,
    merchant_id: Option<Uuid>,
}

/// The member's alerts, newest first, without the ones they dismissed or turned off.
pub async fn alerts(
    db: &PgPool,
    v: &Viewer,
    today: NaiveDate,
    s: &MoneySettings,
) -> Result<Vec<Alert>> {
    let hid = v.household_id;
    let mut out = Vec::new();

    if s.category_spike {
        let cur = household_currency(db, hid).await?;
        let start = month_start(today);
        let rows = sqlx::query_as::<_, Spike>(&format!(
            "SELECT t.category_id, c.name,
                    coalesce(-sum(t.amount_minor) FILTER (WHERE t.booked_on >= $3), 0)::bigint AS now,
                    (coalesce(-sum(t.amount_minor) FILTER (WHERE t.booked_on < $3), 0) / 3)::bigint
                        AS usual
             FROM transactions t JOIN categories c ON c.id = t.category_id AND c.kind = 'expense'
             WHERE t.household_id = $1 AND t.{} AND t.transfer_id IS NULL AND t.currency = $5
               AND t.booked_on >= $4 AND t.booked_on <= $6
             GROUP BY t.category_id, c.name",
            visible_accounts(2)
        ))
        .bind(hid)
        .bind(v.bind_list())
        .bind(start)
        .bind(start - Months::new(3))
        .bind(&cur)
        .bind(today)
        .fetch_all(db)
        .await?;
        for r in rows {
            if r.usual > 0 && r.now * 2 > r.usual * 3 && r.now - r.usual >= 5_000 {
                let mut a = Alert::new(
                    format!("spike:{}:{}", r.category_id, start.format("%Y-%m")),
                    SPIKE,
                    today,
                    r.name,
                    r.now,
                    &cur,
                );
                a.previous_minor = Some(r.usual);
                a.category_id = Some(r.category_id);
                out.push(a);
            }
        }
    }

    if s.new_recurring {
        let rows = sqlx::query_as::<_, Recurring>(&format!(
            "SELECT t.merchant_id, m.name, t.currency,
                    min(-t.amount_minor) AS lo, max(-t.amount_minor) AS hi,
                    (array_agg(-t.amount_minor ORDER BY t.booked_on DESC))[1] AS latest,
                    max(t.booked_on) AS last,
                    count(DISTINCT date_trunc('month', t.booked_on)) AS months, count(*) AS n
             FROM transactions t JOIN merchants m ON m.id = t.merchant_id
             WHERE t.household_id = $1 AND t.{} AND t.amount_minor < 0 AND t.transfer_id IS NULL
               AND NOT EXISTS (SELECT 1 FROM subscriptions s
                               WHERE s.merchant_id = t.merchant_id AND s.status <> 'cancelled')
             GROUP BY t.merchant_id, m.name, t.currency
             HAVING min(t.booked_on) >= $3 AND max(t.booked_on) >= $4",
            visible_accounts(2)
        ))
        .bind(hid)
        .bind(v.bind_list())
        .bind(today - Days::new(100))
        .bind(today - Days::new(40))
        .fetch_all(db)
        .await?;
        for r in rows {
            if r.months >= 2 && r.n == r.months && r.hi * 100 <= r.lo * 115 {
                let mut a = Alert::new(
                    format!("recurring:{}", r.merchant_id),
                    NEW_RECURRING,
                    r.last,
                    r.name,
                    r.latest,
                    &r.currency,
                );
                a.merchant_id = Some(r.merchant_id);
                out.push(a);
            }
        }
    }

    if s.price_increase {
        let rows = sqlx::query_as::<_, Raised>(&format!(
            "SELECT t.merchant_id, m.name, t.currency,
                    (array_agg(t.id ORDER BY t.booked_on DESC, t.created_at DESC))[1] AS tx,
                    (array_agg(-t.amount_minor ORDER BY t.booked_on DESC, t.created_at DESC))[1]
                        AS latest,
                    (array_agg(-t.amount_minor ORDER BY t.booked_on DESC, t.created_at DESC))[2]
                        AS previous,
                    max(t.booked_on) AS last,
                    (array_agg(t.booked_on ORDER BY t.booked_on DESC, t.created_at DESC))[2]
                        AS before,
                    count(DISTINCT date_trunc('month', t.booked_on)) AS months, count(*) AS n,
                    (SELECT s.id FROM subscriptions s
                     WHERE s.merchant_id = t.merchant_id AND s.status = 'active' LIMIT 1) AS sub
             FROM transactions t JOIN merchants m ON m.id = t.merchant_id
             WHERE t.household_id = $1 AND t.{} AND t.amount_minor < 0 AND t.transfer_id IS NULL
               AND t.booked_on >= $3
             GROUP BY t.merchant_id, m.name, t.currency",
            visible_accounts(2)
        ))
        .bind(hid)
        .bind(v.bind_list())
        .bind(today - Days::new(200))
        .fetch_all(db)
        .await?;
        for r in rows {
            let (Some(prev), Some(before)) = (r.previous, r.before) else {
                continue;
            };
            let regular = r.sub.is_some() || (r.months >= 3 && r.n == r.months);
            if regular
                && r.last >= today - Days::new(45)
                && (r.last - before).num_days() >= 20
                && prev > 0
                && r.latest * 100 > prev * 102
                && r.latest - prev >= 50
            {
                let mut a = Alert::new(
                    format!("price:{}:{}", r.merchant_id, r.tx),
                    PRICE,
                    r.last,
                    r.name,
                    r.latest,
                    &r.currency,
                );
                a.previous_minor = Some(prev);
                a.merchant_id = Some(r.merchant_id);
                a.transaction_id = Some(r.tx);
                a.subscription_id = r.sub;
                out.push(a);
            }
        }
    }

    if s.double_charge {
        let rows = sqlx::query_as::<_, Payment>(&format!(
            "SELECT DISTINCT ON (t2.id) t2.id, t2.account_id,
                    coalesce(m.name, nullif(t2.payee, ''), t2.description) AS label,
                    -t2.amount_minor AS amount, t2.currency, t2.booked_on, t2.merchant_id
             FROM transactions t2
             JOIN transactions t1 ON t1.account_id = t2.account_id
                AND t1.amount_minor = t2.amount_minor AND t1.id <> t2.id
                AND (t1.booked_on, t1.created_at, t1.id) < (t2.booked_on, t2.created_at, t2.id)
                AND t2.booked_on - t1.booked_on <= 3
                AND coalesce(t1.merchant_id::text, lower(t1.payee))
                    = coalesce(t2.merchant_id::text, lower(t2.payee))
             LEFT JOIN merchants m ON m.id = t2.merchant_id
             WHERE t2.household_id = $1 AND t2.{} AND t2.amount_minor <= -2000
               AND t2.transfer_id IS NULL AND t2.booked_on >= $3
               AND coalesce(t2.merchant_id::text, nullif(t2.payee, '')) IS NOT NULL",
            visible_accounts(2)
        ))
        .bind(hid)
        .bind(v.bind_list())
        .bind(today - Days::new(30))
        .fetch_all(db)
        .await?;
        for r in rows {
            let mut a = Alert::new(
                format!("double:{}", r.id),
                DOUBLE,
                r.booked_on,
                r.label,
                r.amount,
                &r.currency,
            );
            a.account_id = Some(r.account_id);
            a.transaction_id = Some(r.id);
            a.merchant_id = r.merchant_id;
            out.push(a);
        }
    }

    if s.large_transaction {
        let rows = sqlx::query_as::<_, Payment>(&format!(
            "SELECT t.id, t.account_id,
                    coalesce(m.name, nullif(t.payee, ''), t.description) AS label,
                    -t.amount_minor AS amount, t.currency, t.booked_on, t.merchant_id
             FROM transactions t LEFT JOIN merchants m ON m.id = t.merchant_id
             WHERE t.household_id = $1 AND t.{} AND t.amount_minor <= -$3
               AND t.transfer_id IS NULL AND t.booked_on >= $4",
            visible_accounts(2)
        ))
        .bind(hid)
        .bind(v.bind_list())
        .bind(s.large_minor)
        .bind(today - Days::new(14))
        .fetch_all(db)
        .await?;
        for r in rows {
            let mut a = Alert::new(
                format!("large:{}", r.id),
                LARGE,
                r.booked_on,
                r.label,
                r.amount,
                &r.currency,
            );
            a.account_id = Some(r.account_id);
            a.transaction_id = Some(r.id);
            a.merchant_id = r.merchant_id;
            out.push(a);
        }
    }

    if s.low_balance {
        for f in forecast(db, v, today).await?.accounts {
            if let (true, Some(t)) = (f.below, f.low_balance_minor) {
                let mut a = Alert::new(
                    format!("low:{}:{}", f.account_id, f.low_on),
                    LOW,
                    f.low_on,
                    f.name,
                    f.low_minor,
                    &f.currency,
                );
                a.previous_minor = Some(t);
                a.account_id = Some(f.account_id);
                out.push(a);
            }
        }
    }

    if let Some(user) = v.user_id {
        let dismissed: HashSet<String> = sqlx::query_scalar(
            "SELECT key FROM money_notices
             WHERE household_id = $1 AND user_id = $2 AND dismissed_at IS NOT NULL",
        )
        .bind(hid)
        .bind(user)
        .fetch_all(db)
        .await?
        .into_iter()
        .collect();
        out.retain(|a| !dismissed.contains(&a.key));
    }
    out.sort_by(|a, b| b.on.cmp(&a.on).then_with(|| a.key.cmp(&b.key)));
    Ok(out)
}

/// Hide an alert for the member.
pub async fn dismiss(db: &PgPool, household_id: Uuid, user_id: Uuid, key: &str) -> Result<()> {
    let key = key.trim();
    if key.is_empty() || key.len() > 200 {
        return Err(Error::validation("key must be 1–200 characters"));
    }
    sqlx::query(
        "INSERT INTO money_notices (household_id, user_id, key, dismissed_at)
         VALUES ($1, $2, $3, now())
         ON CONFLICT (household_id, user_id, key) DO UPDATE SET dismissed_at = now()",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(key)
    .execute(db)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------- month review

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ReviewCategory {
    pub category_id: Uuid,
    pub name: String,
    pub key: Option<String>,
    pub spent_minor: i64,
    pub previous_minor: i64,
    pub planned_minor: Option<i64>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct ReviewPayment {
    pub id: Uuid,
    pub label: String,
    pub amount_minor: i64,
    pub booked_on: NaiveDate,
}

/// A month, compared with its plan and with the month before.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MonthReview {
    /// First day of the month.
    pub month: NaiveDate,
    pub currency: String,
    pub spent_minor: i64,
    pub previous_minor: i64,
    /// What the budget made available (none without a budget).
    pub planned_minor: Option<i64>,
    pub income_minor: i64,
    pub uncategorized_minor: i64,
    /// Where most of the money went, most first (at most 6).
    pub categories: Vec<ReviewCategory>,
    /// The largest payments (at most 3).
    pub largest: Vec<ReviewPayment>,
}

/// The month of `spaces` added up: their budgets and the spending on their accounts.
pub async fn review(
    db: &PgPool,
    v: &Viewer,
    spaces: &[Uuid],
    month: NaiveDate,
) -> Result<MonthReview> {
    let v = &v.narrow(spaces);
    let month = month_start(month);
    let end = month_end(month);
    let prev = month - Months::new(1);
    let now = budget::month(db, v, spaces, month, end).await?;
    let before = budget::month(db, v, spaces, prev, month_end(prev)).await?;
    let cats = accounts::list_categories(db, v.household_id).await?;
    let previous: HashMap<Uuid, i64> = before
        .lines
        .iter()
        .map(|l| (l.category_id, l.spent_minor))
        .collect();
    let mut categories: Vec<ReviewCategory> = now
        .lines
        .iter()
        .filter(|l| l.spent_minor > 0)
        .filter_map(|l| {
            let c = cats.iter().find(|c| c.id == l.category_id)?;
            Some(ReviewCategory {
                category_id: l.category_id,
                name: c.name.clone(),
                key: c.key.clone(),
                spent_minor: l.spent_minor,
                previous_minor: previous.get(&l.category_id).copied().unwrap_or(0),
                planned_minor: l.available_minor,
            })
        })
        .collect();
    categories.sort_by_key(|c| -c.spent_minor);
    categories.truncate(6);
    let largest = sqlx::query_as::<_, ReviewPayment>(&format!(
        "SELECT t.id, coalesce(m.name, nullif(t.payee, ''), t.description) AS label,
                -t.amount_minor AS amount_minor, t.booked_on
         FROM transactions t LEFT JOIN merchants m ON m.id = t.merchant_id
         WHERE t.household_id = $1 AND t.{} AND t.amount_minor < 0 AND t.transfer_id IS NULL
           AND t.currency = $3 AND t.booked_on >= $4 AND t.booked_on <= $5
         ORDER BY t.amount_minor, t.booked_on LIMIT 3",
        visible_accounts(2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .bind(&now.currency)
    .bind(month)
    .bind(end)
    .fetch_all(db)
    .await?;
    Ok(MonthReview {
        month,
        currency: now.currency.clone(),
        spent_minor: now.spent_minor,
        previous_minor: before.spent_minor,
        planned_minor: (now.planned_minor > 0).then_some(now.planned_minor),
        income_minor: now.income_minor,
        uncategorized_minor: now.uncategorized_minor,
        categories,
        largest,
    })
}

// ---------------------------------------------------------------- chat messages

struct Words {
    months: [&'static str; 12],
    review: &'static str,
    spent: &'static str,
    less: &'static str,
    more: &'static str,
    same: &'static str,
    plan: &'static str,
    income: &'static str,
    largest: &'static str,
    uncategorized: &'static str,
    alerts: &'static str,
    spike: &'static str,
    recurring: &'static str,
    price: &'static str,
    double: &'static str,
    large: &'static str,
    low: &'static str,
}

const EN: Words = Words {
    months: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
    review: "{month} in review",
    spent: "Spent {amount}",
    less: "{amount} less than {month}",
    more: "{amount} more than {month}",
    same: "as much as {month}",
    plan: "Plan {amount}",
    income: "Income {amount}",
    largest: "Largest",
    uncategorized: "{amount} still to sort",
    alerts: "Money",
    spike: "{label}: {amount} this month, usually {previous}",
    recurring: "{label} charges {amount} every month. Add it to Recurring?",
    price: "{label} went up to {amount} (was {previous})",
    double: "{label}: {amount} charged twice",
    large: "Large payment: {label} {amount}",
    low: "{label} may drop to {amount} on {date}, below {previous}",
};

const FR: Words = Words {
    months: [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ],
    review: "Bilan de {month}",
    spent: "Dépensé {amount}",
    less: "{amount} de moins qu'en {month}",
    more: "{amount} de plus qu'en {month}",
    same: "autant qu'en {month}",
    plan: "Prévu {amount}",
    income: "Revenus {amount}",
    largest: "Plus grosses dépenses",
    uncategorized: "{amount} encore à trier",
    alerts: "Finances",
    spike: "{label} : {amount} ce mois-ci, d'habitude {previous}",
    recurring: "{label} prélève {amount} chaque mois. L'ajouter aux charges récurrentes ?",
    price: "{label} passe à {amount} (avant {previous})",
    double: "{label} : {amount} débité deux fois",
    large: "Grosse dépense : {label} {amount}",
    low: "{label} pourrait descendre à {amount} le {date}, sous {previous}",
};

fn words(lang: &str) -> &'static Words {
    if lang == "fr" { &FR } else { &EN }
}

fn month_name(w: &Words, d: NaiveDate) -> String {
    w.months[d.month0() as usize].to_string()
}

/// One line for an alert, in the member's language.
pub fn describe(a: &Alert, lang: &str) -> String {
    let w = words(lang);
    let m = |v: i64| money::format_plain(v, &a.currency);
    let template = match a.kind.as_str() {
        SPIKE => w.spike,
        NEW_RECURRING => w.recurring,
        PRICE => w.price,
        DOUBLE => w.double,
        LARGE => w.large,
        _ => w.low,
    };
    template
        .replace("{label}", &a.label)
        .replace("{amount}", &m(a.amount_minor))
        .replace("{previous}", &a.previous_minor.map(m).unwrap_or_default())
        .replace("{date}", &format!("{}.{}.", a.on.day(), a.on.month()))
}

/// The review as a chat message; `None` when nothing was spent.
pub fn review_text(r: &MonthReview, lang: &str) -> Option<String> {
    if r.spent_minor <= 0 {
        return None;
    }
    let w = words(lang);
    let m = |v: i64| money::format_plain(v, &r.currency);
    let prev = month_name(w, r.month - Months::new(1));
    let diff = r.spent_minor - r.previous_minor;
    let compare = if r.previous_minor == 0 {
        None
    } else if diff < 0 {
        Some(
            w.less
                .replace("{amount}", &m(-diff))
                .replace("{month}", &prev),
        )
    } else if diff > 0 {
        Some(
            w.more
                .replace("{amount}", &m(diff))
                .replace("{month}", &prev),
        )
    } else {
        Some(w.same.replace("{month}", &prev))
    };
    let mut title = w.review.replace("{month}", &month_name(w, r.month));
    if let Some(first) = title.get(..1) {
        title = first.to_uppercase() + &title[1..];
    }
    let mut text = format!("**{title}**\n");
    let mut head = w.spent.replace("{amount}", &m(r.spent_minor));
    if let Some(c) = compare {
        head.push_str(&format!(" · {c}"));
    }
    text.push_str(&head);
    if let Some(p) = r.planned_minor {
        text.push_str(&format!("\n{}", w.plan.replace("{amount}", &m(p))));
    }
    text.push_str(&format!(
        "\n{}",
        w.income.replace("{amount}", &m(r.income_minor))
    ));
    if !r.categories.is_empty() {
        text.push('\n');
        for c in &r.categories {
            let mut line = format!("\n{} {}", c.name, m(c.spent_minor));
            if c.previous_minor > 0 {
                let pct = (c.spent_minor - c.previous_minor) * 100 / c.previous_minor;
                line.push_str(&format!(" ({}{pct}%)", if pct > 0 { "+" } else { "" }));
            }
            text.push_str(&line);
        }
    }
    if !r.largest.is_empty() {
        let list: Vec<String> = r
            .largest
            .iter()
            .map(|p| format!("{} {}", p.label, m(p.amount_minor)))
            .collect();
        text.push_str(&format!("\n\n{}: {}", w.largest, list.join(", ")));
    }
    if r.uncategorized_minor > 0 {
        text.push_str(&format!(
            "\n{}",
            w.uncategorized
                .replace("{amount}", &m(r.uncategorized_minor))
        ));
    }
    Some(text)
}

/// Claim notices for a member: the keys not sent or dismissed before, now marked sent.
async fn claim(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    keys: &[String],
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "INSERT INTO money_notices (household_id, user_id, key, sent_at)
         SELECT $1, $2, k, now() FROM unnest($3::text[]) AS k
         ON CONFLICT (household_id, user_id, key) DO NOTHING
         RETURNING key",
    )
    .bind(household_id)
    .bind(user_id)
    .bind(keys)
    .fetch_all(db)
    .await?)
}

/// Alerts from the last days go out once; older ones only show in the app.
const FRESH_DAYS: u64 = 3;
/// Most alerts in one message.
const MAX_SENT: usize = 5;

/// Send new alerts, and the review of the month that just ended, to every member who wants them
/// in their linked chats. Returns how many messages went out.
pub async fn run_notices(db: &PgPool, apis: &Apis, now: DateTime<Utc>) -> Result<usize> {
    let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT DISTINCT m.household_id, m.user_id FROM household_members m
         JOIN channel_links l ON l.household_id = m.household_id AND l.user_id = m.user_id
         WHERE m.channels_allowed",
    )
    .fetch_all(db)
    .await?;
    let mut sent = 0;
    for (hid, uid) in rows {
        match notify(db, apis, hid, uid, now).await {
            Ok(n) => sent += n,
            Err(e) => tracing::warn!(household = %hid, user = %uid, "money notices: {e}"),
        }
    }
    Ok(sent)
}

async fn notify(
    db: &PgPool,
    apis: &Apis,
    hid: Uuid,
    uid: Uuid,
    now: DateTime<Utc>,
) -> Result<usize> {
    let ctx = members::context(db, hid, uid).await?;
    if !ctx.apps.contains(AppId::Money) {
        return Ok(0);
    }
    let s = settings(db, hid, uid).await?;
    if !s.push_alerts && !s.monthly_review {
        return Ok(0);
    }
    let (tz, lang) = digests::locale(db, hid, uid).await?;
    let local = now.with_timezone(&tz);
    let today = local.date_naive();
    let v = Viewer::of(&ctx);
    let mut sent = 0;

    if s.push_alerts {
        let fresh: Vec<Alert> = alerts(db, &v, today, &s)
            .await?
            .into_iter()
            .filter(|a| a.on + Days::new(FRESH_DAYS) >= today)
            .take(MAX_SENT)
            .collect();
        if !fresh.is_empty() {
            let keys: Vec<String> = fresh.iter().map(|a| a.key.clone()).collect();
            let claimed: HashSet<String> = claim(db, hid, uid, &keys).await?.into_iter().collect();
            let lines: Vec<String> = fresh
                .iter()
                .filter(|a| claimed.contains(&a.key))
                .map(|a| format!("• {}", describe(a, &lang)))
                .collect();
            if !lines.is_empty() {
                let text = format!("**{}**\n{}", words(&lang).alerts, lines.join("\n"));
                if digests::deliver(db, apis, hid, uid, &text).await? > 0 {
                    sent += 1;
                }
            }
        }
    }

    // The review comes in the first days of a month, from 9 o'clock.
    if s.monthly_review && today.day() <= 3 && local.hour() >= 9 {
        let month = month_start(today) - Months::new(1);
        let key = format!("review:{}", month.format("%Y-%m"));
        // Over the spaces the member selected, as the app shows it.
        let spaces = v.view_spaces(db, None).await?;
        let r = review(db, &v, &spaces, month).await?;
        if let Some(text) = review_text(&r, &lang)
            && !claim(db, hid, uid, &[key]).await?.is_empty()
            && digests::deliver(db, apis, hid, uid, &text).await? > 0
        {
            sent += 1;
        }
    }
    Ok(sent)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn horizons() {
        assert_eq!(horizon(d("2026-12-10")), d("2026-12-31"));
        assert_eq!(horizon(d("2026-12-26")), d("2027-01-31"));
        assert_eq!(horizon(d("2027-02-01")), d("2027-02-28"));
        assert_eq!(day_in(d("2027-02-01"), 31), d("2027-02-28"));
    }

    #[test]
    fn review_message() {
        let r = MonthReview {
            month: d("2026-11-01"),
            currency: "CHF".into(),
            spent_minor: 300_000,
            previous_minor: 320_000,
            planned_minor: Some(350_000),
            income_minor: 600_000,
            uncategorized_minor: 1_500,
            categories: vec![ReviewCategory {
                category_id: Uuid::nil(),
                name: "Groceries".into(),
                key: Some("groceries".into()),
                spent_minor: 88_000,
                previous_minor: 80_000,
                planned_minor: Some(90_000),
            }],
            largest: vec![],
        };
        let en = review_text(&r, "en").unwrap();
        assert!(en.starts_with("**November in review**"), "{en}");
        assert!(en.contains("less than October"), "{en}");
        assert!(en.contains("Groceries CHF 880.00 (+10%)"), "{en}");
        let fr = review_text(&r, "fr").unwrap();
        assert!(fr.starts_with("**Bilan de novembre**"), "{fr}");
        assert!(
            review_text(
                &MonthReview {
                    spent_minor: 0,
                    ..r
                },
                "en"
            )
            .is_none()
        );
    }
}
