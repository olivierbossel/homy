//! What was won. Every source (a chore, a task, a challenge…) calls [`win`] when something is done, in
//! its own transaction; the rest is the same for all: a parent's OK for a child, the money that goes
//! into the pocket money, the prize to hand over.

use super::{guardian, require_guardian, tell};
use crate::auth::AuthContext;
use crate::households::Role;
use crate::members::Profile;
use crate::{Error, Result, new_id};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

/// What a win is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[schema(as = RewardSource)]
pub enum Source {
    Chore,
    Todo,
    Challenge,
    Streak,
    Family,
}

/// Something done that has a prize.
pub(crate) struct Done<'a> {
    pub household_id: Uuid,
    pub winner: Uuid,
    pub source: Source,
    pub source_id: Uuid,
    /// Which time, for what can be won again: the same one never counts twice.
    pub occurrence: String,
    pub title: &'a str,
    pub amount_minor: Option<i64>,
    pub prize: Option<&'a str>,
    pub offered_by: Option<Uuid>,
    /// Who says it is done; nobody for the visitor of a link.
    pub by: Option<Uuid>,
    /// A parent already agreed.
    pub approved: bool,
    pub on: NaiveDate,
}

/// Whether the household and this member have Rewards on: nothing is won without it.
pub(crate) async fn on_for(tx: &mut PgConnection, household_id: Uuid, user: Uuid) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM household_members m JOIN households h ON h.id = m.household_id
         WHERE m.household_id = $1 AND m.user_id = $2 AND m.profile <> 'guest'
           AND NOT 'rewards' = ANY (m.disabled_apps) AND NOT 'rewards' = ANY (h.disabled_apps))",
    )
    .bind(household_id)
    .bind(user)
    .fetch_one(tx)
    .await?)
}

/// Their role and profile, when they are in the household.
pub(super) async fn who(
    tx: &mut PgConnection,
    household_id: Uuid,
    user: Uuid,
) -> Result<Option<(Role, Profile)>> {
    Ok(sqlx::query_as(
        "SELECT role, profile FROM household_members WHERE household_id = $1 AND user_id = $2",
    )
    .bind(household_id)
    .bind(user)
    .fetch_optional(tx)
    .await?)
}

/// Something with a prize was done. What a child did waits for a parent, as does what the visitor of
/// a link ticked for someone; the rest is won at once.
pub(crate) async fn win(tx: &mut PgConnection, d: Done<'_>) -> Result<()> {
    if d.amount_minor.is_none() && d.prize.is_none() {
        return Ok(());
    }
    if !on_for(&mut *tx, d.household_id, d.winner).await? {
        return Ok(());
    }
    let by = match d.by {
        Some(by) => who(&mut *tx, d.household_id, by).await?,
        None => None,
    };
    let child = who(&mut *tx, d.household_id, d.winner)
        .await?
        .is_some_and(|(role, p)| p == Profile::Child && role < Role::Admin);
    let parent = by.is_some_and(|(role, _)| role >= Role::Admin);
    let won = d.approved || parent || (!child && (by.is_some() || d.offered_by == Some(d.winner)));
    // Refused or taken back, it can be done again; still waiting or won, it is left as it is.
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO reward_wins (id, household_id, user_id, source, source_id, occurrence, title,
                                  amount_minor, prize, status, offered_by, decided_by, won_on)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
         ON CONFLICT (user_id, source, source_id, occurrence) DO UPDATE
           SET title = EXCLUDED.title, amount_minor = EXCLUDED.amount_minor,
               prize = EXCLUDED.prize, status = EXCLUDED.status, offered_by = EXCLUDED.offered_by,
               decided_by = EXCLUDED.decided_by, won_on = EXCLUDED.won_on, given_at = NULL,
               created_at = now()
           WHERE reward_wins.status IN ('rejected', 'taken_back')
         RETURNING id",
    )
    .bind(new_id())
    .bind(d.household_id)
    .bind(d.winner)
    .bind(d.source)
    .bind(d.source_id)
    .bind(&d.occurrence)
    .bind(d.title)
    .bind(d.amount_minor)
    .bind(d.prize)
    .bind(if won { "won" } else { "pending" })
    .bind(d.offered_by)
    .bind(d.by.filter(|_| won))
    .bind(d.on)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(id) = id
        && won
    {
        pay(tx, id, d.by, d.on).await?;
    }
    Ok(())
}

/// What follows a win: its money goes into the pocket money, and the winner is told.
async fn pay(tx: &mut PgConnection, win: Uuid, by: Option<Uuid>, on: NaiveDate) -> Result<()> {
    sqlx::query(
        "INSERT INTO pocket_entries (id, household_id, user_id, amount_minor, kind, note, on_date,
                                     win_id, created_by)
         SELECT $2, household_id, user_id, amount_minor, 'reward', title, $3, id, $4
         FROM reward_wins WHERE id = $1 AND amount_minor IS NOT NULL",
    )
    .bind(win)
    .bind(new_id())
    .bind(on)
    .bind(by)
    .execute(&mut *tx)
    .await?;
    tell(tx, win, by).await
}

