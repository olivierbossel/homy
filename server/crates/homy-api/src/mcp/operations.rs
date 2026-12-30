//! The tools that reach the API's own routes: one to find them, and one each to read, change and
//! delete, so that an agent's program can ask before the last two.
//!
//! A route runs as it does for the app, with its checks, as the member the agent acts for.

use super::catalog::{Catalog, Kind, Operation};
use crate::{extract::Acting, state::AppState};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use homy_core::{
    Error, Result,
    assistant::ToolSpec,
    auth::AuthContext,
    connections::oauth::{query, urlencoding},
};
use homy_logs::{Entry, Level};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::sync::{Arc, OnceLock};
use tower::ServiceExt;

pub const FIND: &str = "find_operations";
/// Operations listed by one search; an area named is listed whole.
const LISTED: usize = 40;
/// Bytes read from an answer.
const MAX_ANSWER: usize = 3 * 1024 * 1024;

/// The API as agents reach it.
pub struct Platform {
    router: Router,
    doc: Arc<utoipa::openapi::OpenApi>,
    catalog: OnceLock<Catalog>,
}

/// What a tool gives back.
pub enum Answer {
    Text(String),
    /// A picture: its type and content.
    Image(String, Vec<u8>),
}

pub fn is_operation_tool(name: &str) -> bool {
    name == FIND || kind_of(name).is_some()
}

fn kind_of(tool: &str) -> Option<Kind> {
    [Kind::Read, Kind::Change, Kind::Delete]
        .into_iter()
        .find(|k| k.tool() == tool)
}

/// Whether this sign-in may do this kind of thing.
fn may(a: &AuthContext, kind: Kind) -> bool {
    a.rights.tools
        && match kind {
            Kind::Read => true,
            Kind::Change => a.policy.assistant_can_write,
            Kind::Delete => a.policy.assistant_can_write && a.rights.delete,
        }
}

fn may_run(a: &AuthContext, o: &Operation) -> bool {
    may(a, o.kind) && o.app.is_none_or(|app| a.apps.contains(app))
}

/// The tools this sign-in gets.
pub fn tools(a: &AuthContext) -> Vec<ToolSpec> {
    if !may(a, Kind::Read) {
        return vec![];
    }
    let mut out = vec![ToolSpec {
        name: FIND.into(),
        description: "Everything else Homy can do. Search it when no other tool does what the \
            member asks, before saying that it can't be done: files and folders, budgets, savings \
            goals, accounts, subscriptions, chores and pocket money, photo albums, the trash and \
            more. Each operation found says which tool runs it. Ask for one by name in \
            `operation` to see its arguments before running it."
            .into(),
        input_schema: json!({"type": "object", "properties": {
            "query": {"type": "string", "description": "A few English words, such as \
                \"create album\". Leave out to list everything"},
            "area": {"type": "string", "description": "Only this area, such as chores or files"},
            "operation": {"type": "string", "description": "The name of one operation, for its arguments"}}}),
    }];
    let run = |kind: Kind, about: &str| ToolSpec {
        name: kind.tool().into(),
        description: format!(
            "{about} The operation and its arguments come from {FIND}: look there first."
        ),
        input_schema: input(kind),
    };
    out.push(run(
        Kind::Read,
        "Run an operation that only looks something up.",
    ));
    if may(a, Kind::Change) {
        out.push(run(
            Kind::Change,
            "Run an operation that adds or changes something. Only do what the member asked for.",
        ));
    }
    if may(a, Kind::Delete) {
        out.push(run(
            Kind::Delete,
            "Run an operation that deletes, merges or replaces something. Some can't be undone: \
             say exactly what will go, and only go on once the member agreed.",
        ));
    }
    out
}

fn input(kind: Kind) -> Value {
    let mut fields = json!({
        "operation": {"type": "string", "description": "Its name"},
        "params": {"type": "object", "description": "Its params, by name"},
        "body": {"type": "object", "description": "Its body"},
    });
    if kind == Kind::Change {
        fields["file"] = json!({"type": "object", "description": "For an operation that takes a \
            file, up to 10 MB: give text, or base64",
            "properties": {"name": {"type": "string", "description": "With its extension"},
                "text": {"type": "string"}, "base64": {"type": "string"}},
            "required": ["name"]});
    }
    json!({"type": "object", "properties": fields, "required": ["operation"]})
}

#[derive(Deserialize)]
struct Find {
    #[serde(default)]
    query: String,
    area: Option<String>,
    operation: Option<String>,
}

#[derive(Deserialize)]
struct Run {
    operation: String,
    #[serde(default)]
    params: Option<Map<String, Value>>,
    body: Option<Value>,
    file: Option<File>,
}

#[derive(Deserialize)]
struct File {
    name: String,
    text: Option<String>,
    base64: Option<String>,
}

