//! Homy's own data for external apps (`/ext/v1`): the calendar, tasks, contacts and shopping. Every
//! call needs its permission, and has the rights of the member who has the app open. The answers have
//! types of their own, so that Homy's routes stay free to change.
//!
//! What would send something to people is left out: no guests, no person for a task. An app has no
//! network, and mustn't find one in Homy's own mail.

use super::external::App;
use crate::state::AppState;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use homy_core::{
    Error, Result,
    apps::AppId,
    calendar::{self, Event, NewEvent, Occurrence, RangeQuery, UpdateEvent},
    contacts::{self, Contact, ContactQuery, NewContact, UpdateContact, vcard::Labeled},
    external::Caller,
    shopping::{self, AddItems, ShoppingItem, ShoppingList, UpdateItem},
    spaces::{Space, Viewer},
    todo::{
        self, TodoList,
        tasks::{self, NewTodoTask, NewTodoTasks, TodoTask, UpdateTodoTask},
    },
};
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::PgPool;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(ext_events, ext_add_event))
        .routes(routes!(ext_update_event, ext_delete_event))
        .routes(routes!(ext_todo_lists))
        .routes(routes!(ext_tasks, ext_add_task))
        .routes(routes!(ext_update_task, ext_delete_task))
        .routes(routes!(ext_contacts, ext_add_contact))
        .routes(routes!(ext_update_contact, ext_delete_contact))
        .routes(routes!(ext_shopping_lists))
        .routes(routes!(ext_items, ext_add_items))
        .routes(routes!(ext_update_item, ext_delete_item))
}

/// The member's eyes, once the permission is there and the app it is about is on.
fn viewer(c: &Caller, app: AppId, permission: &str) -> Result<Viewer> {
    c.require(permission)?;
    c.auth.apps.require(app)?;
    Ok(Viewer::of(&c.auth))
}

/// Tells a field that is `null` (emptied) from one that is absent (kept).
fn given<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

// ---------------------------------------------------------------- calendar

/// An event, or one occurrence of an event that repeats.
#[derive(Serialize, ToSchema)]
struct ExtEvent {
    id: Uuid,
    title: String,
    starts_at: DateTime<Utc>,
    /// For all-day events, the midnight after the last day.
    ends_at: DateTime<Utc>,
    all_day: bool,
    location: String,
    repeats: bool,
    /// `null` for an event the member is only invited to.
    space_id: Option<Uuid>,
}

impl From<Occurrence> for ExtEvent {
    fn from(o: Occurrence) -> Self {
        ExtEvent {
            id: o.ref_id,
            title: o.title,
            starts_at: o.starts_at,
            ends_at: o.ends_at,
            all_day: o.all_day,
            location: o.location,
            repeats: o.recurring,
            space_id: o.space_id,
        }
    }
}

impl From<Event> for ExtEvent {
    fn from(e: Event) -> Self {
        ExtEvent {
            id: e.id,
            title: e.title,
            starts_at: e.starts_at,
            ends_at: e.ends_at,
            all_day: e.all_day,
            location: e.location,
            repeats: e.rrule.is_some(),
            space_id: Some(e.space_id),
        }
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ExtRange {
    /// First day (inclusive), in `tz`.
    from: NaiveDate,
    /// Last day (inclusive), in `tz`.
    to: NaiveDate,
    /// IANA time zone (default UTC).
    tz: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ExtNewEvent {
    title: String,
    starts_at: DateTime<Utc>,
    ends_at: Option<DateTime<Utc>>,
    #[serde(default)]
    all_day: bool,
    /// IANA time zone (default UTC).
    tz: Option<String>,
    #[serde(default)]
    location: String,
    #[serde(default)]
    notes: String,
    /// `mine`, `family` or a space's id. Defaults to where the member's new items go.
    space: Option<Space>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ExtUpdateEvent {
    title: Option<String>,
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
    all_day: Option<bool>,
    location: Option<String>,
    notes: Option<String>,
}

/// Guests hear by mail about what happens to their event: an app can't cause that.
async fn without_guests(db: &PgPool, v: &Viewer, id: Uuid) -> Result<()> {
    if calendar::get(db, v, id).await?.guests.is_empty() {
        return Ok(());
    }
    Err(Error::Conflict(
        "an event with guests is changed in Homy".into(),
    ))
}

/// The events between two days. Needs `calendar:read`.
#[utoipa::path(get, path = "/ext/v1/calendar/events", tag = "ext", params(ExtRange),
    responses((status = 200, body = Vec<ExtEvent>), (status = 403), (status = 404)))]
async fn ext_events(
    State(s): State<AppState>,
    App(c): App,
    Query(q): Query<ExtRange>,
) -> Result<Json<Vec<ExtEvent>>> {
    let v = viewer(&c, AppId::Calendar, "calendar:read")?;
    let range = RangeQuery {
        from: q.from,
        to: q.to,
        tz: q.tz,
        space: None,
        calendars: None,
        todo: None,
    };
    // The calendar also shows bills, renewals and birthdays: those belong to other apps.
    let all = calendar::range(&s.db, &v, c.auth.apps, range).await?;
    let events = all.into_iter().filter(|o| o.kind == "event");
    Ok(Json(events.map(ExtEvent::from).collect()))
}

/// Add an event. Needs `calendar:write`.
#[utoipa::path(post, path = "/ext/v1/calendar/events", tag = "ext", request_body = ExtNewEvent,
    responses((status = 201, body = ExtEvent), (status = 400), (status = 403), (status = 404)))]
