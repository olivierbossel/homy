//! Links to lists: one list that anyone holding the link can see, without an account. They follow the
//! rules of the links to calendars ([`crate::calendar::shares`]): the creator's eyes as they are now,
//! a password, an end, a guardian's approval for a child's.
//!
//! Visitors get the names, days and ticks of the tasks. Who does them, their descriptions, comments
//! and files only come when the creator chose to include them. A link shows and nothing more, unless
//! its creator lets visitors complete and add tasks, on a list the creator can change themselves.

use super::tasks::{self, NewTodoTask, NewTodoTasks, TodoPriority, TodoTask};
use super::{TABLE, TodoSection, attachments, sections};
use crate::apps::AppId;
use crate::auth::{self, AuthContext};
use crate::files::{self, FileContent};
use crate::households::Role;
use crate::invoices::double_option;
use crate::members::Profile;
use crate::secret::ServerKey;
use crate::share_links::{self, gone};
use crate::spaces::{self, Viewer};
use crate::storage::Stores;
use crate::{Error, Result, members, new_id};
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

const TOKEN_PREFIX: &str = "ht_";
const CANT_EDIT: &str = "You can't change this list, so a link can't either.";

/// A new link to a list.
#[derive(Debug, Deserialize, ToSchema)]
pub struct NewTodoShare {
    pub list_id: Uuid,
    /// What visitors and the lists of links call it. Default: the name of the list.
    pub name: Option<String>,
    /// When the link stops working; none: until stopped.
    pub expires_at: Option<DateTime<Utc>>,
    /// Asked before anything is shown.
    pub password: Option<String>,
    /// Visitors see who does what, the descriptions, comments and files. Default: no.
    pub include_details: Option<bool>,
    /// Visitors may complete and add tasks. Default: no.
    pub allow_edit: Option<bool>,
}

/// A change to a link to a list: what is left out stays as it is.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct UpdateTodoShare {
    /// `null` or empty: the name of the list.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub name: Option<Option<String>>,
    /// `null`: until stopped.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<DateTime<Utc>>)]
    pub expires_at: Option<Option<DateTime<Utc>>>,
    /// `null` takes the password away. Visitors give a new one again.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>)]
    pub password: Option<Option<String>>,
    pub include_details: Option<bool>,
    pub allow_edit: Option<bool>,
}

/// A link to a list, as its creator and the household's managers see it.
#[derive(Debug, Serialize, ToSchema)]
pub struct TodoShareLink {
    pub id: Uuid,
    /// The name its creator gave it, else the name of the list.
    pub name: String,
    /// The name of the list.
    pub list: String,
    /// The list, while it exists and the requesting member sees it.
    pub list_id: Option<Uuid>,
    /// The secret part of the link: `/t/{token}`.
    pub token: String,
    /// The whole link on the public address, when remote access has one.
    pub url: Option<String>,
    /// `active`, `pending` (waiting for a guardian), `refused`, `revoked`, `expired` or `gone` (the
    /// list is deleted, or its creator can't see it any more).
    pub status: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub has_password: bool,
    pub include_details: bool,
    /// Visitors may complete and add tasks.
    pub allow_edit: bool,
    pub views: i32,
    pub last_viewed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub created_by: Uuid,
    pub created_by_name: String,
    /// The member made it.
    pub mine: bool,
}

