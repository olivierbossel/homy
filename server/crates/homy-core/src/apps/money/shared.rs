//! Shared expenses: who paid what for whom, and who owes whom. A settlement is a payment from
//! one member to another, recorded as an expense the receiver owes in full, so one formula gives
//! every balance: what a member paid minus their shares.

use crate::apps::accounts;
use crate::error::{Error, Result};
use crate::money;
use crate::spaces::Viewer;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::{BTreeMap, HashMap};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SharedExpense {
    pub id: Uuid,
    /// `expense` or `settlement`.
    pub kind: String,
    pub description: String,
    pub amount_minor: i64,
    pub currency: String,
    pub booked_on: NaiveDate,
    pub paid_by: Uuid,
    pub paid_by_name: String,
    /// The bank transaction it was recorded from, when the viewer sees it.
    pub transaction_id: Option<Uuid>,
    pub shares: Vec<Share>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Share {
    pub user_id: Uuid,
    pub name: String,
    pub share_minor: i64,
}

/// What a member is owed (positive) or owes (negative), in one currency.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MemberBalance {
    pub user_id: Uuid,
    pub name: String,
    pub currency: String,
    pub net_minor: i64,
}

/// A payment that settles the balances: `from` pays `to`.
#[derive(Debug, Clone, Serialize, ToSchema, PartialEq, Eq)]
pub struct Settlement {
    pub from: Uuid,
    pub from_name: String,
    pub to: Uuid,
    pub to_name: String,
    pub amount_minor: i64,
    pub currency: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SharedSummary {
    /// Members with a balance that is not zero.
    pub balances: Vec<MemberBalance>,
    /// The fewest payments that bring every balance to zero, per currency.
    pub settle: Vec<Settlement>,
    /// The latest expenses and settlements, newest first.
    pub expenses: Vec<SharedExpense>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ShareInput {
    pub user_id: Uuid,
    pub share_minor: i64,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NewSharedExpense {
    /// Defaults to the transaction's payee or description.
    pub description: Option<String>,
    /// Defaults to what the transaction paid.
    pub amount_minor: Option<i64>,
    pub currency: Option<String>,
    pub booked_on: Option<NaiveDate>,
    /// Defaults to the member recording it.
    pub paid_by: Option<Uuid>,
    /// Split equally between these members (defaults to every member of the household).
    #[serde(default)]
    pub members: Vec<Uuid>,
    /// Or exact shares, which must add up to the amount.
    pub shares: Option<Vec<ShareInput>>,
    /// Record it from a bank transaction the member sees.
    pub transaction_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewSettlement {
    /// Who pays; defaults to the member recording it.
    pub from: Option<Uuid>,
    pub to: Uuid,
    pub amount_minor: i64,
    pub currency: Option<String>,
    pub booked_on: Option<NaiveDate>,
}

#[derive(Debug, FromRow)]
struct ExpenseRow {
    id: Uuid,
    kind: String,
    description: String,
    amount_minor: i64,
    currency: String,
    booked_on: NaiveDate,
    paid_by: Uuid,
    paid_by_name: String,
    transaction_id: Option<Uuid>,
    created_by: Option<Uuid>,
    created_at: DateTime<Utc>,
}

/// The household's members and their names.
async fn members(db: &PgPool, household_id: Uuid) -> Result<HashMap<Uuid, String>> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT u.id, u.name FROM household_members m JOIN users u ON u.id = m.user_id
         WHERE m.household_id = $1 ORDER BY m.joined_at",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

async fn member_ids(db: &PgPool, household_id: Uuid) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT user_id FROM household_members WHERE household_id = $1 ORDER BY joined_at, user_id",
    )
    .bind(household_id)
    .fetch_all(db)
    .await?)
}

/// `amount` split equally between `n` members; the first ones take the cents left over.
pub fn split_equally(amount: i64, n: usize) -> Vec<i64> {
    if n == 0 {
        return vec![];
    }
    let n64 = n as i64;
    let (base, rest) = (amount / n64, amount % n64);
    (0..n64).map(|i| base + i64::from(i < rest)).collect()
}

/// The payments that settle `nets` (member → net, positive when owed): the largest debtor pays
/// the largest creditor until everyone is at zero.
pub fn settle_up(nets: &[(Uuid, i64)]) -> Vec<(Uuid, Uuid, i64)> {
    let mut debtors: Vec<(Uuid, i64)> = nets
        .iter()
        .filter(|(_, n)| *n < 0)
        .map(|(u, n)| (*u, -n))
        .collect();
    let mut creditors: Vec<(Uuid, i64)> = nets.iter().filter(|(_, n)| *n > 0).copied().collect();
    debtors.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    creditors.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let (mut i, mut j, mut out) = (0, 0, vec![]);
    while i < debtors.len() && j < creditors.len() {
        let pay = debtors[i].1.min(creditors[j].1);
        if pay > 0 {
            out.push((debtors[i].0, creditors[j].0, pay));
        }
        debtors[i].1 -= pay;
        creditors[j].1 -= pay;
        if debtors[i].1 == 0 {
            i += 1;
        }
        if creditors[j].1 == 0 {
            j += 1;
        }
    }
    out
}

async fn expenses(db: &PgPool, v: &Viewer, limit: i64) -> Result<Vec<SharedExpense>> {
    let rows = sqlx::query_as::<_, ExpenseRow>(&format!(
        "SELECT e.id, e.kind, e.description, e.amount_minor, e.currency, e.booked_on, e.paid_by,
                u.name AS paid_by_name,
                (SELECT t.id FROM transactions t WHERE t.id = e.transaction_id AND t.household_id = $1
                   AND t.{}) AS transaction_id,
                e.created_by, e.created_at
         FROM shared_expenses e JOIN users u ON u.id = e.paid_by
         WHERE e.household_id = $1
         ORDER BY e.booked_on DESC, e.created_at DESC LIMIT $3",
        accounts::visible_accounts(2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .bind(limit)
    .fetch_all(db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let shares: Vec<(Uuid, Uuid, String, i64)> = sqlx::query_as(
        "SELECT s.expense_id, s.user_id, u.name, s.share_minor
         FROM shared_expense_shares s JOIN users u ON u.id = s.user_id
         WHERE s.expense_id = ANY($1) ORDER BY u.name",
    )
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let mut by_expense: HashMap<Uuid, Vec<Share>> = HashMap::new();
    for (e, user_id, name, share_minor) in shares {
        by_expense.entry(e).or_default().push(Share {
            user_id,
            name,
            share_minor,
        });
    }
    Ok(rows
        .into_iter()
        .map(|r| SharedExpense {
            shares: by_expense.remove(&r.id).unwrap_or_default(),
            id: r.id,
            kind: r.kind,
            description: r.description,
            amount_minor: r.amount_minor,
            currency: r.currency,
            booked_on: r.booked_on,
            paid_by: r.paid_by,
            paid_by_name: r.paid_by_name,
            transaction_id: r.transaction_id,
            created_by: r.created_by,
            created_at: r.created_at,
        })
        .collect())
}

pub async fn summary(db: &PgPool, v: &Viewer) -> Result<SharedSummary> {
    let names = members(db, v.household_id).await?;
    let nets: Vec<(Uuid, String, i64)> = sqlx::query_as(
        "SELECT user_id, currency, sum(n)::bigint FROM (
            SELECT paid_by AS user_id, currency, amount_minor AS n FROM shared_expenses
             WHERE household_id = $1
            UNION ALL
            SELECT s.user_id, e.currency, -s.share_minor FROM shared_expense_shares s
             JOIN shared_expenses e ON e.id = s.expense_id WHERE e.household_id = $1
         ) x GROUP BY user_id, currency HAVING sum(n) <> 0 ORDER BY currency, user_id",
    )
    .bind(v.household_id)
    .fetch_all(db)
    .await?;
    let name = |u: &Uuid| names.get(u).cloned().unwrap_or_default();
    let mut per_currency: BTreeMap<String, Vec<(Uuid, i64)>> = BTreeMap::new();
    for (u, c, n) in &nets {
        per_currency.entry(c.clone()).or_default().push((*u, *n));
    }
    let settle = per_currency
        .iter()
        .flat_map(|(c, ns)| {
            settle_up(ns)
                .into_iter()
                .map(|(from, to, amount)| Settlement {
                    from,
                    from_name: name(&from),
                    to,
                    to_name: name(&to),
                    amount_minor: amount,
                    currency: c.clone(),
                })
        })
        .collect();
    Ok(SharedSummary {
        balances: nets
            .iter()
            .map(|(u, c, n)| MemberBalance {
                user_id: *u,
                name: name(u),
                currency: c.clone(),
                net_minor: *n,
            })
            .collect(),
        settle,
        expenses: expenses(db, v, 200).await?,
    })
}

fn check_member(ids: &[Uuid], u: Uuid) -> Result<()> {
    if ids.contains(&u) {
        Ok(())
    } else {
        Err(Error::validation("not a member of the household"))
    }
}

#[allow(clippy::too_many_arguments)]
async fn insert(
    db: &PgPool,
    v: &Viewer,
    kind: &str,
    description: &str,
    amount: i64,
    currency: &str,
    booked_on: NaiveDate,
    paid_by: Uuid,
    transaction_id: Option<Uuid>,
    shares: &[(Uuid, i64)],
) -> Result<Uuid> {
    let id = Uuid::now_v7();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO shared_expenses (id, household_id, kind, description, amount_minor, currency,
            booked_on, paid_by, transaction_id, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(kind)
    .bind(description)
    .bind(amount)
    .bind(currency)
    .bind(booked_on)
    .bind(paid_by)
    .bind(transaction_id)
    .bind(v.user_id)
    .execute(&mut *tx)
    .await?;
    for (u, s) in shares {
        sqlx::query(
            "INSERT INTO shared_expense_shares (expense_id, user_id, share_minor)
             VALUES ($1, $2, $3)",
        )
        .bind(id)
        .bind(u)
        .bind(s)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(id)
}

async fn household_currency(db: &PgPool, household_id: Uuid) -> Result<String> {
    Ok(
        sqlx::query_scalar("SELECT currency FROM households WHERE id = $1")
            .bind(household_id)
            .fetch_one(db)
            .await?,
    )
}

async fn one(db: &PgPool, v: &Viewer, id: Uuid) -> Result<SharedExpense> {
    expenses(db, v, 1000)
        .await?
        .into_iter()
        .find(|e| e.id == id)
        .ok_or_else(|| Error::not_found("shared expense"))
}

pub async fn create(
    db: &PgPool,
    v: &Viewer,
    input: NewSharedExpense,
    today: NaiveDate,
) -> Result<SharedExpense> {
    let me = v
        .user_id
        .ok_or_else(|| Error::validation("a member records it"))?;
    let ids = member_ids(db, v.household_id).await?;
    let t = match input.transaction_id {
        Some(id) => Some(accounts::get_transaction(db, v, id).await?),
        None => None,
    };
    let amount = input
        .amount_minor
        .or(t.as_ref().map(|t| t.amount_minor.abs()))
        .ok_or_else(|| Error::validation("amount_minor is required"))?;
    if amount <= 0 {
        return Err(Error::validation("amount_minor must be above zero"));
    }
    let currency = match (&input.currency, &t) {
        (Some(c), _) => money::currency(c)?,
        (None, Some(t)) => t.currency.clone(),
        (None, None) => household_currency(db, v.household_id).await?,
    };
    let description = input
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(str::to_string)
        .or(t.as_ref().map(|t| {
            if t.payee.trim().is_empty() {
                t.description.clone()
            } else {
                t.payee.clone()
            }
        }))
        .unwrap_or_default();
    if description.chars().count() > 200 {
        return Err(Error::validation("description is too long"));
    }
    let booked_on = input
        .booked_on
        .or(t.as_ref().map(|t| t.booked_on))
        .unwrap_or(today);
    let paid_by = input.paid_by.unwrap_or(me);
    check_member(&ids, paid_by)?;
    let shares: Vec<(Uuid, i64)> = match input.shares {
        Some(shares) => {
            let mut seen = std::collections::HashSet::new();
            for s in &shares {
                check_member(&ids, s.user_id)?;
                if s.share_minor < 0 || !seen.insert(s.user_id) {
                    return Err(Error::validation("each member has one share, not negative"));
                }
            }
            if shares.iter().map(|s| s.share_minor).sum::<i64>() != amount {
                return Err(Error::validation("the shares must add up to the amount"));
            }
            shares
                .into_iter()
                .map(|s| (s.user_id, s.share_minor))
                .collect()
        }
        None => {
            let mut who: Vec<Uuid> = if input.members.is_empty() {
                ids.clone()
            } else {
                input.members.clone()
            };
            who.sort();
            who.dedup();
            for u in &who {
                check_member(&ids, *u)?;
            }
            who.iter()
                .copied()
                .zip(split_equally(amount, who.len()))
                .collect()
        }
    };
    if shares.is_empty() {
        return Err(Error::validation("share it with at least one member"));
    }
    let id = insert(
        db,
        v,
        "expense",
        &description,
        amount,
        &currency,
        booked_on,
        paid_by,
        t.map(|t| t.id),
        &shares,
    )
    .await?;
    one(db, v, id).await
}

/// Record that `from` paid `to`. Members record their own payments; the owner and admins
/// (`manager`) record anyone's.
pub async fn settle(
    db: &PgPool,
    v: &Viewer,
    manager: bool,
    input: NewSettlement,
    today: NaiveDate,
) -> Result<SharedExpense> {
    let me = v
        .user_id
        .ok_or_else(|| Error::validation("a member records it"))?;
    let ids = member_ids(db, v.household_id).await?;
    let from = input.from.unwrap_or(me);
    check_member(&ids, from)?;
    check_member(&ids, input.to)?;
    if from == input.to {
        return Err(Error::validation("a member cannot pay themselves"));
    }
    if !manager && from != me && input.to != me {
        return Err(Error::Forbidden(
            "only the owner and admins record payments between other members".into(),
        ));
    }
    if input.amount_minor <= 0 {
        return Err(Error::validation("amount_minor must be above zero"));
    }
    let currency = match &input.currency {
        Some(c) => money::currency(c)?,
        None => household_currency(db, v.household_id).await?,
    };
    let id = insert(
        db,
        v,
        "settlement",
        "",
        input.amount_minor,
        &currency,
        input.booked_on.unwrap_or(today),
        from,
        None,
        &[(input.to, input.amount_minor)],
    )
    .await?;
    one(db, v, id).await
}

/// Delete an expense or a settlement: whoever recorded it or paid it, or the owner and admins.
pub async fn delete(db: &PgPool, v: &Viewer, manager: bool, id: Uuid) -> Result<()> {
    let row: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT paid_by, created_by FROM shared_expenses WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(v.household_id)
    .fetch_optional(db)
    .await?;
    let (paid_by, created_by) = row.ok_or_else(|| Error::not_found("shared expense"))?;
    if !manager && v.user_id != Some(paid_by) && v.user_id != created_by {
        return Err(Error::Forbidden(
            "only who recorded or paid it, the owner and admins can delete it".into(),
        ));
    }
    sqlx::query("DELETE FROM shared_expenses WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_split_keeps_every_cent() {
        assert_eq!(split_equally(1000, 3), vec![334, 333, 333]);
        assert_eq!(split_equally(1000, 3).iter().sum::<i64>(), 1000);
        assert!(split_equally(5, 0).is_empty());
    }

    #[test]
    fn settle_up_brings_everyone_to_zero() {
        let (a, b, c) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        // A paid 90 for three, B paid 30 for three: A is owed 50, B is owed −10, C owes 40.
        let pay = settle_up(&[(a, 50), (b, -10), (c, -40)]);
        assert_eq!(pay, vec![(c, a, 40), (b, a, 10)]);
        assert!(settle_up(&[]).is_empty());
    }
}
