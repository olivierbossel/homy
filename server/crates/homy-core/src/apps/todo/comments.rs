//! What members write about a task. Whoever sees it may, also in a space they only read.

use super::tasks::find;
use crate::spaces::Viewer;
use crate::{Error, Result, new_id};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

const MAX_BODY: usize = 5_000;

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct TodoComment {
    pub id: Uuid,
    pub task_id: Uuid,
    pub body: String,
    /// `null` for someone who isn't there any more.
    pub author_id: Option<Uuid>,
    pub author_name: Option<String>,
    /// The member wrote it, and may change it.
    pub mine: bool,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TodoCommentBody {
    pub body: String,
}

const SELECT: &str = "SELECT c.id, c.task_id, c.body, c.created_by AS author_id,
        u.name AS author_name, coalesce(c.created_by = $2, false) AS mine, c.edited_at, c.created_at
     FROM todo_comments c LEFT JOIN users u ON u.id = c.created_by";

fn clean(body: &str) -> Result<String> {
    let b = body.trim();
    if b.is_empty() {
        return Err(Error::validation("write something first"));
    }
    if b.chars().count() > MAX_BODY {
        return Err(Error::validation(format!(
            "Use at most {MAX_BODY} characters for a comment."
        )));
    }
    Ok(b.to_string())
}

/// The oldest first. The caller checks that the member sees the task.
pub(super) async fn of_task(db: &PgPool, v: &Viewer, task: Uuid) -> Result<Vec<TodoComment>> {
    Ok(sqlx::query_as(&format!(
        "{SELECT} WHERE c.task_id = $1 ORDER BY c.created_at, c.id"
    ))
    .bind(task)
    .bind(v.user_id)
    .fetch_all(db)
    .await?)
}

/// A comment on a task the member sees, and the space it is in.
async fn find_comment(db: &PgPool, v: &Viewer, id: Uuid) -> Result<(TodoComment, Uuid)> {
    let c: TodoComment =
        sqlx::query_as(&format!("{SELECT} WHERE c.id = $1 AND c.household_id = $3"))
            .bind(id)
            .bind(v.user_id)
            .bind(v.household_id)
            .fetch_optional(db)
            .await?
            .ok_or_else(|| Error::not_found("comment"))?;
    let (_, space) = find(db, v, c.task_id)
        .await
        .map_err(|_| Error::not_found("comment"))?;
    Ok((c, space))
}

pub async fn add(
    db: &PgPool,
    v: &Viewer,
    task: Uuid,
    input: TodoCommentBody,
) -> Result<TodoComment> {
    let (t, _) = find(db, v, task).await?;
    if t.parent_id.is_some() {
        return Err(Error::validation("comment on its task instead"));
    }
    let id = new_id();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO todo_comments (id, household_id, task_id, created_by, body)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(task)
    .bind(v.user_id)
    .bind(clean(&input.body)?)
    .execute(&mut *tx)
    .await?;
    super::notices::commented(&mut tx, v, task, id).await?;
    tx.commit().await?;
    Ok(find_comment(db, v, id).await?.0)
}

/// Change a comment: its author only.
pub async fn update(
    db: &PgPool,
    v: &Viewer,
    id: Uuid,
    input: TodoCommentBody,
) -> Result<TodoComment> {
    let (c, _) = find_comment(db, v, id).await?;
    if !c.mine {
        return Err(Error::Forbidden("only its author can change it".into()));
    }
    sqlx::query("UPDATE todo_comments SET body = $2, edited_at = now() WHERE id = $1")
        .bind(id)
        .bind(clean(&input.body)?)
        .execute(db)
        .await?;
    Ok(find_comment(db, v, id).await?.0)
}

/// Delete a comment: its author, or someone who may change the list.
pub async fn delete(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    let (c, space) = find_comment(db, v, id).await?;
    if !c.mine {
        v.require_edit(space)?;
    }
    sqlx::query("DELETE FROM todo_comments WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}
