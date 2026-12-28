use crate::routes::upload::{ContentForm, PictureEdit, edit_picture, save_content};
use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use homy_core::{
    Error, Result,
    documents::{
        self, Document, DocumentDetail, DocumentPage, DocumentQuery, Folder, NewDocument,
        NewFolder, TagCount, UpdateDocument, UpdateFolder,
        entries::{self, DocumentEntries, Entry, Link, Target},
        scans::{self, FinishScan, PageImage, Scan, ScanPage, UpdateScanPage},
        settings::{self as doc_settings, DocumentPreferences, DocumentSettings},
        translations::{self, DocumentTranslations, TranslateDocument, Translation},
    },
    files_edit::{self, FileVersions, Saved, Target as FileTarget},
    households::Role,
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    let upload = OpenApiRouter::new()
        .routes(routes!(upload_document))
        .routes(routes!(download_file, document_save))
        .routes(routes!(add_scan_page))
        // The handlers enforce `HOMY_MAX_UPLOAD_MB` themselves.
        .layer(DefaultBodyLimit::disable());
    OpenApiRouter::new()
        .merge(upload)
        .routes(routes!(list_documents))
        .routes(routes!(get_document, update_document, delete_document))
        .routes(routes!(document_versions))
        .routes(routes!(document_picture))
        .routes(routes!(document_version_content))
        .routes(routes!(document_version_restore))
        .routes(routes!(list_tags))
        .routes(routes!(rename_tag, delete_tag))
        .routes(routes!(list_folders, create_folder))
        .routes(routes!(update_folder, delete_folder))
        .routes(routes!(create_scan))
        .routes(routes!(get_scan, delete_scan))
        .routes(routes!(update_scan_page, delete_scan_page))
        .routes(routes!(scan_page_image))
        .routes(routes!(finish_scan))
        .routes(routes!(get_document_settings, set_document_settings))
        .routes(routes!(get_document_preferences, set_document_preferences))
        .routes(routes!(unfile_document))
        .routes(routes!(organize_documents))
        .routes(routes!(list_entries, create_entry))
        .routes(routes!(dismiss_entry))
        .routes(routes!(unlink_entry))
        .routes(routes!(entry_source))
        .routes(routes!(list_translations, translate_document))
        .routes(routes!(get_translation, delete_translation))
}

/// Multipart upload form.
#[derive(ToSchema)]
#[allow(dead_code)]
struct UploadForm {
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
    title: Option<String>,
    folder_id: Option<Uuid>,
    /// Comma-separated tags.
    tags: Option<String>,
    kind: Option<String>,
    /// `mine` or `family` (default: the member's preference).
    space: Option<String>,
}

/// Upload a file as a new document. Indexing runs in the background.
#[utoipa::path(post, path = "/documents", tag = "documents",
    request_body(content = UploadForm, content_type = "multipart/form-data"),
    responses((status = 201, body = Document)))]
async fn upload_document(
    State(s): State<AppState>,
    a: Auth,
    form: Multipart,
) -> Result<(StatusCode, Json<Document>)> {
    let up = crate::routes::upload::read(form, s.config.max_upload_bytes).await?;
    let input = NewDocument {
        title: up.field("title"),
        kind: up.field("kind"),
        tags: up
            .field("tags")
            .map(|t| t.split(',').map(str::to_string).collect())
            .unwrap_or_default(),
        folder_id: up
            .field("folder_id")
            .map(|v| {
                v.parse()
                    .map_err(|_| Error::validation("invalid folder_id"))
            })
            .transpose()?,
        space: up
            .field("space")
            .map(|v| {
                serde_json::from_value(serde_json::Value::String(v))
                    .map_err(|_| Error::validation("space must be mine or family"))
            })
            .transpose()?,
        filename: up.filename,
        mime: up.mime,
        bytes: up.bytes,
    };
    let doc = documents::upload(&s.db, &s.storage, &a.viewer(), input).await?;
    Ok((StatusCode::CREATED, Json(doc)))
}

