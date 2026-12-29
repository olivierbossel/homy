use super::calendar::{DeviceProfileLink, NewAppPassword, NewDeviceProfile};
use crate::routes::files::{RevokeParams, ShareDecision};
use crate::routes::share::{ShareGrant, SharePassword};
use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::{NaiveDate, Utc};
use homy_core::{
    Result,
    auth::{self, ApiToken, CreatedApiToken},
    calendar::profiles,
    contacts::{
        self, Contact, ContactActivity, ContactDuplicates, ContactQuery, ContactTarget,
        MergeContacts, NewContact, UpdateContact, VcardImportResult,
        books::{self, AddressBook, NewAddressBook, UpdateAddressBook},
        shares::{
            self, ContactShareLink, NewContactShare, SharedBook, SharedContact, SharedContactInput,
            UpdateContactShare,
        },
    },
    households::Role,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    let uploads = OpenApiRouter::new()
        .routes(routes!(import_contacts))
        .routes(routes!(
            contact_photo,
            set_contact_photo,
            delete_contact_photo
        ))
        .layer(DefaultBodyLimit::disable());
    // A visitor's photo: what a phone takes, no more.
    let visitor_photo = OpenApiRouter::new()
        .routes(routes!(
            contact_link_photo,
            set_contact_link_photo,
            delete_contact_link_photo
        ))
        .layer(DefaultBodyLimit::max(VISITOR_PHOTO_BYTES + 64 * 1024));
    OpenApiRouter::new()
        .merge(uploads)
        .merge(visitor_photo)
        .routes(routes!(list_books, create_book))
        .routes(routes!(update_book, delete_book))
        .routes(routes!(list_contacts, create_contact))
        .routes(routes!(export_contacts))
        .routes(routes!(contact_duplicates))
        .routes(routes!(merge_contacts))
        .routes(routes!(get_contact, update_contact, delete_contact))
        .routes(routes!(contact_activity))
        .routes(routes!(contact_vcard))
        .routes(routes!(copy_contact))
        .routes(routes!(move_contact))
        .routes(routes!(
            contacts_app_passwords,
            create_contacts_app_password
        ))
        .routes(routes!(revoke_contacts_app_password))
        .routes(routes!(create_contacts_device_profile))
        .routes(routes!(contacts_device_profile))
        .routes(routes!(list_contact_shares, create_contact_share))
        .routes(routes!(update_contact_share, revoke_contact_share))
        .routes(routes!(decide_contact_share))
        .routes(routes!(contact_link_info))
        .routes(routes!(contact_link_unlock))
        .routes(routes!(contact_link_contacts, add_contact_link_contact))
        .routes(routes!(
            update_contact_link_contact,
            delete_contact_link_contact
        ))
        .routes(routes!(contact_link_vcard))
}

/// The largest photo a visitor may send.
const VISITOR_PHOTO_BYTES: usize = 25 * 1024 * 1024;

fn manager(a: &Auth) -> bool {
    a.role >= Role::Admin
}

// ---------------------------------------------------------------- address books

/// The address books the member can see: the Family's and their own.
#[utoipa::path(get, path = "/contact-books", tag = "contacts",
    responses((status = 200, body = Vec<AddressBook>)))]
async fn list_books(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<AddressBook>>> {
    Ok(Json(books::list(&s.db, &a.viewer()).await?))
}

/// Create an address book. Family books are for the owner and admins.
#[utoipa::path(post, path = "/contact-books", tag = "contacts", request_body = NewAddressBook,
    responses((status = 201, body = AddressBook)))]
async fn create_book(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewAddressBook>,
) -> Result<(StatusCode, Json<AddressBook>)> {
    let b = books::create(&s.db, &a.viewer(), manager(&a), input).await?;
    Ok((StatusCode::CREATED, Json(b)))
}

/// Rename, recolor, change agent access, move or hide an address book.
#[utoipa::path(patch, path = "/contact-books/{id}", tag = "contacts",
    request_body = UpdateAddressBook, responses((status = 200, body = AddressBook)))]
