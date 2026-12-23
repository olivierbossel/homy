//! CalDAV (RFC 4791) for calendar apps and CardDAV (RFC 6352) for contacts apps: the member's
//! calendars at `/dav/calendars/<id>/` with events as `<name>.ics`, and address books at
//! `/dav/addressbooks/<id>/` with cards as `<name>.vcf`; sync with `sync-collection` (RFC 6578).
//! Clients sign in with HTTP Basic: the member's email and an app password.

use crate::state::AppState;
use axum::{
    body::{Body, Bytes},
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri, header},
    response::{IntoResponse, Redirect, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use homy_core::{
    Error,
    apps::AppId,
    auth::AuthContext,
    calendar::{
        calendars::{self, Calendar, NewCalendar, UpdateCalendar},
        dav::{self, Preconditions, Put},
    },
    contacts::{
        books::{self, AddressBook, NewAddressBook, UpdateAddressBook},
        dav as cards,
    },
    households::Role,
    spaces::{Space, Viewer},
};
use quick_xml::{events::Event as XmlEvent, name::ResolveResult, reader::NsReader};
use uuid::Uuid;

const DAV: &str = "DAV:";
const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
const CARDDAV: &str = "urn:ietf:params:xml:ns:carddav";
const CS: &str = "http://calendarserver.org/ns/";
const ICAL: &str = "http://apple.com/ns/ical/";
const SYNC_PREFIX: &str = "http://homy.app/ns/sync/";

use homy_core::calendar::calendars::{hex_of, nearest_color as color_of};

// ---------------------------------------------------------------- entry points

/// `/.well-known/caldav` and `/.well-known/carddav` send clients to the DAV root.
pub async fn well_known() -> Redirect {
    Redirect::permanent("/dav/")
}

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
            "Basic realm=\"Homy\", charset=\"UTF-8\"",
        )],
        "sign in with your email and an app password from Homy (Calendar or Contacts → Sync)",
    )
        .into_response()
}

