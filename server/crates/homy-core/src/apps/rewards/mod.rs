//! Rewards: what each member can win, and what they have won.
//!
//! A prize is money, which goes into the winner's pocket money, or anything in words (cinema tickets,
//! a holiday), which someone hands over. Chores and tasks carry their own prize; this app adds what
//! belongs to neither: challenges, chores done several times in a row (streaks) and goals of the whole
//! family. Everything won goes through [`wins`].

pub mod pocket;
pub mod streaks;
pub mod tools;
pub mod wins;

use crate::apps::AppId;
use crate::auth::AuthContext;
use crate::households::Role;
use crate::invoices::double_option;
use crate::members::{self, Profile};
use crate::spaces::Viewer;
use crate::{Error, Result, chores, new_id};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;
use wins::{Done, RewardWin, Source};

pub(crate) const MAX_AMOUNT: i64 = 1_000_000;
const MAX_TITLE: usize = 200;
const MAX_TARGET: i32 = 1000;

/// Parents are the owner and the admins.
pub(crate) fn guardian(ctx: &AuthContext) -> bool {
    ctx.role >= Role::Admin
}

pub(crate) fn require_guardian(ctx: &AuthContext) -> Result<()> {
    if guardian(ctx) {
        Ok(())
    } else {
        Err(Error::Forbidden(
            "only parents (the owner and admins) can do this".into(),
        ))
    }
}

pub(crate) async fn currency(db: &PgPool, household_id: Uuid) -> Result<String> {
    crate::assistant::household_currency(db, household_id).await
}

// ---------------------------------------------------------------- prizes

/// What is won: money or words, one of the two.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[schema(as = RewardPrize)]
pub struct Prize {
    /// Money, in the household's currency.
    pub amount_minor: Option<i64>,
    /// Anything else, in words.
    pub prize: Option<String>,
}

impl Prize {
    pub(crate) fn clean(self) -> Result<Prize> {
        let prize = self
            .prize
            .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|p| !p.is_empty());
        if self.amount_minor.is_some() == prize.is_some() {
            return Err(Error::validation(
                "a reward is an amount or something in words, one of the two",
            ));
        }
        if self
            .amount_minor
            .is_some_and(|a| !(1..=MAX_AMOUNT).contains(&a))
        {
            return Err(Error::validation(
                "the reward must be more than 0 and at most 10 000",
            ));
        }
        if prize
            .as_ref()
            .is_some_and(|p| p.chars().count() > MAX_TITLE)
        {
            return Err(Error::validation(format!(
                "Use at most {MAX_TITLE} characters for the reward."
            )));
        }
        Ok(Prize {
            amount_minor: self.amount_minor,
            prize,
        })
    }
}

/// Whether `by` may offer something to `to` (`None`: whoever does it): parents to anyone, other adults
/// to themselves, children to nobody.
pub(crate) async fn check_offer(
    tx: &mut PgConnection,
    household_id: Uuid,
    by: Option<Uuid>,
    to: Option<Uuid>,
) -> Result<()> {
    let refused = || Error::Forbidden("only parents (the owner and admins) offer rewards".into());
    let by = by.ok_or_else(refused)?;
    if !wins::on_for(&mut *tx, household_id, by).await? {
        return Err(Error::NotFound("the rewards app is turned off".into()));
    }
    match wins::who(tx, household_id, by).await? {
        Some((role, _)) if role >= Role::Admin => Ok(()),
        Some((_, Profile::Adult)) if to == Some(by) => Ok(()),
        _ => Err(refused()),
    }
}

// ---------------------------------------------------------------- what is offered

/// How far something offered is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
#[schema(as = RewardState)]
pub enum State {
    Open,
    /// They said it is done; a parent looks at it.
    Waiting,
    /// A parent said that it isn't done yet.
    Rejected,
}

