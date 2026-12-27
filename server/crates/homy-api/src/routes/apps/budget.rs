use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{NaiveDate, Utc};
use homy_core::{
    Error, Result,
    budget::{
        self, BudgetItem, BudgetMonth, BudgetSuggestion, MonthTotals, NewBudgetItem, SetBudget,
        SetBudgetMonth, UpdateBudgetItem,
    },
    spaces::Space,
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_budget))
        .routes(routes!(budget_suggestions))
        .routes(routes!(budget_history))
        .routes(routes!(set_budget, remove_budget))
        .routes(routes!(set_budget_month, clear_budget_month))
        .routes(routes!(list_budget_items, add_budget_item))
        .routes(routes!(update_budget_item, delete_budget_item))
}

fn parse_month(m: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d")
        .map_err(|_| Error::validation("month must be YYYY-MM"))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct MonthParams {
    /// `YYYY-MM`; defaults to the month of `today`.
    month: Option<String>,
    /// The client's local date (defaults to today in UTC).
    today: Option<NaiveDate>,
    /// History length in months (default 6).
    months: Option<u32>,
    /// Whose budget: `mine`, `family` or a space id; the spaces the member selected, added up, when absent.
    space: Option<Space>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct SpaceParams {
    /// Whose budget: `mine`, `family` or a space id; the spaces the member selected when
    /// absent, or the space their new items go to when changing one.
    space: Option<Space>,
}

impl MonthParams {
    fn today(&self) -> NaiveDate {
        self.today.unwrap_or_else(|| Utc::now().date_naive())
    }
    fn month(&self) -> Result<NaiveDate> {
        match &self.month {
            Some(m) => parse_month(m),
            None => Ok(budget::month_start(self.today())),
        }
    }
}

#[utoipa::path(get, path = "/budget", tag = "budget", params(MonthParams),
    responses((status = 200, body = BudgetMonth)))]
async fn get_budget(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<MonthParams>,
) -> Result<Json<BudgetMonth>> {
    let spaces = a.view_spaces(&s.db, p.space).await?;
    Ok(Json(
        budget::month(&s.db, &a.viewer(), &spaces, p.month()?, p.today()).await?,
    ))
}

/// Average monthly spending per expense category over the last 3 full months.
#[utoipa::path(get, path = "/budget/suggestions", tag = "budget", params(MonthParams),
    responses((status = 200, body = Vec<BudgetSuggestion>)))]
async fn budget_suggestions(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<MonthParams>,
) -> Result<Json<Vec<BudgetSuggestion>>> {
    let spaces = a.view_spaces(&s.db, p.space).await?;
    Ok(Json(
        budget::suggestions(&s.db, &a.viewer(), &spaces, p.month()?).await?,
    ))
}

/// Spending and income for the months up to `month`.
#[utoipa::path(get, path = "/budget/history", tag = "budget", params(MonthParams),
    responses((status = 200, body = Vec<MonthTotals>)))]
async fn budget_history(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<MonthParams>,
) -> Result<Json<Vec<MonthTotals>>> {
    let spaces = a.view_spaces(&s.db, p.space).await?;
    let months = p.months.unwrap_or(6);
    Ok(Json(
        budget::history(&s.db, &a.viewer(), &spaces, p.month()?, months).await?,
    ))
}

/// Set a category's monthly amount; `rollover` carries what is left into the next months.
#[utoipa::path(put, path = "/budget/{category_id}", tag = "budget", request_body = SetBudget,
    params(SpaceParams), responses((status = 204), (status = 403)))]
async fn set_budget(
    State(s): State<AppState>,
    a: Auth,
    Path(category_id): Path<Uuid>,
    Query(q): Query<SpaceParams>,
    Json(input): Json<SetBudget>,
) -> Result<StatusCode> {
    let today = Utc::now().date_naive();
    let space = a.viewer().edit_space(&s.db, q.space).await?;
    budget::set(&s.db, &a.viewer(), space, category_id, input, today).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Stop planning a category monthly (its month amounts too; planned costs stay).
#[utoipa::path(delete, path = "/budget/{category_id}", tag = "budget", params(SpaceParams),
    responses((status = 204), (status = 403)))]
async fn remove_budget(
    State(s): State<AppState>,
    a: Auth,
    Path(category_id): Path<Uuid>,
    Query(q): Query<SpaceParams>,
) -> Result<StatusCode> {
    let space = a.viewer().edit_space(&s.db, q.space).await?;
    budget::remove(&s.db, &a.viewer(), space, category_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A different amount for one month (`YYYY-MM`).
#[utoipa::path(put, path = "/budget/{category_id}/months/{month}", tag = "budget",
    request_body = SetBudgetMonth, params(SpaceParams), responses((status = 204), (status = 403)))]
async fn set_budget_month(
    State(s): State<AppState>,
    a: Auth,
    Path((category_id, month)): Path<(Uuid, String)>,
    Query(q): Query<SpaceParams>,
    Json(input): Json<SetBudgetMonth>,
) -> Result<StatusCode> {
    let month = parse_month(&month)?;
    let space = a.viewer().edit_space(&s.db, q.space).await?;
    budget::set_month(
        &s.db,
        &a.viewer(),
        space,
        category_id,
        month,
        input.amount_minor,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Back to the monthly amount for that month.
#[utoipa::path(delete, path = "/budget/{category_id}/months/{month}", tag = "budget",
    params(SpaceParams), responses((status = 204), (status = 403)))]
async fn clear_budget_month(
    State(s): State<AppState>,
    a: Auth,
    Path((category_id, month)): Path<(Uuid, String)>,
    Query(q): Query<SpaceParams>,
) -> Result<StatusCode> {
    let month = parse_month(&month)?;
    let space = a.viewer().edit_space(&s.db, q.space).await?;
    budget::clear_month(&s.db, &a.viewer(), space, category_id, month).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Yearly and one-off costs planned in the budget.
#[utoipa::path(get, path = "/budget/items", tag = "budget", params(SpaceParams),
    responses((status = 200, body = Vec<BudgetItem>)))]
async fn list_budget_items(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<SpaceParams>,
) -> Result<Json<Vec<BudgetItem>>> {
    let spaces = a.view_spaces(&s.db, q.space).await?;
    Ok(Json(budget::list_items(&s.db, &spaces).await?))
}

#[utoipa::path(post, path = "/budget/items", tag = "budget", request_body = NewBudgetItem,
    params(SpaceParams), responses((status = 201, body = BudgetItem), (status = 403)))]
async fn add_budget_item(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<SpaceParams>,
    Json(input): Json<NewBudgetItem>,
) -> Result<(StatusCode, Json<BudgetItem>)> {
    let today = Utc::now().date_naive();
    let space = a.viewer().edit_space(&s.db, q.space).await?;
    let item = budget::add_item(&s.db, &a.viewer(), space, input, today).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[utoipa::path(patch, path = "/budget/items/{id}", tag = "budget", request_body = UpdateBudgetItem,
    responses((status = 200, body = BudgetItem)))]
async fn update_budget_item(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateBudgetItem>,
) -> Result<Json<BudgetItem>> {
    let today = Utc::now().date_naive();
    Ok(Json(
        budget::update_item(&s.db, &a.viewer(), id, input, today).await?,
    ))
}

#[utoipa::path(delete, path = "/budget/items/{id}", tag = "budget", responses((status = 204)))]
async fn delete_budget_item(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    budget::delete_item(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}
