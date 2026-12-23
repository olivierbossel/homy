//! CalDAV (RFC 4791) for calendar apps: the member's calendars at `/dav/calendars/<id>/`, events
//! as `<name>.ics` objects, sync with `sync-collection` (RFC 6578). Clients sign in with HTTP
//! Basic: the member's email and an app password.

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
    households::Role,
    spaces::{Space, Viewer},
};
use quick_xml::{events::Event as XmlEvent, name::ResolveResult, reader::NsReader};
use uuid::Uuid;

const DAV: &str = "DAV:";
const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
const CS: &str = "http://calendarserver.org/ns/";
const ICAL: &str = "http://apple.com/ns/ical/";
const SYNC_PREFIX: &str = "http://homy.app/ns/sync/";

/// Calendar colors as hex, for clients (`calendar-color`).
const HEX: &[(&str, &str)] = &[
    ("violet", "#8E6CD8"),
    ("blue", "#3B82F6"),
    ("teal", "#14B8A6"),
    ("green", "#22C55E"),
    ("amber", "#F59E0B"),
    ("orange", "#F97316"),
    ("red", "#EF4444"),
    ("pink", "#EC4899"),
];

fn hex_of(color: &str) -> &'static str {
    HEX.iter()
        .find(|(n, _)| *n == color)
        .map(|(_, h)| *h)
        .unwrap_or("#8E6CD8")
}

/// The named color nearest to a client's `#RRGGBB[AA]`.
fn color_of(hex: &str) -> Option<&'static str> {
    let rgb = |h: &str| -> Option<(i32, i32, i32)> {
        let h = h.trim().trim_start_matches('#');
        let p = |i: usize| i32::from_str_radix(h.get(i..i + 2)?, 16).ok();
        Some((p(0)?, p(2)?, p(4)?))
    };
    let (r, g, b) = rgb(hex)?;
    HEX.iter()
        .filter_map(|(n, h)| {
            let (r2, g2, b2) = rgb(h)?;
            Some((n, (r - r2).pow(2) + (g - g2).pow(2) + (b - b2).pow(2)))
        })
        .min_by_key(|(_, d)| *d)
        .map(|(n, _)| *n)
}

// ---------------------------------------------------------------- entry points