async fn update_book(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateAddressBook>,
) -> Result<Json<AddressBook>> {
    Ok(Json(
        books::update(&s.db, &a.viewer(), manager(&a), id, input).await?,
    ))
}

/// Delete an address book and its contacts.
#[utoipa::path(delete, path = "/contact-books/{id}", tag = "contacts",
    responses((status = 204)))]
async fn delete_book(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    books::delete(&s.db, &a.viewer(), manager(&a), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- contacts

#[utoipa::path(get, path = "/contacts", tag = "contacts", params(ContactQuery),
    responses((status = 200, body = Vec<Contact>)))]
async fn list_contacts(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<ContactQuery>,
) -> Result<Json<Vec<Contact>>> {
    Ok(Json(contacts::list(&s.db, &a.viewer(), q).await?))
}

#[utoipa::path(post, path = "/contacts", tag = "contacts", request_body = NewContact,
    responses((status = 201, body = Contact)))]
async fn create_contact(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewContact>,
) -> Result<(StatusCode, Json<Contact>)> {
    let c = contacts::create(&s.db, &a.viewer(), input).await?;
    Ok((StatusCode::CREATED, Json(c)))
}

#[utoipa::path(get, path = "/contacts/{id}", tag = "contacts",
    responses((status = 200, body = Contact)))]
async fn get_contact(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Contact>> {
    Ok(Json(contacts::get(&s.db, &a.viewer(), id).await?))
}

#[utoipa::path(patch, path = "/contacts/{id}", tag = "contacts", request_body = UpdateContact,
    responses((status = 200, body = Contact)))]
async fn update_contact(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateContact>,
) -> Result<Json<Contact>> {
    Ok(Json(contacts::update(&s.db, &a.viewer(), id, input).await?))
}

#[utoipa::path(delete, path = "/contacts/{id}", tag = "contacts",
    responses((status = 204)))]
async fn delete_contact(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    contacts::delete(&s.db, &a.viewer(), id).await?;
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
        contacts::activity(&s.db, &a.viewer(), a.apps, id, today).await?,
    ))
}

/// Contacts that look like the same person (same email, phone or a very similar name), in the
/// books the member can change.
#[utoipa::path(get, path = "/contacts/duplicates", tag = "contacts",
    responses((status = 200, body = Vec<ContactDuplicates>)))]
async fn contact_duplicates(
    State(s): State<AppState>,
    a: Auth,
) -> Result<Json<Vec<ContactDuplicates>>> {
    Ok(Json(contacts::duplicates(&s.db, &a.viewer()).await?))
}

/// Merge contacts of one address book into one; the others are deleted.
#[utoipa::path(post, path = "/contacts/merge", tag = "contacts", request_body = MergeContacts,
    responses((status = 200, body = Contact)))]
async fn merge_contacts(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<MergeContacts>,
) -> Result<Json<Contact>> {
    Ok(Json(contacts::merge(&s.db, &a.viewer(), input).await?))
}

/// Copy a contact, with its photo, to another address book.
#[utoipa::path(post, path = "/contacts/{id}/copy", tag = "contacts", request_body = ContactTarget,
    responses((status = 201, body = Contact)))]
async fn copy_contact(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(t): Json<ContactTarget>,
) -> Result<(StatusCode, Json<Contact>)> {
    let c = contacts::copy(&s.db, &a.viewer(), id, t.address_book_id).await?;
    Ok((StatusCode::CREATED, Json(c)))
}

/// Move a contact to another address book.
#[utoipa::path(post, path = "/contacts/{id}/move", tag = "contacts", request_body = ContactTarget,
    responses((status = 200, body = Contact)))]
async fn move_contact(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(t): Json<ContactTarget>,
) -> Result<Json<Contact>> {
    Ok(Json(
        contacts::move_to(&s.db, &a.viewer(), id, t.address_book_id).await?,
    ))
}

fn vcard_response(filename: &str, body: String) -> Response {
    let ascii: String = filename
        .chars()
        .map(|c| if c.is_ascii() && c != '"' { c } else { '_' })
        .collect();
    (
        [
            (
                header::CONTENT_TYPE,
                "text/vcard; charset=utf-8".to_string(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{ascii}\""),
            ),
        ],
        body,
    )
        .into_response()
}

