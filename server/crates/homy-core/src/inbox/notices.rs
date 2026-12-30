//! What a member is told in their Inbox, with nothing to decide: something was shared with them,
//! they were added to a space, a task was given to them, or they won something. Each notice stays until they say "Got it".
//!
//! A notice only points to its item: names are read when it is shown, and what the member can't see
//! any more isn't. Telling never makes the action itself fail.

use crate::apps::AppId;
use crate::auth::AuthContext;
use crate::rewards::wins::{self, RewardWin};
use crate::shared_items::{self, SharedItem};
use crate::spaces::{self, SpaceInfo, Viewer};
use crate::{Result, new_id};
use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

/// The most notices shown at once; the older ones follow once these are read.
const MAX: i64 = 200;
/// Things of one kind shared by someone within this time are one entry.
const TOGETHER: TimeDelta = TimeDelta::minutes(10);

/// Tell the members who now see an item that it was shared with them: those of `to` who didn't see
/// `from`, but for guests (who have no Inbox) and `quiet`, who did it.
pub async fn shared(
    db: &PgPool,
    household_id: Uuid,
    by: Uuid,
    quiet: &[Uuid],
    item: (&str, Uuid),
    from: Uuid,
    to: Uuid,
) {
    // An Inbox item is in their Inbox already.
    if from == to || item.0 == "inbox_item" {
        return;
    }
    let done = sqlx::query(
        "WITH sees AS (
           SELECT s.id AS space_id, m.user_id
           FROM spaces s JOIN household_members m ON m.household_id = s.household_id
           WHERE s.household_id = $1 AND s.id IN ($6, $7) AND m.profile <> 'guest'
             AND (s.kind = 'family' OR s.owner_user_id = m.user_id
                  OR EXISTS (SELECT 1 FROM space_members x
                             WHERE x.space_id = s.id AND x.user_id = m.user_id))
         )
         INSERT INTO inbox_notices (id, household_id, user_id, kind, by_user, item_kind, item_id, space_id)
         SELECT gen_random_uuid(), $1, n.user_id, 'shared', $2, $4, $5, $7 FROM sees n
         WHERE n.space_id = $7 AND n.user_id <> $2 AND NOT n.user_id = ANY($3)
           AND NOT EXISTS (SELECT 1 FROM sees o WHERE o.space_id = $6 AND o.user_id = n.user_id)
         ON CONFLICT (user_id, kind, item_kind, item_id) DO UPDATE
           SET by_user = EXCLUDED.by_user, space_id = EXCLUDED.space_id, created_at = now()",
    )
    .bind(household_id)
    .bind(by)
    .bind(quiet)
    .bind(item.0)
    .bind(item.1)
    .bind(from)
    .bind(to)
    .execute(db)
    .await;
    if let Err(e) = done {
        tracing::warn!("telling who an item is shared with: {e}");
    }
}

/// Tell a member that they were added to a space.
pub async fn added(db: &PgPool, household_id: Uuid, by: Uuid, space: Uuid, user: Uuid) {
    if by == user {
        return;
    }
    let done = sqlx::query(
        "INSERT INTO inbox_notices (id, household_id, user_id, kind, by_user, item_kind, item_id, space_id)
         VALUES ($1, $2, $3, 'space', $4, 'space', $5, $5)
         ON CONFLICT (user_id, kind, item_kind, item_id) DO UPDATE
           SET by_user = EXCLUDED.by_user, created_at = now()",
    )
    .bind(new_id())
    .bind(household_id)
    .bind(user)
    .bind(by)
    .bind(space)
    .execute(db)
    .await;
    if let Err(e) = done {
        tracing::warn!("telling a member about a space: {e}");
    }
}

