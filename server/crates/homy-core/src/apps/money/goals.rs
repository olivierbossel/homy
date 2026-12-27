//! Savings goals: an amount to reach, by a date or not. A goal linked to an account follows that
//! account's latest stated balance; one without an account follows what members say is saved.

use crate::apps::accounts;
use crate::error::{Error, Result};
use crate::invoices::double_option;
use crate::money;
use crate::spaces::{Space, Viewer};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Goal {
    pub id: Uuid,
    pub name: String,
    /// `mine`, `family`, or the id of the shared space it is in.
    pub space: Space,
    pub space_id: Uuid,
    pub target_minor: i64,
    pub currency: String,
    pub target_date: Option<NaiveDate>,
    /// The account the money is kept in, when the viewer sees it.
    pub account_id: Option<Uuid>,
    pub account_name: Option<String>,
    /// What is saved: the account's latest balance, or the amount members entered.
    pub saved_minor: i64,
    /// The date of the account balance the progress comes from.
    pub saved_as_of: Option<NaiveDate>,
    /// Share of the target reached, 0–100.
    pub percent: i64,
    /// What still has to go in each month to reach the target on time; `None` without a date or
    /// once reached.
    pub monthly_needed_minor: Option<i64>,
    /// Whole months left until the target date (0 in its own month, negative once past).
    pub months_left: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct Row {
    id: Uuid,
    name: String,
    space_id: Uuid,
    target_minor: i64,
    currency: String,
    target_date: Option<NaiveDate>,
    account_id: Option<Uuid>,
    account_name: Option<String>,
    saved_minor: i64,
    balance_minor: Option<i64>,
    balance_as_of: Option<NaiveDate>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NewGoal {
    pub name: String,
    pub target_minor: i64,
    /// Defaults to the linked account's currency, else the household's.
    pub currency: Option<String>,
    pub target_date: Option<NaiveDate>,
    pub account_id: Option<Uuid>,
    /// Saved so far, for a goal without an account.
    pub saved_minor: Option<i64>,
    /// Defaults to where the member's new items go: their own space unless they chose Family.
    pub space: Option<Space>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateGoal {
    pub name: Option<String>,
    pub target_minor: Option<i64>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<NaiveDate>)]
    pub target_date: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<Uuid>)]
    pub account_id: Option<Option<Uuid>>,
    pub saved_minor: Option<i64>,
    pub space: Option<Space>,
}

/// Goals the viewer sees; the account (and its balance) only when the viewer sees it too.
fn select(filter: &str) -> String {
    format!(
        "SELECT g.id, g.name, g.space_id, g.target_minor, g.currency, g.target_date,
                a.id AS account_id, a.name AS account_name, g.saved_minor,
                b.balance_minor, b.as_of AS balance_as_of, g.created_at, g.updated_at
         FROM money_goals g
         LEFT JOIN accounts a ON a.id = g.account_id AND {}
         LEFT JOIN LATERAL (SELECT balance_minor, as_of FROM account_balances
                             WHERE account_id = a.id ORDER BY as_of DESC, created_at DESC LIMIT 1) b
           ON true
         WHERE g.household_id = $1 AND {} {filter}",
        Viewer::sql("a.space_id", 2),
        Viewer::sql("g.space_id", 2),
    )
}

/// Months from `today`'s month to `date`'s month.
fn months_between(today: NaiveDate, date: NaiveDate) -> i64 {
    (date.year() as i64 - today.year() as i64) * 12 + date.month() as i64 - today.month() as i64
}

fn goal(v: &Viewer, r: Row, today: NaiveDate) -> Goal {
    let (saved, as_of) = match (r.account_id, r.balance_minor) {
        (Some(_), Some(b)) => (b, r.balance_as_of),
        (Some(_), None) => (0, None),
        (None, _) => (r.saved_minor, None),
    };
    let remaining = (r.target_minor - saved).max(0);
    let months_left = r.target_date.map(|d| months_between(today, d));
    // The target month counts: a goal for the end of next month leaves two payments.
    let monthly = match months_left {
        Some(m) if remaining > 0 => {
            let n = (m + 1).max(1);
            Some((remaining + n - 1) / n)
        }
        _ => None,
    };
    Goal {
        id: r.id,
        name: r.name,
        space: v.space_of(r.space_id),
        space_id: r.space_id,
        target_minor: r.target_minor,
        currency: r.currency,
        target_date: r.target_date,
        account_id: r.account_id,
        account_name: r.account_name,
        saved_minor: saved,
        saved_as_of: as_of,
        percent: (saved.max(0) * 100 / r.target_minor.max(1)).min(100),
        monthly_needed_minor: monthly,
        months_left,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }
}

pub async fn list(db: &PgPool, v: &Viewer, today: NaiveDate) -> Result<Vec<Goal>> {
    let rows = sqlx::query_as::<_, Row>(&select("ORDER BY g.target_date NULLS LAST, g.created_at"))
        .bind(v.household_id)
        .bind(v.bind_list())
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().map(|r| goal(v, r, today)).collect())
}

pub async fn get(db: &PgPool, v: &Viewer, id: Uuid, today: NaiveDate) -> Result<Goal> {
    let r = sqlx::query_as::<_, Row>(&select("AND g.id = $3"))
        .bind(v.household_id)
        .bind(v.bind())
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("goal"))?;
    Ok(goal(v, r, today))
}

