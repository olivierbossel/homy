//! Tasks and their sub-tasks (tasks with a `parent_id`, one level).

use super::attachments::{self, TodoAttachment};
use super::repeat::{self, TodoRepeat};
use super::{
    TodoList, TodoPerson, editable, insert_before, is_template, lock_list, notices, one_list,
    people, renumber, seen,
};
use crate::invoices::double_option;
use crate::rewards::wins::{self, Done, Source};
use crate::rewards::{self, Prize};
use crate::spaces::Viewer;
use crate::storage::{Stores, place};
use crate::{Error, Result, digests, new_id};
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::{FromRow, PgExecutor, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

const MAX_TITLE: usize = 300;
const MAX_DESCRIPTION: usize = 20_000;
/// Tasks added in one go (pasted lines).
const MAX_ADDED: usize = 100;
/// Tasks on a list, sub-tasks and completed ones included.
const MAX_TASKS: i64 = 5_000;

/// How much a task matters. Kept as a number, so that the database sorts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[repr(i16)]
pub enum TodoPriority {
    Low = 1,
    Medium = 2,
    High = 3,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct TodoTask {
    pub id: Uuid,
    pub list_id: Uuid,
    pub section_id: Option<Uuid>,
    /// The task it is a sub-task of.
    pub parent_id: Option<Uuid>,
    pub title: String,
    pub description: String,
    /// `null` while nobody gave it one.
    pub priority: Option<TodoPriority>,
    /// Who does it; `null` means nobody in particular.
    pub assignee_id: Option<Uuid>,
    pub assignee_name: Option<String>,
    pub due_date: Option<NaiveDate>,
    /// A time on that day, wherever the member is.
    #[schema(value_type = Option<String>)]
    pub due_time: Option<NaiveTime>,
    /// Completing it makes the next one.
    #[schema(value_type = Option<TodoRepeat>)]
    pub repeat: Option<Json<TodoRepeat>>,
    pub position: i32,
    pub completed_at: Option<DateTime<Utc>>,
    pub completed_by_name: Option<String>,
    pub comment_count: i64,
    pub attachment_count: i64,
    /// What doing it wins (the Rewards app): money, in the household's currency.
    pub reward_minor: Option<i64>,
    /// Or something else, in words.
    pub reward_prize: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// A task of the member, with the list it is on.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct MyTodo {
    #[sqlx(flatten)]
    #[serde(flatten)]
    pub task: TodoTask,
    pub list_name: String,
    pub space_id: Uuid,
    /// Sub-tasks: the name of their task.
    pub parent_title: Option<String>,
    /// Its sub-tasks, and how many are done.
    pub subtasks: i64,
    pub subtasks_done: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TodoTaskDetail {
    pub task: TodoTask,
    pub list: TodoList,
    /// Sub-tasks: their task.
    pub parent: Option<TodoTask>,
    pub subtasks: Vec<TodoTask>,
    pub comments: Vec<super::comments::TodoComment>,
    pub attachments: Vec<TodoAttachment>,
    /// Who it can be given to.
    pub people: Vec<TodoPerson>,
    /// The member may complete it: they change the list, or it is theirs.
    pub can_complete: bool,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct NewTodoTask {
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub priority: Option<TodoPriority>,
    pub section_id: Option<Uuid>,
    /// Makes it a sub-task of that task.
    pub parent_id: Option<Uuid>,
    pub assignee_id: Option<Uuid>,
    pub due_date: Option<NaiveDate>,
    #[schema(value_type = Option<String>)]
    pub due_time: Option<NaiveTime>,
    /// Needs a day; a sub-task doesn't repeat.
    pub repeat: Option<TodoRepeat>,
    /// What doing it wins. Parents offer it to anyone, other adults on their own tasks; a sub-task has
    /// none.
    pub reward: Option<Prize>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewTodoTasks {
    pub tasks: Vec<NewTodoTask>,
}

/// What to change; `null` empties the priority, the person, the day, the time, the repeat and the
/// reward.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateTodoTask {
    pub title: Option<String>,
    pub description: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<TodoPriority>)]
    pub priority: Option<Option<TodoPriority>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<Uuid>)]
    pub assignee_id: Option<Option<Uuid>>,
    /// Without a day there is no time and no repeat either.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<NaiveDate>)]
    pub due_date: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub due_time: Option<Option<NaiveTime>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<TodoRepeat>)]
    pub repeat: Option<Option<TodoRepeat>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<Prize>)]
    pub reward: Option<Option<Prize>>,
}