/// Something that can be won.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RewardOffer {
    pub source: Source,
    /// The chore, the task or the reward.
    pub id: Uuid,
    /// What to do; for a streak, the chore.
    pub title: String,
    pub amount_minor: Option<i64>,
    pub prize: Option<String>,
    /// Who can win it; `null`: anyone, or for `family` everyone together.
    pub user_id: Option<Uuid>,
    pub user_name: Option<String>,
    /// How many times it was done, of `target`.
    pub progress: i64,
    /// How many times it takes; `null` for a family goal that a parent says is reached.
    pub target: Option<i64>,
    /// The chore of a streak or of a family goal.
    pub chore_id: Option<Uuid>,
    pub chore_title: Option<String>,
    /// How often its chore repeats: `daily`, `weekly` or `once`.
    pub repeats: Option<String>,
    /// The last day; for a task, the day it is due.
    pub ends_on: Option<NaiveDate>,
    /// The list of a task.
    pub list_id: Option<Uuid>,
    pub state: State,
    /// The member may change it here and end it (`challenge`, `streak` and `family`).
    pub can_manage: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RewardPerson {
    pub user_id: Uuid,
    pub name: String,
    pub is_child: bool,
}

/// One member's page, and what the one who looks at it has to do.
#[derive(Debug, Serialize, ToSchema)]
pub struct RewardPage {
    pub member: RewardPerson,
    pub pocket: pocket::Pocket,
    /// Whose pages this member can open, their own first.
    pub people: Vec<RewardPerson>,
    pub to_win: Vec<RewardOffer>,
    /// The latest first.
    pub won: Vec<RewardWin>,
    /// For parents: what waits for their OK, from everyone.
    pub to_approve: Vec<RewardWin>,
    /// Prizes in words to hand over, to everyone.
    pub to_give: Vec<RewardWin>,
    /// What this member offers to other adults, whose pages they don't see.
    pub offered: Vec<RewardOffer>,
}

#[derive(Debug, Clone, FromRow)]
struct Row {
    id: Uuid,
    kind: Source,
    title: String,
    user_id: Option<Uuid>,
    user_name: Option<String>,
    amount_minor: Option<i64>,
    prize: Option<String>,
    target: Option<i32>,
    chore_id: Option<Uuid>,
    chore_title: Option<String>,
    repeats: Option<String>,
    starts_on: NaiveDate,
    ends_on: Option<NaiveDate>,
    created_by: Option<Uuid>,
    created_at: DateTime<Utc>,
}

const SELECT: &str = "SELECT r.id, r.kind, r.title, r.user_id, u.name AS user_name, r.amount_minor,
        r.prize, r.target, r.chore_id, c.title AS chore_title, c.repeats, r.starts_on, r.ends_on,
        r.created_by, r.created_at
     FROM rewards r LEFT JOIN users u ON u.id = r.user_id LEFT JOIN chores c ON c.id = r.chore_id
     WHERE r.household_id = $1 AND r.closed_at IS NULL AND NOT (r.kind = 'streak' AND c.archived)";

impl Row {
    fn name(&self) -> &str {
        match self.kind {
            Source::Streak => self.chore_title.as_deref().unwrap_or(&self.title),
            _ => &self.title,
        }
    }

    /// Parents manage what is offered to the children, to anyone and to themselves; whoever made an
    /// offer manages it.
    fn managed_by(&self, ctx: &AuthContext) -> bool {
        let theirs = self
            .user_id
            .is_none_or(|u| u == ctx.user_id || ctx.supervised.contains(&u));
        self.created_by == Some(ctx.user_id) || (guardian(ctx) && theirs)
    }

    fn over(&self, today: NaiveDate) -> bool {
        self.ends_on.is_some_and(|d| d < today)
    }

