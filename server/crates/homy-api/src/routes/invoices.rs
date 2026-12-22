use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::{NaiveDate, Utc};
use homy_core::{
    Error, Result,
    invoices::{
        self, Invoice, InvoicePage, InvoiceQuery, InvoiceSummary, NewInvoice, PayInvoice,
        UpdateInvoice,
    },
    qrbill::{self, QrBill},
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_invoices, create_invoice))
        .routes(routes!(invoice_summary))
        .routes(routes!(get_invoice, update_invoice, delete_invoice))
        .routes(routes!(pay_invoice))
        .routes(routes!(reopen_invoice))
        .routes(routes!(parse_qr))
}

#[utoipa::path(get, path = "/invoices", tag = "invoices", params(InvoiceQuery),
    responses((status = 200, body = InvoicePage)))]
async fn list_invoices(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<InvoiceQuery>,
) -> Result<Json<InvoicePage>> {
    Ok(Json(invoices::list(&s.db, a.household_id, q).await?))
}

#[utoipa::path(post, path = "/invoices", tag = "invoices", request_body = NewInvoice,
    responses((status = 201, body = Invoice)))]
async fn create_invoice(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewInvoice>,
) -> Result<(StatusCode, Json<Invoice>)> {
    let inv = invoices::create(&s.db, a.household_id, a.user_id, input).await?;
    Ok((StatusCode::CREATED, Json(inv)))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct SummaryParams {
    /// The client's local date (defaults to today in UTC).
    today: Option<NaiveDate>,
}

/// Open totals, overdue and due-soon counts, and the next bills to pay.
#[utoipa::path(get, path = "/invoices/summary", tag = "invoices", params(SummaryParams),
    responses((status = 200, body = InvoiceSummary)))]
async fn invoice_summary(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<SummaryParams>,
) -> Result<Json<InvoiceSummary>> {
    let today = p.today.unwrap_or_else(|| Utc::now().date_naive());
    Ok(Json(invoices::summary(&s.db, a.household_id, today).await?))
}

#[utoipa::path(get, path = "/invoices/{id}", tag = "invoices", responses((status = 200, body = Invoice)))]
async fn get_invoice(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Invoice>> {
    Ok(Json(invoices::get(&s.db, a.household_id, id).await?))
}

#[utoipa::path(patch, path = "/invoices/{id}", tag = "invoices", request_body = UpdateInvoice,
    responses((status = 200, body = Invoice)))]
async fn update_invoice(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateInvoice>,
) -> Result<Json<Invoice>> {
    Ok(Json(
        invoices::update(&s.db, a.household_id, id, input).await?,
    ))
}

#[utoipa::path(delete, path = "/invoices/{id}", tag = "invoices", responses((status = 204)))]
async fn delete_invoice(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    invoices::delete(&s.db, a.household_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Mark paid (today unless `paid_on` is given).
#[utoipa::path(post, path = "/invoices/{id}/pay", tag = "invoices", request_body = PayInvoice,
    responses((status = 200, body = Invoice)))]
async fn pay_invoice(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    body: Option<Json<PayInvoice>>,
) -> Result<Json<Invoice>> {
    let paid_on = body.and_then(|b| b.0.paid_on);
    Ok(Json(
        invoices::pay(&s.db, a.household_id, id, paid_on).await?,
    ))
}

#[utoipa::path(post, path = "/invoices/{id}/reopen", tag = "invoices",
    responses((status = 200, body = Invoice)))]
async fn reopen_invoice(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Invoice>> {
    Ok(Json(invoices::reopen(&s.db, a.household_id, id).await?))
}

#[derive(Deserialize, ToSchema)]
struct QrPayload {
    /// The text content of a Swiss QR-bill code.
    payload: String,
}

/// Parse a Swiss QR-bill payload (e.g. scanned by the phone camera).
#[utoipa::path(post, path = "/qr-bill/parse", tag = "invoices", request_body = QrPayload,
    responses((status = 200, body = QrBill)))]
async fn parse_qr(_a: Auth, Json(p): Json<QrPayload>) -> Result<Json<QrBill>> {
    qrbill::parse(&p.payload)
        .map(Json)
        .ok_or_else(|| Error::validation("not a Swiss QR-bill"))
}