fn clean_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(Error::validation("name must be 1–120 characters"));
    }
    Ok(name.to_string())
}

fn check_target(t: i64) -> Result<()> {
    if t <= 0 {
        return Err(Error::validation("target_minor must be above zero"));
    }
    Ok(())
}

fn check_saved(s: i64) -> Result<()> {
    if s < 0 {
        return Err(Error::validation("saved_minor cannot be negative"));
    }
    Ok(())
}

/// The account a goal follows: one the viewer sees, in the goal's space or in Family, so a goal
/// never shows an account to people who don't see it.
async fn check_account(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    owner: Uuid,
) -> Result<accounts::Account> {
    let a = accounts::get_account(db, v, id).await?;
    if a.space_id != owner && !v.is_family(a.space_id) {
        return Err(Error::validation(
            "a goal can only follow an account of its own space or of the Family",
        ));
    }
    Ok(a)
}

pub async fn create(db: &PgPool, v: &Viewer, input: NewGoal, today: NaiveDate) -> Result<Goal> {
    let name = clean_name(&input.name)?;
    check_target(input.target_minor)?;
    let saved = input.saved_minor.unwrap_or(0);
    check_saved(saved)?;
    let owner = v.resolve_new(db, input.space).await?;
    let account = match input.account_id {
        Some(id) => Some(check_account(db, v, id, owner).await?),
        None => None,
    };
    let currency = match (&input.currency, &account) {
        (Some(c), _) => money::currency(c)?,
        (None, Some(a)) => a.currency.clone(),
        (None, None) => {
            sqlx::query_scalar("SELECT currency FROM households WHERE id = $1")
                .bind(v.household_id)
                .fetch_one(db)
                .await?
        }
    };
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO money_goals (id, household_id, space_id, name, target_minor, currency,
            target_date, account_id, saved_minor, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(owner)
    .bind(&name)
    .bind(input.target_minor)
    .bind(&currency)
    .bind(input.target_date)
    .bind(input.account_id)
    .bind(saved)
    .bind(v.user_id)
    .execute(db)
    .await?;
    get(db, v, id, today).await
}

pub async fn update(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: UpdateGoal,
    today: NaiveDate,
) -> Result<Goal> {
    let current = get(db, v, id, today).await?;
    v.require_edit(current.space_id)?;
    let name = match &input.name {
        Some(n) => clean_name(n)?,
        None => current.name.clone(),
    };
    let target = input.target_minor.unwrap_or(current.target_minor);
    check_target(target)?;
    let owner = match input.space {
        Some(s) => v.resolve(db, s).await?,
        None => current.space_id,
    };
    // The stored account, even one the viewer no longer sees, stays unless they change it.
    let stored: Option<Uuid> =
        sqlx::query_scalar("SELECT account_id FROM money_goals WHERE id = $1")
            .bind(id)
            .fetch_one(db)
            .await?;
    let account = input.account_id.unwrap_or(stored);
    if let Some(a) = account
        && (input.account_id.is_some() || input.space.is_some())
    {
        check_account(db, v, a, owner).await?;
    }
    let saved: Option<i64> = input.saved_minor;
    if let Some(s) = saved {
        check_saved(s)?;
    }
    let target_date = input.target_date.unwrap_or(current.target_date);
    sqlx::query(
        "UPDATE money_goals SET name = $2, target_minor = $3, target_date = $4, account_id = $5,
            saved_minor = coalesce($6, saved_minor), space_id = $7, updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(&name)
    .bind(target)
    .bind(target_date)
    .bind(account)
    .bind(saved)
    .bind(owner)
    .execute(db)
    .await?;
    get(db, v, id, today).await
}

pub async fn delete(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    crate::spaces::editable_space(db, v, "money_goals", id).await?;
    let r = sqlx::query(&format!(
        "DELETE FROM money_goals g WHERE g.household_id = $1 AND {} AND g.id = $3",
        Viewer::sql("g.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .bind(id)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Error::not_found("goal"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(target: i64, saved: i64, date: Option<NaiveDate>) -> Row {
        Row {
            id: Uuid::nil(),
            name: "Trip".into(),
            space_id: Uuid::nil(),
            target_minor: target,
            currency: "CHF".into(),
            target_date: date,
            account_id: None,
            account_name: None,
            saved_minor: saved,
            balance_minor: None,
            balance_as_of: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn monthly_amount_counts_the_target_month() {
        let today = NaiveDate::from_ymd_opt(2026, 1, 15).unwrap();
        let g = goal(
            &Viewer::system(Uuid::nil()),
            row(300_000, 60_000, NaiveDate::from_ymd_opt(2026, 3, 31)),
            today,
        );
        // January, February and March: 2400 left over 3 months.
        assert_eq!(g.monthly_needed_minor, Some(80_000));
        assert_eq!(g.percent, 20);
        assert_eq!(g.months_left, Some(2));
        let done = goal(
            &Viewer::system(Uuid::nil()),
            row(100, 150, NaiveDate::from_ymd_opt(2026, 3, 31)),
            today,
        );
        assert_eq!((done.percent, done.monthly_needed_minor), (100, None));
        let past = goal(
            &Viewer::system(Uuid::nil()),
            row(100, 0, NaiveDate::from_ymd_opt(2025, 12, 1)),
            today,
        );
        assert_eq!(past.monthly_needed_minor, Some(100));
    }
}
