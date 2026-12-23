use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use homy_core::{
    Result,
    apps::money::merchants::{
        self, Merchant, MerchantDetail, MerchantQuery, MergeMerchant, UpdateMerchant,
    },
};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_merchants))
        .routes(routes!(get_merchant, update_merchant))
        .routes(routes!(merge_merchant))
}

/// Companies the member pays, most spent over the last 12 months first.
#[utoipa::path(get, path = "/merchants", tag = "merchants", params(MerchantQuery),
    responses((status = 200, body = Vec<Merchant>)))]
async fn list_merchants(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<MerchantQuery>,
) -> Result<Json<Vec<Merchant>>> {
    Ok(Json(merchants::list(&s.db, &a.viewer(), a.apps, q).await?))
}

/// One company: spending by month, transactions, bills, subscriptions and documents.
#[utoipa::path(get, path = "/merchants/{id}", tag = "merchants",
    responses((status = 200, body = MerchantDetail)))]
async fn get_merchant(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<MerchantDetail>> {
    Ok(Json(
        merchants::detail(&s.db, &a.viewer(), a.apps, id).await?,
    ))
}

/// Rename a company or set its category (its transactions without one take it).
#[utoipa::path(patch, path = "/merchants/{id}", tag = "merchants", request_body = UpdateMerchant,
    responses((status = 200, body = Merchant)))]
async fn update_merchant(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateMerchant>,
) -> Result<Json<Merchant>> {
    Ok(Json(
        merchants::update(&s.db, &a.viewer(), a.apps, id, input).await?,
    ))
}

/// Merge a company into another; its names are kept as the other's aliases.
#[utoipa::path(post, path = "/merchants/{id}/merge", tag = "merchants", request_body = MergeMerchant,
    responses((status = 200, body = Merchant)))]
async fn merge_merchant(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<MergeMerchant>,
) -> Result<Json<Merchant>> {
    Ok(Json(
        merchants::merge(&s.db, &a.viewer(), a.apps, id, input).await?,
    ))
}