/// One contact as a vCard 3.0 file, with its photo.
#[utoipa::path(get, path = "/contacts/{id}/vcard", tag = "contacts",
    responses((status = 200, content_type = "text/vcard", body = String)))]
async fn contact_vcard(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Response> {
    let (name, body) = contacts::contact_vcard(&s.db, &a.viewer(), id).await?;
    Ok(vcard_response(&name, body))
}

// ---------------------------------------------------------------- photos

/// The contact's photo: a square JPEG of at most 512 px.
#[utoipa::path(get, path = "/contacts/{id}/photo", tag = "contacts",
    responses((status = 200, content_type = "image/jpeg", body = Vec<u8>),
              (status = 304), (status = 404)))]
async fn contact_photo(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Response> {
    let (bytes, etag) = contacts::photo(&s.db, &a.viewer(), id).await?;
    Ok(photo_response(bytes, &etag, &headers))
}

fn photo_response(bytes: Vec<u8>, etag: &str, headers: &HeaderMap) -> Response {
    let etag = format!("\"{etag}\"");
    let cache = [
        (header::ETAG, etag.clone()),
        (header::CACHE_CONTROL, "private, no-cache".to_string()),
    ];
    if headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(',').any(|t| t.trim() == etag))
    {
        return (StatusCode::NOT_MODIFIED, cache).into_response();
    }
    (
        cache,
        [(header::CONTENT_TYPE, "image/jpeg".to_string())],
        bytes,
    )
        .into_response()
}

#[derive(ToSchema)]
#[allow(dead_code)]
struct PhotoForm {
    /// An image (JPEG, PNG, WebP or HEIC); it is cropped to a square.
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
}

/// Set or replace the contact's photo.
#[utoipa::path(put, path = "/contacts/{id}/photo", tag = "contacts",
    request_body(content = PhotoForm, content_type = "multipart/form-data"),
    responses((status = 200, body = Contact)))]
async fn set_contact_photo(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    form: Multipart,
) -> Result<Json<Contact>> {
    let up = crate::routes::upload::read(form, s.config.max_upload_bytes).await?;
    let mime = up.mime.clone().unwrap_or_default();
    Ok(Json(
        contacts::set_photo(&s.db, &a.viewer(), id, up.bytes.to_vec(), &mime).await?,
    ))
}

/// Remove the contact's photo.
#[utoipa::path(delete, path = "/contacts/{id}/photo", tag = "contacts",
    responses((status = 200, body = Contact)))]
async fn delete_contact_photo(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Contact>> {
    Ok(Json(contacts::delete_photo(&s.db, &a.viewer(), id).await?))
}

// ---------------------------------------------------------------- vCard files

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct BookParam {
    /// The address book; defaults to the default book of the space the member's new items go to
    /// (import) or every book the member sees and doesn't hide (export).
    address_book_id: Option<Uuid>,
}

#[derive(ToSchema)]
#[allow(dead_code)]
struct VcardForm {
    /// A vCard (.vcf) file with one or more contacts.
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
}

/// Import a .vcf file into an address book; contacts with a known UID are updated.
#[utoipa::path(post, path = "/contacts/import", tag = "contacts", params(BookParam),
    request_body(content = VcardForm, content_type = "multipart/form-data"),
    responses((status = 200, body = VcardImportResult)))]
async fn import_contacts(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<BookParam>,
    form: Multipart,
) -> Result<Json<VcardImportResult>> {
    let up = crate::routes::upload::read(form, s.config.max_upload_bytes).await?;
    Ok(Json(
        contacts::import_vcard(&s.db, &a.viewer(), p.address_book_id, &up.bytes).await?,
    ))
}

/// Contacts as a vCard 3.0 file.
#[utoipa::path(get, path = "/contacts/export.vcf", tag = "contacts", params(BookParam),
    responses((status = 200, content_type = "text/vcard", body = String)))]
