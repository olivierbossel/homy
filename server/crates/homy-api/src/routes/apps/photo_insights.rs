//! What analysis finds in photos: search, people and faces, places, events, near-duplicates,
//! and how far analysis has come.

use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use homy_core::{
    Error, Result,
    households::Role,
    members::Profile,
    photos::{
        PhotoPage,
        analysis::{self, AnalysisStatus},
        explore::{self, DuplicateGroup, Event, PhotoDetails, PlaceCount, SearchQuery},
        people::{self, Face, MergePeople, Person, UpdateFace, UpdatePerson},
    },
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(search_photos))
        .routes(routes!(list_photo_people))
        .routes(routes!(update_person))
        .routes(routes!(merge_person))
        .routes(routes!(photo_details))
        .routes(routes!(update_face))
        .routes(routes!(delete_faces))
        .routes(routes!(list_photo_places))
        .routes(routes!(list_photo_events))
        .routes(routes!(list_photo_duplicates))
        .routes(routes!(analysis_status, analyse_library))
}

/// Guests look; members name people and sort faces.
fn members_only(a: &Auth) -> Result<()> {
    if a.policy.profile == Profile::Guest {
        return Err(Error::Forbidden("guests cannot change people".into()));
    }
    Ok(())
}

/// Search photos by what they show (with photo search on), tags, captions, places, people's
/// names and file names, with filters. Best matches first.
#[utoipa::path(get, path = "/photos/search", tag = "photos", params(SearchQuery),
    responses((status = 200, body = PhotoPage)))]
async fn search_photos(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<SearchQuery>,
) -> Result<Json<PhotoPage>> {
    Ok(Json(
        explore::search(&s.db, &s.config.ai, &s.models, &a.viewer(), q).await?,
    ))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct PeopleQuery {
    /// Include hidden people.
    hidden: Option<bool>,
}

/// The people recognised in photos the member can see, most photographed first.
#[utoipa::path(get, path = "/photos/people", tag = "photos", params(PeopleQuery),
    responses((status = 200, body = Vec<Person>)))]
async fn list_photo_people(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<PeopleQuery>,
) -> Result<Json<Vec<Person>>> {
    Ok(Json(
        people::list(&s.db, &a.viewer(), q.hidden.unwrap_or(false)).await?,
    ))
}

/// Name a person, hide them, or link them to a member or a contact.
#[utoipa::path(patch, path = "/photos/people/{id}", tag = "photos", request_body = UpdatePerson,
    responses((status = 200, body = Person)))]
async fn update_person(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdatePerson>,
) -> Result<Json<Person>> {
    members_only(&a)?;
    Ok(Json(people::update(&s.db, &a.viewer(), id, input).await?))
}

/// Merge a person into another: the same person recognised twice.
#[utoipa::path(post, path = "/photos/people/{id}/merge", tag = "photos", request_body = MergePeople,
    responses((status = 200, body = Person)))]
async fn merge_person(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<MergePeople>,
) -> Result<Json<Person>> {
    members_only(&a)?;
    Ok(Json(people::merge(&s.db, &a.viewer(), id, input).await?))
}

/// What analysis found in one photo: tags, faces and where it was taken.
#[utoipa::path(get, path = "/photos/{id}/details", tag = "photos",
    responses((status = 200, body = PhotoDetails)))]
async fn photo_details(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<PhotoDetails>> {
    Ok(Json(explore::details(&s.db, &a.viewer(), id).await?))
}

/// Move a face to another person, take it from its person, or hide it.
#[utoipa::path(patch, path = "/photos/faces/{id}", tag = "photos", request_body = UpdateFace,
    responses((status = 200, body = Face)))]
async fn update_face(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateFace>,
) -> Result<Json<Face>> {
    members_only(&a)?;
    Ok(Json(
        people::update_face(&s.db, &a.viewer(), id, input).await?,
    ))
}

#[derive(Serialize, ToSchema)]
struct DeletedFaces {
    faces: u64,
}

/// Delete every face and person of the household (owner). Turn faces off in Settings → AI first,
/// or photos are analysed for faces again.
#[utoipa::path(delete, path = "/photos/faces", tag = "photos",
    responses((status = 200, body = DeletedFaces)))]
async fn delete_faces(State(s): State<AppState>, a: Auth) -> Result<Json<DeletedFaces>> {
    a.require(Role::Owner)?;
    Ok(Json(DeletedFaces {
        faces: people::delete_all(&s.db, a.household_id).await?,
    }))
}

/// Where the member's photos were taken, most photographed first.
#[utoipa::path(get, path = "/photos/places", tag = "photos",
    responses((status = 200, body = Vec<PlaceCount>)))]
async fn list_photo_places(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<PlaceCount>>> {
    Ok(Json(explore::places(&s.db, &a.viewer()).await?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct EventsQuery {
    limit: Option<i64>,
}

/// Photos taken close together, as events, newest first. Open one with `GET /photos/search`
/// from its start to just after its end.
#[utoipa::path(get, path = "/photos/events", tag = "photos", params(EventsQuery),
    responses((status = 200, body = Vec<Event>)))]
async fn list_photo_events(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<EventsQuery>,
) -> Result<Json<Vec<Event>>> {
    Ok(Json(explore::events(&s.db, &a.viewer(), q.limit).await?))
}

/// Photos that look the same, best first in each group.
#[utoipa::path(get, path = "/photos/duplicates", tag = "photos",
    responses((status = 200, body = Vec<DuplicateGroup>)))]
async fn list_photo_duplicates(
    State(s): State<AppState>,
    a: Auth,
) -> Result<Json<Vec<DuplicateGroup>>> {
    Ok(Json(explore::duplicates(&s.db, &a.viewer()).await?))
}

/// How far analysis of the household's photos has come.
#[utoipa::path(get, path = "/photos/analysis", tag = "photos",
    responses((status = 200, body = AnalysisStatus)))]
async fn analysis_status(State(s): State<AppState>, a: Auth) -> Result<Json<AnalysisStatus>> {
    Ok(Json(
        analysis::status(&s.db, &s.config.ai, &s.models, &a.viewer()).await?,
    ))
}

/// Analyse the photos not yet analysed with the household's current choices (admin).
#[utoipa::path(post, path = "/photos/analysis", tag = "photos",
    responses((status = 202, body = AnalysisStatus)))]
async fn analyse_library(
    State(s): State<AppState>,
    a: Auth,
) -> Result<(StatusCode, Json<AnalysisStatus>)> {
    a.require(Role::Admin)?;
    analysis::backfill(&s.db, a.household_id).await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(analysis::status(&s.db, &s.config.ai, &s.models, &a.viewer()).await?),
    ))
}