/// Where a task goes. A sub-task only moves among those of its task.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct MoveTodoTask {
    /// Another list; its sub-tasks go with it.
    pub list_id: Option<Uuid>,
    /// The section it goes to; without it, no section.
    pub section_id: Option<Uuid>,
    /// The task it goes in front of; without it, it goes last.
    pub before: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TodoDone {
    pub done: bool,
}

const SELECT: &str = "SELECT t.id, t.list_id, t.section_id, t.parent_id, t.title, t.description,
        t.priority, t.assignee_id, a.name AS assignee_name, t.due_date, t.due_time, t.repeat,
        t.position, t.completed_at, d.name AS completed_by_name, t.created_at, t.reward_minor,
        t.reward_prize,
        (SELECT count(*) FROM todo_comments c WHERE c.task_id = t.id) AS comment_count,
        (SELECT count(*) FROM todo_attachments f WHERE f.task_id = t.id) AS attachment_count";
const FROM: &str = "FROM todo_tasks t
     LEFT JOIN users a ON a.id = t.assignee_id
     LEFT JOIN users d ON d.id = t.completed_by";

fn clean_title(title: &str) -> Result<String> {
    let t = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() {
        return Err(Error::validation("a task needs a name"));
    }
    if t.chars().count() > MAX_TITLE {
        return Err(Error::validation(format!(
            "Use at most {MAX_TITLE} characters for the name of a task."
        )));
    }
    Ok(t)
}

fn clean_description(text: &str) -> Result<String> {
    let t = text.trim();
    if t.chars().count() > MAX_DESCRIPTION {
        return Err(Error::validation("this description is too long"));
    }
    Ok(t.to_string())
}

/// All that is on a list: open tasks in order, then the completed ones, the latest first.
pub(super) async fn of_list(db: &PgPool, list: Uuid) -> Result<Vec<TodoTask>> {
    Ok(sqlx::query_as(&format!(
        "{SELECT} {FROM} WHERE t.list_id = $1
         ORDER BY t.completed_at DESC NULLS FIRST, t.position, t.created_at, t.id"
    ))
    .bind(list)
    .fetch_all(db)
    .await?)
}

