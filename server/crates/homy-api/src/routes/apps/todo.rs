use super::documents::file_response;
use crate::routes::files::{RevokeParams, ShareDecision};
use crate::routes::share::{ShareGrant, SharePassword};
use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, Utc};
use homy_core::{
    Result,
    todo::{
        self, CopyTodoList, MoveTodoSection, NewTodoList, TodoList, TodoListDetail, TodoSection,
        TodoSectionName, UpdateTodoList,
        attachments::{self, TodoAttachment},
        comments::{self, TodoComment, TodoCommentBody},
        notices::{self, SetTodoMessages, TodoMessages},
        shares::{
            self, NewSharedTodo, NewTodoShare, SharedTodoTask, SharedTodoTasks, TodoShareLink,
            UpdateTodoShare,
        },
        tasks::{
            self, MoveTodoTask, MyTodo, NewTodoTasks, TodoDone, TodoTask, TodoTaskDetail,
            UpdateTodoTask,
        },
    },
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_todo_lists, create_todo_list))
        .routes(routes!(get_todo_list, update_todo_list, delete_todo_list))
        .routes(routes!(add_todo_section))
        .routes(routes!(rename_todo_section, delete_todo_section))
        .routes(routes!(move_todo_section))
        .routes(routes!(my_todos))
        .routes(routes!(add_todo_tasks))
        .routes(routes!(get_todo_task, update_todo_task, delete_todo_task))
        .routes(routes!(move_todo_task))
        .routes(routes!(complete_todo_task))
        .routes(routes!(comment_todo_task))
        .routes(routes!(update_todo_comment, delete_todo_comment))
        .routes(routes!(list_todo_templates))
        .routes(routes!(copy_todo_list))
        .merge(
            OpenApiRouter::new()
                .routes(routes!(attach_todo_file))
                .layer(DefaultBodyLimit::disable()),
        )
        .routes(routes!(get_todo_file, delete_todo_file))
        .routes(routes!(get_todo_messages, set_todo_messages))
        .routes(routes!(list_todo_shares, create_todo_share))
        .routes(routes!(update_todo_share, revoke_todo_share))
        .routes(routes!(decide_todo_share))
        .routes(routes!(todo_link_info))
        .routes(routes!(todo_link_unlock))
        .routes(routes!(todo_link_tasks, add_todo_link_task))
        .routes(routes!(complete_todo_link_task))
        .routes(routes!(todo_link_file))
}

/// The lists of the selected spaces, with how many tasks are left.
#[utoipa::path(get, path = "/todo/lists", tag = "todo", responses((status = 200, body = Vec<TodoList>)))]
async fn list_todo_lists(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<TodoList>>> {
    Ok(Json(todo::lists(&s.db, &a.viewer()).await?))
}

#[utoipa::path(post, path = "/todo/lists", tag = "todo", request_body = NewTodoList,
    responses((status = 201, body = TodoList)))]
async fn create_todo_list(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewTodoList>,
) -> Result<(StatusCode, Json<TodoList>)> {
    let l = todo::create_list(&s.db, &a.viewer(), input).await?;
    Ok((StatusCode::CREATED, Json(l)))
}

/// A list with its sections, tasks and sub-tasks, and who can be given a task.
#[utoipa::path(get, path = "/todo/lists/{id}", tag = "todo",
    responses((status = 200, body = TodoListDetail)))]
async fn get_todo_list(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<TodoListDetail>> {
    Ok(Json(todo::detail(&s.db, &a.viewer(), id).await?))
}

#[utoipa::path(patch, path = "/todo/lists/{id}", tag = "todo", request_body = UpdateTodoList,
    responses((status = 200, body = TodoList)))]
async fn update_todo_list(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateTodoList>,
) -> Result<Json<TodoList>> {
    Ok(Json(
        todo::update_list(&s.db, &a.viewer(), id, input).await?,
    ))
}