async fn export_contacts(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<BookParam>,
) -> Result<Response> {
    let body = contacts::export_vcard(&s.db, &a.viewer(), p.address_book_id).await?;
    Ok(vcard_response("homy-contacts.vcf", body))
}

// ---------------------------------------------------------------- devices (CardDAV)

/// My app passwords for contacts and calendar apps (CardDAV and CalDAV), without their secrets.
#[utoipa::path(get, path = "/contacts/app-passwords", tag = "contacts",
    responses((status = 200, body = Vec<ApiToken>)))]
async fn contacts_app_passwords(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<ApiToken>>> {
    Ok(Json(auth::list_app_passwords(&s.db, &a).await?))
}

/// Create an app password: sign in to CardDAV (and CalDAV) with your email and it. Shown once.
#[utoipa::path(post, path = "/contacts/app-passwords", tag = "contacts",
    request_body = NewAppPassword, responses((status = 201, body = CreatedApiToken)))]
async fn create_contacts_app_password(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewAppPassword>,
) -> Result<(StatusCode, Json<CreatedApiToken>)> {
    let t = auth::create_app_password(&s.db, &a, &input.name).await?;
    Ok((StatusCode::CREATED, Json(t)))
}

#[utoipa::path(delete, path = "/contacts/app-passwords/{id}", tag = "contacts",
    responses((status = 204)))]
async fn revoke_contacts_app_password(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    auth::revoke_app_password(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A one-use link to an Apple configuration profile that adds my address books (and calendars,
/// when Calendar is on) to an iPhone, iPad or Mac.
#[utoipa::path(post, path = "/contacts/devices/profile", tag = "contacts",
    request_body = NewDeviceProfile, responses((status = 201, body = DeviceProfileLink)))]
async fn create_contacts_device_profile(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewDeviceProfile>,
) -> Result<(StatusCode, Json<DeviceProfileLink>)> {
    let token = profiles::create_link(&s.db, &a, &input.name, &input.server_url).await?;
    Ok((
        StatusCode::CREATED,
        Json(DeviceProfileLink {
            path: format!("/api/contacts/profile/{token}.mobileconfig"),
        }),
    ))
}

/// The configuration profile behind a link; makes its app password. No session needed.
#[utoipa::path(get, path = "/contacts/profile/{file}", tag = "contacts",
    responses((status = 200, content_type = "application/x-apple-aspen-config", body = String),
        (status = 404)))]
async fn contacts_device_profile(
    State(s): State<AppState>,
    Path(file): Path<String>,
) -> Result<impl IntoResponse> {
    let token = file.strip_suffix(".mobileconfig").unwrap_or(&file);
    let body = profiles::redeem(&s.db, token).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/x-apple-aspen-config"),
            (header::CACHE_CONTROL, "no-store"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"homy.mobileconfig\"",
            ),
        ],
        body,
    ))
}

// ---------------------------------------------------------------- links to address books

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ContactSharesParams {
    /// Every link of the household (managers).
    all: Option<bool>,
}

/// The member's links to address books (a manager's: everyone's, with `all`).
#[utoipa::path(get, path = "/contact-shares", tag = "contacts", params(ContactSharesParams),
    responses((status = 200, body = Vec<ContactShareLink>)))]
async fn list_contact_shares(
    State(s): State<AppState>,
    a: Auth,
    Query(p): Query<ContactSharesParams>,
) -> Result<Json<Vec<ContactShareLink>>> {
    let url = s.public_url();
    let all = p.all.unwrap_or(false);
    Ok(Json(
        shares::list(&s.db, s.storage.key(), &a, url.as_deref(), all).await?,
    ))
}

/// Make a link anyone can open to see one or several address books.
#[utoipa::path(post, path = "/contact-shares", tag = "contacts", request_body = NewContactShare,
    responses((status = 201, body = ContactShareLink), (status = 400), (status = 404)))]
async fn create_contact_share(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewContactShare>,
) -> Result<(StatusCode, Json<ContactShareLink>)> {
    let url = s.public_url();
    let link = shares::create(&s.db, s.storage.key(), &a, url.as_deref(), input).await?;
    Ok((StatusCode::CREATED, Json(link)))
}

