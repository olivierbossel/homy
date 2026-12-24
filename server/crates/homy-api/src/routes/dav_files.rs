//! WebDAV (RFC 4918, class 1 and 2) for Files at `/dav/files/`, so Finder, Windows Explorer and
//! file managers mount the household's files as a drive. Paths are Files paths
//! (`/dav/files/shared/Files/Plans/a.txt`); every change goes through `files_ops`, so it does
//! what the same change does in the app (a file put in an album becomes a photo, a delete goes to
//! the Trash) and is refused where the app refuses it. Clients sign in with HTTP Basic: the
//! member's email and an app password. Locks are advisory: LOCK answers a token, UNLOCK forgets it.

use crate::state::AppState;
use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use bytes::Bytes;
use homy_core::{
    Error, files,
    files_ops::{self, Conflict, Ctx},
    files_view::{self, Index},
    members::Profile,
    spaces::Viewer,
};
use uuid::Uuid;

const PREFIX: &str = "/dav/files";
const ALLOW: &str =
    "OPTIONS, GET, HEAD, PUT, DELETE, PROPFIND, PROPPATCH, MKCOL, COPY, MOVE, LOCK, UNLOCK";

fn status(code: StatusCode, text: &str) -> Response {
    (
        code,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        text.to_string(),
    )
        .into_response()
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(
            header::WWW_AUTHENTICATE,
            "Basic realm=\"Homy Files\", charset=\"UTF-8\"",
        )],
        "sign in with your email and an app password from Homy (Files → Connect a computer)",
    )
        .into_response()
}

fn error(e: Error) -> Response {
    match e {
        Error::Unauthorized(_) => unauthorized(),
        Error::NotFound(m) => status(StatusCode::NOT_FOUND, &m),
        // Refusals (a photo can't be renamed, nothing can go here…) are forbidden for clients.
        Error::Forbidden(m) | Error::Validation(m) => status(StatusCode::FORBIDDEN, &m),
        Error::Conflict(m) => status(StatusCode::CONFLICT, &m),
        other => {
            tracing::error!("dav files: {other}");
            status(StatusCode::INTERNAL_SERVER_ERROR, "something went wrong")
        }
    }
}

fn basic(headers: &HeaderMap) -> Option<(String, String)> {
    let v = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let b = v
        .strip_prefix("Basic ")
        .or_else(|| v.strip_prefix("basic "))?;
    let raw = String::from_utf8(B64.decode(b.trim()).ok()?).ok()?;
    let (user, pass) = raw.split_once(':')?;
    Some((user.to_string(), pass.to_string()))
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(h) = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(h);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|c| match c {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (c as char).to_string()
            }
            _ => format!("%{c:02X}"),
        })
        .collect()
}

/// The Files path a request path or `Destination` names: its segments, decoded. `None` when it
/// isn't under `/dav/files`, or holds `.`/`..`.
fn files_path(href: &str) -> Option<Vec<String>> {
    let h = href.trim();
    let p = match h.find("://") {
        Some(i) => &h[h[i + 3..].find('/').map(|j| i + 3 + j)?..],
        None => h,
    };
    let p = p.split(['?', '#']).next().unwrap_or("");
    let rest = p.strip_prefix(PREFIX)?;
    if !(rest.is_empty() || rest.starts_with('/')) {
        return None;
    }
    let segs: Vec<String> = rest
        .split('/')
        .filter(|s| !s.is_empty())
        .map(decode)
        .collect();
    if segs
        .iter()
        .any(|s| s == "." || s == ".." || s.contains('/'))
    {
        return None;
    }
    Some(segs)
}

fn href(path: &[String], folder: bool) -> String {
    let mut h = String::from(PREFIX);
    for s in path {
        h.push('/');
        h.push_str(&encode(s));
    }
    if folder {
        h.push('/');
    }
    h
}

/// Files that desktops write next to everything (Finder's `._x` and `.DS_Store`, Windows'
/// `Thumbs.db`): accepted and forgotten, never stored.
fn junk(name: &str) -> bool {
    name.starts_with("._")
        || name == ".DS_Store"
        || name.eq_ignore_ascii_case("Thumbs.db")
        || name.eq_ignore_ascii_case("desktop.ini")
}