/// Delete a list and all that is on it.
#[utoipa::path(delete, path = "/todo/lists/{id}", tag = "todo", responses((status = 204)))]
async fn delete_todo_list(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    todo::delete_list(&s.db, &s.storage, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Add a section at the end of a list.
#[utoipa::path(post, path = "/todo/lists/{id}/sections", tag = "todo",
    request_body = TodoSectionName, responses((status = 201, body = TodoSection)))]
async fn add_todo_section(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<TodoSectionName>,
) -> Result<(StatusCode, Json<TodoSection>)> {
    let x = todo::add_section(&s.db, &a.viewer(), id, input).await?;
    Ok((StatusCode::CREATED, Json(x)))
}

#[utoipa::path(patch, path = "/todo/sections/{id}", tag = "todo", request_body = TodoSectionName,
    responses((status = 200, body = TodoSection)))]
async fn rename_todo_section(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<TodoSectionName>,
) -> Result<Json<TodoSection>> {
    Ok(Json(
        todo::rename_section(&s.db, &a.viewer(), id, input).await?,
    ))
}

/// Delete a section; its tasks stay on the list, without a section.
#[utoipa::path(delete, path = "/todo/sections/{id}", tag = "todo", responses((status = 204)))]
async fn delete_todo_section(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    todo::delete_section(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Put a section in front of another, or last.
#[utoipa::path(post, path = "/todo/sections/{id}/move", tag = "todo",
    request_body = MoveTodoSection, responses((status = 200, body = TodoSection)))]
async fn move_todo_section(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<MoveTodoSection>,
) -> Result<Json<TodoSection>> {
    Ok(Json(
        todo::move_section(&s.db, &a.viewer(), id, input).await?,
    ))
}

/// The member's open tasks: given to them in any space they see, or on their own lists and given to
/// nobody; the first due come first.
#[utoipa::path(get, path = "/todo/mine", tag = "todo", responses((status = 200, body = Vec<MyTodo>)))]
async fn my_todos(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<MyTodo>>> {
    Ok(Json(tasks::mine(&s.db, &a.viewer()).await?))
}

/// Add tasks, or sub-tasks (`parent_id`), at the end.
#[utoipa::path(post, path = "/todo/lists/{id}/tasks", tag = "todo", request_body = NewTodoTasks,
    responses((status = 201, body = Vec<TodoTask>)))]
async fn add_todo_tasks(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<NewTodoTasks>,
) -> Result<(StatusCode, Json<Vec<TodoTask>>)> {
    let t = tasks::add(&s.db, &a.viewer(), id, input).await?;
    Ok((StatusCode::CREATED, Json(t)))
}

/// A task with its sub-tasks, comments and files.
#[utoipa::path(get, path = "/todo/tasks/{id}", tag = "todo",
    responses((status = 200, body = TodoTaskDetail)))]
async fn get_todo_task(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<TodoTaskDetail>> {
    Ok(Json(tasks::get(&s.db, &a.viewer(), id).await?))
}

#[utoipa::path(patch, path = "/todo/tasks/{id}", tag = "todo", request_body = UpdateTodoTask,
    responses((status = 200, body = TodoTask)))]
async fn update_todo_task(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateTodoTask>,
) -> Result<Json<TodoTask>> {
    Ok(Json(tasks::update(&s.db, &a.viewer(), id, input).await?))
}

/// Delete a task, its sub-tasks and its comments.
#[utoipa::path(delete, path = "/todo/tasks/{id}", tag = "todo", responses((status = 204)))]
async fn delete_todo_task(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    tasks::delete(&s.db, &s.storage, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Move a task within its list, to another section or to another list.
#[utoipa::path(post, path = "/todo/tasks/{id}/move", tag = "todo", request_body = MoveTodoTask,
    responses((status = 200, body = TodoTask)))]
async fn move_todo_task(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<MoveTodoTask>,
) -> Result<Json<TodoTask>> {
    Ok(Json(tasks::move_task(&s.db, &a.viewer(), id, input).await?))
}