#[derive(Debug, Clone, FromRow)]
struct Row {
    id: Uuid,
    household_id: Uuid,
    created_by: Uuid,
    created_by_name: String,
    list_id: Option<Uuid>,
    name: String,
    title: Option<String>,
    token_hash: Vec<u8>,
    token_sealed: Vec<u8>,
    expires_at: Option<DateTime<Utc>>,
    password_hash: Option<String>,
    include_details: bool,
    allow_edit: bool,
    status: String,
    revoked_at: Option<DateTime<Utc>>,
    views: i32,
    last_viewed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

const SELECT: &str = "SELECT s.id, s.household_id, s.created_by, u.name AS created_by_name, s.list_id,
     s.name, s.title, s.token_hash, s.token_sealed, s.expires_at, s.password_hash,
     s.include_details, s.allow_edit, s.status, s.revoked_at, s.views, s.last_viewed_at, s.created_at
     FROM todo_shares s JOIN users u ON u.id = s.created_by";

fn is_manager(ctx: &AuthContext) -> bool {
    ctx.role >= Role::Admin
}

#[derive(Debug, Clone, FromRow)]
struct Shared {
    id: Uuid,
    name: String,
    space_id: Uuid,
}

/// The list, when the viewer sees it. A template is no list.
async fn visible(db: &PgPool, v: &Viewer, id: Option<Uuid>) -> Result<Option<Shared>> {
    Ok(sqlx::query_as(&format!(
        "SELECT l.id, l.name, l.space_id FROM {TABLE} l
         WHERE l.id = $1 AND l.household_id = $2 AND NOT l.template AND {}",
        Viewer::sql("l.space_id", 3)
    ))
    .bind(id)
    .bind(v.household_id)
    .bind(v.bind())
    .fetch_optional(db)
    .await?)
}

/// The creator's eyes, or `None` when they left the household or can't use Todo.
async fn creator(db: &PgPool, household: Uuid, user: Uuid) -> Result<Option<Viewer>> {
    match members::context(db, household, user).await {
        Ok(ctx) if ctx.apps.contains(AppId::Todo) => Ok(Some(Viewer::of(&ctx))),
        Ok(_) | Err(Error::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

async fn row(db: &PgPool, id: Uuid) -> Result<Row> {
    Ok(sqlx::query_as(&format!("{SELECT} WHERE s.id = $1"))
        .bind(id)
        .fetch_one(db)
        .await?)
}

/// Make a link to a list the member sees. Guests don't share the household's lists.
pub async fn create(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    input: NewTodoShare,
) -> Result<TodoShareLink> {
    if ctx.policy.profile == Profile::Guest {
        return Err(Error::Forbidden("guests can't share lists by link".into()));
    }
    let me = Viewer::of(ctx);
    let list = visible(db, &me, Some(input.list_id))
        .await?
        .ok_or_else(|| Error::not_found("list"))?;
    let allow_edit = input.allow_edit.unwrap_or(false);
    if allow_edit && !me.can_edit(list.space_id) {
        return Err(Error::validation(CANT_EDIT));
    }
    share_links::check_expiry(input.expires_at)?;
    let name = share_links::name(input.name.as_deref())?;
    let password_hash = share_links::password_hash(input.password.as_deref())?;
    let status = if spaces::needs_approval(db, ctx.household_id, ctx.user_id).await? {
        "pending"
    } else {
        "active"
    };
    let (token, hash) = auth::generate_token(TOKEN_PREFIX);
    let id = new_id();
    sqlx::query(
        "INSERT INTO todo_shares (id, household_id, created_by, list_id, name, title, token_hash,
            token_sealed, expires_at, password_hash, include_details, allow_edit, status)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(list.id)
    .bind(&list.name)
    .bind(name)
    .bind(hash)
    .bind(key.seal(token.as_bytes()))
    .bind(input.expires_at)
    .bind(password_hash)
    .bind(input.include_details.unwrap_or(false))
    .bind(allow_edit)
    .bind(status)
    .execute(db)
    .await?;
    link(key, ctx, public_url, row(db, id).await?, true, Some(&list))
}

/// Change a link (its creator, or a manager); its address stays the same. It works through its
/// creator's eyes, whoever changes it. A child who opens an approved link wider asks again.
pub async fn update(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    id: Uuid,
    input: UpdateTodoShare,
) -> Result<TodoShareLink> {
    let old: Row = sqlx::query_as(&format!(
        "{SELECT} WHERE s.id = $1 AND s.household_id = $2 AND ($3 OR s.created_by = $4)
           AND s.revoked_at IS NULL"
    ))
    .bind(id)
    .bind(ctx.household_id)
    .bind(is_manager(ctx))
    .bind(ctx.user_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::not_found("link"))?;
    let eyes = creator(db, ctx.household_id, old.created_by)
        .await?
        .ok_or_else(|| Error::not_found("link"))?;
    let list = visible(db, &eyes, old.list_id).await?;
    let title = match &input.name {
        Some(n) => share_links::name(n.as_deref())?,
        None => old.title.clone(),
    };
    let expires_at = match input.expires_at {
        Some(at) => {
            share_links::check_expiry(at)?;
            at
        }
        None => old.expires_at,
    };
    let password = match &input.password {
        Some(p) => share_links::password_hash(p.as_deref())?,
        None => old.password_hash.clone(),
    };
    let include_details = input.include_details.unwrap_or(old.include_details);
    let mut allow_edit = input.allow_edit.unwrap_or(old.allow_edit);
    if allow_edit && !list.as_ref().is_some_and(|l| eyes.can_edit(l.space_id)) {
        if !old.allow_edit {
            return Err(Error::validation(CANT_EDIT));
        }
        allow_edit = false;
    }
    let wider = share_links::wider(
        (old.expires_at, expires_at),
        old.password_hash.is_some() && input.password.is_some(),
        &[
            (old.include_details, include_details),
            (old.allow_edit, allow_edit),
        ],
    );
    let asks = wider
        && old.status == "active"
        && spaces::needs_approval(db, ctx.household_id, ctx.user_id).await?;
    sqlx::query(
        "UPDATE todo_shares SET title = $2, expires_at = $3, password_hash = $4,
                include_details = $5, allow_edit = $6, name = coalesce($7, name),
                status = CASE WHEN $8 THEN 'pending' ELSE status END
         WHERE id = $1",
    )
    .bind(id)
    .bind(title)
    .bind(expires_at)
    .bind(password)
    .bind(include_details)
    .bind(allow_edit)
    .bind(list.as_ref().map(|l| &l.name))
    .bind(asks)
    .execute(db)
    .await?;
    let here = visible(db, &Viewer::of(ctx), old.list_id).await?;
    let now = row(db, id).await?;
    link(key, ctx, public_url, now, list.is_some(), here.as_ref())
}

/// A row as a member sees it. `alive`: its creator still sees the list; `here`: the list, when the
/// requesting member sees it.
fn link(
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    r: Row,
    alive: bool,
    here: Option<&Shared>,
) -> Result<TodoShareLink> {
    let token = String::from_utf8(key.open(&r.token_sealed)?).map_err(Error::internal)?;
    let list = here.map_or_else(|| r.name.clone(), |l| l.name.clone());
    Ok(TodoShareLink {
        id: r.id,
        name: r.title.clone().unwrap_or_else(|| list.clone()),
        list,
        list_id: here.map(|l| l.id),
        url: public_url.map(|u| format!("{}/t/{token}", u.trim_end_matches('/'))),
        token,
        status: status_of(&r, alive).into(),
        expires_at: r.expires_at,
        has_password: r.password_hash.is_some(),
        include_details: r.include_details,
        allow_edit: r.allow_edit,
        views: r.views,
        last_viewed_at: r.last_viewed_at,
        created_at: r.created_at,
        created_by: r.created_by,
        created_by_name: r.created_by_name,
        mine: r.created_by == ctx.user_id,
    })
}

/// The member's links, or every link of the household for a manager (`all`), newest first.
pub async fn list(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: Option<&str>,
    all: bool,
) -> Result<Vec<TodoShareLink>> {
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "{SELECT} WHERE s.household_id = $1 AND ($2 OR s.created_by = $3)
         ORDER BY s.created_at DESC"
    ))
    .bind(ctx.household_id)
    .bind(all && is_manager(ctx))
    .bind(ctx.user_id)
    .fetch_all(db)
    .await?;
    let me = Viewer::of(ctx);
    let mut creators: HashMap<Uuid, Option<Viewer>> = HashMap::new();
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        if let std::collections::hash_map::Entry::Vacant(slot) = creators.entry(r.created_by) {
            slot.insert(creator(db, r.household_id, r.created_by).await?);
        }
        let alive = match creators.get(&r.created_by).and_then(Option::as_ref) {
            Some(v) => visible(db, v, r.list_id).await?.is_some(),
            None => false,
        };
        let here = visible(db, &me, r.list_id).await?;
        out.push(link(key, ctx, public_url, r, alive, here.as_ref())?);
    }
    Ok(out)
}

fn status_of(r: &Row, alive: bool) -> &'static str {
    share_links::status(&r.status, r.revoked_at, r.expires_at, alive)
}