/// Every `/dav/files` request.
pub async fn handle(
    State(s): State<AppState>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if method == Method::OPTIONS {
        return (
            StatusCode::OK,
            [("DAV", "1, 2"), ("Allow", ALLOW), ("MS-Author-Via", "DAV")],
        )
            .into_response();
    }
    let Some((email, password)) = basic(&headers) else {
        return unauthorized();
    };
    let ctx = match homy_core::auth::authenticate_dav(&s.db, &email, &password).await {
        Ok(c) => c,
        Err(e) => return error(e),
    };
    if ctx.policy.profile == Profile::Guest {
        return status(StatusCode::FORBIDDEN, "guests cannot use Files");
    }
    let Some(path) = files_path(uri.path()) else {
        return status(StatusCode::NOT_FOUND, "not found");
    };
    let viewer = Viewer::of(&ctx);
    let c = Ctx {
        db: &s.db,
        storage: &s.storage,
        viewer: &viewer,
        apps: ctx.apps,
    };
    let req = Req {
        s: &s,
        c,
        headers: &headers,
    };
    let r = match method.as_str() {
        "PROPFIND" => req.propfind(&path).await,
        "PROPPATCH" => req.proppatch(&path).await,
        "GET" | "HEAD" => req.get(&path, method == Method::HEAD).await,
        "PUT" => req.put(&path, body).await,
        "MKCOL" => req.mkcol(&path).await,
        "DELETE" => req.delete(&path).await,
        "COPY" => req.transfer(&path, true).await,
        "MOVE" => req.transfer(&path, false).await,
        "LOCK" => Ok(req.lock(&path, uri.path())),
        "UNLOCK" => Ok(StatusCode::NO_CONTENT.into_response()),
        _ => Ok(status(StatusCode::METHOD_NOT_ALLOWED, "method not allowed")),
    };
    r.unwrap_or_else(error)
}

struct Req<'a> {
    s: &'a AppState,
    c: Ctx<'a>,
    headers: &'a HeaderMap,
}