/// Change a link to address books without changing its address (its creator, or a manager).
#[utoipa::path(patch, path = "/contact-shares/{id}", tag = "contacts", request_body = UpdateContactShare,
    responses((status = 200, body = ContactShareLink), (status = 400), (status = 404)))]
async fn update_contact_share(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateContactShare>,
) -> Result<Json<ContactShareLink>> {
    let url = s.public_url();
    Ok(Json(
        shares::update(&s.db, s.storage.key(), &a, url.as_deref(), id, input).await?,
    ))
}

/// Stop a link to address books, or delete one that is over (its creator, or a manager).
#[utoipa::path(delete, path = "/contact-shares/{id}", tag = "contacts", params(RevokeParams),
    responses((status = 204), (status = 404), (status = 409)))]
async fn revoke_contact_share(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(p): Query<RevokeParams>,
) -> Result<StatusCode> {
    if p.forever.unwrap_or(false) {
        shares::forget(&s.db, s.storage.key(), &a, id).await?;
    } else {
        shares::revoke(&s.db, &a, id).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// A guardian lets a child's link to address books work, or refuses it.
#[utoipa::path(post, path = "/contact-shares/{id}/decision", tag = "contacts",
    request_body = ShareDecision, responses((status = 204), (status = 403), (status = 404)))]
async fn decide_contact_share(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(d): Json<ShareDecision>,
) -> Result<StatusCode> {
    shares::decide(&s.db, &a, id, d.approve).await?;
    Ok(StatusCode::NO_CONTENT)
}

// What visitors open: no account, only the link's token (and the grant `unlock` gives).

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ContactLinkParams {
    /// What `unlock` gave, for a link with a password.
    grant: Option<String>,
}

/// What a link to address books shows.
#[derive(Serialize, ToSchema)]
pub struct SharedContactsInfo {
    /// A password is needed first.
    pub locked: bool,
    /// What the link is called: its own name, else those of its books (empty while locked).
    pub name: String,
    /// The contacts can be saved as vCard files.
    pub allow_download: bool,
    /// Visitors see (and, where they may, write) the contacts' notes.
    pub include_notes: bool,
    pub expires_at: Option<chrono::DateTime<Utc>>,
    /// Its address books (none while locked).
    pub books: Vec<SharedBook>,
}

/// What a link to address books shows; counts a visit.
#[utoipa::path(get, path = "/c/{token}", tag = "share", params(ContactLinkParams),
    responses((status = 200, body = SharedContactsInfo), (status = 404)))]
async fn contact_link_info(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ContactLinkParams>,
) -> Result<Json<SharedContactsInfo>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    if !o.locked {
        shares::viewed(&s.db, o.id).await?;
    }
    Ok(Json(SharedContactsInfo {
        locked: o.locked,
        name: o.name(),
        allow_download: o.allow_download,
        include_notes: o.include_notes,
        expires_at: o.expires_at,
        books: o.books(),
    }))
}

/// Give the password of a link to address books.
#[utoipa::path(post, path = "/c/{token}/unlock", tag = "share", request_body = SharePassword,
    responses((status = 200, body = ShareGrant), (status = 401), (status = 404)))]
async fn contact_link_unlock(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Json(input): Json<SharePassword>,
) -> Result<Json<ShareGrant>> {
    let grant = shares::unlock(&s.db, &token, &input.password).await?;
    Ok(Json(ShareGrant { grant }))
}

/// The contacts of a link, by name.
#[utoipa::path(get, path = "/c/{token}/contacts", tag = "share", params(ContactLinkParams),
    responses((status = 200, body = Vec<SharedContact>), (status = 401), (status = 404)))]
async fn contact_link_contacts(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ContactLinkParams>,
) -> Result<Json<Vec<SharedContact>>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    Ok(Json(o.contacts(&s.db).await?))
}

/// Add a contact through a link that allows it.
#[utoipa::path(post, path = "/c/{token}/contacts", tag = "share", params(ContactLinkParams),
    request_body = SharedContactInput,
    responses((status = 201, body = SharedContact), (status = 400), (status = 401),
        (status = 403), (status = 404)))]
