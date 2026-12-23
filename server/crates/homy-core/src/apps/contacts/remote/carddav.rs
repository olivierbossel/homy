//! A CardDAV client: finds an account's address books, lists and fetches their cards, and writes
//! them. Servers sign in with a password; Google with an OAuth token.

use reqwest::{Method, StatusCode, Url, header};

use super::{RemoteBook, RemoteCard};
use crate::calendar::providers::RemoteError;
use crate::calendar::providers::caldav::status_error;
use crate::calendar::providers::xml::{self, DAV};

pub const CARDDAV: &str = "urn:ietf:params:xml:ns:carddav";

pub enum Auth {
    Basic { username: String, password: String },
    Bearer(String),
}

pub struct Client<'a> {
    pub http: &'a reqwest::Client,
    pub auth: Auth,
    /// New cards are POSTed to the book, which names them (Google); others get a PUT.
    pub post_new: bool,
}

const PROPFIND_DISCOVER: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:carddav">
  <d:prop><d:current-user-principal/><c:addressbook-home-set/><d:resourcetype/>
    <d:displayname/><d:current-user-privilege-set/></d:prop>
</d:propfind>"#;

const PROPFIND_BOOKS: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:">
  <d:prop><d:resourcetype/><d:displayname/><d:current-user-privilege-set/></d:prop>
</d:propfind>"#;

const PROPFIND_ETAGS: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:"><d:prop><d:getetag/><d:resourcetype/></d:prop></d:propfind>"#;

fn multiget(hrefs: &[String]) -> String {
    let mut s = String::from(
        r#"<?xml version="1.0" encoding="utf-8"?><c:addressbook-multiget xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:carddav"><d:prop><d:getetag/><c:address-data/></d:prop>"#,
    );
    for h in hrefs {
        s.push_str("<d:href>");
        s.push_str(&xml::esc(h));
        s.push_str("</d:href>");
    }
    s.push_str("</c:addressbook-multiget>");
    s
}

fn parse_url(url: &str) -> Result<Url, RemoteError> {
    let u = Url::parse(url.trim()).map_err(|_| RemoteError::Other("not a valid address".into()))?;
    if !matches!(u.scheme(), "http" | "https") {
        return Err(RemoteError::Other(
            "the address must start with https://".into(),
        ));
    }
    Ok(u)
}

/// An href from an answer, as an absolute URL.
fn resolve(base: &Url, href: &str) -> Result<String, RemoteError> {
    base.join(href)
        .map(|u| u.to_string())
        .map_err(|_| RemoteError::Other(format!("bad href {href}")))
}

fn last_segment(href: &str) -> String {
    href.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("Contacts")
        .to_string()
}

