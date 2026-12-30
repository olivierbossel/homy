//! Assistant tools of the Todo app.

use super::comments::{self, TodoCommentBody};
use super::repeat::TodoRepeat;
use super::tasks::{
    self, MyTodo, NewTodoTask, NewTodoTasks, TodoPriority, TodoTask, UpdateTodoTask,
};
use super::{NewTodoList, TodoList, TodoPerson, detail, lists};
use crate::assistant::{
    ToolCtx, date_schema, new_item_space_schema, obj, parse, parse_id, parse_time, spec, tool_space,
};
use crate::error::{Error, Result};
use chrono::NaiveDate;
use homy_ai::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

/// Tools that create or change data (left out for read-only members).
pub const WRITES: &[&str] = &["add_todo_list", "add_todo", "update_todo", "comment_todo"];

/// Tasks a tool lists.
const MAX_LISTED: usize = 60;

pub fn tools() -> Vec<ToolSpec> {
    let time = json!({"type": "string", "description": "HH:MM, only with due"});
    let assignee = json!({"type": "string", "description": "The first name of someone who sees the \
        list, \"me\", or \"nobody\""});
    let repeat = json!({
        "type": "object",
        "description": "Completing the task makes the next one; only with due, not for sub-tasks",
        "properties": {
            "every": {"type": "integer", "minimum": 1, "maximum": 365},
            "unit": {"type": "string", "enum": ["day", "week", "month", "year"]},
            "from": {"type": "string", "enum": ["due", "done"], "description": "Count from the day it was due (default), or from the day it is done"}
        },
        "required": ["every", "unit"]
    });
    vec![
        spec(
            "my_todos",
            "The member's open tasks from every todo list: given to them, or on their own lists; \
             the first due come first. For what they have to do, also use the calendar.",
            obj(json!({}), &[]),
        ),
        spec(
            "todo_list",
            "The open tasks of one todo list with their sections, sub-tasks and ids, who can be \
             given a task, and the names of the other lists. Todo lists are for things to do; \
             things to buy are on shopping lists.",
            obj(
                json!({"list": {"type": "string", "description": "List name or id; leave it out for only the names of the lists"}}),
                &[],
            ),
        ),
        spec(
            "add_todo_list",
            "Make a new todo list.",
            obj(
                json!({"name": {"type": "string"}, "space": new_item_space_schema()}),
                &["name"],
            ),
        ),
        spec(
            "add_todo",
            "Add a task to a todo list. Without a list it goes on the member's only list, or on a \
             new one of their own when they have none.",
            obj(
                json!({
                    "title": {"type": "string"},
                    "list": {"type": "string", "description": "List name or id"},
                    "section": {"type": "string", "description": "A section of the list"},
                    "sub_task_of": {"type": "string", "description": "Id of the task it is a part of"},
                    "description": {"type": "string"},
                    "priority": {"type": "string", "enum": ["low", "medium", "high"]},
                    "assignee": assignee,
                    "due": date_schema(),
                    "time": time,
                    "repeat": repeat
                }),
                &["title"],
            ),
        ),
        spec(
            "update_todo",
            "Change a task: complete it or open it again, rename it, give it to someone, set when \
             it is due. Only pass what changes; due \"none\" takes the day away.",
            obj(
                json!({
                    "id": {"type": "string"},
                    "done": {"type": "boolean"},
                    "title": {"type": "string"},
                    "description": {"type": "string"},
                    "priority": {"type": "string", "enum": ["low", "medium", "high", "none"]},
                    "assignee": assignee,
                    "due": {"type": "string", "description": "YYYY-MM-DD, or none"},
                    "time": time,
                    "repeat": repeat
                }),
                &["id"],
            ),
        ),
        spec(
            "comment_todo",
            "Write a comment on a task, in the member's name.",
            obj(
                json!({"id": {"type": "string"}, "comment": {"type": "string"}}),
                &["id", "comment"],
            ),
        ),
    ]
}

#[derive(Deserialize)]
struct ListInput {
    list: Option<String>,
}

#[derive(Deserialize)]
struct NewListInput {
    name: String,
    space: Option<String>,
}

#[derive(Deserialize)]
struct AddInput {
    title: String,
    list: Option<String>,
    section: Option<String>,
    sub_task_of: Option<String>,
    description: Option<String>,
    priority: Option<TodoPriority>,
    assignee: Option<String>,
    due: Option<String>,
    time: Option<String>,
    repeat: Option<TodoRepeat>,
}

#[derive(Deserialize)]
struct UpdateInput {
    id: String,
    done: Option<bool>,
    title: Option<String>,
    description: Option<String>,
    priority: Option<String>,
    assignee: Option<String>,
    due: Option<String>,
    time: Option<String>,
    repeat: Option<TodoRepeat>,
}

#[derive(Deserialize)]
struct CommentInput {
    id: String,
    comment: String,
}

fn named(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|s| !s.is_empty())
}

fn day(s: &str) -> Result<NaiveDate> {
    s.trim()
        .parse()
        .map_err(|_| Error::validation("dates must be YYYY-MM-DD"))
}