/// A task was given to a member, in the transaction that gives it. The Todo app decides whether there
/// is someone to tell.
pub(crate) async fn given(
    tx: &mut sqlx::PgConnection,
    household_id: Uuid,
    by: Uuid,
    task: Uuid,
    user: Uuid,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO inbox_notices (id, household_id, user_id, kind, by_user, item_kind, item_id)
         SELECT $1, $2, $3, 'task', $4, 'task', $5 FROM household_members
         WHERE household_id = $2 AND user_id = $3 AND profile <> 'guest'
         ON CONFLICT (user_id, kind, item_kind, item_id) DO UPDATE
           SET by_user = EXCLUDED.by_user, created_at = now()",
    )
    .bind(new_id())
    .bind(household_id)
    .bind(user)
    .bind(by)
    .bind(task)
    .execute(tx)
    .await?;
    Ok(())
}

/// A member won something, in the transaction that decides it. They know it themselves when they did it,
/// and a chore is won too often to be told each time.
pub(crate) async fn won(tx: &mut sqlx::PgConnection, win: Uuid, by: Option<Uuid>) -> Result<()> {
    sqlx::query(
        "INSERT INTO inbox_notices (id, household_id, user_id, kind, by_user, item_kind, item_id)
         SELECT $2, household_id, user_id, 'reward', $3, 'reward', id FROM reward_wins
         WHERE id = $1 AND source <> 'chore' AND $3 IS NOT NULL AND user_id <> $3
         ON CONFLICT (user_id, kind, item_kind, item_id) DO UPDATE
           SET by_user = EXCLUDED.by_user, created_at = now()",
    )
    .bind(win)
    .bind(new_id())
    .bind(by)
    .execute(tx)
    .await?;
    Ok(())
}

/// A task given to the member, as the Inbox shows it.
#[derive(Debug, Serialize, FromRow, ToSchema)]
pub struct GivenTask {
    pub id: Uuid,
    pub title: String,
    pub list_name: String,
    pub description: String,
    pub due_date: Option<NaiveDate>,
}

/// Those of `ids` that are still the member's to do, in lists they see.
async fn tasks(db: &PgPool, ctx: &AuthContext, v: &Viewer, ids: &[Uuid]) -> Result<Vec<GivenTask>> {
    if ids.is_empty() || !ctx.apps.contains(AppId::Todo) {
        return Ok(vec![]);
    }
    Ok(sqlx::query_as(&format!(
        "SELECT t.id, t.title, l.name AS list_name, t.description, t.due_date
         FROM todo_tasks t JOIN todo_lists l ON l.id = t.list_id
         WHERE t.household_id = $1 AND t.id = ANY($2) AND t.assignee_id = $3
           AND t.completed_at IS NULL AND {}",
        Viewer::sql("l.space_id", 4)
    ))
    .bind(ctx.household_id)
    .bind(ids)
    .bind(ctx.user_id)
    .bind(v.bind())
    .fetch_all(db)
    .await?)
}

/// The notices a member has read.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ReadNotices {
    pub ids: Vec<Uuid>,
}

pub async fn done(db: &PgPool, ctx: &AuthContext, ids: &[Uuid]) -> Result<()> {
    sqlx::query(
        "DELETE FROM inbox_notices WHERE household_id = $1 AND user_id = $2 AND id = ANY($3)",
    )
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(ids)
    .execute(db)
    .await?;
    Ok(())
}

/// A notice, or several told together, ready to show.
pub struct Told {
    /// The notices to mark as read.
    pub ids: Vec<Uuid>,
    pub at: DateTime<Utc>,
    pub by_name: String,
    pub about: About,
}

pub enum About {
    Shared {
        space_id: Uuid,
        items: Vec<SharedItem>,
    },
    Space(Box<SpaceInfo>),
    Task(GivenTask),
    Won(Box<RewardWin>),
}

#[derive(FromRow)]
struct Row {
    id: Uuid,
    kind: String,
    by_user: Uuid,
    by_name: String,
    item_kind: String,
    item_id: Uuid,
    space_id: Option<Uuid>,
    created_at: DateTime<Utc>,
}

