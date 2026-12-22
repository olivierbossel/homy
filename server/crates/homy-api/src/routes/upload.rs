//! Shared multipart parsing for file uploads.

use axum::extract::Multipart;
use bytes::{Bytes, BytesMut};
use homy_core::{Error, Result};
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
