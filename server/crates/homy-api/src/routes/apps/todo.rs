use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    todo::{
        self, MoveTodoSection, NewTodoList, TodoList, TodoListDetail, TodoSection, TodoSectionName,
        UpdateTodoList,
        comments::{self, TodoComment, TodoCommentBody},
        tasks::{
            self, MoveTodoTask, MyTodo, NewTodoTasks, TodoDone, TodoTask, TodoTaskDetail,
            UpdateTodoTask,
        },
    },
};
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
    todo::delete_list(&s.db, &a.viewer(), id).await?;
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

/// A task with its sub-tasks and comments.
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
    tasks::delete(&s.db, &a.viewer(), id).await?;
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

/// Complete a task with its open sub-tasks, or undo it. Members who only read the list may do it for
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
