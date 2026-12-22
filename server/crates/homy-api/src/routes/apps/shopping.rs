use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    shopping::{
        self, AddItems, AddResult, ClearResult, NewList, ShoppingItem, ShoppingList, Staple,
        UpdateItem, UpdateList,
    },
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_shopping_lists, create_shopping_list))
        .routes(routes!(update_shopping_list, delete_shopping_list))
        .routes(routes!(list_shopping_items, add_shopping_items))
        .routes(routes!(clear_shopping_list))
        .routes(routes!(shopping_suggestions))
        .routes(routes!(update_shopping_item, delete_shopping_item))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ListsParams {
    /// Name of the list created on first use (in the member's language).
    default_name: Option<String>,
}

/// Shopping lists, with the number of unchecked items. Creates a first list if there is none.
#[utoipa::path(get, path = "/shopping/lists", tag = "shopping", params(ListsParams),
    responses((status = 200, body = Vec<ShoppingList>)))]
async fn list_shopping_lists(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<ListsParams>,
) -> Result<Json<Vec<ShoppingList>>> {
    let name = p
        .default_name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or("Groceries");
    Ok(Json(shopping::lists(&s.db, a.household_id, name).await?))
}

#[utoipa::path(post, path = "/shopping/lists", tag = "shopping", request_body = NewList,
    responses((status = 201, body = ShoppingList)))]
async fn create_shopping_list(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewList>,
) -> Result<(StatusCode, Json<ShoppingList>)> {
    let l = shopping::create_list(&s.db, a.household_id, input).await?;
    Ok((StatusCode::CREATED, Json(l)))
}

#[utoipa::path(patch, path = "/shopping/lists/{id}", tag = "shopping", request_body = UpdateList,
    responses((status = 200, body = ShoppingList)))]
async fn update_shopping_list(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateList>,
) -> Result<Json<ShoppingList>> {
    Ok(Json(
        shopping::update_list(&s.db, a.household_id, id, input).await?,
    ))
}

#[utoipa::path(delete, path = "/shopping/lists/{id}", tag = "shopping",
    responses((status = 204)))]
async fn delete_shopping_list(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    shopping::delete_list(&s.db, a.household_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Items by aisle (store order); checked items last.
#[utoipa::path(get, path = "/shopping/lists/{id}/items", tag = "shopping",
    responses((status = 200, body = Vec<ShoppingItem>)))]
async fn list_shopping_items(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ShoppingItem>>> {
    Ok(Json(shopping::items(&s.db, a.household_id, id).await?))
}

/// Add items from free text such as `lait, 2 kg pommes, oeufs x6`.
#[utoipa::path(post, path = "/shopping/lists/{id}/items", tag = "shopping",
    request_body = AddItems, responses((status = 200, body = AddResult)))]
async fn add_shopping_items(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<AddItems>,
) -> Result<Json<AddResult>> {
    Ok(Json(
        shopping::add(&s.db, a.household_id, Some(a.user_id), id, input).await?,
    ))
}

/// Remove checked items and remember them as bought.
#[utoipa::path(post, path = "/shopping/lists/{id}/clear", tag = "shopping",
    responses((status = 200, body = ClearResult)))]
async fn clear_shopping_list(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<ClearResult>> {
    Ok(Json(shopping::clear(&s.db, a.household_id, id).await?))
}

/// Often bought items that are not on the list.
#[utoipa::path(get, path = "/shopping/lists/{id}/suggestions", tag = "shopping",
    responses((status = 200, body = Vec<Staple>)))]
async fn shopping_suggestions(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<Staple>>> {
    Ok(Json(
        shopping::suggestions(&s.db, a.household_id, id).await?,
    ))
}

#[utoipa::path(patch, path = "/shopping/items/{id}", tag = "shopping", request_body = UpdateItem,
    responses((status = 200, body = ShoppingItem)))]
async fn update_shopping_item(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateItem>,
) -> Result<Json<ShoppingItem>> {
    Ok(Json(
        shopping::update_item(&s.db, a.household_id, id, input).await?,
    ))
}

#[utoipa::path(delete, path = "/shopping/items/{id}", tag = "shopping",
    responses((status = 204)))]
async fn delete_shopping_item(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    shopping::delete_item(&s.db, a.household_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