impl Client<'_> {
    fn request(&self, method: Method, url: &Url) -> reqwest::RequestBuilder {
        let r = self.http.request(method, url.clone());
        match &self.auth {
            Auth::Basic { username, password } => r.basic_auth(username, Some(password)),
            Auth::Bearer(t) => r.bearer_auth(t),
        }
    }

    /// Send, following redirects with the same method (`/.well-known/carddav` answers a 301).
    async fn send(
        &self,
        method: Method,
        url: &Url,
        depth: Option<&str>,
        body: Option<String>,
        extra: &[(&str, &str)],
    ) -> Result<(StatusCode, Url, header::HeaderMap, String), RemoteError> {
        let mut url = url.clone();
        for _ in 0..5 {
            let mut r = self.request(method.clone(), &url);
            if let Some(d) = depth {
                r = r.header("Depth", d);
            }
            for (k, v) in extra {
                r = r.header(*k, *v);
            }
            if let Some(b) = &body {
                let ct = if method == Method::PUT || method == Method::POST {
                    "text/vcard; charset=utf-8"
                } else {
                    "application/xml; charset=utf-8"
                };
                r = r.header(header::CONTENT_TYPE, ct).body(b.clone());
            }
            let resp = r.send().await?;
            let status = resp.status();
            if status.is_redirection()
                && let Some(loc) = resp
                    .headers()
                    .get(header::LOCATION)
                    .and_then(|l| l.to_str().ok())
            {
                url = url
                    .join(loc)
                    .map_err(|_| RemoteError::Other("bad redirect".into()))?;
                continue;
            }
            if status == StatusCode::UNAUTHORIZED {
                return Err(RemoteError::Auth);
            }
            let headers = resp.headers().clone();
            let text = resp.text().await?;
            return Ok((status, url, headers, text));
        }
        Err(RemoteError::Other("too many redirects".into()))
    }

    async fn propfind(
        &self,
        url: &Url,
        depth: &str,
        body: &str,
    ) -> Result<(Url, xml::Node), RemoteError> {
        let (status, url, _, text) = self
            .send(
                Method::from_bytes(b"PROPFIND").expect("method"),
                url,
                Some(depth),
                Some(body.to_string()),
                &[],
            )
            .await?;
        if status != StatusCode::MULTI_STATUS {
            return Err(status_error(status));
        }
        Ok((url, xml::parse(&text).map_err(RemoteError::Other)?))
    }

    /// The address books of the account at `url`: a server, a principal, a home or one book.
    pub async fn discover(&self, url: &str) -> Result<Vec<RemoteBook>, RemoteError> {
        let start = parse_url(url)?;
        let found = match self.propfind(&start, "0", PROPFIND_DISCOVER).await {
            Ok(f) => Some(f),
            Err(RemoteError::Auth) => return Err(RemoteError::Auth),
            Err(_) => None,
        };
        let (base, root) = match found {
            Some(f) => f,
            None => {
                let wk = start
                    .join("/.well-known/carddav")
                    .map_err(|_| RemoteError::Other("bad address".into()))?;
                self.propfind(&wk, "0", PROPFIND_DISCOVER).await?
            }
        };
        let resps = xml::responses(&root);
        let first = resps
            .first()
            .ok_or_else(|| RemoteError::Other("the server answered nothing".into()))?;
        // Already an address book.
        if first
            .prop(DAV, "resourcetype")
            .is_some_and(|t| t.child(CARDDAV, "addressbook").is_some())
        {
            return self.books_at(&base, "0").await;
        }
        let home = match first
            .prop(CARDDAV, "addressbook-home-set")
            .and_then(|h| h.child(DAV, "href"))
        {
            Some(h) => resolve(&base, &h.text())?,
            None => {
                let principal = first
                    .prop(DAV, "current-user-principal")
                    .and_then(|p| p.child(DAV, "href"))
                    .map(|h| h.text())
                    .ok_or_else(|| {
                        RemoteError::Other("no CardDAV account at this address".into())
                    })?;
                let purl = Url::parse(&resolve(&base, &principal)?)
                    .map_err(|_| RemoteError::Other("bad principal".into()))?;
                let (pbase, proot) = self.propfind(&purl, "0", PROPFIND_DISCOVER).await?;
                let href = xml::responses(&proot)
                    .first()
                    .and_then(|r| r.prop(CARDDAV, "addressbook-home-set"))
                    .and_then(|h| h.child(DAV, "href"))
                    .map(|h| h.text())
                    .ok_or_else(|| {
                        RemoteError::Other("no address book home on this account".into())
                    })?;
                resolve(&pbase, &href)?
            }
        };
        let home = Url::parse(&home).map_err(|_| RemoteError::Other("bad home".into()))?;
        self.books_at(&home, "1").await
    }

    async fn books_at(&self, url: &Url, depth: &str) -> Result<Vec<RemoteBook>, RemoteError> {
        let (base, root) = self.propfind(url, depth, PROPFIND_BOOKS).await?;
        let mut out = Vec::new();
        for r in xml::responses(&root) {
            if !r
                .prop(DAV, "resourcetype")
                .is_some_and(|t| t.child(CARDDAV, "addressbook").is_some())
            {
                continue;
            }
            let writable = r.prop(DAV, "current-user-privilege-set").is_none_or(|p| {
                ["write", "write-content", "all"]
                    .iter()
                    .any(|n| p.has(DAV, n))
            });
            let href = resolve(&base, &r.href)?;
            let name = r
                .prop(DAV, "displayname")
                .map(|n| n.text())
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| last_segment(&href));
            out.push(RemoteBook {
                remote_id: href,
                name,
                writable,
            });
        }
        Ok(out)
    }

    /// Every card of a book with its ETag.
    pub async fn list(&self, book: &str) -> Result<Vec<(String, Option<String>)>, RemoteError> {
        let url = parse_url(book)?;
        let (base, root) = self.propfind(&url, "1", PROPFIND_ETAGS).await?;
        let me = url.to_string();
        let mut out = Vec::new();
        for r in xml::responses(&root) {
            let href = resolve(&base, &r.href)?;
            if href.trim_end_matches('/') == me.trim_end_matches('/')
                || r.prop(DAV, "resourcetype")
                    .is_some_and(|t| t.child(DAV, "collection").is_some())
            {
                continue;
            }
            out.push((href, r.prop(DAV, "getetag").map(|e| e.text())));
        }
        Ok(out)
    }

    /// These cards' text and ETags.
    pub async fn fetch(
        &self,
        book: &str,
        hrefs: &[String],
    ) -> Result<Vec<RemoteCard>, RemoteError> {
        let url = parse_url(book)?;
        let mut out = Vec::new();
        for chunk in hrefs.chunks(50) {
            // Ask with paths: some servers only match hrefs as they list them.
            let paths: Vec<String> = chunk
                .iter()
                .map(|h| {
                    Url::parse(h)
                        .map(|u| u.path().to_string())
                        .unwrap_or(h.clone())
                })
                .collect();
            let (status, base, _, text) = self
                .send(
                    Method::from_bytes(b"REPORT").expect("method"),
                    &url,
                    Some("1"),
                    Some(multiget(&paths)),
                    &[],
                )
                .await?;
            if status != StatusCode::MULTI_STATUS {
                return Err(status_error(status));
            }
            let root = xml::parse(&text).map_err(RemoteError::Other)?;
            for r in xml::responses(&root) {
                let Some(data) = r.prop(CARDDAV, "address-data") else {
                    continue;
                };
                out.push(RemoteCard {
                    href: resolve(&base, &r.href)?,
                    etag: r.prop(DAV, "getetag").map(|e| e.text()),
                    vcard: data.text(),
                });
            }
        }
        Ok(out)
    }

    /// Write a card over `etag`. Returns its new ETag when the server says.
    pub async fn put(
        &self,
        href: &str,
        body: &str,
        etag: Option<&str>,
    ) -> Result<Option<String>, RemoteError> {
        let url = parse_url(href)?;
        let pre = match etag {
            Some(e) => ("If-Match", e),
            None => ("If-None-Match", "*"),
        };
        let (status, _, headers, _) = self
            .send(Method::PUT, &url, None, Some(body.to_string()), &[pre])
            .await?;
        if !status.is_success() {
            return Err(status_error(status));
        }
        Ok(etag_of(&headers))
    }

    /// Add a new card to `book`: POSTed (the server names it) or PUT at `name`. Returns its href
    /// and ETag.
    pub async fn create(
        &self,
        book: &str,
        name: &str,
        body: &str,
    ) -> Result<(String, Option<String>), RemoteError> {
        let url = parse_url(book)?;
        if self.post_new {
            let (status, base, headers, _) = self
                .send(Method::POST, &url, None, Some(body.to_string()), &[])
                .await?;
            if !status.is_success() {
                return Err(status_error(status));
            }
            let href = headers
                .get(header::LOCATION)
                .and_then(|l| l.to_str().ok())
                .ok_or_else(|| RemoteError::Other("the server didn't name the new card".into()))?;
            return Ok((resolve(&base, href)?, etag_of(&headers)));
        }
        let mut dir = url.to_string();
        if !dir.ends_with('/') {
            dir.push('/');
        }
        let target = Url::parse(&dir)
            .and_then(|u| u.join(&crate::connections::oauth::urlencoding(name)))
            .map_err(|_| RemoteError::Other("bad address book address".into()))?
            .to_string();
        let tag = self.put(&target, body, None).await?;
        Ok((target, tag))
    }

    pub async fn delete(&self, href: &str, etag: Option<&str>) -> Result<(), RemoteError> {
        let url = parse_url(href)?;
        let extra: Vec<(&str, &str)> = etag.map(|e| ("If-Match", e)).into_iter().collect();
        let (status, _, _, _) = self.send(Method::DELETE, &url, None, None, &extra).await?;
        if status.is_success() || status == StatusCode::NOT_FOUND || status == StatusCode::GONE {
            Ok(())
        } else {
            Err(status_error(status))
        }
    }
}

fn etag_of(headers: &header::HeaderMap) -> Option<String> {
    headers
        .get(header::ETAG)
        .and_then(|e| e.to_str().ok())
        .map(str::to_string)
}