/// What was done is undone: a win that still waits for a parent goes away. One that was won stays
/// until a parent takes it back.
pub(crate) async fn undo(tx: &mut PgConnection, source: Source, source_id: Uuid) -> Result<()> {
    sqlx::query(
        "DELETE FROM reward_wins WHERE source = $1 AND source_id = $2 AND status = 'pending'",
    )
    .bind(source)
    .bind(source_id)
    .execute(tx)
    .await?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct RewardWin {
    pub id: Uuid,
    pub user_id: Uuid,
    pub user_name: String,
    #[schema(value_type = Source)]
    pub source: Source,
    /// The chore, the task or the reward. It may be gone.
    pub source_id: Uuid,
    pub title: String,
    /// Money, in the household's currency; else `prize` says what.
    pub amount_minor: Option<i64>,
    pub prize: Option<String>,
    /// `pending` (waiting for a parent), `won`, `rejected` or `taken_back`.
    pub status: String,
    pub offered_by_name: Option<String>,
    /// When a prize in words was handed over; `null` while it is still to give.
    pub given_at: Option<DateTime<Utc>>,
    pub won_on: NaiveDate,
    pub created_at: DateTime<Utc>,
}

pub(super) const SELECT: &str =
    "SELECT w.id, w.user_id, u.name AS user_name, w.source, w.source_id,
        w.title, w.amount_minor, w.prize, w.status, o.name AS offered_by_name, w.given_at, w.won_on,
        w.created_at
     FROM reward_wins w JOIN users u ON u.id = w.user_id LEFT JOIN users o ON o.id = w.offered_by";

/// What a member won, the latest first.
pub(crate) async fn of(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<Vec<RewardWin>> {
    Ok(sqlx::query_as(&format!(
        "{SELECT} WHERE w.household_id = $1 AND w.user_id = $2 AND w.status = 'won'
         ORDER BY w.won_on DESC, w.created_at DESC"
    ))
    .bind(household_id)
    .bind(user_id)
    .fetch_all(db)
    .await?)
}

/// For parents: what waits for their OK, the oldest first.
pub async fn waiting(db: &PgPool, ctx: &AuthContext) -> Result<Vec<RewardWin>> {
    if !guardian(ctx) {
        return Ok(vec![]);
    }
    Ok(sqlx::query_as(&format!(
        "{SELECT} WHERE w.household_id = $1 AND w.status = 'pending' ORDER BY w.created_at"
    ))
    .bind(ctx.household_id)
    .fetch_all(db)
    .await?)
}

/// Prizes in words this member has to hand over, the oldest first: to the children for parents, and
/// what they offered to others. A prize of the whole family comes once.
pub async fn to_give(db: &PgPool, ctx: &AuthContext) -> Result<Vec<RewardWin>> {
    let mut wins: Vec<RewardWin> = sqlx::query_as(&format!(
        "{SELECT} WHERE w.household_id = $1 AND w.status = 'won' AND w.prize IS NOT NULL
           AND w.given_at IS NULL
           AND (w.offered_by = $2 OR ($3 AND (w.source = 'family' OR w.user_id = ANY($4))))
           AND (w.source = 'family' OR w.user_id <> $2)
         ORDER BY w.created_at, w.id"
    ))
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(guardian(ctx))
    .bind(&ctx.supervised)
    .fetch_all(db)
    .await?;
    let mut seen = vec![];
    wins.retain(|w| {
        w.source != Source::Family || {
            let first = !seen.contains(&w.source_id);
            seen.push(w.source_id);
            first
        }
    });
    Ok(wins)
}

#[derive(Debug, Deserialize, ToSchema)]
#[schema(as = RewardDecision)]
pub struct Decision {
    /// `true`: it is won. `false`: not yet, they can say so again.
    pub approve: bool,
}

/// A parent agrees that it was done, or not.
pub async fn decide(
    db: &PgPool,
    ctx: &AuthContext,
    id: Uuid,
    approve: bool,
    today: NaiveDate,
) -> Result<()> {
    require_guardian(ctx)?;
    let mut tx = db.begin().await?;
    let n = sqlx::query(
        "UPDATE reward_wins SET status = $3, decided_by = $4, won_on = $5
         WHERE id = $1 AND household_id = $2 AND status = 'pending'",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(if approve { "won" } else { "rejected" })
    .bind(ctx.user_id)
    .bind(today)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(Error::not_found("reward waiting for approval"));
    }
    if approve {
        pay(&mut tx, id, Some(ctx.user_id), today).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// A win this member may hand over or take back: parents those of the children and of the family,
/// anyone what they offered, and adults their own.
async fn handled(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<(Source, Uuid)> {
    let row: Option<(Source, Uuid, Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT source, source_id, user_id, offered_by FROM reward_wins
         WHERE id = $1 AND household_id = $2 AND status = 'won'",
    )
    .bind(id)
    .bind(ctx.household_id)
    .fetch_optional(db)
    .await?;
    let missing = || Error::not_found("reward");
    let (source, source_id, winner, offered_by) = row.ok_or_else(missing)?;
    let parent = guardian(ctx);
    if (parent && (source == Source::Family || ctx.supervised.contains(&winner)))
        || offered_by == Some(ctx.user_id)
    {
        return Ok((source, source_id));
    }
    if winner != ctx.user_id {
        return Err(missing());
    }
    if parent || (ctx.policy.profile == Profile::Adult && source != Source::Family) {
        return Ok((source, source_id));
    }
    Err(Error::Forbidden(
        "only parents (the owner and admins) can do this".into(),
    ))
}

/// The prize was handed over. That of the family is for everyone at once.
pub async fn give(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    let (source, source_id) = handled(db, ctx, id).await?;
    sqlx::query(
        "UPDATE reward_wins SET given_at = now()
         WHERE household_id = $2 AND status = 'won' AND prize IS NOT NULL AND given_at IS NULL
           AND (id = $1 OR ($3 AND source = 'family' AND source_id = $4))",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(source == Source::Family)
    .bind(source_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Take a win back, and its money.
pub async fn take_back(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    handled(db, ctx, id).await?;
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM pocket_entries WHERE win_id = $1 AND household_id = $2")
        .bind(id)
        .bind(ctx.household_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE reward_wins SET status = 'taken_back', decided_by = $3
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}
