//! Spaces: list them, share with chosen members, manage shared spaces, move items, and the spaces
//! of members who left.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use homy_core::{
    Result,
    spaces::{self, FormerSpace, NewSpaceMember, Space, SpaceChanges, SpaceInfo, SpaceView},
};
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_spaces, create_space))
        .routes(routes!(get_space_view, set_space_view))
        .routes(routes!(space_for))
        .routes(routes!(update_space, delete_space))
        .routes(routes!(set_space_member, remove_space_member))
        .routes(routes!(share_item))
        .routes(routes!(former_spaces))
        .routes(routes!(adopt_former_space))
        .routes(routes!(purge_former_space))
}

/// The spaces the member sees: Family, their own, the shared spaces they are in, and, for the
/// owner and admins, the children's.
#[utoipa::path(get, path = "/spaces", tag = "spaces",
    responses((status = 200, body = Vec<SpaceInfo>)))]
async fn list_spaces(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<SpaceInfo>>> {
    Ok(Json(spaces::list(&s.db, &a.viewer()).await?))
}

/// The member's space lens: the spaces hidden from every list and the focus space of scoped
/// views. Nothing hidden and no focus until they change it.
#[utoipa::path(get, path = "/spaces/view", tag = "spaces",
    responses((status = 200, body = SpaceView)))]
async fn get_space_view(a: Auth) -> Result<Json<SpaceView>> {
    Ok(Json(spaces::get_view(&a.viewer())))
}

/// Save the member's space lens for this household. Spaces they don't see are dropped, hiding
/// every space hides none, and a hidden focus is dropped.
#[utoipa::path(put, path = "/spaces/view", tag = "spaces", request_body = SpaceView,
    responses((status = 200, body = SpaceView)))]
async fn set_space_view(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<SpaceView>,
) -> Result<Json<SpaceView>> {
    Ok(Json(spaces::set_view(&s.db, &a.viewer(), input).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewSpace {
    pub name: String,
    /// The other members and their role; the caller is always in, with `edit`.
    pub members: Vec<NewSpaceMember>,
    /// Its color; one few spaces of the household have when left out.
    pub color: Option<String>,
    /// Its icon; `group` when left out.
    pub icon: Option<String>,
}

/// Create a named shared space up front, such as "Parents", before anything is in it.
#[utoipa::path(post, path = "/spaces", tag = "spaces", request_body = NewSpace,
    responses((status = 201, body = SpaceInfo), (status = 400)))]
async fn create_space(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewSpace>,
) -> Result<(StatusCode, Json<SpaceInfo>)> {
    let space = spaces::create(
        &s.db,
        &a.viewer(),
        &input.name,
        &input.members,
        input.color.as_deref(),
        input.icon.as_deref(),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(space)))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SpaceFor {
    /// The other members; the caller is always in. None means the caller's own space; everyone
    /// means Family.
    pub members: Vec<Uuid>,
}

/// The space for exactly these people, created on first use.
#[utoipa::path(post, path = "/spaces/for", tag = "spaces", request_body = SpaceFor,
    responses((status = 200, body = SpaceInfo), (status = 400)))]
async fn space_for(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<SpaceFor>,
) -> Result<Json<SpaceInfo>> {
    Ok(Json(
        spaces::for_members(&s.db, &a.viewer(), &input.members).await?,
    ))
}

/// Rename a shared space, or change the color and icon everyone sees on a space: the editors of a
/// shared space, the member for their own, the owner and admins for Family.
#[utoipa::path(patch, path = "/spaces/{id}", tag = "spaces", request_body = SpaceChanges,
    responses((status = 200, body = SpaceInfo), (status = 400), (status = 403), (status = 404)))]
async fn update_space(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<SpaceChanges>,
) -> Result<Json<SpaceInfo>> {
    Ok(Json(
        spaces::update(
            &s.db,
            &a.viewer(),
            a.role >= homy_core::households::Role::Admin,
            id,
            input,
        )
        .await?,
    ))
}

/// Delete an empty shared space.
#[utoipa::path(delete, path = "/spaces/{id}", tag = "spaces",
    responses((status = 204), (status = 403), (status = 409)))]
async fn delete_space(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    spaces::delete(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SpaceRole {
    /// `edit` (default) or `read`.
    #[serde(default = "edit")]
    pub role: String,
}

fn edit() -> String {
    "edit".into()
}

/// Add a member to a shared space, or change their role.
#[utoipa::path(put, path = "/spaces/{id}/members/{user_id}", tag = "spaces",
    request_body = SpaceRole, responses((status = 200, body = SpaceInfo), (status = 403)))]
async fn set_space_member(
    State(s): State<AppState>,
    a: Auth,
    Path((id, user_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<SpaceRole>,
) -> Result<Json<SpaceInfo>> {
    Ok(Json(
        spaces::set_member(&s.db, &a.viewer(), id, user_id, &input.role).await?,
    ))
}

/// Take a member out of a shared space; a member may always leave.
#[utoipa::path(delete, path = "/spaces/{id}/members/{user_id}", tag = "spaces",
    responses((status = 204), (status = 403), (status = 409)))]
async fn remove_space_member(
    State(s): State<AppState>,
    a: Auth,
    Path((id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode> {
    spaces::remove_member(&s.db, &a.viewer(), id, user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ShareItem {
    /// `document`, `folder`, `photo`, `album`, `shopping_list`, `calendar`, `address_book`,
    /// `account`, `goal`, `invoice`, `subscription` or `inbox_item`.
    pub kind: String,
    pub id: Uuid,
    pub space: Space,
}

#[derive(Debug, serde::Serialize, ToSchema)]
pub struct Shared {
    /// Where the item is now (its own space when it waits for a guardian).
    pub space_id: Uuid,
}

/// Move an item to another space.
#[utoipa::path(post, path = "/spaces/share", tag = "spaces", request_body = ShareItem,
    responses((status = 200, body = Shared), (status = 403), (status = 404)))]
async fn share_item(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<ShareItem>,
) -> Result<Json<Shared>> {
    let space_id = spaces::share(
        &s.db,
        &a.viewer(),
        a.apps,
        a.role >= homy_core::households::Role::Admin,
        &input.kind,
        input.id,
        input.space,
    )
    .await?;
    Ok(Json(Shared { space_id }))
}

/// Owner only: the spaces of members who left.
#[utoipa::path(get, path = "/households/current/former-spaces", tag = "spaces",
    responses((status = 200, body = Vec<FormerSpace>), (status = 403)))]
async fn former_spaces(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<FormerSpace>>> {
    Ok(Json(spaces::former(&s.db, &a).await?))
}

/// Owner only: move what a former member left to Family.
#[utoipa::path(post, path = "/households/current/former-spaces/{id}/family", tag = "spaces",
    responses((status = 204), (status = 403), (status = 404)))]
async fn adopt_former_space(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    spaces::adopt(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Owner only: delete what a former member left.
#[utoipa::path(delete, path = "/households/current/former-spaces/{id}", tag = "spaces",
    responses((status = 204), (status = 403), (status = 404)))]
async fn purge_former_space(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    spaces::purge(&s.db, &s.storage, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