/// List or search documents.
#[utoipa::path(get, path = "/documents", tag = "documents", params(DocumentQuery),
    responses((status = 200, body = DocumentPage)))]
async fn list_documents(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<DocumentQuery>,
) -> Result<Json<DocumentPage>> {
    Ok(Json(
        documents::list(&s.db, &a.viewer(), q, &s.config.ai, &s.models).await?,
    ))
}

#[utoipa::path(get, path = "/documents/{id}", tag = "documents",
    responses((status = 200, body = DocumentDetail)))]
async fn get_document(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<DocumentDetail>> {
    Ok(Json(documents::get_detail(&s.db, &a.viewer(), id).await?))
}

#[utoipa::path(patch, path = "/documents/{id}", tag = "documents", request_body = UpdateDocument,
    responses((status = 200, body = Document)))]
async fn update_document(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateDocument>,
) -> Result<Json<Document>> {
    Ok(Json(
        documents::update(&s.db, &a.viewer(), id, input).await?,
    ))
}

#[utoipa::path(delete, path = "/documents/{id}", tag = "documents", responses((status = 204)))]
async fn delete_document(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    documents::delete(&s.db, &s.storage, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct DownloadParams {
    /// Send as an attachment instead of inline.
    download: Option<bool>,
}

/// The original file.
#[utoipa::path(get, path = "/documents/{id}/file", tag = "documents", params(DownloadParams),
    responses((status = 200, description = "File bytes", content_type = "application/octet-stream")))]
async fn download_file(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Query(p): Query<DownloadParams>,
) -> Result<Response> {
    let f = documents::file(&s.db, &s.storage, &a.viewer(), id).await?;
    Ok(file_response(f, p.download.unwrap_or(false)))
}

/// Serve stored bytes with their type and an RFC 6266 filename.
pub(crate) fn file_response(f: homy_core::files::FileContent, attachment: bool) -> Response {
    let disposition = if attachment { "attachment" } else { "inline" };
    let ascii: String = f
        .filename
        .chars()
        .map(|c| {
            if (c.is_ascii_graphic() && c != '"' && c != '\\') || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    // A web page or a drawing with scripts, opened from here, must not act as Homy.
    let sealed = ["html", "svg", "xml"].iter().any(|t| f.mime.contains(t));
    let encoded: String = f
        .filename
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    let mut r = (
        [
            (header::CONTENT_TYPE, f.mime),
            (
                header::CONTENT_DISPOSITION,
                format!("{disposition}; filename=\"{ascii}\"; filename*=UTF-8''{encoded}"),
            ),
            // The same address has another content once the file is edited.
            (header::CACHE_CONTROL, "private, no-cache".into()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
        ],
        f.bytes,
    )
        .into_response();
    if sealed {
        r.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            axum::http::HeaderValue::from_static(
                "sandbox; default-src 'none'; img-src data:; style-src 'unsafe-inline'",
            ),
        );
    }
    r
}

/// Tags in use, most used first.
#[utoipa::path(get, path = "/tags", tag = "documents", responses((status = 200, body = Vec<TagCount>)))]
async fn list_tags(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<TagCount>>> {
    Ok(Json(documents::tags(&s.db, &a.viewer()).await?))
}

#[utoipa::path(get, path = "/folders", tag = "documents", responses((status = 200, body = Vec<Folder>)))]
async fn list_folders(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Folder>>> {
    Ok(Json(documents::list_folders(&s.db, &a.viewer()).await?))
}

#[utoipa::path(post, path = "/folders", tag = "documents", request_body = NewFolder,
    responses((status = 201, body = Folder)))]
async fn create_folder(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewFolder>,
) -> Result<(StatusCode, Json<Folder>)> {
    let f = documents::create_folder(&s.db, &a.viewer(), input).await?;
    Ok((StatusCode::CREATED, Json(f)))
}

#[utoipa::path(patch, path = "/folders/{id}", tag = "documents", request_body = UpdateFolder,
    responses((status = 200, body = Folder)))]
