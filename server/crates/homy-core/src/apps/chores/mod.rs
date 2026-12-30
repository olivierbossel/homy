//! Chores.
//!
//! Guardians (the owner and admins) set chores, with an optional reward, for one member or anyone.
//! A child ticking a chore waits for a guardian's OK, which wins the reward (the Rewards app).

pub mod tools;

use crate::auth::AuthContext;
use crate::members::Profile;
use crate::rewards::wins::{self, Done, Source};
use crate::rewards::{MAX_AMOUNT, Prize, currency, guardian, require_guardian};
use crate::{Error, Result, new_id};
use chrono::{DateTime, Datelike, Days, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

const REPEATS: [&str; 3] = ["once", "daily", "weekly"];
/// The period of one-off chores.
const ONCE: NaiveDate = NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();

/// The period a chore done on `today` counts for.
pub fn period(repeats: &str, today: NaiveDate) -> NaiveDate {
    match repeats {
        "daily" => today,
        "weekly" => today - Days::new(today.weekday().num_days_from_monday() as u64),
        _ => ONCE,
    }
}

#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct DayQuery {
    /// The member's local day (default: today in UTC).
    pub today: Option<NaiveDate>,
}

impl DayQuery {
    pub fn day(&self) -> NaiveDate {
        self.today.unwrap_or_else(|| Utc::now().date_naive())
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Completion {
    pub id: Uuid,
    pub done_by: Uuid,
    pub done_by_name: String,
    /// `pending` (waiting for a parent), `approved` or `rejected`.
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Chore {
    pub id: Uuid,
    pub title: String,
    /// Who does it; `None` means anyone.
    pub assignee_id: Option<Uuid>,
    pub assignee_name: Option<String>,
    /// Money won, 0 for none.
    pub reward_minor: i64,
    /// What is won instead of money, in words.
    pub reward_prize: Option<String>,
    pub currency: String,
    /// `once`, `daily` or `weekly`.
    pub repeats: String,
    /// The day, the week's Monday, or 1970-01-01 for one-off chores.
    pub period: NaiveDate,
    /// This period's completion, if any.
    pub done: Option<Completion>,
}

/// A chore a child ticked, waiting for a parent.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PendingChore {
    pub completion_id: Uuid,
    pub chore_id: Uuid,
    pub title: String,
    pub done_by: Uuid,
    pub done_by_name: String,
    /// Money won, 0 for none.
    pub reward_minor: i64,
    /// What is won instead of money, in words.
    pub reward_prize: Option<String>,
    pub currency: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ChoreBoard {
    pub chores: Vec<Chore>,
    /// For parents: ticked chores waiting for their OK.
    pub pending: Vec<PendingChore>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewChore {
    pub title: String,
    pub assignee_id: Option<Uuid>,
    /// Money won, or `reward_prize`: something else, in words.
    pub reward_minor: Option<i64>,
    pub reward_prize: Option<String>,
    /// `once`, `daily` or `weekly` (default).
    pub repeats: Option<String>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateChore {
    pub title: Option<String>,
    #[serde(default, deserialize_with = "crate::invoices::double_option")]
    #[schema(value_type = Option<Uuid>)]
    pub assignee_id: Option<Option<Uuid>>,
    /// Money won; it takes the place of `reward_prize`, and the other way round. 0 for none.
    pub reward_minor: Option<i64>,
    pub reward_prize: Option<String>,
    pub repeats: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct Decision {
    /// `true` approves (and pays the reward), `false` rejects.
    pub approve: bool,
}

#[derive(FromRow)]
struct ChoreRow {
    id: Uuid,
    title: String,
    assignee_id: Option<Uuid>,
    assignee_name: Option<String>,
    reward_minor: i64,
    reward_prize: Option<String>,
    repeats: String,
}

#[derive(FromRow)]
struct DoneRow {
    id: Uuid,
    chore_id: Uuid,
    period: NaiveDate,
    done_by: Uuid,
    done_by_name: String,
    status: String,
    created_at: DateTime<Utc>,
}

async fn is_member(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<Profile> {
    sqlx::query_scalar(
        "SELECT profile FROM household_members WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::validation("that person is not in the household"))
}

/// Today's chores (a child sees theirs and everyone's), and for parents what waits for them.
pub async fn board(db: &PgPool, ctx: &AuthContext, today: NaiveDate) -> Result<ChoreBoard> {
    let currency = currency(db, ctx.household_id).await?;
    let only_mine = !guardian(ctx) && ctx.policy.profile == Profile::Child;
    let rows: Vec<ChoreRow> = sqlx::query_as(
        "SELECT c.id, c.title, c.assignee_id, u.name AS assignee_name, c.reward_minor, c.reward_prize,
                c.repeats
         FROM chores c LEFT JOIN users u ON u.id = c.assignee_id
         WHERE c.household_id = $1 AND NOT c.archived
           AND (NOT $2 OR c.assignee_id IS NULL OR c.assignee_id = $3)
         ORDER BY c.assignee_id IS NULL, u.name, c.created_at",
    )
    .bind(ctx.household_id)
    .bind(only_mine)
    .bind(ctx.user_id)
    .fetch_all(db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let done: Vec<DoneRow> = sqlx::query_as(
        "SELECT k.id, k.chore_id, k.period, k.done_by, u.name AS done_by_name, k.status, k.created_at
         FROM chore_completions k JOIN users u ON u.id = k.done_by
         WHERE k.chore_id = ANY($1)",
    )
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let chores = rows
        .into_iter()
        .map(|r| {
            let p = period(&r.repeats, today);
            let done = done
                .iter()
                .find(|d| d.chore_id == r.id && d.period == p)
                .map(|d| Completion {
                    id: d.id,
                    done_by: d.done_by,
                    done_by_name: d.done_by_name.clone(),
                    status: d.status.clone(),
                    created_at: d.created_at,
                });
            Chore {
                id: r.id,
                title: r.title,
                assignee_id: r.assignee_id,
                assignee_name: r.assignee_name,
                reward_minor: r.reward_minor,
                reward_prize: r.reward_prize,
                currency: currency.clone(),
                repeats: r.repeats,
                period: p,
                done,
            }
        })
        .collect();
    Ok(ChoreBoard {
        chores,
        pending: pending(db, ctx, &currency).await?,
    })
}

/// For parents: what children ticked, waiting for their OK, oldest first.
pub async fn waiting(db: &PgPool, ctx: &AuthContext) -> Result<Vec<PendingChore>> {
    pending(db, ctx, &currency(db, ctx.household_id).await?).await
}

async fn pending(db: &PgPool, ctx: &AuthContext, currency: &str) -> Result<Vec<PendingChore>> {
    if !guardian(ctx) {
        return Ok(vec![]);
    }
    #[derive(FromRow)]
    struct Row {
        completion_id: Uuid,
        chore_id: Uuid,
        title: String,
        done_by: Uuid,
        done_by_name: String,
        reward_minor: i64,
        reward_prize: Option<String>,
        created_at: DateTime<Utc>,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT k.id AS completion_id, c.id AS chore_id, c.title, k.done_by,
                u.name AS done_by_name, c.reward_minor, c.reward_prize, k.created_at
         FROM chore_completions k JOIN chores c ON c.id = k.chore_id JOIN users u ON u.id = k.done_by
         WHERE k.household_id = $1 AND k.status = 'pending' ORDER BY k.created_at",
    )
    .bind(ctx.household_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| PendingChore {
            completion_id: r.completion_id,
            chore_id: r.chore_id,
            title: r.title,
            done_by: r.done_by,
            done_by_name: r.done_by_name,
            reward_minor: r.reward_minor,
            reward_prize: r.reward_prize,
            currency: currency.into(),
            created_at: r.created_at,
        })
        .collect())
}

/// The reward of a chore: an amount (0 for none) or something in words.
fn check_reward(minor: Option<i64>, prize: Option<String>) -> Result<(i64, Option<String>)> {
    let prize = prize.filter(|p| !p.trim().is_empty());
    let minor = minor.unwrap_or(0);
    if minor == 0 && prize.is_none() {
        return Ok((0, None));
    }
    if !(0..=MAX_AMOUNT).contains(&minor) {
        return Err(Error::validation("the reward must be between 0 and 10 000"));
    }
    let p = Prize {
        amount_minor: Some(minor).filter(|m| *m > 0),
        prize,
    }
    .clean()?;
    Ok((p.amount_minor.unwrap_or(0), p.prize))
}

fn check_repeats(r: &str) -> Result<()> {
    if REPEATS.contains(&r) {
        Ok(())
    } else {
        Err(Error::validation("repeats must be once, daily or weekly"))
    }
}

fn check_title(t: &str) -> Result<String> {
    let t = t.trim();
    if t.is_empty() || t.chars().count() > 200 {
        return Err(Error::validation(
            "a chore needs a title (200 characters at most)",
        ));
    }
    Ok(t.to_string())
}

pub async fn create(db: &PgPool, ctx: &AuthContext, input: NewChore) -> Result<Uuid> {
    require_guardian(ctx)?;
    let title = check_title(&input.title)?;
    let repeats = input.repeats.unwrap_or_else(|| "weekly".into());
    check_repeats(&repeats)?;
    let (reward, prize) = check_reward(input.reward_minor, input.reward_prize)?;
    if let Some(a) = input.assignee_id
        && is_member(db, ctx.household_id, a).await? == Profile::Guest
    {
        return Err(Error::validation("guests don't do chores"));
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO chores (id, household_id, title, assignee_id, reward_minor, reward_prize, repeats,
                             created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(title)
    .bind(input.assignee_id)
    .bind(reward)
    .bind(prize)
    .bind(repeats)
    .bind(ctx.user_id)
    .execute(db)
    .await?;
    Ok(id)
}

pub async fn update(db: &PgPool, ctx: &AuthContext, id: Uuid, input: UpdateChore) -> Result<()> {
    require_guardian(ctx)?;
    let title = input.title.as_deref().map(check_title).transpose()?;
    if let Some(r) = &input.repeats {
        check_repeats(r)?;
    }
    let reward = match (input.reward_minor, input.reward_prize) {
        (None, None) => None,
        (minor, prize) => Some(check_reward(minor, prize)?),
    };
    if let Some(Some(a)) = input.assignee_id {
        is_member(db, ctx.household_id, a).await?;
    }
    let n = sqlx::query(
        "UPDATE chores SET title = coalesce($3, title),
                assignee_id = CASE WHEN $4 THEN $5 ELSE assignee_id END,
                reward_minor = coalesce($6, reward_minor),
                reward_prize = CASE WHEN $6 IS NULL THEN reward_prize ELSE $8 END,
                repeats = coalesce($7, repeats)
         WHERE id = $1 AND household_id = $2 AND NOT archived",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(title)
    .bind(input.assignee_id.is_some())
    .bind(input.assignee_id.flatten())
    .bind(reward.as_ref().map(|r| r.0))
    .bind(input.repeats)
    .bind(reward.and_then(|r| r.1))
    .execute(db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(Error::not_found("chore"));
    }
    Ok(())
}

/// Remove a chore. Its history (and rewards paid) stays.
pub async fn archive(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    require_guardian(ctx)?;
    let n = sqlx::query("UPDATE chores SET archived = true WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(ctx.household_id)
        .execute(db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(Error::not_found("chore"));
    }
    Ok(())
}

/// Tick a chore for this period. A child's tick waits for a parent; anyone else's counts at once.
pub async fn complete(db: &PgPool, ctx: &AuthContext, id: Uuid, today: NaiveDate) -> Result<()> {
    let c: Ticked = sqlx::query_as(&format!(
        "{TICKED} WHERE c.id = $1 AND c.household_id = $2 AND NOT c.archived"
    ))
    .bind(id)
    .bind(ctx.household_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("chore"))?;
    if c.assignee_id.is_some_and(|a| a != ctx.user_id) && !guardian(ctx) {
        return Err(Error::Forbidden("this chore is someone else's".into()));
    }
    let child = ctx.policy.profile == Profile::Child && !guardian(ctx);
    let status = if child { "pending" } else { "approved" };
    let period = period(&c.repeats, today);
    let mut tx = db.begin().await?;
    let n = sqlx::query(
        "INSERT INTO chore_completions (id, chore_id, household_id, period, done_by, status)
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (chore_id, period) DO NOTHING",
    )
    .bind(new_id())
    .bind(id)
    .bind(ctx.household_id)
    .bind(period)
    .bind(ctx.user_id)
    .bind(status)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(Error::Conflict("this chore is already done".into()));
    }
    if !child {
        // Ticked by a parent, it still is its assignee's.
        let winner = c.assignee_id.unwrap_or(ctx.user_id);
        won(&mut tx, ctx, &c, winner, period, today).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// A chore that is done, with what it wins.
#[derive(FromRow)]
struct Ticked {
    id: Uuid,
    title: String,
    assignee_id: Option<Uuid>,
    reward_minor: i64,
    reward_prize: Option<String>,
    repeats: String,
    created_by: Option<Uuid>,
}

const TICKED: &str =
    "SELECT c.id, c.title, c.assignee_id, c.reward_minor, c.reward_prize, c.repeats,
        c.created_by FROM chores c";

/// A tick counts: its reward is won, by whom the chore is given to, else by who did it, and it goes
/// towards their streaks and the family's goals.
async fn won(
    tx: &mut PgConnection,
    ctx: &AuthContext,
    c: &Ticked,
    winner: Uuid,
    period: NaiveDate,
    today: NaiveDate,
) -> Result<()> {
    let done = Done {
        household_id: ctx.household_id,
        winner,
        source: Source::Chore,
        source_id: c.id,
        occurrence: period.to_string(),
        title: &c.title,
        amount_minor: Some(c.reward_minor).filter(|m| *m > 0),
        prize: c.reward_prize.as_deref(),
        offered_by: c.created_by,
        by: Some(ctx.user_id),
        approved: true,
        on: today,
    };
    wins::win(&mut *tx, done).await?;
    let (household, me) = (ctx.household_id, ctx.user_id);
    crate::rewards::chore_done(&mut *tx, household, c.id, winner, me, today).await?;
    if c.repeats == "once" {
        archive_once(tx, c.id).await?;
    }
    Ok(())
}

async fn archive_once(tx: &mut PgConnection, chore_id: Uuid) -> Result<()> {
    sqlx::query("UPDATE chores SET archived = true WHERE id = $1 AND repeats = 'once'")
        .bind(chore_id)
        .execute(tx)
        .await?;
    Ok(())
}

/// Untick: the doer while it waits, or a parent.
pub async fn undo(db: &PgPool, ctx: &AuthContext, id: Uuid, today: NaiveDate) -> Result<()> {
    let n = sqlx::query(
        "DELETE FROM chore_completions k USING chores c
         WHERE k.chore_id = c.id AND c.id = $1 AND c.household_id = $2
           AND k.period = CASE c.repeats WHEN 'daily' THEN $3::date
                                         WHEN 'weekly' THEN $4::date ELSE $5::date END
           AND ($6 OR (k.done_by = $7 AND k.status = 'pending'))",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(period("daily", today))
    .bind(period("weekly", today))
    .bind(ONCE)
    .bind(guardian(ctx))
    .bind(ctx.user_id)
    .execute(db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(Error::not_found("done chore"));
    }
    Ok(())
}

/// A parent approves a child's tick (which wins the reward) or rejects it.
pub async fn decide(
    db: &PgPool,
    ctx: &AuthContext,
    completion_id: Uuid,
    approve: bool,
    today: NaiveDate,
) -> Result<()> {
    require_guardian(ctx)?;
    let mut tx = db.begin().await?;
    let row: Option<(Uuid, Uuid, NaiveDate)> = sqlx::query_as(
        "UPDATE chore_completions SET status = $3, decided_by = $4
         WHERE id = $1 AND household_id = $2 AND status = 'pending'
         RETURNING chore_id, done_by, period",
    )
    .bind(completion_id)
    .bind(ctx.household_id)
    .bind(if approve { "approved" } else { "rejected" })
    .bind(ctx.user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (chore, done_by, period) =
        row.ok_or_else(|| Error::not_found("chore waiting for approval"))?;
    if approve {
        let c: Ticked = sqlx::query_as(&format!("{TICKED} WHERE c.id = $1"))
            .bind(chore)
            .fetch_one(&mut *tx)
            .await?;
        won(&mut tx, ctx, &c, done_by, period, today).await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods() {
        let tue = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
        assert_eq!(period("daily", tue), tue);
        assert_eq!(
            period("weekly", tue),
            NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()
        );
        assert_eq!(
            period("weekly", NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()),
            NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()
        );
        assert_eq!(period("once", tue), ONCE);
    }
}
