use crate::{extract::Auth, state::AppState};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Multipart, Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use bytes::BytesMut;
use homy_core::{
    Error, Result,
    documents::{
        self, Document, DocumentDetail, DocumentPage, DocumentQuery, Folder, NewDocument,
        NewFolder, TagCount, UpdateDocument, UpdateFolder,
    },
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn router() -> OpenApiRouter<AppState> {
    let upload = OpenApiRouter::new()
        .routes(routes!(upload_document))
        // The handler enforces `HOMY_MAX_UPLOAD_MB` itself.
        .layer(DefaultBodyLimit::disable());
    OpenApiRouter::new()
        .merge(upload)
        .routes(routes!(list_documents))
        .routes(routes!(get_document, update_document, delete_document))
        .routes(routes!(download_file))
        .routes(routes!(list_tags))
        .routes(routes!(list_folders, create_folder))
        .routes(routes!(update_folder, delete_folder))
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
}

async fn text(field: axum::extract::multipart::Field<'_>) -> Result<String> {
    field
        .text()
        .await
        .map_err(|e| Error::validation(format!("invalid form: {e}")))
}

/// Upload a file as a new document. Indexing runs in the background.
#[utoipa::path(post, path = "/documents", tag = "documents",
    request_body(content = UploadForm, content_type = "multipart/form-data"),
    responses((status = 201, body = Document)))]
async fn upload_document(
    State(s): State<AppState>,
    a: Auth,
    mut form: Multipart,
) -> Result<(StatusCode, Json<Document>)> {
    let max = s.config.max_upload_bytes;
    let mut input = NewDocument::default();
    let mut got_file = false;
    while let Some(mut field) = form
        .next_field()
        .await
        .map_err(|e| Error::validation(format!("invalid form: {e}")))?
    {
        match field.name().unwrap_or_default() {
            "file" => {
                input.filename = field.file_name().unwrap_or("file").to_string();
                input.mime = field.content_type().map(str::to_string);
                let mut buf = BytesMut::new();
                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|e| Error::validation(format!("upload interrupted: {e}")))?
                {
                    if buf.len() + chunk.len() > max {
                        return Err(Error::validation(format!(
                            "file is larger than {} MB",
                            max / 1024 / 1024
                        )));
                    }
                    buf.extend_from_slice(&chunk);
                }
                input.bytes = buf.freeze();
                got_file = true;
            }
            "title" => input.title = Some(text(field).await?),
            "kind" => input.kind = Some(text(field).await?).filter(|k| !k.is_empty()),
            "tags" => input.tags = text(field).await?.split(',').map(str::to_string).collect(),
            "folder_id" => {
                let v = text(field).await?;
                if !v.is_empty() {
                    input.folder_id = Some(
                        v.parse()
                            .map_err(|_| Error::validation("invalid folder_id"))?,
                    );
                }
            }
            _ => {}
        }
    }
    if !got_file {
        return Err(Error::validation("missing file"));
    }
    let doc = documents::upload(&s.db, &s.storage, a.household_id, a.user_id, input).await?;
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
        documents::list(&s.db, a.household_id, q, &s.config.ai).await?,
    ))
}

#[utoipa::path(get, path = "/documents/{id}", tag = "documents",
    responses((status = 200, body = DocumentDetail)))]
async fn get_document(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<DocumentDetail>> {
    Ok(Json(
        documents::get_detail(&s.db, a.household_id, id).await?,
    ))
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
        documents::update(&s.db, a.household_id, id, input).await?,
    ))
}

#[utoipa::path(delete, path = "/documents/{id}", tag = "documents", responses((status = 204)))]
async fn delete_document(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    documents::delete(&s.db, &s.storage, a.household_id, id).await?;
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
    let f = documents::file(&s.db, &s.storage, a.household_id, id).await?;
    let disposition = if p.download.unwrap_or(false) {
        "attachment"
    } else {
        "inline"
    };
    let ascii: String = f
        .filename
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != '"' && c != '\\' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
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
    Ok((
        [
            (header::CONTENT_TYPE, f.mime),
            (
                header::CONTENT_DISPOSITION,
                format!("{disposition}; filename=\"{ascii}\"; filename*=UTF-8''{encoded}"),
            ),
            (header::CACHE_CONTROL, "private, max-age=3600".into()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
        ],
        f.bytes,
    )
        .into_response())
}

/// Tags in use, most used first.
#[utoipa::path(get, path = "/tags", tag = "documents", responses((status = 200, body = Vec<TagCount>)))]
async fn list_tags(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<TagCount>>> {
    Ok(Json(documents::tags(&s.db, a.household_id).await?))
}

#[utoipa::path(get, path = "/folders", tag = "documents", responses((status = 200, body = Vec<Folder>)))]
async fn list_folders(State(s): State<AppState>, a: Auth) -> Result<Json<Vec<Folder>>> {
    Ok(Json(documents::list_folders(&s.db, a.household_id).await?))
}

#[utoipa::path(post, path = "/folders", tag = "documents", request_body = NewFolder,
    responses((status = 201, body = Folder)))]
async fn create_folder(
    State(s): State<AppState>,
    a: Auth,
    Json(input): Json<NewFolder>,
) -> Result<(StatusCode, Json<Folder>)> {
    let f = documents::create_folder(&s.db, a.household_id, input).await?;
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
        documents::update_folder(&s.db, a.household_id, id, input).await?,
    ))
}

/// Delete a folder; its documents and sub-folders move to its parent.
#[utoipa::path(delete, path = "/folders/{id}", tag = "documents", responses((status = 204)))]
async fn delete_folder(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    documents::delete_folder(&s.db, a.household_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
