//! Todo: lists of tasks, with sections. A list is in one space, and everything on it follows: who
//! sees the list sees its tasks and comments, and can be given a task.

pub mod attachments;
pub mod comments;
pub mod notices;
pub mod repeat;
pub mod shares;
pub mod tasks;
pub mod tools;

use crate::spaces::{self, Space, Viewer};
use crate::storage::Stores;
use crate::{Error, Result, new_id};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use tasks::TodoTask;
use utoipa::ToSchema;
use uuid::Uuid;

const TABLE: &str = "todo_lists";
const MAX_NAME: usize = 80;
const MAX_SECTIONS: i64 = 100;

// ---------------------------------------------------------------- types

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct TodoList {
    pub id: Uuid,
    pub name: String,
    /// Tasks left to do, without counting sub-tasks.
    pub open_count: i64,
    /// The space it is in.
    pub space_id: Uuid,
    /// Other lists start from it: it holds no people, dates or completed tasks.
    pub template: bool,
    /// The member may change it.
    #[sqlx(skip)]
    pub can_edit: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct TodoSection {
    pub id: Uuid,
    pub list_id: Uuid,
    pub name: String,
    pub position: i32,
}

/// Someone a task can be given to.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct TodoPerson {
    pub user_id: Uuid,
    pub name: String,
}