fn error(e: Error) -> Response {
    match e {
        Error::Unauthorized(_) => unauthorized(),
        Error::NotFound(m) => status(StatusCode::NOT_FOUND, &m),
        Error::Forbidden(m) => status(StatusCode::FORBIDDEN, &m),
        Error::Validation(m) => status(StatusCode::BAD_REQUEST, &m),
        Error::Conflict(m) if m == dav::PRECONDITION_FAILED => {
            status(StatusCode::PRECONDITION_FAILED, &m)
        }
        Error::Conflict(m) => status(StatusCode::CONFLICT, &m),
        other => {
            tracing::error!("dav: {other}");
            status(StatusCode::INTERNAL_SERVER_ERROR, "internal error")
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

const ALLOW: &str = "OPTIONS, GET, HEAD, PUT, DELETE, PROPFIND, PROPPATCH, REPORT, MKCALENDAR";

/// Every `/dav` request.
pub async fn handle(
    State(s): State<AppState>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if method == Method::OPTIONS {
        return (
            StatusCode::OK,
            [
                ("DAV", "1, 3, calendar-access, addressbook"),
                ("Allow", ALLOW),
            ],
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
    let path = match Path::parse(uri.path()) {
        Some(p) => p,
        None => return status(StatusCode::NOT_FOUND, "not found"),
    };
    // CalDAV needs Calendar, CardDAV needs Contacts, the root and principal either one.
    let calendar = ctx.apps.contains(AppId::Calendar);
    let contacts = ctx.apps.contains(AppId::Contacts);
    let allowed = match path {
        Path::Root | Path::Principal => calendar || contacts,
        Path::Home | Path::Calendar(_) | Path::Object(..) => calendar,
        Path::BookHome | Path::Book(_) | Path::Card(..) => contacts,
    };
    if !allowed {
        return status(StatusCode::NOT_FOUND, "not found");
    }
    let req = Req {
        s: &s,
        ctx: &ctx,
        viewer: Viewer::of(&ctx),
        email,
        headers: &headers,
        body: &body,
        calendar,
        contacts,
    };
    let r = match method.as_str() {
        "PROPFIND" => req.propfind(&path).await,
        "REPORT" => req.report(&path).await,
        "GET" | "HEAD" => req.get(&path, method == Method::HEAD).await,
        "PUT" => req.put(&path).await,
        "DELETE" => req.delete(&path).await,
        "MKCOL" if matches!(path, Path::Book(_)) => req.mkaddressbook(&path).await,
        "MKCALENDAR" | "MKCOL" => req.mkcalendar(&path).await,
        "PROPPATCH" => req.proppatch(&path).await,
        _ => Ok(status(StatusCode::METHOD_NOT_ALLOWED, "method not allowed")),
    };
    r.unwrap_or_else(error)
}

// ---------------------------------------------------------------- paths

#[derive(Debug, Clone, PartialEq, Eq)]
enum Path {
    Root,
    Principal,
    Home,
    Calendar(String),
    Object(String, String),
    BookHome,
    Book(String),
    Card(String, String),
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
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'@' => {
                (c as char).to_string()
            }
            _ => format!("%{c:02X}"),
        })
        .collect()
}

impl Path {
    fn parse(path: &str) -> Option<Path> {
        let rest = path.strip_prefix("/dav")?;
        let segs: Vec<String> = rest
            .split('/')
            .filter(|s| !s.is_empty())
            .map(decode)
            .collect();
        Some(match segs.as_slice() {
            [] => Path::Root,
            [p] if p == "principal" => Path::Principal,
            [h] if h == "calendars" => Path::Home,
            [h, c] if h == "calendars" => Path::Calendar(c.clone()),
            [h, c, o] if h == "calendars" => Path::Object(c.clone(), o.clone()),
            [h] if h == "addressbooks" => Path::BookHome,
            [h, b] if h == "addressbooks" => Path::Book(b.clone()),
            [h, b, o] if h == "addressbooks" => Path::Card(b.clone(), o.clone()),
            _ => return None,
        })
    }

    /// The path an href in a request names (absolute URL or path).
    fn of_href(href: &str) -> Option<Path> {
        let h = href.trim();
        let p = match h.find("://") {
            Some(i) => &h[h[i + 3..].find('/').map(|j| i + 3 + j)?..],
            None => h,
        };
        Path::parse(p)
    }
}

fn cal_href(id: Uuid) -> String {
    format!("/dav/calendars/{id}/")
}

fn obj_href(cal: Uuid, name: &str) -> String {
    format!("/dav/calendars/{cal}/{}", encode(name))
}

fn book_href(id: Uuid) -> String {
    format!("/dav/addressbooks/{id}/")
}

fn card_href(book: Uuid, name: &str) -> String {
    format!("/dav/addressbooks/{book}/{}", encode(name))
}

/// A collection: a calendar or an address book.
enum Coll {
    Cal(Calendar),
    Book(AddressBook),
}

impl Coll {
    fn obj_href(&self, name: &str) -> String {
        match self {
            Coll::Cal(c) => obj_href(c.id, name),
            Coll::Book(b) => card_href(b.id, name),
        }
    }

    /// The object an href names, if it is in this collection.
    fn object_of(&self, href: &str) -> Option<String> {
        match (self, Path::of_href(href)) {
            (Coll::Cal(c), Some(Path::Object(id, n))) if id == c.id.to_string() => Some(n),
            (Coll::Book(b), Some(Path::Card(id, n))) if id == b.id.to_string() => Some(n),
            _ => None,
        }
    }

    async fn position(&self, db: &sqlx::PgPool) -> Result<i64, Error> {
        match self {
            Coll::Cal(c) => dav::position(db, c.id).await,
            Coll::Book(b) => cards::position(db, b.id).await,
        }
    }

    async fn list(
        &self,
        db: &sqlx::PgPool,
        names: Option<&[String]>,
    ) -> Result<Vec<dav::ObjectInfo>, Error> {
        match self {
            Coll::Cal(c) => dav::list(db, c.id, names).await,
            Coll::Book(b) => cards::list(db, b.id, names).await,
        }
    }

    /// Name, ETag and text of each object (or those named).
    async fn get_many(
        &self,
        db: &sqlx::PgPool,
        names: Option<&[String]>,
    ) -> Result<Vec<(String, String, String)>, Error> {
        Ok(match self {
            Coll::Cal(c) => dav::get_many(db, c.id, names)
                .await?
                .into_iter()
                .map(|o| (o.name, o.etag, o.ics))
                .collect(),
            Coll::Book(b) => cards::get_many(db, b.id, names)
                .await?
                .into_iter()
                .map(|o| (o.name, o.etag, o.vcard))
                .collect(),
        })
    }

    async fn changes(
        &self,
        db: &sqlx::PgPool,
        since: i64,
    ) -> Result<(Vec<(String, Option<String>)>, i64), Error> {
        match self {
            Coll::Cal(c) => dav::changes(db, c.id, since).await,
            Coll::Book(b) => cards::changes(db, b.id, since).await,
        }
    }
}

// ---------------------------------------------------------------- XML in

type Name = (String, String);

#[derive(Debug, Default)]
struct XmlReq {
    root: Option<Name>,
    /// Properties asked for (PROPFIND, REPORT).
    props: Vec<Name>,
    allprop: bool,
    hrefs: Vec<String>,
    sync_token: Option<String>,
    /// Properties set (PROPPATCH, MKCALENDAR), with their text.
    set: Vec<(Name, String)>,
    /// The last href is still being read.
    href_open: bool,
}

fn parse_xml(body: &[u8]) -> Result<XmlReq, Error> {
    let mut out = XmlReq::default();
    if body.iter().all(|b| b.is_ascii_whitespace()) {
        out.allprop = true;
        return Ok(out);
    }
    let mut r = NsReader::from_reader(body);
    let mut buf = Vec::new();
    let mut stack: Vec<Name> = Vec::new();
    let bad = |e: quick_xml::Error| Error::validation(format!("invalid XML: {e}"));
    loop {
        let (ns, ev) = r.read_resolved_event_into(&mut buf).map_err(bad)?;
        let name = |local: &str| -> Name {
            let ns = match ns {
                ResolveResult::Bound(n) => n.as_ref().to_string(),
                _ => String::new(),
            };
            (ns, local.to_string())
        };
        match ev {
            XmlEvent::Start(e) => {
                let n = name(e.local_name().as_ref());
                open(&mut out, &mut stack, n);
            }
            XmlEvent::Empty(e) => {
                let n = name(e.local_name().as_ref());
                open(&mut out, &mut stack, n);
                stack.pop();
            }
            XmlEvent::End(_) => {
                if stack.pop().is_some_and(|n| n.0 == DAV && n.1 == "href") {
                    out.href_open = false;
                }
            }
            XmlEvent::Text(t) => on_text(&mut out, &stack, &t.into_inner()),
            XmlEvent::CData(t) => on_text(&mut out, &stack, &t.into_inner()),
            XmlEvent::GeneralRef(r) => {
                let c = match r.resolve_char_ref().ok().flatten() {
                    Some(c) => c.to_string(),
                    None => match r.into_inner().as_ref() {
                        "amp" => "&".into(),
                        "lt" => "<".into(),
                        "gt" => ">".into(),
                        "quot" => "\"".into(),
                        "apos" => "'".into(),
                        _ => String::new(),
                    },
                };
                on_text(&mut out, &stack, &c);
            }
            XmlEvent::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

/// Text inside the current element: an href, a sync token, or the value of a property set.
fn on_text(out: &mut XmlReq, stack: &[Name], text: &str) {
    match stack.last() {
        Some((ns, l)) if ns == DAV && l == "href" => match out.hrefs.last_mut() {
            _ if text.trim().is_empty() && !out.href_open => {}
            // Entity references split text into several events.
            Some(h) if out.href_open => h.push_str(text),
            _ => {
                out.hrefs.push(text.to_string());
                out.href_open = true;
            }
        },
        Some((ns, l)) if ns == DAV && l == "sync-token" => out
            .sync_token
            .get_or_insert_with(String::new)
            .push_str(text),
        _ => {
            let depth = stack.iter().rposition(|s| s.0 == DAV && s.1 == "prop");
            if let (Some(d), Some(last)) = (depth, out.set.last_mut())
                && stack.len() > d + 1
                && stack[d + 1] == last.0
            {
                last.1.push_str(text);
            }
        }
    }
}

/// An element opens: note the root, a property asked for or set, `allprop`.
fn open(out: &mut XmlReq, stack: &mut Vec<Name>, n: Name) {
    if out.root.is_none() {
        out.root = Some(n.clone());
    }
    let in_set = stack.iter().any(|s| s.0 == DAV && s.1 == "set")
        || out
            .root
            .as_ref()
            .is_some_and(|r| r.1 == "mkcalendar" || r.1 == "mkcol");
    if stack.last().is_some_and(|p| p.0 == DAV && p.1 == "prop") {
        if in_set {
            out.set.push((n.clone(), String::new()));
        } else {
            out.props.push(n.clone());
        }
    }
    if n.0 == DAV && n.1 == "allprop" {
        out.allprop = true;
    }
    stack.push(n);
}

// ---------------------------------------------------------------- XML out

/// Escape text content (quotes stay as they are, as clients expect in ETags).
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn esc_attr(s: &str) -> String {
    esc(s).replace('"', "&quot;")
}

fn prefix(ns: &str) -> Option<&'static str> {
    match ns {
        DAV => Some("d"),
        CALDAV => Some("c"),
        CS => Some("cs"),
        CARDDAV => Some("card"),
        ICAL => Some("ic"),
        _ => None,
    }
}

/// An empty element for a property we don't have.
fn empty_el(n: &Name) -> String {
    match prefix(&n.0) {
        Some(p) => format!("<{p}:{}/>", n.1),
        None if n.0.is_empty() => format!("<{}/>", n.1),
        None => format!("<x:{} xmlns:x=\"{}\"/>", n.1, esc_attr(&n.0)),
    }
}

/// One `<response>`: found properties with 200, missing ones with 404.
fn response(href: &str, found: &[String], missing: &[Name]) -> String {
    let mut s = format!("<d:response><d:href>{}</d:href>", esc(href));
    if !found.is_empty() {
        s.push_str("<d:propstat><d:prop>");
        for f in found {
            s.push_str(f);
        }
        s.push_str("</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>");
    }
    if !missing.is_empty() {
        s.push_str("<d:propstat><d:prop>");
        for m in missing {
            s.push_str(&empty_el(m));
        }
        s.push_str("</d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>");
    }
    s.push_str("</d:response>");
    s
}

fn gone(href: &str) -> String {
    format!(
        "<d:response><d:href>{}</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response>",
        esc(href)
    )
}

fn multistatus(responses: Vec<String>, sync_token: Option<i64>) -> Response {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<d:multistatus xmlns:d=\"DAV:\" \
         xmlns:c=\"urn:ietf:params:xml:ns:caldav\" xmlns:cs=\"http://calendarserver.org/ns/\" \
         xmlns:ic=\"http://apple.com/ns/ical/\" xmlns:card=\"urn:ietf:params:xml:ns:carddav\">",
    );
    for r in responses {
        s.push_str(&r);
    }
    if let Some(t) = sync_token {
        s.push_str(&format!("<d:sync-token>{SYNC_PREFIX}{t}</d:sync-token>"));
    }
    s.push_str("</d:multistatus>");
    (
        StatusCode::MULTI_STATUS,
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        s,
    )
        .into_response()
}

// ---------------------------------------------------------------- resources

/// What a property is asked of.
enum Target<'a> {
    Principal,
    Home,
    Calendar {
        cal: &'a Calendar,
        ctag: i64,
    },
    /// An event (`card: false`) or a contact card.
    Object {
        etag: &'a str,
        ics: Option<&'a str>,
        card: bool,
    },
    BookHome,
    Book {
        book: &'a AddressBook,
        ctag: i64,
    },
}

fn is(n: &Name, ns: &str, local: &str) -> bool {
    n.0 == ns && n.1 == local
}

const ALLPROP: &[(&str, &str)] = &[
    (DAV, "resourcetype"),
    (DAV, "displayname"),
    (DAV, "getetag"),
    (DAV, "getcontenttype"),
    (CS, "getctag"),
    (DAV, "sync-token"),
    (ICAL, "calendar-color"),
];

struct Req<'a> {
    s: &'a AppState,
    ctx: &'a AuthContext,
    viewer: Viewer,
    email: String,
    headers: &'a HeaderMap,
    body: &'a Bytes,
    /// Calendar is on: CalDAV is served.
    calendar: bool,
    /// Contacts is on: CardDAV is served.
    contacts: bool,
}

impl Req<'_> {
    fn manager(&self) -> bool {
        self.ctx.role >= Role::Admin
    }

    fn depth(&self) -> u8 {
        match self
            .headers
            .get("Depth")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
        {
            Some("0") => 0,
            _ => 1,
        }
    }

    fn pre(&self) -> Preconditions {
        let h = |n: header::HeaderName| {
            self.headers
                .get(n)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        };
        Preconditions {
            if_match: h(header::IF_MATCH),
            if_none_match_any: h(header::IF_NONE_MATCH).is_some_and(|v| v.trim() == "*"),
        }
    }

    async fn calendar(&self, seg: &str) -> Result<Calendar, Error> {
        let id = Uuid::parse_str(seg).map_err(|_| Error::not_found("calendar"))?;
        calendars::get(&self.s.db, &self.viewer, id).await
    }

    /// Changing the calendar itself: a space the member edits, and a manager for Family's.
    fn can_edit(&self, cal: &Calendar) -> bool {
        self.viewer.can_edit(cal.space_id)
            && (!self.viewer.is_family(cal.space_id) || self.manager())
    }

    async fn book(&self, seg: &str) -> Result<AddressBook, Error> {
        let id = Uuid::parse_str(seg).map_err(|_| Error::not_found("address book"))?;
        books::get(&self.s.db, &self.viewer, id).await
    }

    async fn coll(&self, path: &Path) -> Result<Option<Coll>, Error> {
        Ok(match path {
            Path::Calendar(seg) | Path::Object(seg, _) => {
                Some(Coll::Cal(self.calendar(seg).await?))
            }
            Path::Book(seg) | Path::Card(seg, _) => Some(Coll::Book(self.book(seg).await?)),
            _ => None,
        })
    }

    fn prop(&self, n: &Name, t: &Target) -> Option<String> {
        let principal = "<d:href>/dav/principal/</d:href>";
        Some(match t {
            _ if is(n, DAV, "current-user-principal") => {
                format!("<d:current-user-principal>{principal}</d:current-user-principal>")
            }
            Target::Principal | Target::Home | Target::BookHome
                if self.calendar && is(n, CALDAV, "calendar-home-set") =>
            {
                "<c:calendar-home-set><d:href>/dav/calendars/</d:href></c:calendar-home-set>".into()
            }
            Target::Principal | Target::Home | Target::BookHome
                if self.contacts && is(n, CARDDAV, "addressbook-home-set") =>
            {
                "<card:addressbook-home-set><d:href>/dav/addressbooks/</d:href></card:addressbook-home-set>".into()
            }
            Target::Principal if is(n, DAV, "principal-URL") => {
                format!("<d:principal-URL>{principal}</d:principal-URL>")
            }
            Target::Principal if is(n, CALDAV, "calendar-user-address-set") => format!(
                "<c:calendar-user-address-set><d:href>mailto:{}</d:href></c:calendar-user-address-set>",
                esc(&self.email)
            ),
            Target::Principal if is(n, DAV, "resourcetype") => {
                "<d:resourcetype><d:collection/><d:principal/></d:resourcetype>".into()
            }
            Target::Principal if is(n, DAV, "displayname") => {
                format!("<d:displayname>{}</d:displayname>", esc(&self.email))
            }
            Target::Home | Target::BookHome if is(n, DAV, "resourcetype") => {
                "<d:resourcetype><d:collection/></d:resourcetype>".into()
            }
            Target::Home | Target::BookHome if is(n, DAV, "displayname") => {
                "<d:displayname>Homy</d:displayname>".into()
            }
            Target::Calendar { .. } | Target::Home | Target::Book { .. } | Target::BookHome
                if is(n, DAV, "owner") =>
            {
                format!("<d:owner>{principal}</d:owner>")
            }
            Target::Book { .. } if is(n, DAV, "resourcetype") => {
                "<d:resourcetype><d:collection/><card:addressbook/></d:resourcetype>".into()
            }
            Target::Book { book, .. } if is(n, DAV, "displayname") => {
                format!("<d:displayname>{}</d:displayname>", esc(&book.name))
            }
            Target::Book { ctag, .. } if is(n, CS, "getctag") => {
                format!("<cs:getctag>\"{ctag}\"</cs:getctag>")
            }
            Target::Book { ctag, .. } if is(n, DAV, "sync-token") => {
                format!("<d:sync-token>{SYNC_PREFIX}{ctag}</d:sync-token>")
            }
            Target::Book { .. } if is(n, CARDDAV, "supported-address-data") => {
                "<card:supported-address-data>\
                 <card:address-data-type content-type=\"text/vcard\" version=\"3.0\"/>\
                 </card:supported-address-data>"
                    .into()
            }
            Target::Book { .. } if is(n, CARDDAV, "max-resource-size") => {
                "<card:max-resource-size>10485760</card:max-resource-size>".into()
            }
            Target::Book { .. } if is(n, DAV, "supported-report-set") => {
                "<d:supported-report-set>\
                 <d:supported-report><d:report><card:addressbook-multiget/></d:report></d:supported-report>\
                 <d:supported-report><d:report><card:addressbook-query/></d:report></d:supported-report>\
                 <d:supported-report><d:report><d:sync-collection/></d:report></d:supported-report>\
                 </d:supported-report-set>"
                    .into()
            }
            Target::Book { book, .. } if is(n, DAV, "current-user-privilege-set") => {
                let mut p = String::from("<d:current-user-privilege-set><d:privilege><d:read/></d:privilege><d:privilege><d:read-current-user-privilege-set/></d:privilege>");
                if !book.read_only && self.viewer.can_edit(book.space_id) {
                    p.push_str("<d:privilege><d:write-content/></d:privilege><d:privilege><d:bind/></d:privilege><d:privilege><d:unbind/></d:privilege>");
                    if !self.viewer.is_family(book.space_id) || self.manager() {
                        p.push_str("<d:privilege><d:write/></d:privilege><d:privilege><d:write-properties/></d:privilege>");
                    }
                }
                p.push_str("</d:current-user-privilege-set>");
                p
            }
            Target::Calendar { .. } if is(n, DAV, "resourcetype") => {
                "<d:resourcetype><d:collection/><c:calendar/></d:resourcetype>".into()
            }
            Target::Calendar { cal, .. } if is(n, DAV, "displayname") => {
                format!("<d:displayname>{}</d:displayname>", esc(&cal.name))
            }
            Target::Calendar { ctag, .. } if is(n, CS, "getctag") => {
                format!("<cs:getctag>\"{ctag}\"</cs:getctag>")
            }
            Target::Calendar { ctag, .. } if is(n, DAV, "sync-token") => {
                format!("<d:sync-token>{SYNC_PREFIX}{ctag}</d:sync-token>")
            }
            Target::Calendar { cal, .. } if is(n, ICAL, "calendar-color") => format!(
                "<ic:calendar-color>{}</ic:calendar-color>",
                hex_of(&cal.color)
            ),
            Target::Calendar { cal, .. } if is(n, ICAL, "calendar-order") => {
                format!("<ic:calendar-order>{}</ic:calendar-order>", cal.position)
            }
            Target::Calendar { .. } if is(n, CALDAV, "supported-calendar-component-set") => {
                "<c:supported-calendar-component-set><c:comp name=\"VEVENT\"/></c:supported-calendar-component-set>".into()
            }
            Target::Calendar { .. } if is(n, DAV, "supported-report-set") => {
                "<d:supported-report-set>\
                 <d:supported-report><d:report><c:calendar-multiget/></d:report></d:supported-report>\
                 <d:supported-report><d:report><c:calendar-query/></d:report></d:supported-report>\
                 <d:supported-report><d:report><d:sync-collection/></d:report></d:supported-report>\
                 </d:supported-report-set>"
                    .into()
            }
            Target::Calendar { cal, .. } if is(n, DAV, "current-user-privilege-set") => {
                let mut p = String::from("<d:current-user-privilege-set><d:privilege><d:read/></d:privilege><d:privilege><d:read-current-user-privilege-set/></d:privilege>");
                if !cal.read_only() && self.viewer.can_edit(cal.space_id) {
                    p.push_str("<d:privilege><d:write-content/></d:privilege><d:privilege><d:bind/></d:privilege><d:privilege><d:unbind/></d:privilege>");
                    if self.can_edit(cal) {
                        p.push_str("<d:privilege><d:write/></d:privilege><d:privilege><d:write-properties/></d:privilege>");
                    }
                }
                p.push_str("</d:current-user-privilege-set>");
                p
            }
            Target::Home | Target::BookHome | Target::Principal
                if is(n, DAV, "current-user-privilege-set") =>
            {
                "<d:current-user-privilege-set><d:privilege><d:read/></d:privilege></d:current-user-privilege-set>".into()
            }
            Target::Object { .. } if is(n, DAV, "resourcetype") => "<d:resourcetype/>".into(),
            Target::Object { etag, .. } if is(n, DAV, "getetag") => {
                format!("<d:getetag>{}</d:getetag>", esc(etag))
            }
            Target::Object { card: false, .. } if is(n, DAV, "getcontenttype") => {
                "<d:getcontenttype>text/calendar; charset=utf-8; component=vevent</d:getcontenttype>".into()
            }
            Target::Object { card: true, .. } if is(n, DAV, "getcontenttype") => {
                "<d:getcontenttype>text/vcard; charset=utf-8</d:getcontenttype>".into()
            }
            Target::Object {
                ics: Some(ics),
                card: false,
                ..
            } if is(n, CALDAV, "calendar-data") => {
                format!("<c:calendar-data>{}</c:calendar-data>", esc(ics))
            }
            Target::Object {
                ics: Some(vcf),
                card: true,
                ..
            } if is(n, CARDDAV, "address-data") => {
                format!("<card:address-data>{}</card:address-data>", esc(vcf))
            }
            _ => return None,
        })
    }

    fn answer(&self, href: &str, names: &[Name], t: &Target) -> String {
        let mut found = Vec::new();
        let mut missing = Vec::new();
        for n in names {
            match self.prop(n, t) {
                Some(x) => found.push(x),
                None => missing.push(n.clone()),
            }
        }
        response(href, &found, &missing)
    }

    fn names(x: &XmlReq) -> Vec<Name> {
        if x.allprop || x.props.is_empty() {
            ALLPROP
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect()
        } else {
            x.props.clone()
        }
    }

    /// Answer for each calendar's properties.
    async fn calendar_response(&self, cal: &Calendar, names: &[Name]) -> Result<String, Error> {
        let ctag = dav::position(&self.s.db, cal.id).await?;
        Ok(self.answer(&cal_href(cal.id), names, &Target::Calendar { cal, ctag }))
    }

    async fn book_response(&self, book: &AddressBook, names: &[Name]) -> Result<String, Error> {
        let ctag = cards::position(&self.s.db, book.id).await?;
        Ok(self.answer(&book_href(book.id), names, &Target::Book { book, ctag }))
    }

    async fn propfind(&self, path: &Path) -> Result<Response, Error> {
        let x = parse_xml(self.body)?;
        let names = Self::names(&x);
        let depth = self.depth();
        let mut out = Vec::new();
        match path {
            Path::Root | Path::Principal => {
                let href = if *path == Path::Root {
                    "/dav/"
                } else {
                    "/dav/principal/"
                };
                out.push(self.answer(href, &names, &Target::Principal));
            }
            Path::Home => {
                out.push(self.answer("/dav/calendars/", &names, &Target::Home));
                if depth > 0 {
                    for cal in calendars::list(&self.s.db, &self.viewer).await? {
                        out.push(self.calendar_response(&cal, &names).await?);
                    }
                }
            }
            Path::Calendar(seg) => {
                let cal = self.calendar(seg).await?;
                out.push(self.calendar_response(&cal, &names).await?);
                if depth > 0 {
                    for o in dav::list(&self.s.db, cal.id, None).await? {
                        out.push(self.answer(
                            &obj_href(cal.id, &o.name),
                            &names,
                            &Target::Object {
                                etag: &o.etag,
                                ics: None,
                                card: false,
                            },
                        ));
                    }
                }
            }
            Path::Object(seg, name) => {
                let cal = self.calendar(seg).await?;
                let o = dav::list(&self.s.db, cal.id, Some(std::slice::from_ref(name)))
                    .await?
                    .pop()
                    .ok_or_else(|| Error::not_found("event"))?;
                out.push(self.answer(
                    &obj_href(cal.id, &o.name),
                    &names,
                    &Target::Object {
                        etag: &o.etag,
                        ics: None,
                        card: false,
                    },
                ));
            }
            Path::BookHome => {
                out.push(self.answer("/dav/addressbooks/", &names, &Target::BookHome));
                if depth > 0 {
                    for book in books::list(&self.s.db, &self.viewer).await? {
                        out.push(self.book_response(&book, &names).await?);
                    }
                }
            }
            Path::Book(seg) => {
                let book = self.book(seg).await?;
                out.push(self.book_response(&book, &names).await?);
                if depth > 0 {
                    for o in cards::list(&self.s.db, book.id, None).await? {
                        out.push(self.answer(
                            &card_href(book.id, &o.name),
                            &names,
                            &Target::Object {
                                etag: &o.etag,
                                ics: None,
                                card: true,
                            },
                        ));
                    }
                }
            }
            Path::Card(seg, name) => {
                let book = self.book(seg).await?;
                let o = cards::list(&self.s.db, book.id, Some(std::slice::from_ref(name)))
                    .await?
                    .pop()
                    .ok_or_else(|| Error::not_found("contact"))?;
                out.push(self.answer(
                    &card_href(book.id, &o.name),
                    &names,
                    &Target::Object {
                        etag: &o.etag,
                        ics: None,
                        card: true,
                    },
                ));
            }
        }
        Ok(multistatus(out, None))
    }

    async fn report(&self, path: &Path) -> Result<Response, Error> {
        let x = parse_xml(self.body)?;
        let names = Self::names(&x);
        let coll = match path {
            Path::Calendar(_) | Path::Book(_) => self.coll(path).await?.expect("a collection"),
            // Principal searches and the like: nothing to report.
            _ => return Ok(multistatus(vec![], None)),
        };
        let card = matches!(coll, Coll::Book(_));
        let wants_data = names
            .iter()
            .any(|n| is(n, CALDAV, "calendar-data") || is(n, CARDDAV, "address-data"));
        let db = &self.s.db;
        let objects = async |only: Option<Vec<String>>| -> Result<Vec<(String, String, Option<String>)>, Error> {
            if wants_data {
                Ok(coll
                    .get_many(db, only.as_deref())
                    .await?
                    .into_iter()
                    .map(|(n, e, d)| (n, e, Some(d)))
                    .collect())
            } else {
                Ok(coll
                    .list(db, only.as_deref())
                    .await?
                    .into_iter()
                    .map(|o| (o.name, o.etag, None))
                    .collect())
            }
        };
        let render = |list: Vec<(String, String, Option<String>)>| -> Vec<String> {
            list.iter()
                .map(|(name, etag, data)| {
                    self.answer(
                        &coll.obj_href(name),
                        &names,
                        &Target::Object {
                            etag,
                            ics: data.as_deref(),
                            card,
                        },
                    )
                })
                .collect()
        };
        let root = x.root.clone().unwrap_or_default();
        match (root.0.as_str(), root.1.as_str()) {
            (CALDAV, "calendar-multiget") | (CARDDAV, "addressbook-multiget") => {
                let wanted: Vec<String> =
                    x.hrefs.iter().filter_map(|h| coll.object_of(h)).collect();
                let found = objects(Some(wanted.clone())).await?;
                let mut out = render(found.clone());
                for w in wanted {
                    if !found.iter().any(|f| f.0 == w) {
                        out.push(gone(&coll.obj_href(&w)));
                    }
                }
                Ok(multistatus(out, None))
            }
            (CALDAV, "calendar-query") | (CARDDAV, "addressbook-query") => {
                Ok(multistatus(render(objects(None).await?), None))
            }
            (DAV, "sync-collection") => {
                let since = match x
                    .sync_token
                    .as_deref()
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                {
                    None => 0,
                    Some(t) => match t
                        .strip_prefix(SYNC_PREFIX)
                        .and_then(|n| n.parse::<i64>().ok())
                    {
                        Some(n) => n,
                        None => return Ok(invalid_sync_token()),
                    },
                };
                if since == 0 {
                    let now = coll.position(db).await?;
                    return Ok(multistatus(render(objects(None).await?), Some(now)));
                }
                let (changed, now) = match coll.changes(db, since).await {
                    Ok(c) => c,
                    Err(Error::Validation(_)) => return Ok(invalid_sync_token()),
                    Err(e) => return Err(e),
                };
                let live: Vec<String> = changed
                    .iter()
                    .filter(|(_, t)| t.is_some())
                    .map(|(n, _)| n.clone())
                    .collect();
                let mut out = if live.is_empty() {
                    vec![]
                } else {
                    render(objects(Some(live)).await?)
                };
                for (n, t) in &changed {
                    if t.is_none() {
                        out.push(gone(&coll.obj_href(n)));
                    }
                }
                Ok(multistatus(out, Some(now)))
            }
            _ => Ok(status(StatusCode::FORBIDDEN, "unsupported report")),
        }
    }

    async fn get(&self, path: &Path, head: bool) -> Result<Response, Error> {
        let (Path::Object(_, name) | Path::Card(_, name)) = path else {
            return Ok(status(StatusCode::OK, "Homy DAV"));
        };
        let coll = self.coll(path).await?.expect("a collection");
        let (_, etag, text) = coll
            .get_many(&self.s.db, Some(std::slice::from_ref(name)))
            .await?
            .pop()
            .ok_or_else(|| Error::not_found("object"))?;
        let mime = match coll {
            Coll::Cal(_) => "text/calendar; charset=utf-8",
            Coll::Book(_) => "text/vcard; charset=utf-8",
        };
        let body = if head {
            Body::empty()
        } else {
            Body::from(text)
        };
        Ok((
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, mime.to_string()),
                (header::ETAG, etag),
            ],
            body,
        )
            .into_response())
    }

    async fn put(&self, path: &Path) -> Result<Response, Error> {
        let body = String::from_utf8_lossy(self.body);
        let put = match path {
            Path::Object(seg, name) => {
                let cal = self.calendar(seg).await?;
                dav::put(&self.s.db, &self.viewer, &cal, name, &body, &self.pre()).await?
            }
            Path::Card(seg, name) => {
                let book = self.book(seg).await?;
                cards::put(&self.s.db, &self.viewer, &book, name, &body, &self.pre()).await?
            }
            _ => {
                return Ok(status(
                    StatusCode::METHOD_NOT_ALLOWED,
                    "PUT an event to a calendar or a card to an address book",
                ));
            }
        };
        let (code, tag) = match put {
            Put::Created(t) => (StatusCode::CREATED, t),
            Put::Updated(t) => (StatusCode::NO_CONTENT, t),
        };
        Ok((code, [(header::ETAG, tag)]).into_response())
    }

    async fn delete(&self, path: &Path) -> Result<Response, Error> {
        match path {
            Path::Object(seg, name) => {
                let cal = self.calendar(seg).await?;
                if cal.read_only() {
                    return Err(Error::Forbidden("this calendar is read-only".into()));
                }
                dav::delete(&self.s.db, cal.id, name, &self.pre()).await?;
            }
            Path::Calendar(seg) => {
                let cal = self.calendar(seg).await?;
                calendars::delete(&self.s.db, &self.viewer, self.manager(), cal.id).await?;
            }
            Path::Card(seg, name) => {
                let book = self.book(seg).await?;
                cards::delete(&self.s.db, &book, name, &self.pre()).await?;
            }
            Path::Book(seg) => {
                let book = self.book(seg).await?;
                books::delete(&self.s.db, &self.viewer, self.manager(), book.id).await?;
            }
            _ => return Ok(status(StatusCode::FORBIDDEN, "not deletable")),
        }
        Ok(StatusCode::NO_CONTENT.into_response())
    }

    /// Extended MKCOL of an address book: a new book in the member's own space.
    async fn mkaddressbook(&self, path: &Path) -> Result<Response, Error> {
        let Path::Book(seg) = path else {
            return Ok(status(
                StatusCode::FORBIDDEN,
                "address books go in /dav/addressbooks/",
            ));
        };
        let Ok(id) = Uuid::parse_str(seg) else {
            return Ok(status(
                StatusCode::FORBIDDEN,
                "name new address books with a UUID",
            ));
        };
        if sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM address_books WHERE id = $1)",
        )
        .bind(id)
        .fetch_one(&self.s.db)
        .await?
        {
            return Ok(status(StatusCode::METHOD_NOT_ALLOWED, "it already exists"));
        }
        let x = parse_xml(self.body)?;
        let name = x
            .set
            .iter()
            .find(|(n, _)| is(n, DAV, "displayname"))
            .map(|(_, v)| v.trim().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "Contacts".into());
        books::create_with_id(
            &self.s.db,
            &self.viewer,
            self.manager(),
            id,
            NewAddressBook {
                name,
                color: None,
                space: Some(Space::Mine),
                agent_access: None,
            },
        )
        .await?;
        Ok(StatusCode::CREATED.into_response())
    }

    async fn mkcalendar(&self, path: &Path) -> Result<Response, Error> {
        let Path::Calendar(seg) = path else {
            return Ok(status(
                StatusCode::FORBIDDEN,
                "calendars go in /dav/calendars/",
            ));
        };
        let Ok(id) = Uuid::parse_str(seg) else {
            return Ok(status(
                StatusCode::FORBIDDEN,
                "name new calendars with a UUID",
            ));
        };
        if calendars::get(&self.s.db, &Viewer::system(self.ctx.household_id), id)
            .await
            .is_ok()
            || sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM calendars WHERE id = $1)",
            )
            .bind(id)
            .fetch_one(&self.s.db)
            .await?
        {
            return Ok(status(StatusCode::METHOD_NOT_ALLOWED, "it already exists"));
        }
        let x = parse_xml(self.body)?;
        let get = |ns: &str, l: &str| {
            x.set
                .iter()
                .find(|(n, _)| is(n, ns, l))
                .map(|(_, v)| v.trim().to_string())
        };
        let name = get(DAV, "displayname")
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "Calendar".into());
        calendars::create_with_id(
            &self.s.db,
            &self.viewer,
            self.manager(),
            id,
            NewCalendar {
                name,
                color: get(ICAL, "calendar-color")
                    .and_then(|c| color_of(&c))
                    .map(String::from),
                space: Some(Space::Mine),
                agent_access: None,
                default_reminders: None,
            },
        )
        .await?;
        Ok(StatusCode::CREATED.into_response())
    }

    async fn proppatch(&self, path: &Path) -> Result<Response, Error> {
        if let Path::Book(seg) = path {
            return self.proppatch_book(seg).await;
        }
        let Path::Calendar(seg) = path else {
            return Ok(status(
                StatusCode::FORBIDDEN,
                "only calendars have settable properties",
            ));
        };
        let cal = self.calendar(seg).await?;
        let x = parse_xml(self.body)?;
        let mut input = UpdateCalendar::default();
        let mut ok = Vec::new();
        let mut refused = Vec::new();
        for (n, v) in &x.set {
            if is(n, DAV, "displayname") && !v.trim().is_empty() {
                input.name = Some(v.trim().to_string());
            } else if is(n, ICAL, "calendar-color") && color_of(v).is_some() {
                input.color = color_of(v).map(String::from);
            } else if is(n, ICAL, "calendar-order") && v.trim().parse::<i32>().is_ok() {
                input.position = v.trim().parse().ok();
            } else {
                refused.push(n.clone());
                continue;
            }
            ok.push(n.clone());
        }
        let status_of = |code: &str, list: &[Name]| -> String {
            let mut s = String::from("<d:propstat><d:prop>");
            for n in list {
                s.push_str(&empty_el(n));
            }
            s.push_str(&format!(
                "</d:prop><d:status>HTTP/1.1 {code}</d:status></d:propstat>"
            ));
            s
        };
        let applied =
            calendars::update(&self.s.db, &self.viewer, self.manager(), cal.id, input).await;
        let mut body = format!("<d:response><d:href>{}</d:href>", esc(&cal_href(cal.id)));
        match applied {
            Ok(_) => {
                if !ok.is_empty() {
                    body.push_str(&status_of("200 OK", &ok));
                }
                if !refused.is_empty() {
                    body.push_str(&status_of("403 Forbidden", &refused));
                }
            }
            Err(Error::Forbidden(_)) => {
                ok.extend(refused);
                body.push_str(&status_of("403 Forbidden", &ok));
            }
            Err(e) => return Err(e),
        }
        body.push_str("</d:response>");
        Ok(multistatus(vec![body], None))
    }
}