async fn row<'e>(db: impl PgExecutor<'e>, id: Uuid) -> Result<TodoTask> {
    sqlx::query_as(&format!("{SELECT} {FROM} WHERE t.id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("task"))
}

/// A task the member sees, and the space of its list.
pub(super) async fn find(db: &PgPool, v: &Viewer, id: Uuid) -> Result<(TodoTask, Uuid)> {
    let list: Uuid =
        sqlx::query_scalar("SELECT list_id FROM todo_tasks WHERE id = $1 AND household_id = $2")
            .bind(id)
            .bind(v.household_id)
            .fetch_optional(db)
            .await?
            .ok_or_else(|| Error::not_found("task"))?;
    let space = seen(db, v, list)
        .await
        .map_err(|_| Error::not_found("task"))?;
    Ok((row(db, id).await?, space))
}

async fn find_editable(db: &PgPool, v: &Viewer, id: Uuid) -> Result<(TodoTask, Uuid)> {
    let (task, space) = find(db, v, id).await?;
    v.require_edit(space)?;
    Ok((task, space))
}

/// Whether the member may tick it: they change the list, or it is theirs, or part of a task of theirs.
fn may_complete(v: &Viewer, space: Uuid, task: &TodoTask, parent: Option<&TodoTask>) -> bool {
    let theirs = |t: &TodoTask| t.assignee_id.is_some() && t.assignee_id == v.user_id;
    v.can_edit(space) || theirs(task) || parent.is_some_and(theirs)
}

pub async fn get(db: &PgPool, v: &Viewer, id: Uuid) -> Result<TodoTaskDetail> {
    let (task, space) = find(db, v, id).await?;
    let parent = match task.parent_id {
        Some(p) => Some(row(db, p).await?),
        None => None,
    };
    let subtasks = sqlx::query_as(&format!(
        "{SELECT} {FROM} WHERE t.parent_id = $1 ORDER BY t.position, t.created_at, t.id"
    ))
    .bind(id)
    .fetch_all(db)
    .await?;
    let list = one_list(db, v, task.list_id).await?;
    Ok(TodoTaskDetail {
        subtasks,
        comments: super::comments::of_task(db, v, id).await?,
        people: people(db, v.household_id, space).await?,
        attachments: attachments::of_task(db, id).await?,
        can_complete: !list.template && may_complete(v, space, &task, parent.as_ref()),
        list,
        parent,
        task,
    })
}

/// The member's open tasks: given to them, in any space they see, or on their own lists and given
/// to nobody. Of those, sub-tasks only come when they have a day.
pub async fn mine(db: &PgPool, v: &Viewer) -> Result<Vec<MyTodo>> {
    Ok(sqlx::query_as(&format!(
        "{SELECT}, l.name AS list_name, l.space_id, p.title AS parent_title,
            (SELECT count(*) FROM todo_tasks s WHERE s.parent_id = t.id) AS subtasks,
            (SELECT count(*) FROM todo_tasks s
             WHERE s.parent_id = t.id AND s.completed_at IS NOT NULL) AS subtasks_done
         {FROM}
         JOIN todo_lists l ON l.id = t.list_id
         LEFT JOIN todo_tasks p ON p.id = t.parent_id
         WHERE t.household_id = $1 AND t.completed_at IS NULL AND NOT l.template AND {}
           AND (t.assignee_id = $3
                OR (t.assignee_id IS NULL AND l.space_id = $4
                    AND (t.parent_id IS NULL OR t.due_date IS NOT NULL)))
         ORDER BY t.due_date NULLS LAST, t.priority DESC NULLS LAST, t.due_time NULLS LAST,
                  lower(l.name), t.position, t.created_at, t.id",
        Viewer::sql("l.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(v.bind())
    .bind(v.user_id)
    .bind(v.personal())
    .fetch_all(db)
    .await?)
}

async fn check_assignee(db: &PgPool, space: Uuid, user: Option<Uuid>) -> Result<()> {
    let Some(user) = user else { return Ok(()) };
    let sees: bool = sqlx::query_scalar("SELECT todo_sees($1, $2)")
        .bind(space)
        .bind(user)
        .fetch_one(db)
        .await?;
    if !sees {
        return Err(Error::validation(
            "Only someone who sees the list can be given a task.",
        ));
    }
    Ok(())
}

async fn check_section(db: &PgPool, list: Uuid, section: Option<Uuid>) -> Result<()> {
    let Some(section) = section else {
        return Ok(());
    };
    let there: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM todo_sections WHERE id = $1 AND list_id = $2)",
    )
    .bind(section)
    .bind(list)
    .fetch_one(db)
    .await?;
    if !there {
        return Err(Error::validation("this section isn't on the list"));
    }
    Ok(())
}

/// What a task of a template can't have.
fn template_only() -> Error {
    Error::validation("A template holds no people, dates or completed tasks.")
}

/// A repeat needs a day to start from, and a task of its own.
fn check_repeat(
    repeat: Option<&TodoRepeat>,
    day: Option<NaiveDate>,
    parent: Option<Uuid>,
) -> Result<()> {
    let Some(r) = repeat else { return Ok(()) };
    if parent.is_some() {
        return Err(Error::validation("a sub-task repeats with its task"));
    }
    if day.is_none() {
        return Err(Error::validation("a task that repeats needs a day"));
    }
    r.check()
}

/// The reward of a task, once it is sure that `by` may offer it to `to`.
async fn check_reward(
    db: &PgPool,
    v: &Viewer,
    reward: Option<Prize>,
    to: Option<Uuid>,
    parent: Option<Uuid>,
) -> Result<Prize> {
    if parent.is_some() {
        return Err(Error::validation("a sub-task has no reward of its own"));
    }
    let mut conn = db.acquire().await?;
    rewards::check_offer(&mut conn, v.household_id, v.user_id, to).await?;
    reward.map_or(Ok(Prize::default()), Prize::clean)
}

/// Add tasks at the end of their section, or of the sub-tasks of their task.
pub async fn add(
    db: &PgPool,
    v: &Viewer,
    list: Uuid,
    input: NewTodoTasks,
) -> Result<Vec<TodoTask>> {
    add_by(db, v, list, input, v.user_id).await
}

/// [`add`], with the eyes of `v` and by someone else: nobody for the visitor of a link.
pub(super) async fn add_by(
    db: &PgPool,
    v: &Viewer,
    list: Uuid,
    input: NewTodoTasks,
    by: Option<Uuid>,
) -> Result<Vec<TodoTask>> {
    let space = editable(db, v, list).await?;
    if input.tasks.is_empty() {
        return Err(Error::validation("nothing to add"));
    }
    if input.tasks.len() > MAX_ADDED {
        return Err(Error::validation(format!(
            "Add at most {MAX_ADDED} tasks at a time."
        )));
    }
    let template = is_template(db, list).await?;
    for t in &input.tasks {
        if template && (t.assignee_id.is_some() || t.due_date.is_some()) {
            return Err(template_only());
        }
        check_repeat(t.repeat.as_ref(), t.due_date, t.parent_id)?;
        if t.reward.is_some() {
            check_reward(db, v, t.reward.clone(), t.assignee_id, t.parent_id).await?;
        }
        clean_title(&t.title)?;
        clean_description(&t.description)?;
        check_assignee(db, space, t.assignee_id).await?;
        check_section(db, list, t.section_id).await?;
        if t.due_time.is_some() && t.due_date.is_none() {
            return Err(Error::validation("a time needs a day"));
        }
        if let Some(p) = t.parent_id {
            let parent = row(db, p).await?;
            if parent.list_id != list {
                return Err(Error::not_found("task"));
            }
            if parent.parent_id.is_some() {
                return Err(Error::validation("a sub-task has no sub-tasks"));
            }
        }
    }
    let mut tx = db.begin().await?;
    lock_list(&mut tx, list).await?;
    let there: i64 = sqlx::query_scalar("SELECT count(*) FROM todo_tasks WHERE list_id = $1")
        .bind(list)
        .fetch_one(&mut *tx)
        .await?;
    if there + input.tasks.len() as i64 > MAX_TASKS {
        return Err(Error::validation("this list is full"));
    }
    let mut ids = Vec::with_capacity(input.tasks.len());
    for t in &input.tasks {
        let reward = t.reward.clone().map(Prize::clean).transpose()?;
        let id = new_id();
        let section = t.section_id.filter(|_| t.parent_id.is_none());
        // Something is left to do in it again.
        if let Some(p) = t.parent_id {
            open_one(&mut tx, p).await?;
        }
        sqlx::query(
            "INSERT INTO todo_tasks (id, household_id, list_id, section_id, parent_id, title,
                 description, priority, assignee_id, due_date, due_time, created_by, repeat,
                 repeat_day, reward_minor, reward_prize, reward_by, position)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13,
                 CASE WHEN $13 IS NOT NULL THEN extract(day FROM $10)::smallint END, $14, $15, $16,
                 (SELECT coalesce(max(position) + 1, 0) FROM todo_tasks
                  WHERE list_id = $3 AND section_id IS NOT DISTINCT FROM $4
                    AND parent_id IS NOT DISTINCT FROM $5))",
        )
        .bind(id)
        .bind(v.household_id)
        .bind(list)
        .bind(section)
        .bind(t.parent_id)
        .bind(clean_title(&t.title)?)
        .bind(clean_description(&t.description)?)
        .bind(t.priority)
        .bind(t.assignee_id)
        .bind(t.due_date)
        .bind(t.due_time)
        .bind(by)
        .bind(t.repeat.map(Json))
        .bind(reward.as_ref().and_then(|r| r.amount_minor))
        .bind(reward.as_ref().and_then(|r| r.prize.clone()))
        .bind(by.filter(|_| reward.is_some()))
        .execute(&mut *tx)
        .await?;
        notices::given(&mut tx, v, id, t.assignee_id).await?;
        ids.push(id);
    }
    tx.commit().await?;
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        out.push(row(db, id).await?);
    }
    Ok(out)
}