async fn ext_add_event(
    State(s): State<AppState>,
    App(c): App,
    Json(n): Json<ExtNewEvent>,
) -> Result<(StatusCode, Json<ExtEvent>)> {
    let v = viewer(&c, AppId::Calendar, "calendar:write")?;
    let input = NewEvent {
        title: n.title,
        starts_at: n.starts_at,
        ends_at: n.ends_at,
        all_day: n.all_day,
        tz: n.tz,
        location: n.location,
        notes: n.notes,
        rrule: None,
        reminders: None,
        calendar_id: None,
        space: n.space,
        guests: vec![],
        meeting_url: None,
        base_url: None,
    };
    let e = calendar::create(&s.db, &v, input).await?;
    Ok((StatusCode::CREATED, Json(e.into())))
}

/// Change an event; one with guests answers 409. Needs `calendar:write`.
#[utoipa::path(patch, path = "/ext/v1/calendar/events/{id}", tag = "ext",
    request_body = ExtUpdateEvent,
    responses((status = 200, body = ExtEvent), (status = 403), (status = 404), (status = 409)))]
async fn ext_update_event(
    State(s): State<AppState>,
    App(c): App,
    Path(id): Path<Uuid>,
    Json(u): Json<ExtUpdateEvent>,
) -> Result<Json<ExtEvent>> {
    let v = viewer(&c, AppId::Calendar, "calendar:write")?;
    without_guests(&s.db, &v, id).await?;
    let input = UpdateEvent {
        title: u.title,
        starts_at: u.starts_at,
        ends_at: u.ends_at,
        all_day: u.all_day,
        location: u.location,
        notes: u.notes,
        ..Default::default()
    };
    Ok(Json(calendar::update(&s.db, &v, id, input).await?.into()))
}

/// Delete an event; one with guests answers 409. Needs `calendar:delete`.
#[utoipa::path(delete, path = "/ext/v1/calendar/events/{id}", tag = "ext",
    responses((status = 204), (status = 403), (status = 404), (status = 409)))]
