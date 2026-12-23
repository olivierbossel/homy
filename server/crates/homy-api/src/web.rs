//! The web app built into the binary (feature `embed-web`): static files, and `index.html` for
//! client-side routes. `HOMY_WEB_DIR`, when set, is served instead.

use axum::{
    body::Body,
    http::{HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};

#[derive(rust_embed::Embed)]
#[folder = "../../../apps/homy/dist"]
struct Assets;

pub fn available() -> bool {
    Assets::get("index.html").is_some()
}

pub async fn serve(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let file = if path.is_empty() {
        None
    } else {
        Assets::get(path).map(|f| (path, f))
    };
    let (path, file) = match file {
        Some(found) => found,
        None => match Assets::get("index.html") {
            Some(f) => ("index.html", f),
            None => return StatusCode::NOT_FOUND.into_response(),
        },
    };
    let mime = mime_type(path, file.metadata.mimetype());
    let mut res = Response::new(Body::from(file.data.into_owned()));
    if let Ok(v) = HeaderValue::from_str(&mime) {
        res.headers_mut().insert(header::CONTENT_TYPE, v);
    }
    let etag = format!("\"{}\"", hex(&file.metadata.sha256_hash()[..16]));
    if let Ok(v) = HeaderValue::from_str(&etag) {
        res.headers_mut().insert(header::ETAG, v);
    }
    res
}

/// The same types `ServeDir` gives (JavaScript as `text/javascript`, so it is cached as an
/// immutable asset).
fn mime_type(path: &str, guessed: &str) -> String {
    if path.ends_with(".js") || path.ends_with(".mjs") {
        return "text/javascript".into();
    }
    if guessed.starts_with("text/") && !guessed.contains("charset") {
        return format!("{guessed}; charset=utf-8");
    }
    guessed.to_string()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
