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
        Photo, PhotoPage,
        analysis::{self, AnalysisStatus},
        compression::{self, CompressionEstimate, CompressionStatus},
        documents,
        explore::{self, DuplicateGroup, Event, PhotoDetails, PlaceCount, SearchQuery},
        people::{self, Face, MergePeople, NamePerson, Person, UpdateFace, UpdatePerson},
        preferences::{self, MyPhotos, PhotoPreferences, SetMe},
        settings::{self, PeopleManagers, PhotoSettings},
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
        .routes(routes!(name_on_photo))
        .routes(routes!(list_photo_duplicates))
        .routes(routes!(list_blurry_photos))
        .routes(routes!(keep_blurry_photo))
        .routes(routes!(list_document_suggestions))
        .routes(routes!(answer_document_suggestion))
        .routes(routes!(analysis_status, analyse_library))
        .routes(routes!(get_photo_settings, set_photo_settings))
        .routes(routes!(get_photo_preferences, set_photo_preferences))
        .routes(routes!(set_photo_me))
        .routes(routes!(compression_status))
        .routes(routes!(estimate_compression))
        .routes(routes!(compress_library))
        .routes(routes!(compress_photo))
}

/// Guests look; members name people and sort faces, or only admins when the household says so.
async fn may_manage_people(s: &AppState, a: &Auth) -> Result<()> {
    if a.policy.profile == Profile::Guest {
        return Err(Error::Forbidden("guests cannot change people".into()));
    }
    if settings::get(&s.db, a.household_id).await?.people_managers == PeopleManagers::Admins {
        a.require(Role::Admin)?;
    }
    Ok(())
}

/// Search photos by what they show (with a photo search model), tags, captions, places, people's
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
    may_manage_people(&s, &a).await?;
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
    may_manage_people(&s, &a).await?;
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
    Ok(Json(
        explore::details(&s.db, &s.config.ai, &s.models, &a.viewer(), id).await?,
    ))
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
    may_manage_people(&s, &a).await?;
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
    Ok(Json(
        explore::duplicates(&s.db, &s.config.ai, &s.models, &a.viewer()).await?,
    ))
}

/// Photos where nothing is sharp, blurriest first. Homy only suggests them: it deletes nothing.
#[utoipa::path(get, path = "/photos/blurry", tag = "photos",
    responses((status = 200, body = Vec<Photo>)))]
async fn list_blurry_photos(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Photo>>> {
    Ok(Json(explore::blurry(&s.db, &a.viewer()).await?))
}

/// Keep a blurry photo: it is not suggested again.
#[utoipa::path(post, path = "/photos/{id}/keep-blurry", tag = "photos",
    responses((status = 204)))]
async fn keep_blurry_photo(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    explore::keep_blurry(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Say that someone is in a photo, without face recognition. Returns who is in it.
#[utoipa::path(post, path = "/photos/{id}/people", tag = "photos", request_body = NamePerson,
    responses((status = 200, body = Vec<Face>)))]
async fn name_on_photo(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<NamePerson>,
) -> Result<Json<Vec<Face>>> {
    may_manage_people(&s, &a).await?;
    Ok(Json(
        people::name_on_photo(&s.db, &s.config.ai, &s.models, &a.viewer(), id, input).await?,
    ))
}

/// Photos that look like documents, found without AI, waiting for a member's answer.
#[utoipa::path(get, path = "/photos/documents", tag = "photos",
    responses((status = 200, body = Vec<Photo>)))]
async fn list_document_suggestions(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Photo>>> {
    Ok(Json(
        documents::suggestions(&s.db, &s.config.ai, &s.models, &a.viewer()).await?,
    ))
}

#[derive(Deserialize, ToSchema)]
struct DocumentAnswer {
    /// Send it to my Inbox (it leaves Photos), or keep it as a photo.
    document: bool,
}

/// Say whether a photo is a document: it goes to my Inbox, or stays a photo for good.
#[utoipa::path(post, path = "/photos/{id}/document", tag = "photos", request_body = DocumentAnswer,
    responses((status = 204)))]
async fn answer_document_suggestion(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<DocumentAnswer>,
) -> Result<StatusCode> {
    documents::answer(
        &s.db,
        &s.storage,
        &a.viewer(),
        a.user_id,
        id,
        input.document,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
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

/// The household's Photos settings. Everyone can read them.
#[utoipa::path(get, path = "/photos/settings", tag = "photos",
    responses((status = 200, body = PhotoSettings)))]
