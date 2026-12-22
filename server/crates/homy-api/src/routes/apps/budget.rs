use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{NaiveDate, Utc};
use homy_core::{
    Error, Result,
    budget::{self, BudgetMonth, BudgetSuggestion, MonthTotals, SetBudget},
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
}

impl MonthParams {
    fn today(&self) -> NaiveDate {
        self.today.unwrap_or_else(|| Utc::now().date_naive())
    }
    fn month(&self) -> Result<NaiveDate> {
        match &self.month {
            Some(m) => NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d")
                .map_err(|_| Error::validation("month must be YYYY-MM")),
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
    Ok(Json(
        budget::month(&s.db, a.household_id, p.month()?, p.today()).await?,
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
    Ok(Json(
        budget::suggestions(&s.db, a.household_id, p.month()?).await?,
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
    Ok(Json(
        budget::history(&s.db, a.household_id, p.month()?, p.months.unwrap_or(6)).await?,
    ))
}

#[utoipa::path(put, path = "/budget/{category_id}", tag = "budget", request_body = SetBudget,
    responses((status = 204)))]
async fn set_budget(
    State(s): State<AppState>,
    a: Auth,
    Path(category_id): Path<Uuid>,
    Json(input): Json<SetBudget>,
) -> Result<StatusCode> {
    budget::set(&s.db, a.household_id, category_id, input.amount_minor).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/budget/{category_id}", tag = "budget", responses((status = 204)))]
async fn remove_budget(
    State(s): State<AppState>,
    a: Auth,
    Path(category_id): Path<Uuid>,
) -> Result<StatusCode> {
    budget::remove(&s.db, a.household_id, category_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
