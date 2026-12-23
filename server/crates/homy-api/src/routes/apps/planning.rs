//! Money planning: savings goals, shared expenses, net worth and the tax year.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::IntoResponse,
};
use chrono::{Datelike, NaiveDate};
use homy_core::{
    Error, Result,
    apps::money::{
        goals::{self, Goal, NewGoal, UpdateGoal},
        networth::{self, NetWorth},
        shared::{self, NewSettlement, NewSharedExpense, SharedExpense, SharedSummary},
        tax::{self, TaxCountry, TaxReport, TaxSettings},
    },
    households::Role,
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_goals, create_goal))
        .routes(routes!(update_goal, delete_goal))
        .routes(routes!(shared_summary, create_shared_expense))
        .routes(routes!(delete_shared_expense))
        .routes(routes!(settle_shared))
        .routes(routes!(net_worth))
        .routes(routes!(tax_countries))
        .routes(routes!(tax_settings, set_tax_settings))
        .routes(routes!(tax_report))
        .routes(routes!(export_tax_report))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Today {
    /// The client's local date (defaults to today in UTC).
    pub today: Option<NaiveDate>,
}

fn today(t: Option<NaiveDate>) -> NaiveDate {
    t.unwrap_or_else(|| chrono::Utc::now().date_naive())
}

// ================================================================ goals

/// The savings goals the member sees: the Family's and their own.
#[utoipa::path(get, path = "/money/goals", tag = "money", params(Today),
    responses((status = 200, body = Vec<Goal>)))]
async fn list_goals(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<Today>,
) -> Result<Json<Vec<Goal>>> {
    Ok(Json(goals::list(&s.db, &a.viewer(), today(q.today)).await?))
}

#[utoipa::path(post, path = "/money/goals", tag = "money", params(Today), request_body = NewGoal,
    responses((status = 201, body = Goal)))]
async fn create_goal(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<Today>,
    Json(input): Json<NewGoal>,
) -> Result<(StatusCode, Json<Goal>)> {
    let g = goals::create(&s.db, &a.viewer(), input, today(q.today)).await?;
    Ok((StatusCode::CREATED, Json(g)))
}

#[utoipa::path(patch, path = "/money/goals/{id}", tag = "money", params(Today),
    request_body = UpdateGoal, responses((status = 200, body = Goal)))]
async fn update_goal(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(q): Query<Today>,
    Json(input): Json<UpdateGoal>,
) -> Result<Json<Goal>> {
    Ok(Json(
        goals::update(&s.db, &a.viewer(), id, input, today(q.today)).await?,
    ))
}

#[utoipa::path(delete, path = "/money/goals/{id}", tag = "money",
    responses((status = 204)))]
async fn delete_goal(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    goals::delete(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ================================================================ shared expenses

/// Who owes whom, the payments that settle it, and the latest shared expenses.
#[utoipa::path(get, path = "/money/shared", tag = "money",
    responses((status = 200, body = SharedSummary)))]
async fn shared_summary(State(s): State<AppState>, a: Auth) -> Result<Json<SharedSummary>> {
    Ok(Json(shared::summary(&s.db, &a.viewer()).await?))
}

/// Record an expense paid for others, split equally or by exact shares.
#[utoipa::path(post, path = "/money/shared", tag = "money", params(Today),
    request_body = NewSharedExpense, responses((status = 201, body = SharedExpense)))]
async fn create_shared_expense(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<Today>,
    Json(input): Json<NewSharedExpense>,
) -> Result<(StatusCode, Json<SharedExpense>)> {
    let e = shared::create(&s.db, &a.viewer(), input, today(q.today)).await?;
    Ok((StatusCode::CREATED, Json(e)))
}

/// Delete an expense or a settlement: whoever recorded or paid it, the owner and admins.
#[utoipa::path(delete, path = "/money/shared/{id}", tag = "money",
    responses((status = 204)))]
async fn delete_shared_expense(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    shared::delete(&s.db, &a.viewer(), a.role >= Role::Admin, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Record a payment from one member to another.
#[utoipa::path(post, path = "/money/shared/settle", tag = "money", params(Today),
    request_body = NewSettlement, responses((status = 201, body = SharedExpense)))]
async fn settle_shared(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<Today>,
    Json(input): Json<NewSettlement>,
) -> Result<(StatusCode, Json<SharedExpense>)> {
    let e = shared::settle(
        &s.db,
        &a.viewer(),
        a.role >= Role::Admin,
        input,
        today(q.today),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(e)))
}

