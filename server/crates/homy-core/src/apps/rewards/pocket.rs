//! Pocket money: the money a member won or was given, less what they spent. It is a list of entries
//! (allowance, rewards, gifts, spending); allowances are paid when the balance is next read, for every
//! week or month that has come.

use super::{MAX_AMOUNT, currency, guardian, require_guardian};
use crate::auth::AuthContext;
use crate::members::Profile;
use crate::{Error, Result, new_id};
use chrono::{DateTime, Days, Months, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Allowance {
    pub amount_minor: i64,
    /// `week` or `month`.
    pub every: String,
    /// The next payday.
    pub next_on: NaiveDate,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Pocket {
    pub user_id: Uuid,
    pub name: String,
    pub balance_minor: i64,
    pub currency: String,
    pub allowance: Option<Allowance>,
}

#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct PocketEntry {
    pub id: Uuid,
    pub amount_minor: i64,
    /// `allowance`, `reward`, `gift`, `spend` or `adjust`.
    pub kind: String,
    pub note: String,
    pub on_date: NaiveDate,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewEntry {
    /// Always positive; `spend` takes it out.
    pub amount_minor: i64,
    /// `gift` (in), `spend` (out) or `adjust` (in; negative to take out). Only parents can do more than `spend`.
    pub kind: String,
    #[serde(default)]
    pub note: String,
    pub on_date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetAllowance {
    pub amount_minor: i64,
    /// `week` or `month`.
    pub every: String,
    /// First payday (default: today).
    pub next_on: Option<NaiveDate>,
}

/// Whose pocket money and rewards this member sees: their own, and for parents every child's.
pub(super) async fn members(db: &PgPool, ctx: &AuthContext) -> Result<Vec<(Uuid, String)>> {
    if ctx.policy.profile == Profile::Guest {
        return Ok(vec![]);
    }
    let mut ids = vec![ctx.user_id];
    if guardian(ctx) {
        ids.extend(&ctx.supervised);
    }
    Ok(sqlx::query_as(
        "SELECT u.id, u.name FROM household_members m JOIN users u ON u.id = m.user_id
         WHERE m.household_id = $1 AND m.user_id = ANY($2)
         ORDER BY m.user_id <> $3, m.joined_at",
    )
    .bind(ctx.household_id)
    .bind(&ids)
    .bind(ctx.user_id)
    .fetch_all(db)
    .await?)
}

/// Someone else's page isn't there, but for parents and their children.
pub(super) fn check(ctx: &AuthContext, user_id: Uuid) -> Result<()> {
    let own = user_id == ctx.user_id && ctx.policy.profile != Profile::Guest;
    if own || (guardian(ctx) && ctx.supervised.contains(&user_id)) {
        Ok(())
    } else {
        Err(Error::not_found("pocket money"))
    }
}

fn next_payday(day: NaiveDate, every: &str) -> NaiveDate {
    match every {
        "month" => day + Months::new(1),
        _ => day + Days::new(7),
    }
}

/// Pay every allowance whose payday has come, once per week or month passed.
pub async fn pay_due(db: &PgPool, household_id: Uuid, today: NaiveDate) -> Result<()> {
    let mut tx = db.begin().await?;
    let due: Vec<(Uuid, i64, String, NaiveDate)> = sqlx::query_as(
        "SELECT user_id, amount_minor, every, next_on FROM allowances
         WHERE household_id = $1 AND next_on <= $2 FOR UPDATE",
    )
    .bind(household_id)
    .bind(today)
    .fetch_all(&mut *tx)
    .await?;
    for (user_id, amount, every, mut day) in due {
        // At most two years of catching up.
        for _ in 0..104 {
            if day > today {
                break;
            }
            sqlx::query(
                "INSERT INTO pocket_entries (id, household_id, user_id, amount_minor, kind, on_date)
                 VALUES ($1, $2, $3, $4, 'allowance', $5)",
            )
            .bind(new_id())
            .bind(household_id)
            .bind(user_id)
            .bind(amount)
            .bind(day)
            .execute(&mut *tx)
            .await?;
            day = next_payday(day, &every);
        }
        if day <= today {
            // Too far behind: start again from the next payday.
            day = next_payday(today, &every);
        }
        sqlx::query("UPDATE allowances SET next_on = $3 WHERE household_id = $1 AND user_id = $2")
            .bind(household_id)
            .bind(user_id)
            .bind(day)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// The pocket money the member sees, their own first.
pub async fn pockets(db: &PgPool, ctx: &AuthContext, today: NaiveDate) -> Result<Vec<Pocket>> {
    pay_due(db, ctx.household_id, today).await?;
    let mut out = vec![];
    for (user_id, name) in members(db, ctx).await? {
        out.push(pocket(db, ctx, user_id, name).await?);
    }
    Ok(out)
}

/// One member's, without paying what is due first.
pub(super) async fn pocket(
    db: &PgPool,
    ctx: &AuthContext,
    user_id: Uuid,
    name: String,
) -> Result<Pocket> {
    let balance_minor: i64 = sqlx::query_scalar(
        "SELECT coalesce(sum(amount_minor), 0)::bigint FROM pocket_entries
         WHERE household_id = $1 AND user_id = $2",
    )
    .bind(ctx.household_id)
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let allowance: Option<Allowance> = sqlx::query_as(
        "SELECT amount_minor, every, next_on FROM allowances WHERE household_id = $1 AND user_id = $2",
    )
    .bind(ctx.household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(Pocket {
        user_id,
        name,
        balance_minor,
        currency: currency(db, ctx.household_id).await?,
        allowance,
    })
}

pub async fn entries(db: &PgPool, ctx: &AuthContext, user_id: Uuid) -> Result<Vec<PocketEntry>> {
    check(ctx, user_id)?;
    Ok(sqlx::query_as(
        "SELECT id, amount_minor, kind, note, on_date, created_at FROM pocket_entries
         WHERE household_id = $1 AND user_id = $2 ORDER BY on_date DESC, created_at DESC LIMIT 100",
    )
    .bind(ctx.household_id)
    .bind(user_id)
    .fetch_all(db)
    .await?)
}

pub async fn add_entry(
    db: &PgPool,
    ctx: &AuthContext,
    user_id: Uuid,
    input: NewEntry,
    today: NaiveDate,
) -> Result<()> {
    check(ctx, user_id)?;
    let amount = match input.kind.as_str() {
        "spend" => -input.amount_minor.abs(),
        "gift" => input.amount_minor.abs(),
        "adjust" => input.amount_minor,
        _ => return Err(Error::validation("kind must be gift, spend or adjust")),
    };
    if !guardian(ctx) && input.kind != "spend" {
        return Err(Error::Forbidden(
            "only parents (the owner and admins) can add money".into(),
        ));
    }
    if amount == 0 || amount.abs() > MAX_AMOUNT * 10 {
        return Err(Error::validation("enter an amount"));
    }
    sqlx::query(
        "INSERT INTO pocket_entries (id, household_id, user_id, amount_minor, kind, note, on_date,
                                    created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(new_id())
    .bind(ctx.household_id)
    .bind(user_id)
    .bind(amount)
    .bind(&input.kind)
    .bind(input.note.trim())
    .bind(input.on_date.unwrap_or(today))
    .bind(ctx.user_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_allowance(
    db: &PgPool,
    ctx: &AuthContext,
    user_id: Uuid,
    input: SetAllowance,
    today: NaiveDate,
) -> Result<()> {
    require_guardian(ctx)?;
    check(ctx, user_id)?;
    if !ctx.supervised.contains(&user_id) {
        return Err(Error::validation("an allowance is for a child"));
    }
    if !["week", "month"].contains(&input.every.as_str()) {
        return Err(Error::validation(
            "an allowance is paid every week or month",
        ));
    }
    if input.amount_minor <= 0 || input.amount_minor > MAX_AMOUNT {
        return Err(Error::validation("enter an amount"));
    }
    sqlx::query(
        "INSERT INTO allowances (household_id, user_id, amount_minor, every, next_on)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (household_id, user_id)
         DO UPDATE SET amount_minor = $3, every = $4, next_on = $5",
    )
    .bind(ctx.household_id)
    .bind(user_id)
    .bind(input.amount_minor)
    .bind(&input.every)
    .bind(input.next_on.unwrap_or(today))
    .execute(db)
    .await?;
    Ok(())
}

pub async fn stop_allowance(db: &PgPool, ctx: &AuthContext, user_id: Uuid) -> Result<()> {
    require_guardian(ctx)?;
    check(ctx, user_id)?;
    sqlx::query("DELETE FROM allowances WHERE household_id = $1 AND user_id = $2")
        .bind(ctx.household_id)
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paydays() {
        let d = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        assert_eq!(
            next_payday(d, "week"),
            NaiveDate::from_ymd_opt(2026, 2, 7).unwrap()
        );
        assert_eq!(
            next_payday(d, "month"),
            NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()
        );
    }
}