/// A list and all that is on it.
#[derive(Debug, Serialize, ToSchema)]
pub struct TodoListDetail {
    pub list: TodoList,
    /// In order.
    pub sections: Vec<TodoSection>,
    /// In order, sub-tasks among them (`parent_id`); those done last come first at the end.
    pub tasks: Vec<TodoTask>,
    /// Who sees the list: tasks can be given to them.
    pub people: Vec<TodoPerson>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewTodoList {
    pub name: String,
    /// Defaults to where the member's new items go: their own space unless they chose Family.
    pub space: Option<Space>,
}

/// A new list with the sections, tasks and sub-tasks of another: nothing is done, and people,
/// dates, comments and files stay behind.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CopyTodoList {
    pub name: String,
    /// Defaults to where the member's new items go.
    pub space: Option<Space>,
    /// Make a template, which other lists start from.
    #[serde(default)]
    pub template: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateTodoList {
    pub name: Option<String>,
    /// Move it to another space. Tasks of people who don't see it there are given to nobody.
    pub space: Option<Space>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TodoSectionName {
    pub name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MoveTodoSection {
    /// The section it goes in front of; without it, it goes last.
    pub before: Option<Uuid>,
}

/// A name in one line, not blank and not too long.
fn clean_name(name: &str) -> Result<String> {
    let n = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() {
        return Err(Error::validation("name is required"));
    }
    Ok(n.chars().take(MAX_NAME).collect())
}

// ---------------------------------------------------------------- lists

const LIST_SELECT: &str = "SELECT l.id, l.name, l.space_id, l.template, l.created_at,
        (SELECT count(*) FROM todo_tasks t
         WHERE t.list_id = l.id AND t.parent_id IS NULL AND t.completed_at IS NULL) AS open_count
     FROM todo_lists l";

fn with_rights(v: &Viewer, mut l: TodoList) -> TodoList {
    l.can_edit = v.can_edit(l.space_id);
    l
}

/// The lists of the spaces the member selected, by name.
pub async fn lists(db: &PgPool, v: &Viewer) -> Result<Vec<TodoList>> {
    by_name(db, v, false, v.bind_list()).await
}

/// The templates of every space the member sees, by name.
pub async fn templates(db: &PgPool, v: &Viewer) -> Result<Vec<TodoList>> {
    by_name(db, v, true, v.bind()).await
}

async fn by_name(
    db: &PgPool,
    v: &Viewer,
    template: bool,
    spaces: Option<Vec<Uuid>>,
) -> Result<Vec<TodoList>> {
    let rows = sqlx::query_as::<_, TodoList>(&format!(
        "{LIST_SELECT} WHERE l.household_id = $1 AND {} AND l.template = $3
         ORDER BY lower(l.name), l.created_at",
        Viewer::sql("l.space_id", 2)
    ))
    .bind(v.household_id)
    .bind(spaces)
    .bind(template)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|l| with_rights(v, l)).collect())
}

/// The space of a list the member sees.
async fn seen(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Uuid> {
    spaces::visible_space(db, v, TABLE, id).await
}

/// The space of a list the member may change (403 in a space they only read).
async fn editable(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Uuid> {
    spaces::editable_space(db, v, TABLE, id).await
}

async fn is_template(db: &PgPool, id: Uuid) -> Result<bool> {
    let t = sqlx::query_scalar("SELECT template FROM todo_lists WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await?;
    Ok(t.unwrap_or(false))
}

async fn one_list(db: &PgPool, v: &Viewer, id: Uuid) -> Result<TodoList> {
    seen(db, v, id).await?;
    let l = sqlx::query_as::<_, TodoList>(&format!("{LIST_SELECT} WHERE l.id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("list"))?;
    Ok(with_rights(v, l))
}

/// Everyone who sees `space`.
async fn people(db: &PgPool, household_id: Uuid, space: Uuid) -> Result<Vec<TodoPerson>> {
    Ok(sqlx::query_as(
        "SELECT u.id AS user_id, u.name FROM household_members m JOIN users u ON u.id = m.user_id
         WHERE m.household_id = $1 AND todo_sees($2, u.id) ORDER BY lower(u.name), u.id",
    )
    .bind(household_id)
    .bind(space)
    .fetch_all(db)
    .await?)
}

async fn sections(db: &PgPool, list: Uuid) -> Result<Vec<TodoSection>> {
    Ok(sqlx::query_as(
        "SELECT id, list_id, name, position FROM todo_sections WHERE list_id = $1
         ORDER BY position, created_at",
    )
    .bind(list)
    .fetch_all(db)
    .await?)
}

pub async fn detail(db: &PgPool, v: &Viewer, id: Uuid) -> Result<TodoListDetail> {
    let list = one_list(db, v, id).await?;
    Ok(TodoListDetail {
        sections: sections(db, id).await?,
        tasks: tasks::of_list(db, id).await?,
        people: people(db, v.household_id, list.space_id).await?,
        list,
    })
}

pub async fn create_list(db: &PgPool, v: &Viewer, input: NewTodoList) -> Result<TodoList> {
    let id = new_id();
    sqlx::query(
        "INSERT INTO todo_lists (id, household_id, name, space_id, created_by)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(clean_name(&input.name)?)
    .bind(v.resolve_new(db, input.space).await?)
    .bind(v.user_id)
    .execute(db)
    .await?;
    one_list(db, v, id).await
}

/// Make a list from another one, or a template from a list.
pub async fn copy_list(
    db: &PgPool,
    v: &Viewer,
    from: Uuid,
    input: CopyTodoList,
) -> Result<TodoList> {
    seen(db, v, from).await?;
    let name = clean_name(&input.name)?;
    let space = v.resolve_new(db, input.space).await?;
    let id = new_id();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO todo_lists (id, household_id, name, space_id, created_by, template)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(name)
    .bind(space)
    .bind(v.user_id)
    .bind(input.template)
    .execute(&mut *tx)
    .await?;
    // Copying offers the rewards again, which is for parents.
    let offers = crate::rewards::check_offer(&mut tx, v.household_id, v.user_id, None)
        .await
        .is_ok();
    // A task that repeats comes once: those it left behind when they were done have `next_due`.
    sqlx::query(
        "WITH s AS MATERIALIZED (
             SELECT id, gen_random_uuid() AS new FROM todo_sections WHERE list_id = $1
         ), t AS MATERIALIZED (
             SELECT t.id, gen_random_uuid() AS new FROM todo_tasks t
             LEFT JOIN todo_tasks p ON p.id = t.parent_id
             WHERE t.list_id = $1 AND t.next_due IS NULL AND p.next_due IS NULL
         ), made AS (
             INSERT INTO todo_sections (id, household_id, list_id, name, position)
             SELECT s.new, x.household_id, $2, x.name, x.position
             FROM todo_sections x JOIN s ON s.id = x.id
         )
         INSERT INTO todo_tasks (id, household_id, list_id, section_id, parent_id, title,
             description, priority, position, created_by, reward_minor, reward_prize, reward_by)
         SELECT t.new, x.household_id, $2, s.new, p.new, x.title, x.description, x.priority,
                x.position, $3, CASE WHEN $4 THEN x.reward_minor END,
                CASE WHEN $4 THEN x.reward_prize END, CASE WHEN $4 THEN $3 END
         FROM todo_tasks x JOIN t ON t.id = x.id
              LEFT JOIN s ON s.id = x.section_id LEFT JOIN t p ON p.id = x.parent_id",
    )
    .bind(from)
    .bind(id)
    .bind(v.user_id)
    .bind(offers)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    one_list(db, v, id).await
}

pub async fn update_list(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: UpdateTodoList,
) -> Result<TodoList> {
    if let Some(name) = input.name.as_deref() {
        editable(db, v, id).await?;
        sqlx::query("UPDATE todo_lists SET name = $2 WHERE id = $1")
            .bind(id)
            .bind(clean_name(name)?)
            .execute(db)
            .await?;
    }
    if let Some(space) = input.space {
        spaces::move_item(db, v, TABLE, id, space).await?;
    }
    one_list(db, v, id).await
}

pub async fn delete_list(db: &PgPool, storage: &Stores, v: &Viewer, id: Uuid) -> Result<()> {
    editable(db, v, id).await?;
    let files = attachments::held(db, Some(id), None).await?;
    sqlx::query("DELETE FROM todo_lists WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    attachments::release(db, storage, files).await
}

// ---------------------------------------------------------------- sections

/// The list of a section the member may change.
async fn section_list(db: &PgPool, v: &Viewer, id: Uuid) -> Result<Uuid> {
    let list: Uuid =
        sqlx::query_scalar("SELECT list_id FROM todo_sections WHERE id = $1 AND household_id = $2")
            .bind(id)
            .bind(v.household_id)
            .fetch_optional(db)
            .await?
            .ok_or_else(|| Error::not_found("section"))?;
    seen(db, v, list)
        .await
        .map_err(|_| Error::not_found("section"))?;
    editable(db, v, list).await?;
    Ok(list)
}

async fn one_section(db: &PgPool, id: Uuid) -> Result<TodoSection> {
    sqlx::query_as("SELECT id, list_id, name, position FROM todo_sections WHERE id = $1")
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::not_found("section"))
}

/// Add a section at the end of a list.
pub async fn add_section(
    db: &PgPool,
    v: &Viewer,
    list: Uuid,
    input: TodoSectionName,
) -> Result<TodoSection> {
    editable(db, v, list).await?;
    let name = clean_name(&input.name)?;
    let (n, last): (i64, i32) = sqlx::query_as(
        "SELECT count(*), coalesce(max(position), -1) FROM todo_sections WHERE list_id = $1",
    )
    .bind(list)
    .fetch_one(db)
    .await?;
    if n >= MAX_SECTIONS {
        return Err(Error::validation("this list has too many sections"));
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO todo_sections (id, household_id, list_id, name, position)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(list)
    .bind(name)
    .bind(last + 1)
    .execute(db)
    .await?;
    one_section(db, id).await
}

pub async fn rename_section(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: TodoSectionName,
) -> Result<TodoSection> {
    section_list(db, v, id).await?;
    sqlx::query("UPDATE todo_sections SET name = $2 WHERE id = $1")
        .bind(id)
        .bind(clean_name(&input.name)?)
        .execute(db)
        .await?;
    one_section(db, id).await
}

pub async fn move_section(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: MoveTodoSection,
) -> Result<TodoSection> {
    let list = section_list(db, v, id).await?;
    let mut tx = db.begin().await?;
    lock_list(&mut tx, list).await?;
    let mut order: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM todo_sections WHERE list_id = $1 AND id <> $2 ORDER BY position, created_at",
    )
    .bind(list)
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    insert_before(&mut order, id, input.before)?;
    renumber(&mut tx, "todo_sections", &order).await?;
    tx.commit().await?;
    one_section(db, id).await
}

/// Delete a section; its tasks stay on the list, after those without a section.
pub async fn delete_section(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    let list = section_list(db, v, id).await?;
    let mut tx = db.begin().await?;
    lock_list(&mut tx, list).await?;
    sqlx::query(
        "UPDATE todo_tasks SET section_id = NULL, position = position + 1 +
             (SELECT coalesce(max(position), -1) FROM todo_tasks
              WHERE list_id = $2 AND section_id IS NULL AND parent_id IS NULL)
         WHERE section_id = $1",
    )
    .bind(id)
    .bind(list)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM todo_sections WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

// ---------------------------------------------------------------- order

/// Two members who move things on the same list at once take turns.
async fn lock_list(tx: &mut sqlx::PgConnection, list: Uuid) -> Result<()> {
    sqlx::query("SELECT 1 FROM todo_lists WHERE id = $1 FOR UPDATE")
        .bind(list)
        .execute(tx)
        .await?;
    Ok(())
}

/// Put `id` in front of `before`, or last.
fn insert_before(order: &mut Vec<Uuid>, id: Uuid, before: Option<Uuid>) -> Result<()> {
    let at = match before {
        None => order.len(),
        Some(b) if b == id => return Err(Error::validation("it can't go before itself")),
        Some(b) => order
            .iter()
            .position(|o| *o == b)
            .ok_or_else(|| Error::validation("before isn't there any more"))?,
    };
    order.insert(at, id);
    Ok(())
}

/// Write the positions of `order`. `table` is a constant of the caller.
async fn renumber(tx: &mut sqlx::PgConnection, table: &str, order: &[Uuid]) -> Result<()> {
    sqlx::query(&format!(
        "UPDATE {table} x SET position = o.n::int - 1
         FROM unnest($1::uuid[]) WITH ORDINALITY AS o(id, n) WHERE x.id = o.id"
    ))
    .bind(order)
    .execute(tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_one_short_line() {
        assert_eq!(clean_name("  Holiday \n plans ").unwrap(), "Holiday plans");
        assert!(clean_name(" \n ").is_err());
        assert_eq!(clean_name(&"é".repeat(200)).unwrap().chars().count(), 80);
    }

    #[test]
    fn goes_before_or_last() {
        let [a, b, c] = [new_id(), new_id(), new_id()];
        let mut order = vec![a, b];
        insert_before(&mut order, c, Some(b)).unwrap();
        assert_eq!(order, [a, c, b]);
        let mut order = vec![a, b];
        insert_before(&mut order, c, None).unwrap();
        assert_eq!(order, [a, b, c]);
        assert!(insert_before(&mut vec![a], c, Some(b)).is_err());
        assert!(insert_before(&mut vec![a], c, Some(c)).is_err());
    }
}