/// The one of `all` called `wanted`: its id, its whole name, else a part of it.
fn pick<'a, T>(
    what: &str,
    all: &'a [T],
    wanted: &str,
    id: impl Fn(&T) -> Uuid,
    name: impl Fn(&T) -> &str,
) -> Result<&'a T> {
    let w = wanted.trim().to_lowercase();
    let is = |t: &&T| id(t).to_string() == w || name(t).to_lowercase() == w;
    if let Some(t) = all.iter().find(is) {
        return Ok(t);
    }
    let close: Vec<&T> = all
        .iter()
        .filter(|t| name(t).to_lowercase().contains(&w))
        .collect();
    match close[..] {
        [one] => Ok(one),
        _ => Err(Error::validation(format!(
            "{} {what} named \"{w}\"; there are: {}",
            if close.is_empty() { "no" } else { "several" },
            all.iter().map(&name).collect::<Vec<_>>().join(", ")
        ))),
    }
}

fn pick_list<'a>(all: &'a [TodoList], wanted: &str) -> Result<&'a TodoList> {
    pick("list", all, wanted, |l| l.id, |l| &l.name)
}

/// `me`, `nobody` or a name, among those who see the list.
fn pick_person(ctx: &ToolCtx<'_>, people: &[TodoPerson], word: &str) -> Result<Option<Uuid>> {
    match word.trim().to_lowercase().as_str() {
        "me" => Ok(Some(ctx.user_id)),
        "nobody" | "none" | "anyone" => Ok(None),
        w => pick(
            "person who sees the list",
            people,
            w,
            |p| p.user_id,
            |p| &p.name,
        )
        .map(|p| Some(p.user_id)),
    }
}

fn task_json(t: &TodoTask) -> Value {
    let mut o = json!({"id": t.id, "title": t.title});
    if !t.description.is_empty() {
        o["description"] = json!(t.description);
    }
    if let Some(p) = t.priority {
        o["priority"] = json!(p);
    }
    if let Some(n) = &t.assignee_name {
        o["assignee"] = json!(n);
    }
    if let Some(d) = t.due_date {
        o["due"] = json!(d);
    }
    if let Some(h) = t.due_time {
        o["time"] = json!(h.format("%H:%M").to_string());
    }
    if let Some(r) = &t.repeat {
        o["repeat"] = json!(r.0);
    }
    if t.comment_count > 0 {
        o["comments"] = json!(t.comment_count);
    }
    if let Some(at) = t.completed_at {
        o["done"] = json!(at.date_naive());
    }
    o
}

fn mine_json(t: &MyTodo, ctx: &ToolCtx<'_>) -> Value {
    let mut o = task_json(&t.task);
    o["list"] = json!(t.list_name);
    if let Some(p) = &t.parent_title {
        o["part_of"] = json!(p);
    }
    if t.task.due_date.is_some_and(|d| d < ctx.today()) {
        o["overdue"] = json!(true);
    }
    o
}

