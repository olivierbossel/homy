use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{StatusCode, header},
    response::IntoResponse,
};
use chrono::{NaiveDate, Utc};
use homy_core::{
    Result,
    contacts::{
        self, Contact, ContactActivity, ContactQuery, NewContact, UpdateContact, VcardImportResult,
    },
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    let import = OpenApiRouter::new()
        .routes(routes!(import_contacts))
        .layer(DefaultBodyLimit::disable());
    OpenApiRouter::new()
        .merge(import)
        .routes(routes!(list_contacts, create_contact))
        .routes(routes!(export_contacts))
        .routes(routes!(get_contact, update_contact, delete_contact))
        .routes(routes!(contact_activity))
}

#[utoipa::path(get, path = "/contacts", tag = "contacts", params(ContactQuery),
    responses((status = 200, body = Vec<Contact>)))]
async fn list_contacts(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<ContactQuery>,
) -> Result<Json<Vec<Contact>>> {
    Ok(Json(contacts::list(&s.db, a.household_id, q).await?))
}

#[utoipa::path(post, path = "/contacts", tag = "contacts", request_body = NewContact,
    responses((status = 201, body = Contact)))]
async fn create_contact(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewContact>,
) -> Result<(StatusCode, Json<Contact>)> {
    let c = contacts::create(&s.db, a.household_id, input).await?;
    Ok((StatusCode::CREATED, Json(c)))
}

#[utoipa::path(get, path = "/contacts/{id}", tag = "contacts",
    responses((status = 200, body = Contact)))]
async fn get_contact(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Contact>> {
    Ok(Json(contacts::get(&s.db, a.household_id, id).await?))
}

#[utoipa::path(patch, path = "/contacts/{id}", tag = "contacts", request_body = UpdateContact,
    responses((status = 200, body = Contact)))]
async fn update_contact(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateContact>,
) -> Result<Json<Contact>> {
    Ok(Json(
        contacts::update(&s.db, a.household_id, id, input).await?,
    ))
}

#[utoipa::path(delete, path = "/contacts/{id}", tag = "contacts",
    responses((status = 204)))]
async fn delete_contact(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    contacts::delete(&s.db, a.household_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct TodayParam {
    /// The client's local date (defaults to today in UTC).
    today: Option<NaiveDate>,
}

/// Bills, subscriptions, documents and upcoming events that mention the contact.
#[utoipa::path(get, path = "/contacts/{id}/activity", tag = "contacts", params(TodayParam),
    responses((status = 200, body = ContactActivity)))]
async fn contact_activity(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(p): Query<TodayParam>,
) -> Result<Json<ContactActivity>> {
    let today = p.today.unwrap_or_else(|| Utc::now().date_naive());
    Ok(Json(
        contacts::activity(&s.db, a.household_id, a.apps, id, today).await?,
    ))
}

#[derive(ToSchema)]
#[allow(dead_code)]
struct VcardForm {
    /// A vCard (.vcf) file with one or more contacts.
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
}

/// Import a .vcf file; contacts with a known UID are updated.
#[utoipa::path(post, path = "/contacts/import", tag = "contacts",
    request_body(content = VcardForm, content_type = "multipart/form-data"),
    responses((status = 200, body = VcardImportResult)))]
async fn import_contacts(
    State(s): State<AppState>,
    a: Auth,
    form: Multipart,
) -> Result<Json<VcardImportResult>> {
    let up = crate::routes::upload::read(form, s.config.max_upload_bytes).await?;
    Ok(Json(
        contacts::import_vcard(&s.db, a.household_id, &up.bytes).await?,
    ))
}

/// Every contact as a vCard 3.0 file.
#[utoipa::path(get, path = "/contacts/export.vcf", tag = "contacts",
    responses((status = 200, content_type = "text/vcard", body = String)))]
async fn export_contacts(State(s): State<AppState>, a: Auth) -> Result<impl IntoResponse> {
    let body = contacts::export_vcard(&s.db, a.household_id).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/vcard; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"homy-contacts.vcf\"",
            ),
        ],
        body,
    ))
}