impl File {
    fn content(self) -> Result<(String, Vec<u8>)> {
        let bytes = match (self.text, self.base64) {
            (Some(t), None) => t.into_bytes(),
            (None, Some(b)) => BASE64
                .decode(b.split_whitespace().collect::<String>())
                .map_err(|_| Error::validation("the file isn't valid base64"))?,
            _ => return Err(Error::validation("give the file's text, or its base64")),
        };
        Ok((self.name, bytes))
    }
}

fn read<T: for<'de> Deserialize<'de>>(input: Value) -> Result<T> {
    serde_json::from_value(input).map_err(|e| Error::validation(format!("invalid input: {e}")))
}

impl Platform {
    pub fn new(
        router: Router<AppState>,
        state: AppState,
        doc: Arc<utoipa::openapi::OpenApi>,
    ) -> Self {
        Self {
            router: router.with_state(state),
            doc,
            catalog: OnceLock::new(),
        }
    }

    /// Read once, when an agent first asks.
    fn catalog(&self) -> &Catalog {
        self.catalog.get_or_init(|| {
            Catalog::new(&serde_json::to_value(self.doc.as_ref()).unwrap_or_default())
        })
    }

    pub async fn call(&self, a: &AuthContext, tool: &str, input: Value) -> Result<Answer> {
        match kind_of(tool) {
            Some(kind) => self.run(a, kind, read(input)?).await,
            None => self.find(a, read(input)?),
        }
    }

    fn known(&self, a: &AuthContext, id: &str) -> Result<&Operation> {
        self.catalog()
            .get(id.trim())
            .filter(|o| may_run(a, o))
            .ok_or_else(|| {
                Error::validation(format!(
                    "there is no operation {id} for you: search with {FIND}"
                ))
            })
    }

    fn find(&self, a: &AuthContext, f: Find) -> Result<Answer> {
        if let Some(id) = f.operation.as_deref().filter(|o| !o.trim().is_empty()) {
            return Ok(Answer::Text(self.known(a, id)?.full().to_string()));
        }
        let area = f.area.map(|a| a.trim().to_lowercase());
        let area = area.as_deref().filter(|a| !a.is_empty());
        let found = self.catalog().find(&f.query, |o| {
            may_run(a, o)
                && area.is_none_or(|x| o.area == x || o.app.is_some_and(|app| app.as_str() == x))
        });
        let shown = if area.is_some() { found.len() } else { LISTED };
        let mut out = json!({
            "operations": found.iter().take(shown).map(|o| o.brief()).collect::<Vec<_>>(),
        });
        if found.len() > shown {
            out["more"] = json!(found.len() - shown);
        }
        if found.is_empty() || found.len() > shown {
            let mut areas: Vec<&str> = self
                .catalog()
                .find("", |o| may_run(a, o))
                .iter()
                .map(|o| o.area)
                .collect();
            areas.sort_unstable();
            areas.dedup();
            out["areas"] = json!(areas);
        }
        Ok(Answer::Text(out.to_string()))
    }

    async fn run(&self, a: &AuthContext, kind: Kind, r: Run) -> Result<Answer> {
        let o = self.known(a, &r.operation)?;
        if o.kind != kind {
            return Err(Error::validation(format!(
                "{} runs with {}",
                o.id,
                o.kind.tool()
            )));
        }
        let started = std::time::Instant::now();
        let mut request = request(o, r)?;
        request.extensions_mut().insert(Acting(a.clone()));
        let answer = match self.router.clone().oneshot(request).await {
            Ok(r) => r,
            Err(e) => match e {},
        };
        let status = answer.status();
        // Which operation, never what it was asked or what it found.
        let failed = !status.is_success();
        Entry::new(
            Level::Info,
            if failed { "tool.failed" } else { "tool.called" },
            o.id.as_str(),
        )
        .status(status.as_u16())
        .took(started.elapsed())
        .with("tool", kind.tool())
        .with("operation", o.id.as_str())
        .with("app", o.app.map(|x| x.as_str()))
        .record();
        let kind = answer
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .unwrap_or_default()
            .to_string();
        let body = to_bytes(answer.into_body(), MAX_ANSWER).await;
        if failed {
            return Err(refusal(status, &body.unwrap_or_default()));
        }
        let body = body.map_err(|_| {
            Error::validation(
                "this is too big to give here: the member can open it in Homy (a picture has a thumbnail)",
            )
        })?;
        if body.is_empty() {
            return Ok(Answer::Text(json!({"done": true}).to_string()));
        }
        if matches!(
            kind.as_str(),
            "image/jpeg" | "image/png" | "image/webp" | "image/gif"
        ) {
            return Ok(Answer::Image(kind, body.to_vec()));
        }
        let readable = kind == "application/json" || kind.starts_with("text/");
        match String::from_utf8(body.to_vec()) {
            Ok(t) if readable => Ok(Answer::Text(t)),
            _ => Err(Error::validation(format!(
                "this is a {kind} file, which can't be given here: the member can open it in Homy"
            ))),
        }
    }
}