    fn offer(self, ctx: &AuthContext, progress: i64, state: State) -> RewardOffer {
        RewardOffer {
            can_manage: self.managed_by(ctx),
            source: self.kind,
            id: self.id,
            title: self.name().to_string(),
            amount_minor: self.amount_minor,
            prize: self.prize,
            user_id: self.user_id,
            user_name: self.user_name,
            progress,
            target: self.target.map(i64::from),
            chore_id: self.chore_id,
            chore_title: self.chore_title,
            repeats: self.repeats,
            ends_on: self.ends_on,
            list_id: None,
            state,
        }
    }

    fn done<'a>(
        &'a self,
        household_id: Uuid,
        winner: Uuid,
        by: Option<Uuid>,
        on: NaiveDate,
    ) -> Done<'a> {
        Done {
            household_id,
            winner,
            source: self.kind,
            source_id: self.id,
            occurrence: String::new(),
            title: self.name(),
            amount_minor: self.amount_minor,
            prize: self.prize.as_deref(),
            offered_by: self.created_by,
            by,
            approved: false,
            on,
        }
    }
}

async fn row(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<Row> {
    sqlx::query_as(&format!("{SELECT} AND r.id = $2"))
        .bind(household_id)
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("reward"))
}

/// The periods of a chore that count for `user`, in order. A chore given to someone is theirs, whoever
/// ticked it.
async fn periods(tx: &mut PgConnection, r: &Row, user: Uuid) -> Result<Vec<NaiveDate>> {
    let repeats = r.repeats.as_deref().unwrap_or("daily");
    Ok(sqlx::query_scalar(
        "SELECT k.period FROM chore_completions k JOIN chores c ON c.id = k.chore_id
         WHERE k.chore_id = $1 AND k.status = 'approved' AND coalesce(c.assignee_id, k.done_by) = $2
           AND k.period >= $3 AND ($4::date IS NULL OR k.period <= $4)
         ORDER BY k.period",
    )
    .bind(r.chore_id)
    .bind(user)
    .bind(chores::period(repeats, r.starts_on))
    .bind(r.ends_on)
    .fetch_all(tx)
    .await?)
}

/// The chores done for a family goal since it was set.
async fn together(tx: &mut PgConnection, household_id: Uuid, r: &Row) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM chore_completions
         WHERE household_id = $1 AND status = 'approved' AND created_at >= $2
           AND ($3::uuid IS NULL OR chore_id = $3) AND ($4::date IS NULL OR created_at::date <= $4)",
    )
    .bind(household_id)
    .bind(r.created_at)
    .bind(r.chore_id)
    .bind(r.ends_on)
    .fetch_one(tx)
    .await?)
}