pub async fn update(db: &PgPool, v: &Viewer, id: Uuid, input: UpdateTodoTask) -> Result<TodoTask> {
    let (cur, space) = find_editable(db, v, id).await?;
    if let Some(who) = input.assignee_id {
        check_assignee(db, space, who).await?;
    }
    let due_date = input.due_date.unwrap_or(cur.due_date);
    let due_time = match (due_date, input.due_time) {
        (None, Some(Some(_))) => return Err(Error::validation("a time needs a day")),
        (None, _) => None,
        (_, t) => t.unwrap_or(cur.due_time),
    };
    let repeat = match input.repeat {
        Some(r) => r,
        None => cur.repeat.map(|r| r.0).filter(|_| due_date.is_some()),
    };
    check_repeat(repeat.as_ref(), due_date, cur.parent_id)?;
    if (due_date.is_some() || input.assignee_id.flatten().is_some())
        && is_template(db, cur.list_id).await?
    {
        return Err(template_only());
    }
    // An app that sends the whole task back changes no reward.
    let same = |r: &Option<Prize>| {
        r.clone().unwrap_or_default()
            == Prize {
                amount_minor: cur.reward_minor,
                prize: cur.reward_prize.clone(),
            }
    };
    let reward = match input.reward.filter(|r| !same(r)) {
        Some(r) => {
            let to = input.assignee_id.unwrap_or(cur.assignee_id);
            Some(check_reward(db, v, r, to, cur.parent_id).await?)
        }
        None => None,
    };
    let mut tx = db.begin().await?;
    sqlx::query(
        "UPDATE todo_tasks SET title = coalesce($2, title), description = coalesce($3, description),
                priority = CASE WHEN $10 THEN $4 ELSE priority END,
                assignee_id = CASE WHEN $5 THEN $6 ELSE assignee_id END,
                due_date = $7, due_time = $8, repeat = $9,
                reward_minor = CASE WHEN $11 THEN $12 ELSE reward_minor END,
                reward_prize = CASE WHEN $11 THEN $13 ELSE reward_prize END,
                reward_by = CASE WHEN $11 THEN $14 ELSE reward_by END,
                -- The 31st stays the 31st after a shorter month, until another day is picked.
                repeat_day = CASE WHEN $9 IS NULL THEN NULL
                                  WHEN repeat_day IS NULL OR due_date IS DISTINCT FROM $7
                                  THEN extract(day FROM $7)::smallint
                                  ELSE repeat_day END
         WHERE id = $1",
    )
    .bind(id)
    .bind(input.title.as_deref().map(clean_title).transpose()?)
    .bind(
        input
            .description
            .as_deref()
            .map(clean_description)
            .transpose()?,
    )
    .bind(input.priority.flatten())
    .bind(input.assignee_id.is_some())
    .bind(input.assignee_id.flatten())
    .bind(due_date)
    .bind(due_time)
    .bind(repeat.map(Json))
    .bind(input.priority.is_some())
    .bind(reward.is_some())
    .bind(reward.as_ref().and_then(|r| r.amount_minor))
    .bind(reward.as_ref().and_then(|r| r.prize.clone()))
    .bind(v.user_id)
    .execute(&mut *tx)
    .await?;
    if let Some(who) = input.assignee_id.filter(|who| *who != cur.assignee_id) {
        notices::given(&mut tx, v, id, who).await?;
    }
    tx.commit().await?;
    row(db, id).await
}