async fn update_folder(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateFolder>,
) -> Result<Json<Folder>> {
    Ok(Json(
        documents::update_folder(&s.db, &a.viewer(), id, input).await?,
    ))
}

/// Delete a folder; its documents and sub-folders move to its parent.
#[utoipa::path(delete, path = "/folders/{id}", tag = "documents", responses((status = 204)))]
async fn delete_folder(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    documents::delete_folder(&s.db, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
struct RenameTag {
    /// The new name; an existing tag's name merges the two.
    name: String,
}

#[derive(serde::Serialize, ToSchema)]
struct TagChange {
    /// Documents that changed.
    documents: u64,
}

/// Rename a tag on every document the member can see, or merge it into another tag.
#[utoipa::path(patch, path = "/tags/{tag}", tag = "documents", request_body = RenameTag,
    responses((status = 200, body = TagChange)))]
async fn rename_tag(
    State(s): State<AppState>,
    a: Auth,
    Path(tag): Path<String>,
    Json(input): Json<RenameTag>,
) -> Result<Json<TagChange>> {
    let documents = documents::rename_tag(&s.db, &a.viewer(), &tag, &input.name).await?;
    Ok(Json(TagChange { documents }))
}

/// Take a tag off every document the member can see.
#[utoipa::path(delete, path = "/tags/{tag}", tag = "documents",
    responses((status = 200, body = TagChange)))]
async fn delete_tag(
    State(s): State<AppState>,
    a: Auth,
    Path(tag): Path<String>,
) -> Result<Json<TagChange>> {
    let documents = documents::delete_tag(&s.db, &a.viewer(), &tag).await?;
    Ok(Json(TagChange { documents }))
}

/// Start a scan: pages are added one photo at a time, then saved as one PDF document.
#[utoipa::path(post, path = "/scans", tag = "documents", responses((status = 201, body = Scan)))]
async fn create_scan(State(s): State<AppState>, a: Auth) -> Result<(StatusCode, Json<Scan>)> {
    let scan = scans::create(&s.db, &s.storage, &a.viewer()).await?;
    Ok((StatusCode::CREATED, Json(scan)))
}

#[utoipa::path(get, path = "/scans/{id}", tag = "documents", responses((status = 200, body = Scan)))]
async fn get_scan(State(s): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> Result<Json<Scan>> {
    Ok(Json(scans::get(&s.db, &a.viewer(), id).await?))
}

/// Throw a scan away with its photos.
#[utoipa::path(delete, path = "/scans/{id}", tag = "documents", responses((status = 204)))]
async fn delete_scan(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    scans::delete(&s.db, &s.storage, &a.viewer(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A photo for a scan.
#[derive(ToSchema)]
#[allow(dead_code)]
struct ScanPhotoForm {
    #[schema(value_type = String, format = Binary)]
    file: Vec<u8>,
}

/// Add a photo as the scan's last page. The page outline is found in it.
#[utoipa::path(post, path = "/scans/{id}/pages", tag = "documents",
    request_body(content = ScanPhotoForm, content_type = "multipart/form-data"),
    responses((status = 201, body = ScanPage)))]
async fn add_scan_page(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    form: Multipart,
) -> Result<(StatusCode, Json<ScanPage>)> {
    let up = crate::routes::upload::read(form, s.config.max_upload_bytes).await?;
    let page = scans::add_page(&s.db, &s.storage, &a.viewer(), id, up.bytes, up.mime).await?;
    Ok((StatusCode::CREATED, Json(page)))
}

/// Move a page's corners, turn it, change its colour mode or its position.
#[utoipa::path(patch, path = "/scans/{id}/pages/{page_id}", tag = "documents",
    request_body = UpdateScanPage, responses((status = 200, body = ScanPage)))]