async fn add_contact_link_contact(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ContactLinkParams>,
    Json(input): Json<SharedContactInput>,
) -> Result<(StatusCode, Json<SharedContact>)> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    Ok((StatusCode::CREATED, Json(o.add(&s.db, input).await?)))
}

/// Change a contact through a link that allows it.
#[utoipa::path(patch, path = "/c/{token}/contacts/{id}", tag = "share",
    params(ContactLinkParams), request_body = SharedContactInput,
    responses((status = 200, body = SharedContact), (status = 400), (status = 401),
        (status = 403), (status = 404)))]
async fn update_contact_link_contact(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<ContactLinkParams>,
    Json(input): Json<SharedContactInput>,
) -> Result<Json<SharedContact>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    Ok(Json(o.change(&s.db, id, input).await?))
}

/// Delete a contact through a link that allows it.
#[utoipa::path(delete, path = "/c/{token}/contacts/{id}", tag = "share",
    params(ContactLinkParams),
    responses((status = 204), (status = 401), (status = 403), (status = 404)))]
async fn delete_contact_link_contact(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<ContactLinkParams>,
) -> Result<StatusCode> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    o.remove(&s.db, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Set the photo of a contact through a link that allows it (at most 25 MB).
#[utoipa::path(put, path = "/c/{token}/contacts/{id}/photo", tag = "share",
    params(ContactLinkParams),
    request_body(content = PhotoForm, content_type = "multipart/form-data"),
    responses((status = 200, body = SharedContact), (status = 401), (status = 403),
        (status = 404)))]
async fn set_contact_link_photo(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<ContactLinkParams>,
    form: Multipart,
) -> Result<Json<SharedContact>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    o.check_contact(&s.db, id).await?;
    let max = s.config.max_upload_bytes.min(VISITOR_PHOTO_BYTES as _);
    let up = crate::routes::upload::read(form, max).await?;
    let mime = up.mime.clone().unwrap_or_default();
    let photo = Some((up.bytes.to_vec(), mime.as_str()));
    Ok(Json(o.set_photo(&s.db, id, photo).await?))
}

/// Remove the photo of a contact through a link that allows it.
#[utoipa::path(delete, path = "/c/{token}/contacts/{id}/photo", tag = "share",
    params(ContactLinkParams),
    responses((status = 200, body = SharedContact), (status = 401), (status = 403),
        (status = 404)))]
async fn delete_contact_link_photo(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<ContactLinkParams>,
) -> Result<Json<SharedContact>> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    Ok(Json(o.set_photo(&s.db, id, None).await?))
}

/// The photo of a contact of a link.
#[utoipa::path(get, path = "/c/{token}/contacts/{id}/photo", tag = "share",
    params(ContactLinkParams),
    responses((status = 200, content_type = "image/jpeg", body = Vec<u8>),
        (status = 304), (status = 401), (status = 404)))]
async fn contact_link_photo(
    State(s): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Query(p): Query<ContactLinkParams>,
    headers: HeaderMap,
) -> Result<Response> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    let (bytes, etag) = o.photo(&s.db, id).await?;
    Ok(photo_response(bytes, &etag, &headers))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ContactLinkVcard {
    /// What `unlock` gave, for a link with a password.
    grant: Option<String>,
    /// Only this contact.
    contact: Option<Uuid>,
    /// Only this address book.
    book: Option<Uuid>,
}

/// The contacts of a link as a vCard 3.0 file, when the link allows downloads.
#[utoipa::path(get, path = "/c/{token}/contacts.vcf", tag = "share", params(ContactLinkVcard),
    responses((status = 200, content_type = "text/vcard", body = String),
        (status = 401), (status = 403), (status = 404)))]
async fn contact_link_vcard(
    State(s): State<AppState>,
    Path(token): Path<String>,
    Query(p): Query<ContactLinkVcard>,
) -> Result<Response> {
    let o = shares::open(&s.db, &token, p.grant.as_deref()).await?;
    let (name, body) = o.vcard(&s.db, p.contact, p.book).await?;
    Ok(vcard_response(&name, body))
}