/// Complete a task with its open sub-tasks, or undo it. One that repeats makes the next. Members who only read the list may do it for
/// tasks given to them.
#[utoipa::path(put, path = "/todo/tasks/{id}/done", tag = "todo", request_body = TodoDone,
    responses((status = 200, body = TodoTask)))]
async fn complete_todo_task(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<TodoDone>,
) -> Result<Json<TodoTask>> {
    Ok(Json(
        tasks::set_done(&s.db, &a.viewer(), id, input.done).await?,
    ))
}

#[utoipa::path(post, path = "/todo/tasks/{id}/comments", tag = "todo",
    request_body = TodoCommentBody, responses((status = 201, body = TodoComment)))]
async fn comment_todo_task(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<TodoCommentBody>,
) -> Result<(StatusCode, Json<TodoComment>)> {
    let c = comments::add(&s.db, &a.viewer(), id, input).await?;
    Ok((StatusCode::CREATED, Json(c)))
}

/// Change a comment of one's own.
#[utoipa::path(patch, path = "/todo/comments/{id}", tag = "todo", request_body = TodoCommentBody,
    responses((status = 200, body = TodoComment)))]
async fn update_todo_comment(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<TodoCommentBody>,
) -> Result<Json<TodoComment>> {
    Ok(Json(comments::update(&s.db, &a.viewer(), id, input).await?))
}

/// Delete a comment: its author, or an editor of the list.
#[utoipa::path(delete, path = "/todo/comments/{id}", tag = "todo", responses((status = 204)))]
async fn delete_todo_comment(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    comments::delete(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- templates

/// The templates of every space the member sees.
#[utoipa::path(get, path = "/todo/templates", tag = "todo",
    responses((status = 200, body = Vec<TodoList>)))]
async fn list_todo_templates(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<TodoList>>> {
    Ok(Json(todo::templates(&s.db, &a.viewer()).await?))
}

/// Start a list from a template (or from another list), or save a list as a template: its sections
/// and tasks, without people, dates, comments, files or ticks.
#[utoipa::path(post, path = "/todo/lists/{id}/copy", tag = "todo", request_body = CopyTodoList,
    responses((status = 201, body = TodoList), (status = 404)))]
async fn copy_todo_list(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<CopyTodoList>,
) -> Result<(StatusCode, Json<TodoList>)> {
    let l = todo::copy_list(&s.db, &a.viewer(), id, input).await?;
    Ok((StatusCode::CREATED, Json(l)))
}

// ---------------------------------------------------------------- files

/// Multipart upload form.
#[derive(ToSchema)]
#[allow(dead_code)]
struct TodoFileForm {
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
}

/// Attach a file or a photo to a task.
#[utoipa::path(post, path = "/todo/tasks/{id}/files", tag = "todo",
    request_body(content = TodoFileForm, content_type = "multipart/form-data"),
    responses((status = 201, body = TodoAttachment), (status = 400), (status = 413)))]
async fn attach_todo_file(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    form: Multipart,
) -> Result<(StatusCode, Json<TodoAttachment>)> {
    let up = crate::routes::upload::read(form, s.config.max_upload_bytes).await?;
    let f = attachments::add(
        &s.db,
        &s.storage,
        &a.viewer(),
        id,
        &up.filename,
        up.mime.as_deref(),
        up.bytes,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(f)))
}

/// A file of a task.
#[utoipa::path(get, path = "/todo/files/{id}", tag = "todo",
    responses((status = 200, content_type = "application/octet-stream", body = Vec<u8>), (status = 404)))]