// ================================================================ net worth

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct NetWorthQuery {
    /// How many months to show, this one included (default 12).
    pub months: Option<u32>,
    pub today: Option<NaiveDate>,
    /// Whose net worth: `mine`, `family` or a space id; the member's default space when absent.
    pub space: Option<homy_core::spaces::Space>,
}

/// Net worth at the end of each month, from the balances banks stated.
#[utoipa::path(get, path = "/money/net-worth", tag = "money", params(NetWorthQuery),
    responses((status = 200, body = NetWorth)))]
async fn net_worth(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<NetWorthQuery>,
) -> Result<Json<NetWorth>> {
    let space = a.view_space(&s.db, q.space).await?;
    let v = a.viewer().narrow(space);
    Ok(Json(
        networth::net_worth(&s.db, &v, today(q.today), q.months.unwrap_or(12)).await?,
    ))
}

// ================================================================ tax year

/// The countries the tax-year help knows, their regions and groups.
#[utoipa::path(get, path = "/money/tax/countries", tag = "money",
    responses((status = 200, body = Vec<TaxCountry>)))]
async fn tax_countries(_a: Auth) -> Json<Vec<TaxCountry>> {
    Json(tax::countries())
}

/// The household's tax country and region.
#[utoipa::path(get, path = "/money/tax/settings", tag = "money",
    responses((status = 200, body = TaxSettings)))]
async fn tax_settings(State(s): State<AppState>, a: Auth) -> Result<Json<TaxSettings>> {
    Ok(Json(tax::settings(&s.db, a.household_id).await?))
}

/// Set the household's tax country and region (owner and admins).
#[utoipa::path(put, path = "/money/tax/settings", tag = "money", request_body = TaxSettings,
    responses((status = 200, body = TaxSettings)))]
async fn set_tax_settings(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<TaxSettings>,
) -> Result<Json<TaxSettings>> {
    a.require(Role::Admin)?;
    Ok(Json(tax::set_settings(&s.db, a.household_id, input).await?))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TaxQuery {
    /// Defaults to last year.
    pub year: Option<i32>,
    /// `en` or `fr`, for the notice and the exports.
    pub lang: Option<String>,
}

fn year(q: &TaxQuery) -> i32 {
    q.year
        .unwrap_or_else(|| chrono::Utc::now().date_naive().year() - 1)
}

/// The tax year: payments by group, year-end balances and documents. Indicative only.
#[utoipa::path(get, path = "/money/tax", tag = "money", params(TaxQuery),
    responses((status = 200, body = TaxReport)))]
async fn tax_report(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<TaxQuery>,
) -> Result<Json<TaxReport>> {
    let lang = q.lang.clone().unwrap_or_else(|| "en".into());
    Ok(Json(
        tax::report(&s.db, &a.viewer(), year(&q), &lang).await?,
    ))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TaxExportQuery {
    pub year: Option<i32>,
    pub lang: Option<String>,
    /// `csv` (default) or `pdf`.
    pub format: Option<String>,
}

/// The tax year as a CSV or PDF file, the notice included.
#[utoipa::path(get, path = "/money/tax/export", tag = "money", params(TaxExportQuery),
    responses(
        (status = 200, content_type = "text/csv", body = String),
        (status = 200, content_type = "application/pdf", body = Vec<u8>),
    ))]
async fn export_tax_report(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<TaxExportQuery>,
) -> Result<impl IntoResponse> {
    let lang = q.lang.clone().unwrap_or_else(|| "en".into());
    let tq = TaxQuery {
        year: q.year,
        lang: Some(lang.clone()),
    };
    let y = year(&tq);
    let r = tax::report(&s.db, &a.viewer(), y, &lang).await?;
    let Some(country) = r.country.clone() else {
        return Err(Error::validation(
            "choose the household's tax country first",
        ));
    };
    match q.format.as_deref().unwrap_or("csv") {
        "csv" => Ok((
            [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"homy-tax-{y}.csv\""),
                ),
            ],
            tax::csv(&r, &lang).into_bytes(),
        )),
        "pdf" => Ok((
            [
                (header::CONTENT_TYPE, "application/pdf".to_string()),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"homy-tax-{y}.pdf\""),
                ),
            ],
            tax::pdf(&r, &lang, tax::country_name(&country, &lang)),
        )),
        _ => Err(Error::validation("format must be csv or pdf")),
    }
}