pub async fn call(ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    let (db, v) = (ctx.db, &ctx.viewer);
    match name {
        "my_todos" => {
            let all = tasks::mine(db, v).await?;
            Ok(json!({
                "tasks": all.iter().take(MAX_LISTED).map(|t| mine_json(t, ctx)).collect::<Vec<_>>(),
                "total": all.len(),
            }))
        }
        "todo_list" => {
            let i: ListInput = parse(input)?;
            let all = lists(db, v).await?;
            let names = |but: Option<Uuid>| {
                all.iter()
                    .filter(|l| Some(l.id) != but)
                    .map(|l| json!({"name": l.name, "id": l.id, "open": l.open_count, "space": v.word(l.space_id)}))
                    .collect::<Vec<_>>()
            };
            let Some(w) = named(i.list.as_deref()) else {
                return Ok(json!({"lists": names(None)}));
            };
            let d = detail(db, v, pick_list(&all, w)?.id).await?;
            let open: Vec<&TodoTask> = d
                .tasks
                .iter()
                .filter(|t| t.completed_at.is_none())
                .collect();
            let tasks: Vec<Value> = open
                .iter()
                .filter(|t| t.parent_id.is_none())
                .take(MAX_LISTED)
                .map(|t| {
                    let mut o = task_json(t);
                    if let Some(s) = d.sections.iter().find(|s| Some(s.id) == t.section_id) {
                        o["section"] = json!(s.name);
                    }
                    let subs: Vec<Value> = open
                        .iter()
                        .filter(|s| s.parent_id == Some(t.id))
                        .map(|s| task_json(s))
                        .collect();
                    if !subs.is_empty() {
                        o["sub_tasks"] = json!(subs);
                    }
                    o
                })
                .collect();
            Ok(json!({
                "list": d.list.name,
                "list_id": d.list.id,
                "tasks": tasks,
                "open": d.list.open_count,
                "sections": d.sections.iter().map(|s| &s.name).collect::<Vec<_>>(),
                "people": d.people.iter().map(|p| &p.name).collect::<Vec<_>>(),
                "other_lists": names(Some(d.list.id)),
            }))
        }
        "add_todo_list" => {
            let i: NewListInput = parse(input)?;
            let space = match named(i.space.as_deref()) {
                Some(w) => Some(tool_space(ctx, w).await?),
                None => None,
            };
            let l = super::create_list(
                db,
                v,
                NewTodoList {
                    name: i.name,
                    space,
                },
            )
            .await?;
            Ok(json!({"list": l.name, "list_id": l.id, "space": v.word(l.space_id)}))
        }
        "add_todo" => {
            let i: AddInput = parse(input)?;
            let parent = named(i.sub_task_of.as_deref()).map(parse_id).transpose()?;
            let list = match (parent, named(i.list.as_deref())) {
                (Some(p), _) => tasks::find(db, v, p).await?.0.list_id,
                (None, wanted) => {
                    let all = lists(db, v).await?;
                    let own: Vec<&TodoList> = all.iter().filter(|l| l.can_edit).collect();
                    match (wanted, &own[..]) {
                        (Some(w), _) => pick_list(&all, w)?.id,
                        (None, [one]) => one.id,
                        (None, []) => {
                            let name = "To do".to_string();
                            super::create_list(db, v, NewTodoList { name, space: None })
                                .await?
                                .id
                        }
                        (None, several) => {
                            return Err(Error::validation(format!(
                                "which list? There are: {}",
                                several
                                    .iter()
                                    .map(|l| l.name.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            )));
                        }
                    }
                }
            };
            let d = detail(db, v, list).await?;
            let section_id = match named(i.section.as_deref()) {
                Some(w) => Some(pick("section", &d.sections, w, |s| s.id, |s| &s.name)?.id),
                None => None,
            };
            let assignee_id = match named(i.assignee.as_deref()) {
                Some(w) => pick_person(ctx, &d.people, w)?,
                None => None,
            };
            let task = NewTodoTask {
                title: i.title,
                description: i.description.unwrap_or_default(),
                priority: i.priority,
                section_id,
                parent_id: parent,
                assignee_id,
                due_date: named(i.due.as_deref()).map(day).transpose()?,
                due_time: named(i.time.as_deref()).map(parse_time).transpose()?,
                repeat: i.repeat,
                reward: None,
            };
            let added = tasks::add(db, v, list, NewTodoTasks { tasks: vec![task] }).await?;
            Ok(json!({
                "list": d.list.name,
                "list_id": d.list.id,
                "added": added.iter().map(task_json).collect::<Vec<_>>(),
            }))
        }
        "update_todo" => {
            let i: UpdateInput = parse(input)?;
            let id = parse_id(&i.id)?;
            let d = tasks::get(db, v, id).await?;
            let assignee_id = match named(i.assignee.as_deref()) {
                Some(w) => Some(pick_person(ctx, &d.people, w)?),
                None => None,
            };
            let priority = match named(i.priority.as_deref()) {
                Some("none") => Some(None),
                Some(p) => Some(Some(parse::<TodoPriority>(json!(p))?)),
                None => None,
            };
            let due_date = match named(i.due.as_deref()) {
                Some("none") => Some(None),
                Some(d) => Some(Some(day(d)?)),
                None => None,
            };
            let due_time = named(i.time.as_deref())
                .map(parse_time)
                .transpose()?
                .map(Some);
            let mut t = d.task;
            if i.title.is_some()
                || i.description.is_some()
                || priority.is_some()
                || assignee_id.is_some()
                || due_date.is_some()
                || due_time.is_some()
                || i.repeat.is_some()
            {
                let change = UpdateTodoTask {
                    title: i.title,
                    description: i.description,
                    priority,
                    assignee_id,
                    due_date,
                    due_time,
                    repeat: i.repeat.map(Some),
                    reward: None,
                };
                t = tasks::update(db, v, id, change).await?;
            }
            if let Some(done) = i.done {
                t = tasks::set_done(db, v, id, done).await?;
            }
            Ok(json!({"list": d.list.name, "list_id": d.list.id, "updated": task_json(&t)}))
        }
        "comment_todo" => {
            let i: CommentInput = parse(input)?;
            let id = parse_id(&i.id)?;
            comments::add(db, v, id, TodoCommentBody { body: i.comment }).await?;
            let d = tasks::get(db, v, id).await?;
            Ok(json!({"list": d.list.name, "list_id": d.list.id, "commented": d.task.title}))
        }
        other => Err(Error::validation(format!("unknown tool: {other}"))),
    }
}

/// The member's tasks due today or before, for the assistant's overview.
pub async fn overview(ctx: &ToolCtx<'_>) -> Result<Value> {
    let today = ctx.today();
    let all = tasks::mine(ctx.db, &ctx.viewer).await?;
    let due = all
        .iter()
        .filter(|t| t.task.due_date.is_some_and(|d| d <= today));
    Ok(json!({
        "due_or_overdue": due.take(10).map(|t| mine_json(t, ctx)).collect::<Vec<_>>(),
        "open": all.len(),
    }))
}