async fn get_photo_settings(State(s): State<AppState>, a: Auth) -> Result<Json<PhotoSettings>> {
    Ok(Json(settings::get(&s.db, a.household_id).await?))
}

/// Change the household's Photos settings (owner and admins). Analyses turned on catch up with
/// the photos already there.
#[utoipa::path(put, path = "/photos/settings", tag = "photos", request_body = PhotoSettings,
    responses((status = 200, body = PhotoSettings)))]
async fn set_photo_settings(
    State(s): State<AppState>,
    a: Auth,
    Json(body): Json<PhotoSettings>,
) -> Result<Json<PhotoSettings>> {
    a.require(Role::Admin)?;
    Ok(Json(settings::set(&s.db, a.household_id, body).await?))
}

/// My own Photos preferences, where my uploads go, and who I am in the photos.
#[utoipa::path(get, path = "/photos/preferences", tag = "photos",
    responses((status = 200, body = MyPhotos)))]
async fn get_photo_preferences(State(s): State<AppState>, a: Auth) -> Result<Json<MyPhotos>> {
    Ok(Json(preferences::mine(&s.db, &a.viewer()).await?))
}

/// Change my own Photos preferences.
#[utoipa::path(put, path = "/photos/preferences", tag = "photos", request_body = PhotoPreferences,
    responses((status = 200, body = MyPhotos)))]
async fn set_photo_preferences(
    State(s): State<AppState>,
    a: Auth,
    Json(body): Json<PhotoPreferences>,
) -> Result<Json<MyPhotos>> {
    Ok(Json(preferences::set(&s.db, &a.viewer(), body).await?))
}

/// Say which person is me, and keep me out of face recognition (my faces are deleted) or let me
/// back in. Guests can't.
#[utoipa::path(put, path = "/photos/me", tag = "photos", request_body = SetMe,
    responses((status = 200, body = MyPhotos)))]
async fn set_photo_me(
    State(s): State<AppState>,
    a: Auth,
    Json(body): Json<SetMe>,
) -> Result<Json<MyPhotos>> {
    if a.policy.profile == Profile::Guest {
        return Err(Error::Forbidden("guests cannot change people".into()));
    }
    Ok(Json(preferences::set_me(&s.db, &a.viewer(), body).await?))
}

/// How much of the library is stored compressed, what is waiting, and which formats this server
/// can write (owner and admins).
#[utoipa::path(get, path = "/photos/compression", tag = "photos",
    responses((status = 200, body = CompressionStatus)))]
async fn compression_status(State(s): State<AppState>, a: Auth) -> Result<Json<CompressionStatus>> {
    a.require(Role::Admin)?;
    Ok(Json(compression::status(&s.db, a.household_id).await?))
}

/// Estimate what compressing the library with these settings would save, from a few photos
/// compressed in memory (owner and admins).
#[utoipa::path(post, path = "/photos/compression/estimate", tag = "photos",
    request_body = homy_core::compress::Compression,
    responses((status = 200, body = CompressionEstimate)))]
async fn estimate_compression(
    State(s): State<AppState>,
    a: Auth,
    Json(body): Json<homy_core::compress::Compression>,
) -> Result<Json<CompressionEstimate>> {
    a.require(Role::Admin)?;
    body.validate().map_err(Error::validation)?;
    Ok(Json(
        compression::estimate(&s.db, &s.storage, a.household_id, &body).await?,
    ))
}

/// Compress the photos and videos already in the library, in the background. Originals are
/// replaced: this can't be undone (owner and admins).
#[utoipa::path(post, path = "/photos/compression/run", tag = "photos",
    responses((status = 202, body = CompressionStatus)))]
async fn compress_library(
    State(s): State<AppState>,
    a: Auth,
) -> Result<(StatusCode, Json<CompressionStatus>)> {
    a.require(Role::Admin)?;
    compression::start_library(&s.db, a.household_id).await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(compression::status(&s.db, a.household_id).await?),
    ))
}

/// Compress one photo or video now with the household's compression settings, even when the
/// household stores originals. The original is replaced (owner and admins).
#[utoipa::path(post, path = "/photos/{id}/compress", tag = "photos",
    params(("id" = Uuid, Path)),
    responses((status = 202), (status = 409)))]
async fn compress_photo(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    a.require(Role::Admin)?;
    compression::request(&s.db, a.household_id, id).await?;
    Ok(StatusCode::ACCEPTED)
}