/// What this member hasn't read yet, the latest first.
pub async fn list(db: &PgPool, ctx: &AuthContext, v: &Viewer) -> Result<Vec<Told>> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT n.id, n.kind, n.by_user, u.name AS by_name, n.item_kind, n.item_id, n.space_id,
                n.created_at
         FROM inbox_notices n JOIN users u ON u.id = n.by_user
         WHERE n.household_id = $1 AND n.user_id = $2
         ORDER BY n.created_at DESC, n.id LIMIT $3",
    )
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(MAX)
    .fetch_all(db)
    .await?;
    if rows.is_empty() {
        return Ok(vec![]);
    }
    let asked: Vec<(&str, Uuid)> = rows
        .iter()
        .filter(|r| r.kind == "shared")
        .map(|r| (r.item_kind.as_str(), r.item_id))
        .collect();
    let mut items = shared_items::named(db, v, ctx.apps, &asked).await?;
    let given: Vec<Uuid> = rows
        .iter()
        .filter(|r| r.kind == "task")
        .map(|r| r.item_id)
        .collect();
    let mut given = tasks(db, ctx, v, &given).await?;
    let mut won = match ctx.apps.contains(AppId::Rewards) && rows.iter().any(|r| r.kind == "reward")
    {
        true => wins::of(db, ctx.household_id, ctx.user_id).await?,
        false => vec![],
    };
    let mut in_spaces = match rows.iter().any(|r| r.kind == "space") {
        true => spaces::list(db, v).await?,
        false => vec![],
    };
    let mut out: Vec<Told> = Vec::new();
    // The person and kind of thing of each entry of `out`, to put the next ones with it.
    let mut groups: Vec<Option<(Uuid, String)>> = Vec::new();
    for r in rows {
        match r.kind.as_str() {
            "shared" => {
                let found = items
                    .iter()
                    .position(|i| i.kind == r.item_kind && i.id == r.item_id);
                let Some(item) = found.map(|i| items.swap_remove(i)) else {
                    continue;
                };
                let group = (r.by_user, r.item_kind);
                let with = out.iter_mut().zip(&groups).find(|(t, g)| {
                    g.as_ref() == Some(&group)
                        && t.at - r.created_at <= TOGETHER
                        && matches!(&t.about, About::Shared { space_id, .. } if *space_id == item.space_id)
                });
                if let Some((told, _)) = with
                    && let About::Shared { items, .. } = &mut told.about
                {
                    told.ids.push(r.id);
                    items.push(item);
                    continue;
                }
                out.push(Told {
                    ids: vec![r.id],
                    at: r.created_at,
                    by_name: r.by_name,
                    about: About::Shared {
                        space_id: item.space_id,
                        items: vec![item],
                    },
                });
                groups.push(Some(group));
            }
            "space" => {
                let found = in_spaces.iter().position(|s| Some(s.id) == r.space_id);
                if let Some(i) = found {
                    out.push(Told {
                        ids: vec![r.id],
                        at: r.created_at,
                        by_name: r.by_name,
                        about: About::Space(Box::new(in_spaces.swap_remove(i))),
                    });
                    groups.push(None);
                }
            }
            "task" => {
                if let Some(i) = given.iter().position(|t| t.id == r.item_id) {
                    out.push(Told {
                        ids: vec![r.id],
                        at: r.created_at,
                        by_name: r.by_name,
                        about: About::Task(given.swap_remove(i)),
                    });
                    groups.push(None);
                }
            }
            "reward" => {
                if let Some(i) = won.iter().position(|w| w.id == r.item_id) {
                    out.push(Told {
                        ids: vec![r.id],
                        at: r.created_at,
                        by_name: r.by_name,
                        about: About::Won(Box::new(won.swap_remove(i))),
                    });
                    groups.push(None);
                }
            }
            _ => {}
        }
    }
    Ok(out)
}