async fn get_todo_file(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Response> {
    let f = attachments::content(&s.db, &s.storage, &a.viewer(), id).await?;
    Ok(file_response(f, false))
}

/// Take a file off a task.
#[utoipa::path(delete, path = "/todo/files/{id}", tag = "todo", responses((status = 204)))]
async fn delete_todo_file(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    attachments::remove(&s.db, &s.storage, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- reminders and messages

/// Whether the member's linked chats hear of their tasks.
#[utoipa::path(get, path = "/todo/messages", tag = "todo", responses((status = 200, body = TodoMessages)))]
async fn get_todo_messages(State(s): State<AppState>, a: Auth) -> Result<Json<TodoMessages>> {
    Ok(Json(
        notices::settings(&s.db, a.household_id, a.user_id).await?,
    ))
}

#[utoipa::path(put, path = "/todo/messages", tag = "todo", request_body = SetTodoMessages,
    responses((status = 200, body = TodoMessages)))]
async fn set_todo_messages(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<SetTodoMessages>,
) -> Result<Json<TodoMessages>> {
    Ok(Json(
        notices::set(&s.db, a.household_id, a.user_id, input).await?,
    ))
}

/// Tell linked chats of the tasks that are due, given to someone or commented on, every minute, for
/// as long as the server runs.
pub fn schedule_messages(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            homy_logs::new_trace(&state.logs, async {
                match notices::run_due(&state.db, &state.config.channels, Utc::now()).await {
                    Ok(0) => {}
                    Ok(n) => tracing::info!(sent = n, "todo messages sent"),
                    Err(e) => tracing::warn!("todo messages: {e}"),
                }
            })
            .await;
        }
    })
}

// ---------------------------------------------------------------- links to lists

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct TodoSharesParams {
    /// Every link of the household (managers).
    all: Option<bool>,
}

/// The member's links to lists (a manager's: everyone's, with `all`).
#[utoipa::path(get, path = "/todo-shares", tag = "todo", params(TodoSharesParams),
    responses((status = 200, body = Vec<TodoShareLink>)))]
async fn list_todo_shares(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<TodoSharesParams>,
) -> Result<Json<Vec<TodoShareLink>>> {
    let url = s.public_url();
    let all = p.all.unwrap_or(false);
    Ok(Json(
        shares::list(&s.db, s.storage.key(), &a, url.as_deref(), all).await?,
    ))
}

/// Make a link anyone can open to see a list.
#[utoipa::path(post, path = "/todo-shares", tag = "todo", request_body = NewTodoShare,
    responses((status = 201, body = TodoShareLink), (status = 400), (status = 404)))]
async fn create_todo_share(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewTodoShare>,
) -> Result<(StatusCode, Json<TodoShareLink>)> {
    let url = s.public_url();
    let link = shares::create(&s.db, s.storage.key(), &a, url.as_deref(), input).await?;
    Ok((StatusCode::CREATED, Json(link)))
}

/// Change a link to a list without changing its address (its creator, or a manager).
#[utoipa::path(patch, path = "/todo-shares/{id}", tag = "todo", request_body = UpdateTodoShare,
    responses((status = 200, body = TodoShareLink), (status = 400), (status = 404)))]
async fn update_todo_share(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateTodoShare>,
) -> Result<Json<TodoShareLink>> {
    let url = s.public_url();
    Ok(Json(
        shares::update(&s.db, s.storage.key(), &a, url.as_deref(), id, input).await?,
    ))
}

/// Stop a link to a list, or delete one that is over (its creator, or a manager).
#[utoipa::path(delete, path = "/todo-shares/{id}", tag = "todo", params(RevokeParams),
    responses((status = 204), (status = 404), (status = 409)))]
async fn revoke_todo_share(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(p): Query<RevokeParams>,
) -> Result<StatusCode> {
    if p.forever.unwrap_or(false) {
        shares::forget(&s.db, s.storage.key(), &a, id).await?;
    } else {
        shares::revoke(&s.db, &a, id).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// A guardian lets a child's link to a list work, or refuses it.
#[utoipa::path(post, path = "/todo-shares/{id}/decision", tag = "todo",
    request_body = ShareDecision, responses((status = 204), (status = 403), (status = 404)))]