pub async fn move_task(db: &PgPool, v: &Viewer, id: Uuid, input: MoveTodoTask) -> Result<TodoTask> {
    let (cur, space) = find_editable(db, v, id).await?;
    let list = input.list_id.unwrap_or(cur.list_id);
    if cur.parent_id.is_some() && (list != cur.list_id || input.section_id.is_some()) {
        return Err(Error::validation("a sub-task stays with its task"));
    }
    let mut to = space;
    if list != cur.list_id {
        to = editable(db, v, list).await?;
        if is_template(db, list).await? != is_template(db, cur.list_id).await? {
            return Err(Error::validation(
                "Tasks don't move between templates and lists.",
            ));
        }
    }
    check_section(db, list, input.section_id).await?;
    let mut tx = db.begin().await?;
    // Always in the same order, so that two moves between two lists don't wait for each other.
    let mut locks = [cur.list_id, list];
    locks.sort();
    for l in locks {
        lock_list(&mut tx, l).await?;
    }
    if list != cur.list_id {
        // People who don't see the other list lose the task, and its sub-tasks.
        sqlx::query(
            "UPDATE todo_tasks t SET list_id = l.id, assignee_id =
                 CASE WHEN todo_sees(l.space_id, t.assignee_id) THEN t.assignee_id END
             FROM todo_lists l WHERE l.id = $2 AND (t.id = $1 OR t.parent_id = $1)",
        )
        .bind(id)
        .bind(list)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE files f SET space_id = $2 FROM todo_attachments a
             WHERE a.task_id = $1 AND f.id = a.file_id",
        )
        .bind(id)
        .bind(to)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("UPDATE todo_tasks SET section_id = $2 WHERE id = $1")
        .bind(id)
        .bind(input.section_id)
        .execute(&mut *tx)
        .await?;
    let mut order: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM todo_tasks WHERE list_id = $1 AND section_id IS NOT DISTINCT FROM $2
           AND parent_id IS NOT DISTINCT FROM $3 AND id <> $4
         ORDER BY position, created_at, id",
    )
    .bind(list)
    .bind(input.section_id)
    .bind(cur.parent_id)
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    insert_before(&mut order, id, input.before)?;
    renumber(&mut tx, "todo_tasks", &order).await?;
    tx.commit().await?;
    if to != space {
        place::relayout_item(db, v.household_id, "todo_tasks", id).await?;
    }
    row(db, id).await
}