/// Stop a link (its creator, or a manager).
pub async fn revoke(db: &PgPool, ctx: &AuthContext, id: Uuid) -> Result<()> {
    let done = sqlx::query(
        "UPDATE todo_shares SET revoked_at = coalesce(revoked_at, now())
         WHERE id = $1 AND household_id = $2 AND ($3 OR created_by = $4)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(is_manager(ctx))
    .bind(ctx.user_id)
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::not_found("link"));
    }
    Ok(())
}

/// Delete a link that doesn't work any more (its creator, or a manager).
pub async fn forget(db: &PgPool, key: &ServerKey, ctx: &AuthContext, id: Uuid) -> Result<()> {
    let links = list(db, key, ctx, None, true).await?;
    let link = links
        .iter()
        .find(|l| l.id == id)
        .ok_or_else(|| Error::not_found("link"))?;
    share_links::check_over(&link.status)?;
    sqlx::query("DELETE FROM todo_shares WHERE id = $1 AND household_id = $2")
        .bind(id)
        .bind(ctx.household_id)
        .execute(db)
        .await?;
    Ok(())
}

/// A guardian lets a child's link work, or refuses it.
pub async fn decide(db: &PgPool, ctx: &AuthContext, id: Uuid, approve: bool) -> Result<()> {
    ctx.require(Role::Admin)?;
    let done = sqlx::query(
        "UPDATE todo_shares SET status = $4
         WHERE id = $1 AND household_id = $2 AND status = 'pending' AND created_by = ANY($3)",
    )
    .bind(id)
    .bind(ctx.household_id)
    .bind(&ctx.supervised)
    .bind(if approve { "active" } else { "refused" })
    .execute(db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::not_found("link"));
    }
    Ok(())
}