impl Req<'_> {
    /// An address book's name is the one property clients may set.
    async fn proppatch_book(&self, seg: &str) -> Result<Response, Error> {
        let book = self.book(seg).await?;
        let x = parse_xml(self.body)?;
        let mut input = UpdateAddressBook::default();
        let mut ok = Vec::new();
        let mut refused = Vec::new();
        for (n, v) in &x.set {
            if is(n, DAV, "displayname") && !v.trim().is_empty() {
                input.name = Some(v.trim().to_string());
                ok.push(n.clone());
            } else {
                refused.push(n.clone());
            }
        }
        let status_of = |code: &str, list: &[Name]| -> String {
            let mut s = String::from("<d:propstat><d:prop>");
            for n in list {
                s.push_str(&empty_el(n));
            }
            s.push_str(&format!(
                "</d:prop><d:status>HTTP/1.1 {code}</d:status></d:propstat>"
            ));
            s
        };
        let applied = if ok.is_empty() {
            Ok(book.clone())
        } else {
            books::update(&self.s.db, &self.viewer, self.manager(), book.id, input).await
        };
        let mut body = format!("<d:response><d:href>{}</d:href>", esc(&book_href(book.id)));
        match applied {
            Ok(_) => {
                if !ok.is_empty() {
                    body.push_str(&status_of("200 OK", &ok));
                }
                if !refused.is_empty() {
                    body.push_str(&status_of("403 Forbidden", &refused));
                }
            }
            Err(Error::Forbidden(_)) => {
                ok.extend(refused);
                body.push_str(&status_of("403 Forbidden", &ok));
            }
            Err(e) => return Err(e),
        }
        body.push_str("</d:response>");
        Ok(multistatus(vec![body], None))
    }
}