/// What `member` can win, as `ctx` may see it.
async fn to_win(
    db: &PgPool,
    ctx: &AuthContext,
    member: &AuthContext,
    today: NaiveDate,
) -> Result<Vec<RewardOffer>> {
    let mut conn = db.acquire().await?;
    let me = member.user_id;
    let on = |app| ctx.apps.contains(app) && member.apps.contains(app);
    let mut out = vec![];

    #[derive(FromRow)]
    struct Count {
        reward_id: Uuid,
        count: i32,
    }
    let counts: Vec<Count> = sqlx::query_as(
        "SELECT reward_id, count FROM reward_progress WHERE household_id = $1 AND user_id = $2",
    )
    .bind(ctx.household_id)
    .bind(me)
    .fetch_all(&mut *conn)
    .await?;
    let said: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT source_id, status FROM reward_wins
         WHERE household_id = $1 AND user_id = $2 AND source = 'challenge'",
    )
    .bind(ctx.household_id)
    .bind(me)
    .fetch_all(&mut *conn)
    .await?;
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "{SELECT} AND (r.user_id IS NULL OR r.user_id = $2) AND (r.ends_on IS NULL OR r.ends_on >= $3)
           AND (r.kind <> 'streak' OR c.assignee_id IS NULL OR c.assignee_id = $2)
         ORDER BY r.created_at"
    ))
    .bind(ctx.household_id)
    .bind(me)
    .bind(today)
    .fetch_all(&mut *conn)
    .await?;
    for r in rows {
        if r.chore_id.is_some() && !on(AppId::Chores) {
            continue;
        }
        let (progress, state) = match r.kind {
            Source::Challenge => {
                let state = match said.iter().find(|(id, _)| *id == r.id) {
                    Some((_, s)) if s == "pending" => State::Waiting,
                    Some((_, s)) if s == "rejected" => State::Rejected,
                    Some(_) => continue,
                    None => State::Open,
                };
                let n = counts.iter().find(|c| c.reward_id == r.id);
                (n.map_or(0, |c| c.count.into()), state)
            }
            Source::Streak => {
                let repeats = r.repeats.clone().unwrap_or_default();
                let done = periods(&mut conn, &r, me).await?;
                let now = chores::period(&repeats, today);
                let target = r.target.unwrap_or(1) as u32;
                let n = streaks::current(&done, &repeats, target, now);
                (n.into(), State::Open)
            }
            _ if r.target.is_some() => (
                together(&mut conn, ctx.household_id, &r).await?,
                State::Open,
            ),
            _ => (0, State::Open),
        };
        out.push(r.offer(ctx, progress, state));
    }

    if on(AppId::Todo) {
        #[derive(FromRow)]
        struct Task {
            id: Uuid,
            list_id: Uuid,
            title: String,
            reward_minor: Option<i64>,
            reward_prize: Option<String>,
            assignee_id: Option<Uuid>,
            assignee_name: Option<String>,
            due_date: Option<NaiveDate>,
            status: Option<String>,
        }
        // To do, or done and not agreed yet, on lists that both of them see.
        let tasks: Vec<Task> = sqlx::query_as(&format!(
            "SELECT t.id, t.list_id, t.title, t.reward_minor, t.reward_prize, t.assignee_id,
                    a.name AS assignee_name, t.due_date, w.status
             FROM todo_tasks t JOIN todo_lists l ON l.id = t.list_id
                  LEFT JOIN users a ON a.id = t.assignee_id
                  LEFT JOIN reward_wins w ON w.source = 'todo' AND w.source_id = t.id AND w.user_id = $2
             WHERE t.household_id = $1 AND NOT l.template
               AND (t.reward_minor IS NOT NULL OR t.reward_prize IS NOT NULL)
               AND ((t.completed_at IS NULL AND (t.assignee_id IS NULL OR t.assignee_id = $2)
                     AND w.status IS DISTINCT FROM 'won')
                    OR (t.completed_at IS NOT NULL AND w.status IN ('pending', 'rejected')))
               AND todo_sees(l.space_id, $2) AND {}
             ORDER BY t.due_date NULLS LAST, t.created_at",
            Viewer::sql("l.space_id", 3)
        ))
        .bind(ctx.household_id)
        .bind(me)
        .bind(Viewer::of(ctx).bind())
        .fetch_all(&mut *conn)
        .await?;
        out.extend(tasks.into_iter().map(|t| RewardOffer {
            source: Source::Todo,
            id: t.id,
            title: t.title,
            amount_minor: t.reward_minor,
            prize: t.reward_prize,
            user_id: t.assignee_id,
            user_name: t.assignee_name,
            progress: 0,
            target: Some(1),
            chore_id: None,
            chore_title: None,
            repeats: None,
            ends_on: t.due_date,
            list_id: Some(t.list_id),
            state: match t.status.as_deref() {
                Some("pending") => State::Waiting,
                Some("rejected") => State::Rejected,
                _ => State::Open,
            },
            can_manage: false,
        }));
    }

    if on(AppId::Chores) {
        let board = chores::board(db, member, today).await?;
        out.extend(board.chores.into_iter().filter_map(|c| {
            let money = Some(c.reward_minor).filter(|m| *m > 0);
            let theirs = c.assignee_id.is_none_or(|a| a == me);
            if !theirs || (money.is_none() && c.reward_prize.is_none()) {
                return None;
            }
            let state = match &c.done {
                None => State::Open,
                Some(d) if d.done_by != me && c.assignee_id.is_none() => return None,
                Some(d) if d.status == "pending" => State::Waiting,
                Some(d) if d.status == "rejected" => State::Rejected,
                Some(_) => return None,
            };
            Some(RewardOffer {
                source: Source::Chore,
                id: c.id,
                title: c.title,
                amount_minor: money,
                prize: c.reward_prize,
                user_id: c.assignee_id,
                user_name: c.assignee_name,
                progress: 0,
                target: Some(1),
                chore_id: Some(c.id),
                chore_title: None,
                repeats: Some(c.repeats),
                ends_on: None,
                list_id: None,
                state,
                can_manage: false,
            })
        }));
    }
    Ok(out)
}