async fn ext_delete_event(
    State(s): State<AppState>,
    App(c): App,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let v = viewer(&c, AppId::Calendar, "calendar:delete")?;
    without_guests(&s.db, &v, id).await?;
    calendar::delete(&s.db, &v, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- todo

/// A to-do list or a shopping list.
#[derive(Serialize, ToSchema)]
struct ExtList {
    id: Uuid,
    name: String,
    /// What is left on it.
    open_count: i64,
    space_id: Uuid,
}

impl From<TodoList> for ExtList {
    fn from(l: TodoList) -> Self {
        ExtList {
            id: l.id,
            name: l.name,
            open_count: l.open_count,
            space_id: l.space_id,
        }
    }
}

impl From<ShoppingList> for ExtList {
    fn from(l: ShoppingList) -> Self {
        ExtList {
            id: l.id,
            name: l.name,
            open_count: l.open_count,
            space_id: l.space_id,
        }
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ExtOfList {
    /// The list.
    list: Uuid,
}

#[derive(Serialize, ToSchema)]
struct ExtTask {
    id: Uuid,
    list_id: Uuid,
    /// The task it is a sub-task of.
    parent_id: Option<Uuid>,
    title: String,
    description: String,
    due_date: Option<NaiveDate>,
    #[schema(value_type = Option<String>)]
    due_time: Option<NaiveTime>,
    done: bool,
}

impl From<TodoTask> for ExtTask {
    fn from(t: TodoTask) -> Self {
        ExtTask {
            id: t.id,
            list_id: t.list_id,
            parent_id: t.parent_id,
            title: t.title,
            description: t.description,
            due_date: t.due_date,
            due_time: t.due_time,
            done: t.completed_at.is_some(),
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ExtNewTask {
    list_id: Uuid,
    title: String,
    #[serde(default)]
    description: String,
    due_date: Option<NaiveDate>,
    #[schema(value_type = Option<String>)]
    due_time: Option<NaiveTime>,
}

/// What to change; `null` empties the day and the time.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ExtUpdateTask {
    title: Option<String>,
    description: Option<String>,
    #[serde(default, deserialize_with = "given")]
    #[schema(value_type = Option<NaiveDate>)]
    due_date: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "given")]
    #[schema(value_type = Option<String>)]
    due_time: Option<Option<NaiveTime>>,
    done: Option<bool>,
}

/// The to-do lists. Needs `todo:read`.
#[utoipa::path(get, path = "/ext/v1/todo/lists", tag = "ext",
    responses((status = 200, body = Vec<ExtList>), (status = 403), (status = 404)))]
async fn ext_todo_lists(State(s): State<AppState>, App(c): App) -> Result<Json<Vec<ExtList>>> {
    let v = viewer(&c, AppId::Todo, "todo:read")?;
    let lists = todo::lists(&s.db, &v).await?;
    Ok(Json(lists.into_iter().map(Into::into).collect()))
}

/// The tasks of a list. Needs `todo:read`.
#[utoipa::path(get, path = "/ext/v1/todo/tasks", tag = "ext", params(ExtOfList),
    responses((status = 200, body = Vec<ExtTask>), (status = 403), (status = 404)))]
async fn ext_tasks(
    State(s): State<AppState>,
    App(c): App,
    Query(q): Query<ExtOfList>,
) -> Result<Json<Vec<ExtTask>>> {
    let v = viewer(&c, AppId::Todo, "todo:read")?;
    let tasks = todo::detail(&s.db, &v, q.list).await?.tasks;
    Ok(Json(tasks.into_iter().map(Into::into).collect()))
}

/// Add a task to a list. Needs `todo:write`.
#[utoipa::path(post, path = "/ext/v1/todo/tasks", tag = "ext", request_body = ExtNewTask,
    responses((status = 201, body = ExtTask), (status = 400), (status = 403), (status = 404)))]
async fn ext_add_task(
    State(s): State<AppState>,
    App(c): App,
    Json(n): Json<ExtNewTask>,
) -> Result<(StatusCode, Json<ExtTask>)> {
    let v = viewer(&c, AppId::Todo, "todo:write")?;
    let task = NewTodoTask {
        title: n.title,
        description: n.description,
        due_date: n.due_date,
        due_time: n.due_time,
        ..Default::default()
    };
    let input = NewTodoTasks { tasks: vec![task] };
    let added = tasks::add(&s.db, &v, n.list_id, input).await?;
    let task = added
        .into_iter()
        .next()
        .ok_or_else(|| Error::validation("nothing to add"))?;
    Ok((StatusCode::CREATED, Json(task.into())))
}

/// Change a task, or tick it. Needs `todo:write`.
#[utoipa::path(patch, path = "/ext/v1/todo/tasks/{id}", tag = "ext", request_body = ExtUpdateTask,
    responses((status = 200, body = ExtTask), (status = 400), (status = 403), (status = 404)))]
async fn ext_update_task(
    State(s): State<AppState>,
    App(c): App,
    Path(id): Path<Uuid>,
    Json(u): Json<ExtUpdateTask>,
) -> Result<Json<ExtTask>> {
    let v = viewer(&c, AppId::Todo, "todo:write")?;
    let input = UpdateTodoTask {
        title: u.title,
        description: u.description,
        due_date: u.due_date,
        due_time: u.due_time,
        ..Default::default()
    };
    let mut task = tasks::update(&s.db, &v, id, input).await?;
    if let Some(done) = u.done {
        task = tasks::set_done(&s.db, &v, id, done).await?;
    }
    Ok(Json(task.into()))
}

/// Delete a task. Needs `todo:delete`.
#[utoipa::path(delete, path = "/ext/v1/todo/tasks/{id}", tag = "ext",
    responses((status = 204), (status = 403), (status = 404)))]