/// `/.well-known/caldav` sends clients to the DAV root.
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
        "sign in with your email and an app password from Homy → Calendar → Sync",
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
            [("DAV", "1, 3, calendar-access"), ("Allow", ALLOW)],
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
    // A household without Calendar has no CalDAV.
    if !ctx.apps.contains(AppId::Calendar) {
        return status(StatusCode::NOT_FOUND, "not found");
    }
    let req = Req {
        s: &s,
        ctx: &ctx,
        viewer: Viewer::of(&ctx),
        email,
        headers: &headers,
        body: &body,
    };
    let path = match Path::parse(uri.path()) {
        Some(p) => p,
        None => return status(StatusCode::NOT_FOUND, "not found"),
    };
    let r = match method.as_str() {
        "PROPFIND" => req.propfind(&path).await,
        "REPORT" => req.report(&path).await,
        "GET" | "HEAD" => req.get(&path, method == Method::HEAD).await,
        "PUT" => req.put(&path).await,
        "DELETE" => req.delete(&path).await,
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
         xmlns:ic=\"http://apple.com/ns/ical/\">",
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
    Calendar { cal: &'a Calendar, ctag: i64 },
    Object { etag: &'a str, ics: Option<&'a str> },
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

    fn can_edit(&self, cal: &Calendar) -> bool {
        cal.owner_id.is_some() || self.manager()
    }

    fn prop(&self, n: &Name, t: &Target) -> Option<String> {
        let principal = "<d:href>/dav/principal/</d:href>";
        Some(match t {
            _ if is(n, DAV, "current-user-principal") => {
                format!("<d:current-user-principal>{principal}</d:current-user-principal>")
            }
            Target::Principal | Target::Home if is(n, CALDAV, "calendar-home-set") => {
                "<c:calendar-home-set><d:href>/dav/calendars/</d:href></c:calendar-home-set>".into()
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
            Target::Home if is(n, DAV, "resourcetype") => {
                "<d:resourcetype><d:collection/></d:resourcetype>".into()
            }
            Target::Home if is(n, DAV, "displayname") => {
                "<d:displayname>Homy</d:displayname>".into()
            }
            Target::Calendar { .. } | Target::Home if is(n, DAV, "owner") => {
                format!("<d:owner>{principal}</d:owner>")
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
                if cal.source != "ics" {
                    p.push_str("<d:privilege><d:write-content/></d:privilege><d:privilege><d:bind/></d:privilege><d:privilege><d:unbind/></d:privilege>");
                    if self.can_edit(cal) {
                        p.push_str("<d:privilege><d:write/></d:privilege><d:privilege><d:write-properties/></d:privilege>");
                    }
                }
                p.push_str("</d:current-user-privilege-set>");
                p
            }
            Target::Home | Target::Principal if is(n, DAV, "current-user-privilege-set") => {
                "<d:current-user-privilege-set><d:privilege><d:read/></d:privilege></d:current-user-privilege-set>".into()
            }
            Target::Object { .. } if is(n, DAV, "resourcetype") => "<d:resourcetype/>".into(),
            Target::Object { etag, .. } if is(n, DAV, "getetag") => {
                format!("<d:getetag>{}</d:getetag>", esc(etag))
            }
            Target::Object { .. } if is(n, DAV, "getcontenttype") => {
                "<d:getcontenttype>text/calendar; charset=utf-8; component=vevent</d:getcontenttype>".into()
            }
            Target::Object { ics: Some(ics), .. } if is(n, CALDAV, "calendar-data") => {
                format!("<c:calendar-data>{}</c:calendar-data>", esc(ics))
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
                    },
                ));
            }
        }
        Ok(multistatus(out, None))
    }

    async fn report(&self, path: &Path) -> Result<Response, Error> {
        let x = parse_xml(self.body)?;
        let names = Self::names(&x);
        let Path::Calendar(seg) = path else {
            // Principal searches and the like: nothing to report.
            return Ok(multistatus(vec![], None));
        };
        let cal = self.calendar(seg).await?;
        let wants_data = names.iter().any(|n| is(n, CALDAV, "calendar-data"));
        let root = x.root.clone().unwrap_or_default();
        let objects = |only: Option<Vec<String>>| {
            let db = self.s.db.clone();
            async move {
                if wants_data {
                    dav::get_many(&db, cal.id, only.as_deref()).await.map(|v| {
                        v.into_iter()
                            .map(|o| (o.name, o.etag, Some(o.ics)))
                            .collect::<Vec<_>>()
                    })
                } else {
                    dav::list(&db, cal.id, only.as_deref())
                        .await
                        .map(|v| v.into_iter().map(|o| (o.name, o.etag, None)).collect())
                }
            }
        };
        let render = |list: Vec<(String, String, Option<String>)>| -> Vec<String> {
            list.iter()
                .map(|(name, etag, ics)| {
                    self.answer(
                        &obj_href(cal.id, name),
                        &names,
                        &Target::Object {
                            etag,
                            ics: ics.as_deref(),
                        },
                    )
                })
                .collect()
        };
        match (root.0.as_str(), root.1.as_str()) {
            (CALDAV, "calendar-multiget") => {
                let wanted: Vec<String> = x
                    .hrefs
                    .iter()
                    .filter_map(|h| match Path::of_href(h) {
                        Some(Path::Object(c, n)) if c == seg.as_str() => Some(n),
                        _ => None,
                    })
                    .collect();
                let found = objects(Some(wanted.clone())).await?;
                let mut out = render(found.clone());
                for w in wanted {
                    if !found.iter().any(|f| f.0 == w) {
                        out.push(gone(&obj_href(cal.id, &w)));
                    }
                }
                Ok(multistatus(out, None))
            }
            (CALDAV, "calendar-query") => Ok(multistatus(render(objects(None).await?), None)),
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
                    let now = dav::position(&self.s.db, cal.id).await?;
                    return Ok(multistatus(render(objects(None).await?), Some(now)));
                }
                let (changed, now) = match dav::changes(&self.s.db, cal.id, since).await {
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
                        out.push(gone(&obj_href(cal.id, n)));
                    }
                }
                Ok(multistatus(out, Some(now)))
            }
            _ => Ok(status(StatusCode::FORBIDDEN, "unsupported report")),
        }
    }

    async fn get(&self, path: &Path, head: bool) -> Result<Response, Error> {
        let Path::Object(seg, name) = path else {
            return Ok(status(StatusCode::OK, "Homy CalDAV"));
        };
        let cal = self.calendar(seg).await?;
        let o = dav::get_many(&self.s.db, cal.id, Some(std::slice::from_ref(name)))
            .await?
            .pop()
            .ok_or_else(|| Error::not_found("event"))?;
        let body = if head {
            Body::empty()
        } else {
            Body::from(o.ics)
        };
        Ok((
            StatusCode::OK,
            [
                (
                    header::CONTENT_TYPE,
                    "text/calendar; charset=utf-8".to_string(),
                ),
                (header::ETAG, o.etag),
            ],
            body,
        )
            .into_response())
    }

    async fn put(&self, path: &Path) -> Result<Response, Error> {
        let Path::Object(seg, name) = path else {
            return Ok(status(
                StatusCode::METHOD_NOT_ALLOWED,
                "PUT an event to a calendar",
            ));
        };
        let cal = self.calendar(seg).await?;
        let body = String::from_utf8_lossy(self.body);
        let (code, tag) =
            match dav::put(&self.s.db, &self.viewer, &cal, name, &body, &self.pre()).await? {
                Put::Created(t) => (StatusCode::CREATED, t),
                Put::Updated(t) => (StatusCode::NO_CONTENT, t),
            };
        Ok((code, [(header::ETAG, tag)]).into_response())
    }

    async fn delete(&self, path: &Path) -> Result<Response, Error> {
        match path {
            Path::Object(seg, name) => {
                let cal = self.calendar(seg).await?;
                if cal.source == "ics" {
                    return Err(Error::Forbidden("this calendar is read-only".into()));
                }
                dav::delete(&self.s.db, cal.id, name, &self.pre()).await?;
            }
            Path::Calendar(seg) => {
                let cal = self.calendar(seg).await?;
                calendars::delete(&self.s.db, &self.viewer, self.manager(), cal.id).await?;
            }
            _ => return Ok(status(StatusCode::FORBIDDEN, "not deletable")),
        }
        Ok(StatusCode::NO_CONTENT.into_response())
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