async fn update_scan_page(
    State(s): State<AppState>,
    a: Auth,
    Path((id, page_id)): Path<(Uuid, Uuid)>,
    Json(input): Json<UpdateScanPage>,
) -> Result<Json<ScanPage>> {
    Ok(Json(
        scans::update_page(&s.db, &a.viewer(), id, page_id, input).await?,
    ))
}

#[utoipa::path(delete, path = "/scans/{id}/pages/{page_id}", tag = "documents",
    responses((status = 204)))]
async fn delete_scan_page(
    State(s): State<AppState>,
    a: Auth,
    Path((id, page_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode> {
    scans::delete_page(&s.db, &s.storage, &a.viewer(), id, page_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct PageImageParams {
    /// `preview` (the finished page, default) or `photo` (the upright photo).
    #[param(inline)]
    kind: Option<PageImage>,
}

/// A page's photo or the preview of the finished page, as JPEG.
#[utoipa::path(get, path = "/scans/{id}/pages/{page_id}/image", tag = "documents",
    params(PageImageParams),
    responses((status = 200, description = "JPEG", content_type = "image/jpeg")))]
async fn scan_page_image(
    State(s): State<AppState>,
    a: Auth,
    Path((id, page_id)): Path<(Uuid, Uuid)>,
    Query(p): Query<PageImageParams>,
) -> Result<Response> {
    let which = p.kind.unwrap_or_default();
    let bytes = scans::image(&s.db, &s.storage, &a.viewer(), id, page_id, which).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            // A page's settings change its version, which the client puts in the URL.
            (header::CACHE_CONTROL, "private, max-age=86400"),
        ],
        bytes,
    )
        .into_response())
}

/// Save the pages as one PDF document; the scan is closed.
#[utoipa::path(post, path = "/scans/{id}/finish", tag = "documents", request_body = FinishScan,
    responses((status = 201, body = Document)))]
async fn finish_scan(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<FinishScan>,
) -> Result<(StatusCode, Json<Document>)> {
    let doc = scans::finish(&s.db, &s.storage, &a.viewer(), id, input).await?;
    Ok((StatusCode::CREATED, Json(doc)))
}

/// The household's Documents settings.
#[utoipa::path(get, path = "/documents/settings", tag = "documents",
    responses((status = 200, body = DocumentSettings)))]
async fn get_document_settings(
    State(s): State<AppState>,
    a: Auth,
) -> Result<Json<DocumentSettings>> {
    Ok(Json(doc_settings::get(&s.db, a.household_id).await?))
}

/// Change the household's Documents settings (owner and admins).
#[utoipa::path(put, path = "/documents/settings", tag = "documents", request_body = DocumentSettings,
    responses((status = 200, body = DocumentSettings)))]
async fn set_document_settings(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<DocumentSettings>,
) -> Result<Json<DocumentSettings>> {
    a.require(Role::Admin)?;
    doc_settings::set(&s.db, a.household_id, &input).await?;
    Ok(Json(doc_settings::get(&s.db, a.household_id).await?))
}

/// The member's own Documents preferences.
#[utoipa::path(get, path = "/documents/preferences", tag = "documents",
    responses((status = 200, body = DocumentPreferences)))]
async fn get_document_preferences(
    State(s): State<AppState>,
    a: Auth,
) -> Result<Json<DocumentPreferences>> {
    Ok(Json(
        doc_settings::preferences(&s.db, a.household_id, a.user_id).await?,
    ))
}

#[utoipa::path(put, path = "/documents/preferences", tag = "documents",
    request_body = DocumentPreferences, responses((status = 200, body = DocumentPreferences)))]
async fn set_document_preferences(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<DocumentPreferences>,
) -> Result<Json<DocumentPreferences>> {
    doc_settings::set_preferences(&s.db, a.household_id, a.user_id, &input).await?;
    Ok(Json(
        doc_settings::preferences(&s.db, a.household_id, a.user_id).await?,
    ))
}

/// Undo an automatic filing: the document leaves its folder and stays where it is from then on.
#[utoipa::path(post, path = "/documents/{id}/unfile", tag = "documents",
    responses((status = 200, body = Document), (status = 409, description = "Not filed automatically")))]