fn invalid_sync_token() -> Response {
    (
        StatusCode::FORBIDDEN,
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<d:error xmlns:d=\"DAV:\"><d:valid-sync-token/></d:error>",
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        assert_eq!(Path::parse("/dav/"), Some(Path::Root));
        assert_eq!(Path::parse("/dav/calendars/"), Some(Path::Home));
        assert_eq!(
            Path::parse("/dav/calendars/abc/x%40y.ics"),
            Some(Path::Object("abc".into(), "x@y.ics".into()))
        );
        assert_eq!(
            Path::of_href("https://h.example/dav/calendars/abc/1.ics"),
            Some(Path::Object("abc".into(), "1.ics".into()))
        );
        assert_eq!(Path::parse("/dav/addressbooks/"), Some(Path::BookHome));
        assert_eq!(
            Path::parse("/dav/addressbooks/b/a%20b.vcf"),
            Some(Path::Card("b".into(), "a b.vcf".into()))
        );
        assert_eq!(Path::parse("/api/x"), None);
        assert_eq!(encode("a b@c.ics"), "a%20b@c.ics");
    }

    #[test]
    fn colors() {
        assert_eq!(color_of("#3B82F6FF"), Some("blue"));
        assert_eq!(color_of("#FF2D55"), Some("red"));
        assert_eq!(color_of("nope"), None);
    }

    #[test]
    fn reads_requests() {
        let x = parse_xml(
            br#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/">
            <d:prop><d:displayname/><cs:getctag/><d:resourcetype/></d:prop></d:propfind>"#,
        )
        .unwrap();
        assert_eq!(x.props.len(), 3);
        assert!(x.props.contains(&(CS.into(), "getctag".into())));
        let x = parse_xml(
            br#"<d:sync-collection xmlns:d="DAV:"><d:sync-token>http://homy.app/ns/sync/4</d:sync-token>
            <d:sync-level>1</d:sync-level><d:prop><d:getetag/></d:prop></d:sync-collection>"#,
        )
        .unwrap();
        assert_eq!(x.sync_token.as_deref(), Some("http://homy.app/ns/sync/4"));
        assert_eq!(x.root, Some((DAV.into(), "sync-collection".into())));
        let x = parse_xml(
            br#"<d:propertyupdate xmlns:d="DAV:" xmlns:a="http://apple.com/ns/ical/"><d:set><d:prop>
            <d:displayname>Sport &amp; fun</d:displayname><a:calendar-color>#FF2D55</a:calendar-color></d:prop></d:set></d:propertyupdate>"#,
        )
        .unwrap();
        assert_eq!(x.set.len(), 2);
        assert_eq!(x.set[0].1, "Sport & fun");
        assert_eq!(x.set[1].1, "#FF2D55");
        let x = parse_xml(
            br#"<c:calendar-multiget xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
            <d:prop><d:getetag/><c:calendar-data/></d:prop><d:href>/dav/calendars/a/1.ics</d:href></c:calendar-multiget>"#,
        )
        .unwrap();
        assert_eq!(x.hrefs, ["/dav/calendars/a/1.ics"]);
        assert!(parse_xml(b"").unwrap().allprop);
    }
}