async fn ext_delete_task(
    State(s): State<AppState>,
    App(c): App,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let v = viewer(&c, AppId::Todo, "todo:delete")?;
    tasks::delete(&s.db, &s.storage, &v, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- contacts

#[derive(Serialize, ToSchema)]
struct ExtContact {
    id: Uuid,
    /// `person` or `organization`.
    kind: String,
    name: String,
    given_name: String,
    family_name: String,
    organization: String,
    emails: Vec<Labeled>,
    phones: Vec<Labeled>,
    /// Year 1604 means the year is unknown.
    birthday: Option<NaiveDate>,
    space_id: Uuid,
}

impl From<Contact> for ExtContact {
    fn from(c: Contact) -> Self {
        ExtContact {
            id: c.id,
            kind: c.kind,
            name: c.name,
            given_name: c.given_name,
            family_name: c.family_name,
            organization: c.organization,
            emails: c.emails.0,
            phones: c.phones.0,
            birthday: c.birthday,
            space_id: c.space_id,
        }
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ExtFind {
    /// Matches names, organisation, emails and phones.
    q: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ExtNewContact {
    /// `person` (default) or `organization`.
    kind: Option<String>,
    /// Built from the other names when empty.
    #[serde(default)]
    name: String,
    #[serde(default)]
    given_name: String,
    #[serde(default)]
    family_name: String,
    #[serde(default)]
    organization: String,
    #[serde(default)]
    emails: Vec<Labeled>,
    #[serde(default)]
    phones: Vec<Labeled>,
    birthday: Option<NaiveDate>,
    /// `mine`, `family` or a space's id. Defaults to where the member's new items go.
    space: Option<Space>,
}

/// What to change; `null` empties the birthday.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ExtUpdateContact {
    name: Option<String>,
    given_name: Option<String>,
    family_name: Option<String>,
    organization: Option<String>,
    emails: Option<Vec<Labeled>>,
    phones: Option<Vec<Labeled>>,
    #[serde(default, deserialize_with = "given")]
    #[schema(value_type = Option<NaiveDate>)]
    birthday: Option<Option<NaiveDate>>,
}

/// The contacts. Needs `contacts:read`.
#[utoipa::path(get, path = "/ext/v1/contacts", tag = "ext", params(ExtFind),
    responses((status = 200, body = Vec<ExtContact>), (status = 403), (status = 404)))]
async fn ext_contacts(
    State(s): State<AppState>,
    App(c): App,
    Query(f): Query<ExtFind>,
) -> Result<Json<Vec<ExtContact>>> {
    let v = viewer(&c, AppId::Contacts, "contacts:read")?;
    let q = ContactQuery {
        q: f.q,
        ..Default::default()
    };
    let all = contacts::list(&s.db, &v, q).await?;
    Ok(Json(all.into_iter().map(Into::into).collect()))
}

/// Add a contact. Needs `contacts:write`.
#[utoipa::path(post, path = "/ext/v1/contacts", tag = "ext", request_body = ExtNewContact,
    responses((status = 201, body = ExtContact), (status = 400), (status = 403), (status = 404)))]
async fn ext_add_contact(
    State(s): State<AppState>,
    App(c): App,
    Json(n): Json<ExtNewContact>,
) -> Result<(StatusCode, Json<ExtContact>)> {
    let v = viewer(&c, AppId::Contacts, "contacts:write")?;
    let input = NewContact {
        kind: n.kind,
        name: n.name,
        given_name: n.given_name,
        family_name: n.family_name,
        organization: n.organization,
        emails: n.emails,
        phones: n.phones,
        birthday: n.birthday,
        space: n.space,
        ..Default::default()
    };
    let made = contacts::create(&s.db, &v, input).await?;
    Ok((StatusCode::CREATED, Json(made.into())))
}

/// Change a contact. Needs `contacts:write`.
#[utoipa::path(patch, path = "/ext/v1/contacts/{id}", tag = "ext", request_body = ExtUpdateContact,
    responses((status = 200, body = ExtContact), (status = 400), (status = 403), (status = 404)))]
async fn ext_update_contact(
    State(s): State<AppState>,
    App(c): App,
    Path(id): Path<Uuid>,
    Json(u): Json<ExtUpdateContact>,
) -> Result<Json<ExtContact>> {
    let v = viewer(&c, AppId::Contacts, "contacts:write")?;
    let input = UpdateContact {
        name: u.name,
        given_name: u.given_name,
        family_name: u.family_name,
        organization: u.organization,
        emails: u.emails,
        phones: u.phones,
        birthday: u.birthday,
        ..Default::default()
    };
    Ok(Json(contacts::update(&s.db, &v, id, input).await?.into()))
}