/// The page of `member` (the one who asks when `None`).
pub async fn page(
    db: &PgPool,
    ctx: &AuthContext,
    member: Option<Uuid>,
    today: NaiveDate,
) -> Result<RewardPage> {
    let id = member.unwrap_or(ctx.user_id);
    pocket::check(ctx, id)?;
    pocket::pay_due(db, ctx.household_id, today).await?;
    let people: Vec<RewardPerson> = pocket::members(db, ctx)
        .await?
        .into_iter()
        .map(|(user_id, name)| RewardPerson {
            is_child: ctx.supervised.contains(&user_id)
                || (user_id == ctx.user_id && ctx.policy.profile == Profile::Child),
            user_id,
            name,
        })
        .collect();
    let find = people.iter().find(|p| p.user_id == id);
    let (name, is_child) = find
        .map(|p| (p.name.clone(), p.is_child))
        .ok_or_else(|| Error::not_found("member"))?;
    let to_win = if id == ctx.user_id {
        to_win(db, ctx, ctx, today).await?
    } else {
        let member = members::context(db, ctx.household_id, id).await?;
        to_win(db, ctx, &member, today).await?
    };
    let seen: Vec<Uuid> = people.iter().map(|p| p.user_id).collect();
    let offered = sqlx::query_as::<_, Row>(&format!(
        "{SELECT} AND r.created_by = $2 AND r.user_id IS NOT NULL AND NOT r.user_id = ANY($3)
           AND (r.ends_on IS NULL OR r.ends_on >= $4)
           AND NOT EXISTS (SELECT 1 FROM reward_wins w WHERE w.source = 'challenge'
                           AND w.source_id = r.id AND w.status IN ('won', 'taken_back'))
         ORDER BY r.created_at"
    ))
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(&seen)
    .bind(today)
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| r.offer(ctx, 0, State::Open))
    .collect();
    Ok(RewardPage {
        pocket: pocket::pocket(db, ctx, id, name.clone()).await?,
        member: RewardPerson {
            user_id: id,
            name,
            is_child,
        },
        people,
        to_win,
        won: wins::of(db, ctx.household_id, id).await?,
        to_approve: wins::waiting(db, ctx).await?,
        to_give: wins::to_give(db, ctx).await?,
        offered,
    })
}

// ---------------------------------------------------------------- offering

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewReward {
    /// `challenge` (something in words), `streak` (a chore several times in a row) or `family` (a goal
    /// of everyone together).
    pub kind: String,
    /// What to do or to reach; a streak has the title of its chore.
    #[serde(default)]
    pub title: String,
    /// Who can win it: parents give anyone, `null` is whoever does it; others only themselves.
    pub user_id: Option<Uuid>,
    /// Money or words: what is won.
    pub reward: Prize,
    /// How many times: of the challenge (1 by default), in a row for a streak, chores done together for
    /// a family goal. A family goal without it is reached when a parent says so.
    pub target: Option<i32>,
    /// The chore of a streak; for a family goal, the only one that counts.
    pub chore_id: Option<Uuid>,
    /// The last day it can be won.
    pub ends_on: Option<NaiveDate>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateReward {
    pub title: Option<String>,
    pub reward: Option<Prize>,
    pub target: Option<i32>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<NaiveDate>)]
    pub ends_on: Option<Option<NaiveDate>>,
}

