//! Shared multipart parsing for file uploads.

use axum::extract::Multipart;
use bytes::{Bytes, BytesMut};
use homy_core::{
    Error, Result,
    files_edit::{self, Saved},
};
use std::collections::HashMap;

pub struct Upload {
    pub filename: String,
    pub mime: Option<String>,
    pub bytes: Bytes,
    /// Other text fields of the form.
    pub fields: HashMap<String, String>,
}

impl Upload {
    pub fn field(&self, name: &str) -> Option<String> {
        self.fields
            .get(name)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    }
}

/// An upload that replaces the content of a file. `base` is the file it started from; the name and
/// type stay those of the file.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct ContentForm {
    #[schema(value_type = String, format = Binary)]
    pub file: String,
    pub base: Option<uuid::Uuid>,
}

/// Read a [`ContentForm`] and save it over the file of `target`.
pub async fn save_content(
    s: &crate::state::AppState,
    v: &homy_core::spaces::Viewer,
    target: files_edit::Target,
    form: Multipart,
) -> Result<Saved> {
    let up = read(form, s.config.max_upload_bytes).await?;
    let base = up
        .field("base")
        .map(|b| b.parse().map_err(|_| Error::validation("invalid base")))
        .transpose()?;
    let (filename, mime) = files_edit::name_of(&s.db, v, target).await?;
    files_edit::save(
        &s.db,
        &s.storage,
        v,
        target,
        files_edit::Save {
            base,
            filename,
            mime,
            bytes: up.bytes,
            autosave: false,
        },
    )
    .await
}

/// An edit of a picture. Without `copy_as` it replaces the picture, which becomes a version.
#[derive(serde::Deserialize, utoipa::ToSchema)]
pub struct PictureEdit {
    /// The file the edit was made on: 409 (`changed`) when the item has another one now.
    pub base: Option<uuid::Uuid>,
    /// Leave the picture as it is, and make another one with this name beside it.
    pub copy_as: Option<String>,
    pub edit: homy_core::image_edit::ImageEdit,
}

/// Apply a [`PictureEdit`] to a photo or a document. Returns `None` when it made a copy.
pub async fn edit_picture(
    s: &crate::state::AppState,
    v: &homy_core::spaces::Viewer,
    target: files_edit::Target,
    p: PictureEdit,
) -> Result<Option<Saved>> {
    use homy_core::image_edit;
    match p.copy_as {
        Some(name) => {
            image_edit::copy(&s.db, &s.storage, v, target, &name, p.edit).await?;
            Ok(None)
        }
        None => image_edit::save(&s.db, &s.storage, v, target, p.base, p.edit)
            .await
            .map(Some),
    }
}

fn invalid(e: impl std::fmt::Display) -> Error {
    Error::validation(format!("invalid form: {e}"))
}

/// Read a form with one `file` field (at most `max` bytes) and any number of text fields.
pub async fn read(mut form: Multipart, max: usize) -> Result<Upload> {
    let mut file: Option<(String, Option<String>, Bytes)> = None;
    let mut fields = HashMap::new();
    while let Some(mut field) = form.next_field().await.map_err(invalid)? {
        let name = field.name().unwrap_or_default().to_string();
        if name == "file" {
            let filename = field.file_name().unwrap_or("file").to_string();
            let mime = field.content_type().map(str::to_string);
            let mut buf = BytesMut::new();
            while let Some(chunk) = field.chunk().await.map_err(invalid)? {
                if buf.len() + chunk.len() > max {
                    return Err(Error::validation(format!(
                        "file is larger than {} MB",
                        max / 1024 / 1024
                    )));
                }
                buf.extend_from_slice(&chunk);
            }
            file = Some((filename, mime, buf.freeze()));
        } else {
            fields.insert(name, field.text().await.map_err(invalid)?);
        }
    }
    let (filename, mime, bytes) = file.ok_or_else(|| Error::validation("missing file"))?;
    Ok(Upload {
        filename,
        mime,
        bytes,
        fields,
    })
}