/// What a path is in the index.
enum Found<'a> {
    Folder(&'a [String]),
    File(&'a files_view::Entry),
}

fn find<'a>(idx: &'a Index, path: &'a [String]) -> Option<Found<'a>> {
    if path.is_empty() || idx.folder(path).is_some() {
        return Some(Found::Folder(path));
    }
    idx.file(path).filter(|e| !e.companion).map(Found::File)
}

fn http_date(t: chrono::DateTime<chrono::Utc>) -> String {
    t.format("%a, %d %b %Y %H:%M:%S GMT").to_string()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn etag(e: &files_view::Entry) -> String {
    format!("\"{}-{}\"", e.file_id.simple(), e.size)
}

const LOCKS: &str = "<D:supportedlock><D:lockentry><D:lockscope><D:exclusive/></D:lockscope>\
     <D:locktype><D:write/></D:locktype></D:lockentry></D:supportedlock><D:lockdiscovery/>";

fn folder_response(path: &[String], name: &str, modified: Option<String>) -> String {
    format!(
        "<D:response><D:href>{}</D:href><D:propstat><D:prop>\
         <D:displayname>{}</D:displayname><D:resourcetype><D:collection/></D:resourcetype>\
         {}{LOCKS}</D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>",
        esc(&href(path, true)),
        esc(name),
        modified
            .map(|m| format!("<D:getlastmodified>{m}</D:getlastmodified>"))
            .unwrap_or_default(),
    )
}

fn file_response(e: &files_view::Entry) -> String {
    format!(
        "<D:response><D:href>{}</D:href><D:propstat><D:prop>\
         <D:displayname>{}</D:displayname><D:resourcetype/>\
         <D:getcontentlength>{}</D:getcontentlength><D:getcontenttype>{}</D:getcontenttype>\
         <D:getlastmodified>{}</D:getlastmodified><D:creationdate>{}</D:creationdate>\
         <D:getetag>{}</D:getetag>{LOCKS}</D:prop><D:status>HTTP/1.1 200 OK</D:status>\
         </D:propstat></D:response>",
        esc(&href(&e.path, false)),
        esc(e.name()),
        e.size,
        esc(&e.mime),
        http_date(e.modified_at),
        e.created_at.to_rfc3339(),
        esc(&etag(e)),
    )
}

fn multistatus(responses: Vec<String>) -> Response {
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:multistatus xmlns:D=\"DAV:\">{}</D:multistatus>",
        responses.concat()
    );
    (
        StatusCode::MULTI_STATUS,
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        body,
    )
        .into_response()
}

impl Req<'_> {
    async fn index(&self) -> Result<Index, Error> {
        files_view::index(self.c.db, self.c.viewer, self.c.apps).await
    }

    fn joined(path: &[String]) -> String {
        path.join("/")
    }

    async fn propfind(&self, path: &[String]) -> Result<Response, Error> {
        let idx = self.index().await?;
        // `infinity` is answered as 1: a client walks down itself.
        let depth = self
            .headers
            .get("depth")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("1");
        let mut out = Vec::new();
        match find(&idx, path).ok_or_else(|| Error::not_found("file"))? {
            Found::File(e) => out.push(file_response(e)),
            Found::Folder(p) => {
                let folder_modified = |p: &[String]| {
                    idx.folder(p)
                        .map(|f| idx.tree_folder(f))
                        .and_then(|t| t.modified_at)
                        .map(http_date)
                };
                out.push(folder_response(
                    p,
                    p.last().map(String::as_str).unwrap_or("Homy"),
                    folder_modified(p),
                ));
                if depth != "0" {
                    // In the app's order: spaces, then Photos, Documents, Files, Inbox…
                    for t in idx.tree(p)?.folders {
                        let mut fp = p.to_vec();
                        fp.push(t.name.clone());
                        let modified = t.modified_at.map(http_date);
                        out.push(folder_response(&fp, &t.name, modified));
                    }
                    for e in idx
                        .entries
                        .iter()
                        .filter(|e| e.folder() == p && !e.companion)
                    {
                        out.push(file_response(e));
                    }
                }
            }
        }
        Ok(multistatus(out))
    }

    /// Clients set times and attributes; Homy keeps its own, and says yes.
    async fn proppatch(&self, path: &[String]) -> Result<Response, Error> {
        let idx = self.index().await?;
        let folder = match find(&idx, path).ok_or_else(|| Error::not_found("file"))? {
            Found::Folder(_) => true,
            Found::File(_) => false,
        };
        Ok(multistatus(vec![format!(
            "<D:response><D:href>{}</D:href><D:propstat><D:prop/>\
             <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>",
            esc(&href(path, folder))
        )]))
    }

    async fn get(&self, path: &[String], head: bool) -> Result<Response, Error> {
        let idx = self.index().await?;
        match find(&idx, path).ok_or_else(|| Error::not_found("file"))? {
            Found::Folder(p) => {
                // A browser opening a folder: a plain list.
                let mut text = String::new();
                for f in idx.children(p) {
                    text.push_str(&format!("{}/\n", f.name()));
                }
                for e in idx
                    .entries
                    .iter()
                    .filter(|e| e.folder() == p && !e.companion)
                {
                    text.push_str(&format!("{}\n", e.name()));
                }
                Ok(status(StatusCode::OK, &text))
            }
            Found::File(e) => {
                let headers = [
                    (header::CONTENT_TYPE, e.mime.clone()),
                    (header::ETAG, etag(e)),
                    (header::LAST_MODIFIED, http_date(e.modified_at)),
                    (header::CONTENT_LENGTH, e.size.to_string()),
                ];
                if head {
                    return Ok((StatusCode::OK, headers).into_response());
                }
                let f = files::content(
                    self.c.db,
                    self.c.storage,
                    self.c.viewer.household_id,
                    e.file_id,
                )
                .await?;
                let mut headers = headers;
                headers[3].1 = f.bytes.len().to_string();
                Ok((StatusCode::OK, headers, f.bytes).into_response())
            }
        }
    }

    async fn put(&self, path: &[String], body: Body) -> Result<Response, Error> {
        let Some((name, parent)) = path.split_last() else {
            return Err(Error::Forbidden("Put files in a folder.".into()));
        };
        let bytes: Bytes = axum::body::to_bytes(body, self.s.config.max_upload_bytes)
            .await
            .map_err(|_| Error::validation("That file is too large."))?;
        if junk(name) {
            return Ok(StatusCode::CREATED.into_response());
        }
        let mime = self
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .filter(|m| !m.is_empty() && *m != "application/octet-stream")
            .map(String::from);
        let full = Self::joined(path);
        if files_ops::overwrite(&self.c, &full, mime.as_deref(), bytes.clone()).await? {
            return Ok(StatusCode::NO_CONTENT.into_response());
        }
        files_ops::upload(
            &self.c,
            &Self::joined(parent),
            name,
            mime.as_deref(),
            bytes,
            Conflict::Ask,
        )
        .await?;
        Ok(StatusCode::CREATED.into_response())
    }

    async fn mkcol(&self, path: &[String]) -> Result<Response, Error> {
        let Some((name, parent)) = path.split_last() else {
            return Err(Error::Conflict("That folder is already there.".into()));
        };
        let idx = self.index().await?;
        if find(&idx, path).is_some() {
            return Ok(status(StatusCode::METHOD_NOT_ALLOWED, "already there"));
        }
        if !parent.is_empty() && idx.folder(parent).is_none() {
            return Err(Error::Conflict("Its folder isn't there.".into()));
        }
        files_ops::mkdir(&self.c, &Self::joined(parent), name).await?;
        Ok(StatusCode::CREATED.into_response())
    }

    async fn delete(&self, path: &[String]) -> Result<Response, Error> {
        if path.last().is_some_and(|n| junk(n)) {
            return Ok(StatusCode::NO_CONTENT.into_response());
        }
        let idx = self.index().await?;
        if find(&idx, path).is_none() {
            return Err(Error::not_found("file"));
        }
        files_ops::delete(&self.c, &[Self::joined(path)]).await?;
        Ok(StatusCode::NO_CONTENT.into_response())
    }

    /// COPY and MOVE to `Destination`; `Overwrite: F` keeps what is there.
    async fn transfer(&self, path: &[String], copy: bool) -> Result<Response, Error> {
        let dest = self
            .headers
            .get("destination")
            .and_then(|v| v.to_str().ok())
            .and_then(files_path)
            .ok_or_else(|| Error::validation("A destination in Files is needed."))?;
        let overwrite = self
            .headers
            .get("overwrite")
            .and_then(|v| v.to_str().ok())
            .is_none_or(|v| !v.trim().eq_ignore_ascii_case("f"));
        let Some((dest_name, dest_parent)) = dest.split_last() else {
            return Err(Error::Forbidden("Nothing can go there.".into()));
        };
        if dest == path {
            return Err(Error::Forbidden("That's the same place.".into()));
        }
        let idx = self.index().await?;
        if find(&idx, path).is_none() {
            return Err(Error::not_found("file"));
        }
        if !dest_parent.is_empty() && idx.folder(dest_parent).is_none() {
            return Err(Error::Conflict(
                "The destination folder isn't there.".into(),
            ));
        }
        let existed = find(&idx, &dest).is_some();
        if existed {
            if !overwrite {
                return Ok(status(StatusCode::PRECONDITION_FAILED, "already there"));
            }
            files_ops::delete(&self.c, &[Self::joined(&dest)]).await?;
        }
        let src_parent = &path[..path.len() - 1];
        let src = Self::joined(path);
        if !copy && src_parent == dest_parent {
            files_ops::rename(&self.c, &src, dest_name).await?;
        } else {
            let out = files_ops::transfer(
                &self.c,
                std::slice::from_ref(&src),
                &Self::joined(dest_parent),
                copy,
                Conflict::Ask,
            )
            .await?;
            if !out.conflicts.is_empty() {
                return Ok(status(StatusCode::PRECONDITION_FAILED, "already there"));
            }
            // It lands under its own name; then it takes the one asked for.
            if let Some(to) = out.done.first().and_then(|d| d.to.clone())
                && to.rsplit('/').next() != Some(dest_name.as_str())
            {
                files_ops::rename(&self.c, &to, dest_name).await?;
            }
        }
        Ok(if existed {
            StatusCode::NO_CONTENT
        } else {
            StatusCode::CREATED
        }
        .into_response())
    }

    /// An advisory lock: a token, so clients that lock before writing (Finder, Office) can.
    fn lock(&self, _path: &[String], uri: &str) -> Response {
        let token = format!("opaquelocktoken:{}", Uuid::new_v4());
        let timeout = self
            .headers
            .get("timeout")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("Second-3600")
            .to_string();
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:prop xmlns:D=\"DAV:\"><D:lockdiscovery>\
             <D:activelock><D:locktype><D:write/></D:locktype><D:lockscope><D:exclusive/></D:lockscope>\
             <D:depth>infinity</D:depth><D:timeout>{}</D:timeout>\
             <D:locktoken><D:href>{token}</D:href></D:locktoken>\
             <D:lockroot><D:href>{}</D:href></D:lockroot></D:activelock></D:lockdiscovery></D:prop>",
            esc(&timeout),
            esc(uri),
        );
        (
            StatusCode::OK,
            [
                (
                    header::CONTENT_TYPE,
                    "application/xml; charset=utf-8".to_string(),
                ),
                (
                    header::HeaderName::from_static("lock-token"),
                    format!("<{token}>"),
                ),
            ],
            body,
        )
            .into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_under_files() {
        assert_eq!(files_path("/dav/files"), Some(vec![]));
        assert_eq!(files_path("/dav/files/"), Some(vec![]));
        assert_eq!(
            files_path("/dav/files/shared/Files/a%20b.txt"),
            Some(vec!["shared".into(), "Files".into(), "a b.txt".into()])
        );
        assert_eq!(
            files_path("https://h.example/dav/files/shared/x?y"),
            Some(vec!["shared".into(), "x".into()])
        );
        assert_eq!(files_path("/dav/files/shared/../x"), None);
        assert_eq!(files_path("/dav/files/a%2Fb"), None);
        assert_eq!(files_path("/dav/filesx"), None);
        assert_eq!(files_path("/dav/calendars/"), None);
    }

    #[test]
    fn hrefs_round_trip() {
        let p = vec!["shared".to_string(), "Été & co".to_string()];
        assert_eq!(files_path(&href(&p, true)), Some(p.clone()));
        assert!(href(&p, true).ends_with('/'));
    }

    #[test]
    fn desktop_junk() {
        assert!(junk("._photo.jpg"));
        assert!(junk(".DS_Store"));
        assert!(!junk(".env"));
    }
}
