//! Chores and pocket money.
//!
//! Guardians (the owner and admins) set chores, with an optional reward, for one member or anyone.
//! A child ticking a chore waits for a guardian's OK, which pays the reward into their pocket money.
//! Pocket money is a list of entries per child (allowance, rewards, gifts, spending); allowances are
//! paid when the balance is next read, for every week or month that has come.

pub mod tools;

use crate::auth::AuthContext;
use crate::households::Role;
use crate::members::Profile;
use crate::{Error, Result, new_id};
use chrono::{DateTime, Datelike, Days, Months, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

const REPEATS: [&str; 3] = ["once", "daily", "weekly"];
/// The period of one-off chores.
const ONCE: NaiveDate = NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
const MAX_REWARD: i64 = 1_000_000;

fn guardian(ctx: &AuthContext) -> bool {
    ctx.role >= Role::Admin
}

fn require_guardian(ctx: &AuthContext) -> Result<()> {
    if guardian(ctx) {
        Ok(())
    } else {
        Err(Error::Forbidden(
            "only parents (the owner and admins) can do this".into(),
        ))
    }
}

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

// ---------------------------------------------------------------- chores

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
    pub reward_minor: i64,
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
    pub reward_minor: i64,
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
    pub reward_minor: Option<i64>,
    /// `once`, `daily` or `weekly` (default).
    pub repeats: Option<String>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateChore {
    pub title: Option<String>,
    #[serde(default, deserialize_with = "crate::invoices::double_option")]
    #[schema(value_type = Option<Uuid>)]
    pub assignee_id: Option<Option<Uuid>>,
    pub reward_minor: Option<i64>,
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

async fn currency(db: &PgPool, household_id: Uuid) -> Result<String> {
    crate::assistant::household_currency(db, household_id).await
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
        "SELECT c.id, c.title, c.assignee_id, u.name AS assignee_name, c.reward_minor, c.repeats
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
        created_at: DateTime<Utc>,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT k.id AS completion_id, c.id AS chore_id, c.title, k.done_by,
                u.name AS done_by_name, c.reward_minor, k.created_at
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
            currency: currency.into(),
            created_at: r.created_at,
        })
        .collect())
}