// ---------------------------------------------------------------- the visitor's side

/// A comment seen through a link that includes them.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct SharedTodoComment {
    pub id: Uuid,
    #[serde(skip)]
    pub task_id: Uuid,
    pub body: String,
    pub author_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// A file seen through a link that includes them.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct SharedTodoFile {
    pub id: Uuid,
    #[serde(skip)]
    pub task_id: Uuid,
    pub name: String,
    pub mime: String,
    pub size_bytes: i64,
}

/// A task or a sub-task seen through a link.
#[derive(Debug, Serialize, ToSchema)]
pub struct SharedTodoTask {
    pub id: Uuid,
    pub section_id: Option<Uuid>,
    /// The task it is a sub-task of.
    pub parent_id: Option<Uuid>,
    pub title: String,
    pub priority: Option<TodoPriority>,
    pub due_date: Option<NaiveDate>,
    #[schema(value_type = Option<String>)]
    pub due_time: Option<NaiveTime>,
    pub done: bool,
    /// These are empty unless the link includes details.
    pub description: String,
    pub assignee_name: Option<String>,
    pub comments: Vec<SharedTodoComment>,
    pub files: Vec<SharedTodoFile>,
}

/// What is on the list of a link, in order; the completed tasks come last.
#[derive(Debug, Serialize, ToSchema)]
pub struct SharedTodoTasks {
    pub sections: Vec<TodoSection>,
    pub tasks: Vec<SharedTodoTask>,
}

/// A task a visitor adds.
#[derive(Debug, Deserialize, ToSchema)]
pub struct NewSharedTodo {
    pub title: String,
    pub section_id: Option<Uuid>,
}

/// A link opened by a visitor.
pub struct Opened {
    pub id: Uuid,
    pub expires_at: Option<DateTime<Utc>>,
    /// A password is needed and the visitor hasn't given it.
    pub locked: bool,
    /// Visitors see people, descriptions, comments and files.
    pub include_details: bool,
    allow_edit: bool,
    title: Option<String>,
    list: Shared,
    /// The creator's eyes.
    viewer: Viewer,
}

async fn row_of(db: &PgPool, token: &str) -> Result<Row> {
    let r: Option<Row> = sqlx::query_as(&format!("{SELECT} WHERE s.token_hash = $1"))
        .bind(auth::hash_token(token))
        .fetch_optional(db)
        .await?;
    r.filter(|r| status_of(r, true) == "active")
        .ok_or_else(gone)
}

/// Open a link: 404 when it doesn't work (unknown, stopped, expired, waiting, or its list is gone).
/// `grant` is what [`unlock`] gave for a link with a password.
pub async fn open(db: &PgPool, token: &str, grant: Option<&str>) -> Result<Opened> {
    let r = row_of(db, token).await?;
    let viewer = creator(db, r.household_id, r.created_by)
        .await?
        .ok_or_else(gone)?;
    let list = visible(db, &viewer, r.list_id).await?.ok_or_else(gone)?;
    Ok(Opened {
        id: r.id,
        expires_at: r.expires_at,
        locked: share_links::grant(&r.token_hash, r.password_hash.as_deref())
            .is_some_and(|want| grant != Some(want.as_str())),
        include_details: r.include_details,
        allow_edit: r.allow_edit && viewer.can_edit(list.space_id),
        title: r.title,
        list,
        viewer,
    })
}

/// Check a link's password; the answer is the grant to send with every request.
pub async fn unlock(db: &PgPool, token: &str, password: &str) -> Result<String> {
    let r = row_of(db, token).await?;
    share_links::unlock(r.id, &r.token_hash, r.password_hash.as_deref(), password)
}