/// Open a completed task again, and take back the one that followed it.
async fn open_one(tx: &mut sqlx::PgConnection, id: Uuid) -> Result<()> {
    let opened = sqlx::query(
        "UPDATE todo_tasks SET completed_at = NULL, completed_by = NULL
         WHERE id = $1 AND completed_at IS NOT NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if opened.rows_affected() == 1 {
        repeat::take_back(tx, id).await?;
    }
    Ok(())
}

/// Complete a task and its open sub-tasks, or undo it: the sub-tasks completed with it open again. A
/// sub-task that opens again opens its task. A task that repeats makes the next one.
pub async fn set_done(db: &PgPool, v: &Viewer, id: Uuid, done: bool) -> Result<TodoTask> {
    done_by(db, v, id, done, v.user_id).await
}

/// [`set_done`], with the eyes of `v` and by someone else: nobody for the visitor of a link.
pub(super) async fn done_by(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    done: bool,
    by: Option<Uuid>,
) -> Result<TodoTask> {
    let (task, space) = find(db, v, id).await?;
    let parent = match task.parent_id {
        Some(p) => Some(row(db, p).await?),
        None => None,
    };
    if !may_complete(v, space, &task, parent.as_ref()) {
        return Err(Error::Forbidden("you can only read this space".into()));
    }
    if is_template(db, task.list_id).await? {
        return Err(template_only());
    }
    let tz = match v.user_id {
        Some(user) => digests::locale(db, v.household_id, user).await?.0,
        None => chrono_tz::UTC,
    };
    let mut tx = db.begin().await?;
    // Two people who tick it at once make one next task.
    lock_list(&mut tx, task.list_id).await?;
    let task = row(&mut *tx, id).await?;
    if done {
        // `now()` is the same for the whole statement: it ties the sub-tasks to their task.
        sqlx::query(
            "UPDATE todo_tasks SET completed_at = now(), completed_by = $2
             WHERE (id = $1 OR parent_id = $1) AND completed_at IS NULL",
        )
        .bind(id)
        .bind(by)
        .execute(&mut *tx)
        .await?;
        if task.completed_at.is_none() {
            let today = Utc::now().with_timezone(&tz).date_naive();
            repeat::make_next(&mut tx, &task, today).await?;
            won(&mut tx, v.household_id, &task, by, today).await?;
        }
    } else if task.completed_at.is_some() {
        wins::undo(&mut tx, Source::Todo, id).await?;
        sqlx::query(
            "UPDATE todo_tasks s SET completed_at = NULL, completed_by = NULL FROM todo_tasks t
             WHERE t.id = $1 AND s.parent_id = t.id AND s.completed_at = t.completed_at",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        open_one(&mut tx, id).await?;
        if let Some(p) = task.parent_id {
            open_one(&mut tx, p).await?;
        }
    }
    tx.commit().await?;
    row(db, id).await
}

/// A task with a reward was done: who it is given to wins it, else who did it. The visitor of a link
/// wins nothing.
async fn won(
    tx: &mut sqlx::PgConnection,
    household_id: Uuid,
    task: &TodoTask,
    by: Option<Uuid>,
    today: NaiveDate,
) -> Result<()> {
    let Some(winner) = task.assignee_id.or(by) else {
        return Ok(());
    };
    let offered_by: Option<Uuid> =
        sqlx::query_scalar("SELECT reward_by FROM todo_tasks WHERE id = $1")
            .bind(task.id)
            .fetch_one(&mut *tx)
            .await?;
    let done = Done {
        household_id,
        winner,
        source: Source::Todo,
        source_id: task.id,
        occurrence: String::new(),
        title: &task.title,
        amount_minor: task.reward_minor,
        prize: task.reward_prize.as_deref(),
        offered_by,
        by,
        approved: false,
        on: today,
    };
    wins::win(tx, done).await
}

pub async fn delete(db: &PgPool, storage: &Stores, v: &Viewer, id: Uuid) -> Result<()> {
    find_editable(db, v, id).await?;
    let files = attachments::held(db, None, Some(id)).await?;
    sqlx::query("DELETE FROM todo_tasks WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    attachments::release(db, storage, files).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        assert_eq!(clean_title(" Call\n Léa  ").unwrap(), "Call Léa");
        assert!(clean_title("  ").is_err());
        assert!(clean_title(&"a".repeat(301)).is_err());
    }
}