async fn decide_todo_share(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(d): Json<ShareDecision>,
) -> Result<StatusCode> {
    shares::decide(&s.db, &a, id, d.approve).await?;
    Ok(StatusCode::NO_CONTENT)
}

// What visitors open: no account, only the link's token (and the grant `unlock` gives).

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct TodoLinkParams {
    /// What `unlock` gave, for a link with a password.
    grant: Option<String>,
}

/// What a link to a list shows.
#[derive(Serialize, ToSchema)]
pub struct SharedTodoInfo {
    /// A password is needed first.
    pub locked: bool,
    /// What the link is called: its own name, else the name of the list (empty while locked).
    pub name: String,
    /// Visitors see who does what, the descriptions, comments and files.
    pub include_details: bool,
    /// Visitors may complete and add tasks.
    pub can_edit: bool,
    pub expires_at: Option<DateTime<Utc>>,
}

/// What a link to a list shows; counts a visit.
#[utoipa::path(get, path = "/t/{token}", tag = "share", params(TodoLinkParams),
    responses((status = 200, body = SharedTodoInfo), (status = 404)))]
async fn todo_link_info(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<TodoLinkParams>,
) -> Result<Json<SharedTodoInfo>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    if !o.locked {
        shares::viewed(&s.db, o.id).await?;
    }
    Ok(Json(SharedTodoInfo {
        locked: o.locked,
        name: o.name(),
        include_details: o.include_details,
        can_edit: o.can_edit(),
        expires_at: o.expires_at,
    }))
}

/// Give the password of a link to a list.
#[utoipa::path(post, path = "/t/{token}/unlock", tag = "share", request_body = SharePassword,
    responses((status = 200, body = ShareGrant), (status = 401), (status = 404)))]
async fn todo_link_unlock(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Json(input): Json<SharePassword>,
) -> Result<Json<ShareGrant>> {
    let grant = shares::unlock(&s.db, &token, &input.password).await?;
    Ok(Json(ShareGrant { grant }))
}

/// The sections and tasks of a link.
#[utoipa::path(get, path = "/t/{token}/tasks", tag = "share", params(TodoLinkParams),
    responses((status = 200, body = SharedTodoTasks), (status = 401), (status = 404)))]
async fn todo_link_tasks(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<TodoLinkParams>,
) -> Result<Json<SharedTodoTasks>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    Ok(Json(o.tasks(&s.db).await?))
}

/// Add a task through a link that allows it.
#[utoipa::path(post, path = "/t/{token}/tasks", tag = "share", params(TodoLinkParams),
    request_body = NewSharedTodo,
    responses((status = 201, body = SharedTodoTask), (status = 400), (status = 401),
        (status = 403), (status = 404)))]
async fn add_todo_link_task(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<TodoLinkParams>,
    Json(input): Json<NewSharedTodo>,
) -> Result<(StatusCode, Json<SharedTodoTask>)> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    Ok((StatusCode::CREATED, Json(o.add(&s.db, input).await?)))
}

/// Complete a task through a link that allows it, or undo it.
#[utoipa::path(put, path = "/t/{token}/tasks/{id}/done", tag = "share", params(TodoLinkParams),
    request_body = TodoDone,
    responses((status = 200, body = SharedTodoTask), (status = 401), (status = 403),
        (status = 404)))]
async fn complete_todo_link_task(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<TodoLinkParams>,
    Json(input): Json<TodoDone>,
) -> Result<Json<SharedTodoTask>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    Ok(Json(o.set_done(&s.db, id, input.done).await?))
}

/// A file of a task, through a link that includes them.
#[utoipa::path(get, path = "/t/{token}/files/{id}", tag = "share", params(TodoLinkParams),
    responses((status = 200, content_type = "application/octet-stream", body = Vec<u8>),
        (status = 401), (status = 404)))]
async fn todo_link_file(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<TodoLinkParams>,
) -> Result<Response> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    Ok(file_response(o.file(&s.db, &s.storage, id).await?, false))
}