/// Delete a contact. Needs `contacts:delete`.
#[utoipa::path(delete, path = "/ext/v1/contacts/{id}", tag = "ext",
    responses((status = 204), (status = 403), (status = 404)))]
async fn ext_delete_contact(
    State(s): State<AppState>,
    App(c): App,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let v = viewer(&c, AppId::Contacts, "contacts:delete")?;
    contacts::delete(&s.db, &v, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- shopping

#[derive(Serialize, ToSchema)]
struct ExtItem {
    id: Uuid,
    list_id: Uuid,
    name: String,
    quantity: String,
    note: String,
    checked: bool,
}

impl From<ShoppingItem> for ExtItem {
    fn from(i: ShoppingItem) -> Self {
        ExtItem {
            id: i.id,
            list_id: i.list_id,
            name: i.name,
            quantity: i.quantity,
            note: i.note,
            checked: i.checked,
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ExtNewItems {
    list_id: Uuid,
    /// Separated by commas, semicolons or new lines: `milk, 2 kg apples`.
    text: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ExtUpdateItem {
    name: Option<String>,
    quantity: Option<String>,
    note: Option<String>,
    checked: Option<bool>,
}

/// The shopping lists. Needs `shopping:read`.
#[utoipa::path(get, path = "/ext/v1/shopping/lists", tag = "ext",
    responses((status = 200, body = Vec<ExtList>), (status = 403), (status = 404)))]
async fn ext_shopping_lists(State(s): State<AppState>, App(c): App) -> Result<Json<Vec<ExtList>>> {
    let v = viewer(&c, AppId::Shopping, "shopping:read")?;
    let lists = shopping::lists(&s.db, &v, "Groceries").await?;
    Ok(Json(lists.into_iter().map(Into::into).collect()))
}

/// The items of a list. Needs `shopping:read`.
#[utoipa::path(get, path = "/ext/v1/shopping/items", tag = "ext", params(ExtOfList),
    responses((status = 200, body = Vec<ExtItem>), (status = 403), (status = 404)))]
async fn ext_items(
    State(s): State<AppState>,
    App(c): App,
    Query(q): Query<ExtOfList>,
) -> Result<Json<Vec<ExtItem>>> {
    let v = viewer(&c, AppId::Shopping, "shopping:read")?;
    let items = shopping::items(&s.db, &v, q.list).await?;
    Ok(Json(items.into_iter().map(Into::into).collect()))
}

/// Add items to a list; those already on it are skipped. Needs `shopping:write`.
#[utoipa::path(post, path = "/ext/v1/shopping/items", tag = "ext", request_body = ExtNewItems,
    responses((status = 201, body = Vec<ExtItem>), (status = 400), (status = 403), (status = 404)))]
async fn ext_add_items(
    State(s): State<AppState>,
    App(c): App,
    Json(n): Json<ExtNewItems>,
) -> Result<(StatusCode, Json<Vec<ExtItem>>)> {
    let v = viewer(&c, AppId::Shopping, "shopping:write")?;
    let r = shopping::add(&s.db, &v, n.list_id, AddItems { text: n.text }).await?;
    let added = r.added.into_iter().map(Into::into).collect();
    Ok((StatusCode::CREATED, Json(added)))
}

/// Change an item, or tick it. Needs `shopping:write`.
#[utoipa::path(patch, path = "/ext/v1/shopping/items/{id}", tag = "ext",
    request_body = ExtUpdateItem,
    responses((status = 200, body = ExtItem), (status = 400), (status = 403), (status = 404)))]
async fn ext_update_item(
    State(s): State<AppState>,
    App(c): App,
    Path(id): Path<Uuid>,
    Json(u): Json<ExtUpdateItem>,
) -> Result<Json<ExtItem>> {
    let v = viewer(&c, AppId::Shopping, "shopping:write")?;
    let input = UpdateItem {
        name: u.name,
        quantity: u.quantity,
        note: u.note,
        aisle: None,
        checked: u.checked,
    };
    let item = shopping::update_item(&s.db, &v, id, input).await?;
    Ok(Json(item.into()))
}

/// Delete an item. Needs `shopping:delete`.
#[utoipa::path(delete, path = "/ext/v1/shopping/items/{id}", tag = "ext",
    responses((status = 204), (status = 403), (status = 404)))]
async fn ext_delete_item(
    State(s): State<AppState>,
    App(c): App,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let v = viewer(&c, AppId::Shopping, "shopping:delete")?;
    shopping::delete_item(&s.db, &v, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