async fn unfile_document(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Document>> {
    Ok(Json(documents::unfile(&s.db, &a.viewer(), id).await?))
}

#[derive(serde::Serialize, ToSchema)]
struct Organized {
    /// Documents that went into a folder.
    moved: u64,
}

/// File the documents the member can see that aren't in a folder yet, by the household's rules.
#[utoipa::path(post, path = "/documents/organize", tag = "documents",
    responses((status = 200, body = Organized)))]
async fn organize_documents(State(s): State<AppState>, a: Auth) -> Result<Json<Organized>> {
    let moved = documents::organize(&s.db, &a.viewer()).await?;
    Ok(Json(Organized { moved }))
}

/// What a document gave in other apps, and what it could still give (for the apps that are on).
#[utoipa::path(get, path = "/documents/{id}/entries", tag = "documents",
    responses((status = 200, body = DocumentEntries)))]
async fn list_entries(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<DocumentEntries>> {
    Ok(Json(entries::list(&s.db, &a.viewer(), id).await?))
}

/// Make an entry in another app from a document: a bill, an expense (or attach the receipt to a
/// transaction), a subscription or an appointment.
#[utoipa::path(post, path = "/documents/{id}/entries", tag = "documents", request_body = Entry,
    responses((status = 201, body = Link), (status = 409, description = "That app is turned off")))]
async fn create_entry(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(entry): Json<Entry>,
) -> Result<(StatusCode, Json<Link>)> {
    let link = entries::create(&s.db, &a.viewer(), id, entry).await?;
    Ok((StatusCode::CREATED, Json(link)))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct DismissParams {
    /// The suggestion (e.g. `event:1`); every suggestion of the kind when absent.
    key: Option<String>,
}

/// Stop suggesting an entry for the document: one suggestion, or this whole kind of entry.
#[utoipa::path(post, path = "/documents/{id}/entries/{target}/dismiss", tag = "documents",
    params(("target" = Target, Path,), DismissParams), responses((status = 204)))]
async fn dismiss_entry(
    State(s): State<AppState>,
    a: Auth,
    Path((id, target)): Path<(Uuid, Target)>,
    Query(q): Query<DismissParams>,
) -> Result<StatusCode> {
    entries::dismiss(&s.db, &a.viewer(), id, target, q.key.as_deref()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Unlink an entry from its document; the entry stays.
#[utoipa::path(delete, path = "/documents/{id}/entries/{target}/{entry_id}", tag = "documents",
    params(("target" = Target, Path,)), responses((status = 204)))]
async fn unlink_entry(
    State(s): State<AppState>,
    a: Auth,
    Path((id, target, entry_id)): Path<(Uuid, Target, Uuid)>,
) -> Result<StatusCode> {
    entries::unlink(&s.db, &a.viewer(), id, target, entry_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The document an entry (a bill, a transaction, a subscription, an event) comes from.
#[utoipa::path(get, path = "/documents/sources/{target}/{entry_id}", tag = "documents",
    params(("target" = Target, Path,)),
    responses((status = 200, body = Document), (status = 404, description = "No source document the member can see")))]
async fn entry_source(
    State(s): State<AppState>,
    a: Auth,
    Path((target, entry_id)): Path<(Target, Uuid)>,
) -> Result<Json<Document>> {
    Ok(Json(
        entries::source(&s.db, &a.viewer(), target, entry_id).await?,
    ))
}

/// The languages a document was translated to, and whether the member can ask for others.
#[utoipa::path(get, path = "/documents/{id}/translations", tag = "documents",
    responses((status = 200, body = DocumentTranslations)))]
async fn list_translations(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<DocumentTranslations>> {
    Ok(Json(
        translations::list(&s.db, &s.config.ai, &s.models, &a.viewer(), id).await?,
    ))
}

/// Translate a document's text. The translation is made in the background; when there is one
/// already, it comes back as it is.
#[utoipa::path(post, path = "/documents/{id}/translations", tag = "documents",
    request_body = TranslateDocument,
    responses((status = 200, body = Translation), (status = 409, description = "Translation isn't set up, the member's limit is reached, or the document has no text")))]
