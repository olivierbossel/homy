//! Files and photos of a task. They are in the space of its list, and count against its quota.

use super::tasks::find;
use crate::files::{self, FileContent};
use crate::spaces::Viewer;
use crate::storage::{Stores, place};
use crate::{Error, Result, new_id};
use bytes::Bytes;
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

const MAX_FILES: i64 = 30;

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct TodoAttachment {
    pub id: Uuid,
    pub task_id: Uuid,
    pub name: String,
    pub mime: String,
    pub size_bytes: i64,
    pub created_at: DateTime<Utc>,
}

const SELECT: &str = "SELECT a.id, a.task_id, a.name, f.mime, f.size_bytes, a.created_at
     FROM todo_attachments a JOIN files f ON f.id = a.file_id";

/// The oldest first. The caller checks that the task can be seen.
pub(super) async fn of_task(db: &PgPool, task: Uuid) -> Result<Vec<TodoAttachment>> {
    Ok(sqlx::query_as(&format!(
        "{SELECT} WHERE a.task_id = $1 ORDER BY a.created_at, a.id"
    ))
    .bind(task)
    .fetch_all(db)
    .await?)
}

pub async fn add(
    db: &PgPool,
    storage: &Stores,
    v: &Viewer,
    task: Uuid,
    name: &str,
    mime: Option<&str>,
    bytes: Bytes,
) -> Result<TodoAttachment> {
    let (t, space) = find(db, v, task).await?;
    v.require_edit(space)?;
    if t.parent_id.is_some() {
        return Err(Error::validation("add the file to its task instead"));
    }
    let there: i64 = sqlx::query_scalar("SELECT count(*) FROM todo_attachments WHERE task_id = $1")
        .bind(task)
        .fetch_one(db)
        .await?;
    if there >= MAX_FILES {
        return Err(Error::validation(format!(
            "A task holds at most {MAX_FILES} files."
        )));
    }
    let file = files::store(
        db,
        storage,
        v.household_id,
        v.user_id,
        space,
        name,
        mime,
        bytes,
    )
    .await?;
    let id = new_id();
    let kept = sqlx::query(
        "INSERT INTO todo_attachments (id, household_id, task_id, file_id, name, created_by)
         SELECT $1, $2, $3, id, filename, $5 FROM files WHERE id = $4",
    )
    .bind(id)
    .bind(v.household_id)
    .bind(task)
    .bind(file)
    .bind(v.user_id)
    .execute(db)
    .await;
    if let Err(e) = kept {
        // The task was deleted meanwhile.
        files::release(db, storage, file).await?;
        return Err(e.into());
    }
    place::relayout_item(db, v.household_id, "todo_tasks", task).await?;
    Ok(sqlx::query_as(&format!("{SELECT} WHERE a.id = $1"))
        .bind(id)
        .fetch_one(db)
        .await?)
}

/// The task and the file of an attachment.
pub(super) async fn row(db: &PgPool, household_id: Uuid, id: Uuid) -> Result<(Uuid, Uuid)> {
    sqlx::query_as(
        "SELECT task_id, file_id FROM todo_attachments WHERE id = $1 AND household_id = $2",
    )
    .bind(id)
    .bind(household_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("file"))
}

pub async fn content(db: &PgPool, storage: &Stores, v: &Viewer, id: Uuid) -> Result<FileContent> {
    let (task, file) = row(db, v.household_id, id).await?;
    find(db, v, task)
        .await
        .map_err(|_| Error::not_found("file"))?;
    files::content(db, storage, v.household_id, file).await
}

pub async fn remove(db: &PgPool, storage: &Stores, v: &Viewer, id: Uuid) -> Result<()> {
    let (task, file) = row(db, v.household_id, id).await?;
    let (_, space) = find(db, v, task)
        .await
        .map_err(|_| Error::not_found("file"))?;
    v.require_edit(space)?;
    sqlx::query("DELETE FROM todo_attachments WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    files::release(db, storage, file).await
}

/// The files of a list, or of a task, before it is deleted.
pub(super) async fn held(db: &PgPool, list: Option<Uuid>, task: Option<Uuid>) -> Result<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT a.file_id FROM todo_attachments a JOIN todo_tasks t ON t.id = a.task_id
         WHERE t.list_id = $1 OR t.id = $2",
    )
    .bind(list)
    .bind(task)
    .fetch_all(db)
    .await?)
}

/// Delete those that nothing holds any more.
pub(super) async fn release(db: &PgPool, storage: &Stores, files: Vec<Uuid>) -> Result<()> {
    for f in files {
        files::release(db, storage, f).await?;
    }
    Ok(())
}