/// What the route said when it refused, as the member would read it.
fn refusal(status: StatusCode, body: &[u8]) -> Error {
    if status.is_server_error() {
        return Error::validation("something went wrong in Homy");
    }
    let said = serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(String::from))
        .unwrap_or_else(|| String::from_utf8_lossy(body).chars().take(500).collect());
    Error::validation(match said.trim() {
        "" => format!("refused ({})", status.as_u16()),
        s => s.to_string(),
    })
}

/// A param as it goes in an address.
fn word(name: &str, v: &Value) -> Result<Option<String>> {
    Ok(match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        Value::Bool(_) | Value::Number(_) => Some(v.to_string()),
        Value::Array(a) => {
            let mut words = vec![];
            for x in a {
                words.extend(word(name, x)?);
            }
            Some(words.join(","))
        }
        Value::Object(_) => {
            return Err(Error::validation(format!("{name} must be a single value")));
        }
    })
}

fn request(o: &Operation, r: Run) -> Result<Request<Body>> {
    let given = r.params.unwrap_or_default();
    if let Some(unknown) = given
        .keys()
        .find(|k| !o.params.iter().any(|p| p.name == **k))
    {
        let names: Vec<&str> = o.params.iter().map(|p| p.name.as_str()).collect();
        return Err(Error::validation(format!(
            "{} has no param {unknown}; it has: {}",
            o.id,
            if names.is_empty() {
                "none".into()
            } else {
                names.join(", ")
            }
        )));
    }
    let mut path = o.path.clone();
    let mut asked: Vec<(&str, String)> = vec![];
    for p in &o.params {
        let value = match given.get(&p.name) {
            Some(v) => word(&p.name, v)?,
            None => None,
        };
        match value {
            // `.` and `..` would name another route.
            Some(v) if p.in_path && !v.is_empty() && !v.chars().all(|c| c == '.') => {
                path = path.replace(&format!("{{{}}}", p.name), &urlencoding(&v));
            }
            Some(v) if !p.in_path => asked.push((&p.name, v)),
            _ if p.required => {
                return Err(Error::validation(format!("{} needs {}", o.id, p.name)));
            }
            _ => {}
        }
    }
    if !asked.is_empty() {
        let pairs: Vec<(&str, &str)> = asked.iter().map(|(k, v)| (*k, v.as_str())).collect();
        path = format!("{path}?{}", query(&pairs));
    }
    let http = Request::builder().method(o.method.as_str()).uri(path);
    let bad = |e: axum::http::Error| Error::validation(e.to_string());
    let Some(b) = &o.body else {
        return http.body(Body::empty()).map_err(bad);
    };
    if !b.form {
        if r.file.is_some() {
            return Err(Error::validation(format!("{} takes no file", o.id)));
        }
        return match r.body {
            None if b.required => Err(Error::validation(format!("{} needs a body", o.id))),
            None => http.body(Body::empty()).map_err(bad),
            Some(v) => http
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(v.to_string()))
                .map_err(bad),
        };
    }
    let file = match (&b.file, r.file) {
        (Some(field), Some(f)) => {
            let (name, content) = f.content()?;
            Some((field.as_str(), name, content))
        }
        (Some(_), None) => return Err(Error::validation(format!("{} needs a file", o.id))),
        (None, _) => None,
    };
    let boundary = format!("homy-{}", homy_core::new_id().simple());
    http.header(
        header::CONTENT_TYPE,
        format!("multipart/form-data; boundary={boundary}"),
    )
    .body(Body::from(form(&boundary, r.body, file)?))
    .map_err(bad)
}

fn form(
    boundary: &str,
    fields: Option<Value>,
    file: Option<(&str, String, Vec<u8>)>,
) -> Result<Vec<u8>> {
    // A name goes between quotes on a line of its own.
    let plain = |s: &str| s.replace(['"', '\r', '\n'], "_");
    let mut out = vec![];
    for (k, v) in fields
        .as_ref()
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let Some(v) = word(k, v)? else { continue };
        out.extend_from_slice(
            format!(
                "--{boundary}\r\ncontent-disposition: form-data; name=\"{}\"\r\n\r\n{v}\r\n",
                plain(k)
            )
            .as_bytes(),
        );
    }
    if let Some((field, name, content)) = file {
        let kind = homy_core::files::guess_mime(&name, None);
        out.extend_from_slice(
            format!(
                "--{boundary}\r\ncontent-disposition: form-data; name=\"{field}\"; filename=\"{}\"\r\n\
                 content-type: {kind}\r\n\r\n",
                plain(&name)
            )
            .as_bytes(),
        );
        out.extend_from_slice(&content);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    Ok(out)
}