async fn translate_document(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(input): Json<TranslateDocument>,
) -> Result<Json<Translation>> {
    Ok(Json(
        translations::translate(&s.db, &s.config.ai, &s.models, &a.viewer(), id, input).await?,
    ))
}

/// A translation, with the text translated so far.
#[utoipa::path(get, path = "/documents/{id}/translations/{lang}", tag = "documents",
    responses((status = 200, body = Translation)))]
async fn get_translation(
    State(s): State<AppState>,
    a: Auth,
    Path((id, lang)): Path<(Uuid, String)>,
) -> Result<Json<Translation>> {
    Ok(Json(
        translations::get(&s.db, &a.viewer(), id, &lang).await?,
    ))
}

#[utoipa::path(delete, path = "/documents/{id}/translations/{lang}", tag = "documents",
    responses((status = 204)))]
async fn delete_translation(
    State(s): State<AppState>,
    a: Auth,
    Path((id, lang)): Path<(Uuid, String)>,
) -> Result<StatusCode> {
    translations::delete(&s.db, &a.viewer(), id, &lang).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Replace the content of a file; what it was becomes an earlier version. 409 (`changed`) when it
/// has another content than the one the change started from.
#[utoipa::path(put, path = "/documents/{id}/file", tag = "documents",
    request_body(content = ContentForm, content_type = "multipart/form-data"),
    responses((status = 200, body = Saved), (status = 403), (status = 404), (status = 409)))]
async fn document_save(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    form: Multipart,
) -> Result<Json<Saved>> {
    let saved = save_content(&s, &a.viewer(), FileTarget::Document(id), form).await?;
    Ok(Json(saved))
}

/// Edit the picture of a document, in place or as another document.
#[utoipa::path(post, path = "/documents/{id}/picture", tag = "documents",
    request_body = PictureEdit,
    responses((status = 200, body = Option<Saved>), (status = 400), (status = 403),
        (status = 404), (status = 409)))]
async fn document_picture(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
    Json(p): Json<PictureEdit>,
) -> Result<Json<Option<Saved>>> {
    let done = edit_picture(&s, &a.viewer(), FileTarget::Document(id), p).await?;
    Ok(Json(done))
}

/// The current content of a file and its earlier versions.
#[utoipa::path(get, path = "/documents/{id}/versions", tag = "documents",
    responses((status = 200, body = FileVersions), (status = 403), (status = 404)))]
async fn document_versions(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<FileVersions>> {
    let v = a.viewer();
    Ok(Json(
        files_edit::versions(&s.db, &v, FileTarget::Document(id)).await?,
    ))
}

/// The content of an earlier version.
#[utoipa::path(get, path = "/documents/{id}/versions/{version}/content", tag = "documents",
    responses((status = 200, description = "File bytes", content_type = "application/octet-stream"),
        (status = 404)))]
async fn document_version_content(
    State(s): State<AppState>,
    a: Auth,
    Path((id, version)): Path<(Uuid, Uuid)>,
) -> Result<Response> {
    let v = a.viewer();
    let f = files_edit::version_content(&s.db, &s.storage, &v, FileTarget::Document(id), version)
        .await?;
    Ok(file_response(f, false))
}

/// Put an earlier version back; the current content becomes a version.
#[utoipa::path(post, path = "/documents/{id}/versions/{version}/restore", tag = "documents",
    responses((status = 200, body = Saved), (status = 403), (status = 404)))]
async fn document_version_restore(
    State(s): State<AppState>,
    a: Auth,
    Path((id, version)): Path<(Uuid, Uuid)>,
) -> Result<Json<Saved>> {
    let v = a.viewer();
    let saved =
        files_edit::restore(&s.db, &s.storage, &v, FileTarget::Document(id), version).await?;
    Ok(Json(saved))
}