/// Count a visit.
pub async fn viewed(db: &PgPool, id: Uuid) -> Result<()> {
    sqlx::query("UPDATE todo_shares SET views = views + 1, last_viewed_at = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

impl Opened {
    fn require_unlocked(&self) -> Result<()> {
        if self.locked {
            Err(share_links::locked())
        } else {
            Ok(())
        }
    }

    fn require_edit(&self) -> Result<()> {
        self.require_unlocked()?;
        if self.allow_edit {
            Ok(())
        } else {
            Err(Error::Forbidden("this link only shows the list".into()))
        }
    }

    /// What it is called; empty while locked.
    pub fn name(&self) -> String {
        if self.locked {
            return String::new();
        }
        (self.title.clone()).unwrap_or_else(|| self.list.name.clone())
    }

    /// Visitors may complete and add tasks; never while locked.
    pub fn can_edit(&self) -> bool {
        !self.locked && self.allow_edit
    }

    fn shown(&self, t: TodoTask) -> SharedTodoTask {
        let details = self.include_details;
        SharedTodoTask {
            id: t.id,
            section_id: t.section_id,
            parent_id: t.parent_id,
            title: t.title,
            priority: t.priority,
            due_date: t.due_date,
            due_time: t.due_time,
            done: t.completed_at.is_some(),
            description: if details {
                t.description
            } else {
                String::new()
            },
            assignee_name: t.assignee_name.filter(|_| details),
            comments: vec![],
            files: vec![],
        }
    }

    /// The sections and tasks of the list.
    pub async fn tasks(&self, db: &PgPool) -> Result<SharedTodoTasks> {
        self.require_unlocked()?;
        let list = self.list.id;
        let mut tasks: Vec<SharedTodoTask> = (tasks::of_list(db, list).await?.into_iter())
            .map(|t| self.shown(t))
            .collect();
        if self.include_details {
            let comments: Vec<SharedTodoComment> = sqlx::query_as(
                "SELECT c.id, c.task_id, c.body, u.name AS author_name, c.created_at
                 FROM todo_comments c JOIN todo_tasks t ON t.id = c.task_id
                      LEFT JOIN users u ON u.id = c.created_by
                 WHERE t.list_id = $1 ORDER BY c.created_at, c.id",
            )
            .bind(list)
            .fetch_all(db)
            .await?;
            let files: Vec<SharedTodoFile> = sqlx::query_as(
                "SELECT a.id, a.task_id, a.name, f.mime, f.size_bytes
                 FROM todo_attachments a JOIN todo_tasks t ON t.id = a.task_id
                      JOIN files f ON f.id = a.file_id
                 WHERE t.list_id = $1 ORDER BY a.created_at, a.id",
            )
            .bind(list)
            .fetch_all(db)
            .await?;
            let at: HashMap<Uuid, usize> =
                tasks.iter().enumerate().map(|(i, t)| (t.id, i)).collect();
            for c in comments {
                if let Some(i) = at.get(&c.task_id) {
                    tasks[*i].comments.push(c);
                }
            }
            for f in files {
                if let Some(i) = at.get(&f.task_id) {
                    tasks[*i].files.push(f);
                }
            }
        }
        Ok(SharedTodoTasks {
            sections: sections(db, list).await?,
            tasks,
        })
    }

    /// A task of the list, whatever else the creator sees.
    async fn require_task(&self, db: &PgPool, id: Uuid) -> Result<()> {
        let (t, _) = tasks::find(db, &self.viewer, id).await?;
        if t.list_id == self.list.id {
            Ok(())
        } else {
            Err(Error::not_found("task"))
        }
    }

    /// Add a task at the end of the list, or of a section.
    pub async fn add(&self, db: &PgPool, input: NewSharedTodo) -> Result<SharedTodoTask> {
        self.require_edit()?;
        let task = NewTodoTask {
            title: input.title,
            section_id: input.section_id,
            ..Default::default()
        };
        let tasks = vec![task];
        let made =
            tasks::add_by(db, &self.viewer, self.list.id, NewTodoTasks { tasks }, None).await?;
        let one = made.into_iter().next();
        one.map(|t| self.shown(t))
            .ok_or_else(|| Error::not_found("task"))
    }

    /// Complete a task, or undo it.
    pub async fn set_done(&self, db: &PgPool, id: Uuid, done: bool) -> Result<SharedTodoTask> {
        self.require_edit()?;
        self.require_task(db, id).await?;
        let t = tasks::done_by(db, &self.viewer, id, done, None).await?;
        Ok(self.shown(t))
    }

    /// A file of a task, when the link includes them.
    pub async fn file(&self, db: &PgPool, storage: &Stores, id: Uuid) -> Result<FileContent> {
        self.require_unlocked()?;
        if !self.include_details {
            return Err(Error::not_found("file"));
        }
        let (task, file) = attachments::row(db, self.viewer.household_id, id).await?;
        self.require_task(db, task)
            .await
            .map_err(|_| Error::not_found("file"))?;
        files::content(db, storage, self.viewer.household_id, file).await
    }
}
