//! Net worth: what every account the member sees is worth, from the balances banks stated (or
//! members entered), at the end of each month. Loans count against it. Amounts are never
//! converted: each currency has its own line.

use crate::error::Result;
use crate::spaces::Viewer;
use chrono::{Datelike, Months, NaiveDate};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use std::collections::BTreeMap;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct NetWorth {
    /// One line per currency, the household's first.
    pub series: Vec<NetWorthSeries>,
    /// Each account's latest balance, as it counts (loans negative).
    pub accounts: Vec<AccountWorth>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct NetWorthSeries {
    pub currency: String,
    /// Oldest month first.
    pub points: Vec<NetWorthPoint>,
    /// Today's total: the latest point.
    pub total_minor: i64,
    /// Change since the first month shown.
    pub change_minor: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct NetWorthPoint {
    /// `YYYY-MM`.
    pub month: String,
    pub total_minor: i64,
    pub assets_minor: i64,
    pub debts_minor: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema, FromRow)]
pub struct AccountWorth {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    pub currency: String,
    pub owner_id: Option<Uuid>,
    /// `None` until the account has a balance.
    pub balance_minor: Option<i64>,
    pub as_of: Option<NaiveDate>,
}

/// What a balance adds to net worth: a loan is owed however the bank writes it.
pub fn worth(kind: &str, balance: i64) -> i64 {
    if kind == "loan" {
        -balance.abs()
    } else {
        balance
    }
}

/// Net worth at the end of each of the last `months` months (this one included).
pub async fn net_worth(db: &PgPool, v: &Viewer, today: NaiveDate, months: u32) -> Result<NetWorth> {
    let months = months.clamp(1, 120);
    let this_month = today.with_day(1).unwrap_or(today);
    let first = this_month - Months::new(months - 1);
    let household: String = sqlx::query_scalar("SELECT currency FROM households WHERE id = $1")
        .bind(v.household_id)
        .fetch_one(db)
        .await?;
    // Each month's end (today for this month) and each visible account's latest balance on it.
    let rows: Vec<(NaiveDate, String, String, i64)> = sqlx::query_as(&format!(
        "SELECT m.month::date, a.kind, a.currency, b.balance_minor
         FROM generate_series($3::date, $4::date, interval '1 month') AS m(month)
         CROSS JOIN accounts a
         JOIN LATERAL (SELECT balance_minor FROM account_balances
                        WHERE account_id = a.id
                          AND as_of <= least((m.month + interval '1 month' - interval '1 day')::date, $5::date)
                        ORDER BY as_of DESC, created_at DESC LIMIT 1) b ON true
         WHERE a.household_id = $1 AND {}",
        Viewer::sql("a.owner_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .bind(first)
    .bind(this_month)
    .bind(today)
    .fetch_all(db)
    .await?;
    // currency → month → (assets, debts)
    let mut totals: BTreeMap<String, BTreeMap<NaiveDate, (i64, i64)>> = BTreeMap::new();
    for (month, kind, currency, balance) in rows {
        let w = worth(&kind, balance);
        let e = totals
            .entry(currency)
            .or_default()
            .entry(month)
            .or_default();
        if w >= 0 {
            e.0 += w;
        } else {
            e.1 += w;
        }
    }
    let mut series: Vec<NetWorthSeries> = totals
        .into_iter()
        .map(|(currency, by_month)| {
            let points: Vec<NetWorthPoint> = (0..months)
                .map(|i| first + Months::new(i))
                .map(|m| {
                    let (a, d) = by_month.get(&m).copied().unwrap_or_default();
                    NetWorthPoint {
                        month: m.format("%Y-%m").to_string(),
                        total_minor: a + d,
                        assets_minor: a,
                        debts_minor: d,
                    }
                })
                .collect();
            let total = points.last().map_or(0, |p| p.total_minor);
            let start = points.first().map_or(0, |p| p.total_minor);
            NetWorthSeries {
                currency,
                points,
                total_minor: total,
                change_minor: total - start,
            }
        })
        .collect();
    series.sort_by_key(|s| s.currency != household);
    let accounts = sqlx::query_as::<_, AccountWorth>(&format!(
        "SELECT a.id, a.name, a.kind, a.currency, a.owner_id, b.balance_minor, b.as_of
         FROM accounts a
         LEFT JOIN LATERAL (SELECT balance_minor, as_of FROM account_balances
                             WHERE account_id = a.id ORDER BY as_of DESC, created_at DESC LIMIT 1) b
           ON true
         WHERE a.household_id = $1 AND NOT a.archived AND {}
         ORDER BY a.kind = 'loan', a.created_at",
        Viewer::sql("a.owner_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|mut a| {
        a.balance_minor = a.balance_minor.map(|b| worth(&a.kind, b));
        a
    })
    .collect();
    Ok(NetWorth { series, accounts })
}

#[cfg(test)]
mod tests {
    #[test]
    fn loans_count_against_net_worth() {
        assert_eq!(super::worth("loan", 500_000), -500_000);
        assert_eq!(super::worth("loan", -500_000), -500_000);
        assert_eq!(super::worth("credit_card", -12_000), -12_000);
        assert_eq!(super::worth("savings", 9_000), 9_000);
    }
}