fn clean_title(title: &str) -> Result<String> {
    let t = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() || t.chars().count() > MAX_TITLE {
        return Err(Error::validation(format!(
            "Say what to do, in at most {MAX_TITLE} characters."
        )));
    }
    Ok(t)
}

fn check_target(kind: Source, target: Option<i32>) -> Result<()> {
    let least = if kind == Source::Streak { 2 } else { 1 };
    match target {
        Some(n) if !(least..=MAX_TARGET).contains(&n) => Err(Error::validation(format!(
            "How many times is between {least} and {MAX_TARGET}."
        ))),
        None if kind == Source::Streak => Err(Error::validation("say how many times in a row")),
        _ => Ok(()),
    }
}

pub async fn create(
    db: &PgPool,
    ctx: &AuthContext,
    input: NewReward,
    today: NaiveDate,
) -> Result<Uuid> {
    let kind = match input.kind.as_str() {
        "challenge" => Source::Challenge,
        "streak" => Source::Streak,
        "family" => Source::Family,
        _ => return Err(Error::validation("kind is challenge, streak or family")),
    };
    let mut tx = db.begin().await?;
    check_offer(&mut tx, ctx.household_id, Some(ctx.user_id), input.user_id).await?;
    if let Some(user) = input.user_id
        && !wins::on_for(&mut tx, ctx.household_id, user).await?
    {
        return Err(Error::validation("this person doesn't use Rewards"));
    }
    if kind == Source::Family && input.user_id.is_some() {
        return Err(Error::validation("a goal of the family is for everyone"));
    }
    let prize = input.reward.clean()?;
    let target = input.target.or((kind == Source::Challenge).then_some(1));
    check_target(kind, target)?;
    if input.ends_on.is_some_and(|d| d < today) {
        return Err(Error::validation("the last day is already over"));
    }
    if let Some(chore) = input.chore_id {
        if kind == Source::Challenge {
            return Err(Error::validation("a challenge has no chore"));
        }
        ctx.apps.require(AppId::Chores)?;
        let found: Option<(String, Option<Uuid>)> = sqlx::query_as(
            "SELECT repeats, assignee_id FROM chores
             WHERE id = $1 AND household_id = $2 AND NOT archived",
        )
        .bind(chore)
        .bind(ctx.household_id)
        .fetch_optional(&mut *tx)
        .await?;
        let (repeats, assignee) = found.ok_or_else(|| Error::not_found("chore"))?;
        if kind == Source::Streak && repeats == "once" {
            return Err(Error::validation("this chore doesn't repeat"));
        }
        if assignee.is_some() && input.user_id.is_some() && assignee != input.user_id {
            return Err(Error::validation("this chore is someone else's"));
        }
    } else if kind == Source::Streak {
        return Err(Error::validation("say which chore"));
    }
    if kind == Source::Family && target.is_some() {
        ctx.apps.require(AppId::Chores)?;
    }
    let title = match kind {
        Source::Streak => String::new(),
        _ => clean_title(&input.title)?,
    };
    let id = new_id();
    sqlx::query(
        "INSERT INTO rewards (id, household_id, kind, title, user_id, amount_minor, prize, target,
                              chore_id, starts_on, ends_on, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(kind)
    .bind(title)
    .bind(input.user_id)
    .bind(prize.amount_minor)
    .bind(prize.prize)
    .bind(target)
    .bind(input.chore_id)
    .bind(today)
    .bind(input.ends_on)
    .bind(ctx.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

/// One this member may change. Those they can't see aren't there.
async fn managed(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<Row> {
    let r = row(db, ctx.household_id, id).await?;
    if r.managed_by(ctx) {
        return Ok(r);
    }
    if r.user_id.is_none_or(|u| u == ctx.user_id) {
        require_guardian(ctx)?;
    }
    Err(Error::not_found("reward"))
}

pub async fn update(db: &PgPool, ctx: &AuthContext, id: Uuid, input: UpdateReward) -> Result<()> {
    let r = managed(db, ctx, id).await?;
    if input.target.is_some() && r.target.is_none() {
        return Err(Error::validation("this goal doesn't count anything"));
    }
    check_target(r.kind, input.target.or(r.target))?;
    let title = match (&input.title, r.kind) {
        (Some(t), k) if k != Source::Streak => Some(clean_title(t)?),
        _ => None,
    };
    let prize = input.reward.map(Prize::clean).transpose()?;
    sqlx::query(
        "UPDATE rewards SET title = coalesce($3, title), target = coalesce($4, target),
                amount_minor = CASE WHEN $5 THEN $6 ELSE amount_minor END,
                prize = CASE WHEN $5 THEN $7 ELSE prize END,
                ends_on = CASE WHEN $8 THEN $9 ELSE ends_on END
         WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(title)
    .bind(input.target)
    .bind(prize.is_some())
    .bind(prize.as_ref().and_then(|p| p.amount_minor))
    .bind(prize.as_ref().and_then(|p| p.prize.clone()))
    .bind(input.ends_on.is_some())
    .bind(input.ends_on.flatten())
    .execute(db)
    .await?;
    Ok(())
}

/// Offer it no more. What was won with it stays.
pub async fn end(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    managed(db, ctx, id).await?;
    sqlx::query("UPDATE rewards SET closed_at = now() WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(ctx.household_id)
        .execute(db)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------- getting there

#[derive(Debug, Deserialize, ToSchema)]
pub struct RewardProgress {
    /// How many times it is done now. At the target, it is done.
    pub count: i32,
    /// For parents: the child it is about.
    pub user_id: Option<Uuid>,
}

/// How far a member is with a challenge. Reaching its target wins it, or asks a parent.
pub async fn progress(
    db: &PgPool,
    ctx: &AuthContext,
    id: Uuid,
    input: RewardProgress,
    today: NaiveDate,
) -> Result<()> {
    let user = input.user_id.unwrap_or(ctx.user_id);
    pocket::check(ctx, user)?;
    let r = row(db, ctx.household_id, id).await?;
    if r.user_id.is_some_and(|u| u != user) {
        return Err(Error::not_found("reward"));
    }
    if r.kind != Source::Challenge {
        return Err(Error::validation("this one counts by itself"));
    }
    if r.over(today) {
        return Err(Error::Conflict("this challenge is over".into()));
    }
    let target = r.target.unwrap_or(1);
    let mut tx = db.begin().await?;
    let won: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM reward_wins WHERE source = 'challenge' AND source_id = $1
                        AND user_id = $2 AND status IN ('won', 'taken_back'))",
    )
    .bind(id)
    .bind(user)
    .fetch_one(&mut *tx)
    .await?;
    if won {
        return Err(Error::Conflict("this challenge is already won".into()));
    }
    let count = input.count.clamp(0, target);
    sqlx::query(
        "INSERT INTO reward_progress (reward_id, household_id, user_id, count)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (reward_id, user_id) DO UPDATE SET count = EXCLUDED.count",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(user)
    .bind(count)
    .execute(&mut *tx)
    .await?;
    if count == target {
        wins::win(
            &mut tx,
            r.done(ctx.household_id, user, Some(ctx.user_id), today),
        )
        .await?;
    } else {
        sqlx::query(
            "DELETE FROM reward_wins WHERE source = 'challenge' AND source_id = $1 AND user_id = $2
               AND status = 'pending'",
        )
        .bind(id)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// A parent says that a goal of the family is reached: everyone wins it.
pub async fn reached(db: &PgPool, ctx: &AuthContext, id: Uuid, today: NaiveDate) -> Result<()> {
    require_guardian(ctx)?;
    let r = row(db, ctx.household_id, id).await?;
    if r.kind != Source::Family || r.target.is_some() {
        return Err(Error::validation("this one counts by itself"));
    }
    let mut tx = db.begin().await?;
    family_wins(&mut tx, ctx.household_id, &r, Some(ctx.user_id), today).await?;
    tx.commit().await?;
    Ok(())
}

async fn family_wins(
    tx: &mut PgConnection,
    household_id: Uuid,
    r: &Row,
    by: Option<Uuid>,
    today: NaiveDate,
) -> Result<()> {
    let closed =
        sqlx::query("UPDATE rewards SET closed_at = now() WHERE id = $1 AND closed_at IS NULL")
            .bind(r.id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if closed == 0 {
        return Ok(());
    }
    let everyone: Vec<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM household_members WHERE household_id = $1 AND profile <> 'guest'
         ORDER BY joined_at",
    )
    .bind(household_id)
    .fetch_all(&mut *tx)
    .await?;
    for user in everyone {
        let done = Done {
            approved: true,
            ..r.done(household_id, user, by, today)
        };
        wins::win(&mut *tx, done).await?;
    }
    Ok(())
}

/// A chore was done, and agreed to: it may complete a streak of `user` or a goal of the family.
pub(crate) async fn chore_done(
    tx: &mut PgConnection,
    household_id: Uuid,
    chore: Uuid,
    user: Uuid,
    by: Uuid,
    today: NaiveDate,
) -> Result<()> {
    // Locked, so that of two chores done at once the second one counts the first.
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "{SELECT} AND (r.chore_id = $2 OR (r.kind = 'family' AND r.chore_id IS NULL))
           AND r.target IS NOT NULL AND r.kind <> 'challenge'
           AND (r.user_id IS NULL OR r.user_id = $3)
         ORDER BY r.id FOR UPDATE OF r"
    ))
    .bind(household_id)
    .bind(chore)
    .bind(user)
    .fetch_all(&mut *tx)
    .await?;
    for r in rows {
        let target = r.target.unwrap_or(1);
        if r.kind == Source::Family {
            if together(&mut *tx, household_id, &r).await? >= target.into() {
                family_wins(&mut *tx, household_id, &r, Some(by), today).await?;
            }
            continue;
        }
        let done = periods(&mut *tx, &r, user).await?;
        let repeats = r.repeats.as_deref().unwrap_or("daily");
        let due = i64::from(streaks::reached(&done, repeats, target as u32));
        let made: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM reward_wins
             WHERE source = 'streak' AND source_id = $1 AND user_id = $2",
        )
        .bind(r.id)
        .bind(user)
        .fetch_one(&mut *tx)
        .await?;
        for n in made + 1..=due {
            let done = Done {
                occurrence: n.to_string(),
                approved: true,
                ..r.done(household_id, user, Some(by), today)
            };
            wins::win(&mut *tx, done).await?;
        }
    }
    Ok(())
}

/// Tell the winner in their Inbox, unless they did it themselves. A chore is won too often for that.
async fn tell(tx: &mut PgConnection, win: Uuid, by: Option<Uuid>) -> Result<()> {
    crate::inbox::notices::won(tx, win, by).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prize_is_money_or_words() {
        let p = |amount_minor, prize: Option<&str>| {
            Prize {
                amount_minor,
                prize: prize.map(Into::into),
            }
            .clean()
        };
        assert_eq!(p(Some(500), Some(" ")).unwrap().prize, None);
        assert_eq!(
            p(None, Some(" Cinema  tickets ")).unwrap().prize.as_deref(),
            Some("Cinema tickets")
        );
        assert!(p(None, None).is_err());
        assert!(p(Some(500), Some("Cinema")).is_err());
        assert!(p(Some(0), None).is_err());
        assert!(p(Some(MAX_AMOUNT + 1), None).is_err());
    }
}