fn check_reward(r: i64) -> Result<i64> {
    if !(0..=MAX_REWARD).contains(&r) {
        return Err(Error::validation("the reward must be between 0 and 10 000"));
    }
    Ok(r)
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
    let reward = check_reward(input.reward_minor.unwrap_or(0))?;
    if let Some(a) = input.assignee_id
        && is_member(db, ctx.household_id, a).await? == Profile::Guest
    {
        return Err(Error::validation("guests don't do chores"));
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO chores (id, household_id, title, assignee_id, reward_minor, repeats, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(title)
    .bind(input.assignee_id)
    .bind(reward)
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
    let reward = input.reward_minor.map(check_reward).transpose()?;
    if let Some(Some(a)) = input.assignee_id {
        is_member(db, ctx.household_id, a).await?;
    }
    let n = sqlx::query(
        "UPDATE chores SET title = coalesce($3, title),
                assignee_id = CASE WHEN $4 THEN $5 ELSE assignee_id END,
                reward_minor = coalesce($6, reward_minor), repeats = coalesce($7, repeats)
         WHERE id = $1 AND household_id = $2 AND NOT archived",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(title)
    .bind(input.assignee_id.is_some())
    .bind(input.assignee_id.flatten())
    .bind(reward)
    .bind(input.repeats)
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
    let row: Option<(Option<Uuid>, String)> = sqlx::query_as(
        "SELECT assignee_id, repeats FROM chores WHERE id = $1 AND household_id = $2 AND NOT archived",
    )
    .bind(id)
    .bind(ctx.household_id)
    .fetch_optional(db)
    .await?;
    let (assignee, repeats) = row.ok_or_else(|| Error::not_found("chore"))?;
    if assignee.is_some_and(|a| a != ctx.user_id) && !guardian(ctx) {
        return Err(Error::Forbidden("this chore is someone else's".into()));
    }
    let child = ctx.policy.profile == Profile::Child && !guardian(ctx);
    let status = if child { "pending" } else { "approved" };
    let n = sqlx::query(
        "INSERT INTO chore_completions (id, chore_id, household_id, period, done_by, status)
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (chore_id, period) DO NOTHING",
    )
    .bind(new_id())
    .bind(id)
    .bind(ctx.household_id)
    .bind(period(&repeats, today))
    .bind(ctx.user_id)
    .bind(status)
    .execute(db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(Error::Conflict("this chore is already done".into()));
    }
    if !child && repeats == "once" {
        archive_once(db, id).await?;
    }
    Ok(())
}

async fn archive_once(db: &PgPool, chore_id: Uuid) -> Result<()> {
    sqlx::query("UPDATE chores SET archived = true WHERE id = $1 AND repeats = 'once'")
        .bind(chore_id)
        .execute(db)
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

/// A parent approves a child's tick (paying the reward) or rejects it.
pub async fn decide(
    db: &PgPool,
    ctx: &AuthContext,
    completion_id: Uuid,
    approve: bool,
    today: NaiveDate,
) -> Result<()> {
    require_guardian(ctx)?;
    let mut tx = db.begin().await?;
    let row: Option<(Uuid, Uuid, i64, String, String)> = sqlx::query_as(
        "UPDATE chore_completions k SET status = $3, decided_by = $4
         FROM chores c
         WHERE k.id = $1 AND k.household_id = $2 AND k.status = 'pending' AND c.id = k.chore_id
         RETURNING k.done_by, c.id, c.reward_minor, c.title, c.repeats",
    )
    .bind(completion_id)
    .bind(ctx.household_id)
    .bind(if approve { "approved" } else { "rejected" })
    .bind(ctx.user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (done_by, chore_id, reward, title, repeats) =
        row.ok_or_else(|| Error::not_found("chore waiting for approval"))?;
    if approve && reward > 0 {
        sqlx::query(
            "INSERT INTO pocket_entries (id, household_id, user_id, amount_minor, kind, note,
                                        on_date, completion_id, created_by)
             VALUES ($1, $2, $3, $4, 'reward', $5, $6, $7, $8)",
        )
        .bind(new_id())
        .bind(ctx.household_id)
        .bind(done_by)
        .bind(reward)
        .bind(&title)
        .bind(today)
        .bind(completion_id)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    if approve && repeats == "once" {
        archive_once(db, chore_id).await?;
    }
    Ok(())
}

// ---------------------------------------------------------------- pocket money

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
    /// `gift` (in), `spend` (out) or `adjust` (in; negative to take out). Children can only `spend`.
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

/// Whose pocket money this member sees: a parent sees every child's, a child their own.
async fn pocket_members(db: &PgPool, ctx: &AuthContext) -> Result<Vec<(Uuid, String)>> {
    let ids: Vec<Uuid> = if guardian(ctx) {
        ctx.supervised.clone()
    } else if ctx.policy.profile == Profile::Child {
        vec![ctx.user_id]
    } else {
        vec![]
    };
    Ok(sqlx::query_as(
        "SELECT u.id, u.name FROM household_members m JOIN users u ON u.id = m.user_id
         WHERE m.household_id = $1 AND m.user_id = ANY($2) ORDER BY m.joined_at",
    )
    .bind(ctx.household_id)
    .bind(&ids)
    .fetch_all(db)
    .await?)
}

async fn check_pocket(db: &PgPool, ctx: &AuthContext, user_id: Uuid) -> Result<()> {
    if pocket_members(db, ctx)
        .await?
        .iter()
        .any(|(id, _)| *id == user_id)
    {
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

pub async fn pockets(db: &PgPool, ctx: &AuthContext, today: NaiveDate) -> Result<Vec<Pocket>> {
    pay_due(db, ctx.household_id, today).await?;
    let currency = currency(db, ctx.household_id).await?;
    let mut out = vec![];
    for (user_id, name) in pocket_members(db, ctx).await? {
        let balance: i64 = sqlx::query_scalar(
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
        out.push(Pocket {
            user_id,
            name,
            balance_minor: balance,
            currency: currency.clone(),
            allowance,
        });
    }
    Ok(out)
}

pub async fn entries(db: &PgPool, ctx: &AuthContext, user_id: Uuid) -> Result<Vec<PocketEntry>> {
    check_pocket(db, ctx, user_id).await?;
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
    check_pocket(db, ctx, user_id).await?;
    let amount = match input.kind.as_str() {
        "spend" => -input.amount_minor.abs(),
        "gift" => input.amount_minor.abs(),
        "adjust" => input.amount_minor,
        _ => return Err(Error::validation("kind must be gift, spend or adjust")),
    };
    if !guardian(ctx) && input.kind != "spend" {
        return Err(Error::Forbidden(
            "children can only note what they spent".into(),
        ));
    }
    if amount == 0 || amount.abs() > MAX_REWARD * 10 {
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
    check_pocket(db, ctx, user_id).await?;
    if !["week", "month"].contains(&input.every.as_str()) {
        return Err(Error::validation(
            "an allowance is paid every week or month",
        ));
    }
    if input.amount_minor <= 0 || input.amount_minor > MAX_REWARD {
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
    check_pocket(db, ctx, user_id).await?;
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
