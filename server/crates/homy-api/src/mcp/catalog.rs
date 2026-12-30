//! What agents may reach of the API besides the assistant's own tools, read from the OpenAPI
//! document: a new route is there as soon as it exists.
//!
//! Each area (a tag of the API) is open or closed, and the routes of an open area that stay with the
//! member are named one by one. The tests below fail when a new area, or a new route that may reach
//! people or secrets, isn't decided on.

use homy_core::apps::AppId;
use serde_json::{Value, json};

/// Whether an area is for agents.
#[derive(Clone, Copy)]
enum Area {
    /// All its routes, but those in [`KEPT`]. With the app it belongs to.
    Open(Option<AppId>),
    /// None, but those in [`ALSO`]. With the reason.
    Closed(#[allow(dead_code)] &'static str),
}

use Area::{Closed, Open};

const AREAS: &[(&str, Area)] = &[
    ("accounts", Open(Some(AppId::Money))),
    ("activity", Open(None)),
    ("agents", Closed("who may act for the member")),
    ("ai", Closed("settings with keys")),
    ("assistant", Closed("the member's own conversations")),
    ("auth", Closed("signing in")),
    ("budget", Open(Some(AppId::Money))),
    // Each calendar and address book says what agents may do with it. Their tools follow that; the
    // routes, made for the member, don't.
    (
        "calendar",
        Closed("its tools follow each calendar's setting for agents"),
    ),
    ("channels", Closed("settings with keys")),
    ("chores", Open(Some(AppId::Chores))),
    (
        "connections",
        Closed("accounts outside Homy; mail has its own tools"),
    ),
    (
        "contacts",
        Closed("its tools follow each address book's setting for agents"),
    ),
    ("devices", Closed("for the phone app")),
    ("digests", Closed("sends mail")),
    ("documents", Open(Some(AppId::Documents))),
    (
        "ext",
        Closed("for added apps, with a token of their own; agents have the same data"),
    ),
    (
        "external-apps",
        Closed("the owner adds apps; their tools are the assistant's"),
    ),
    ("files", Open(None)),
    ("households", Closed("who is in the household")),
    ("inbox", Open(None)),
    ("instance", Closed("the installation")),
    ("invoices", Open(Some(AppId::Money))),
    ("logs", Closed("has its own tools and permission")),
    ("mailboxes", Closed("mail has its own tools and permission")),
    ("members", Closed("what members may do")),
    ("merchants", Open(Some(AppId::Money))),
    ("money", Open(Some(AppId::Money))),
    ("photos", Open(Some(AppId::Photos))),
    ("portability", Closed("everything at once")),
    ("remote", Closed("the installation")),
    ("share", Closed("for visitors with a link")),
    ("shopping", Open(Some(AppId::Shopping))),
    ("rewards", Open(Some(AppId::Rewards))),
    (
        "spaces",
        Closed("who sees what; `list_spaces` and `share_item` are tools"),
    ),
    ("storage", Closed("where the household's files are")),
    ("subscriptions", Open(Some(AppId::Money))),
    ("system", Closed("nothing for agents")),
    ("todo", Open(Some(AppId::Todo))),
    ("uploads", Closed("parts of big files, for the app")),
];

/// Routes of closed areas that agents may use.
const ALSO: &[&str] = &["list_members"];

/// Routes of open areas that stay with the member.
const KEPT: &[&str] = &[
    // Links that open without an account.
    "create_todo_share",
    "decide_todo_share",
    "files_decide_share",
    "files_revoke_share",
    "files_share",
    "files_shares",
    "files_update_share",
    "list_todo_shares",
    "revoke_todo_share",
    "update_todo_share",
    // What visitors sent, for a person to look at.
    "decide_visitor_photos",
    "visitor_photo_thumbnail",
    "visitor_photos",
    // Passwords.
    "files_app_passwords",
    "files_create_app_password",
    "files_revoke_app_password",
    // Answers that go out by mail, and the invitations found in the member's mail.
    "answer_cancelled_invitation",
    "answer_mail_invitation",
    "feed_inbox",
    // Archives, videos and PDFs made to download, which an agent can't look into.
    "export_tax_report",
    "files_zip",
    "files_zip_selection",
    "photo_stream",
    "photo_video",
];

/// Routes that take something away, though not with `DELETE`.
const DELETES: &[&str] = &[
    "clear_shopping_list",
    "compress_library",
    "compress_photo",
    "files_delete",
    "files_empty_trash",
    "files_purge",
    "merge_merchant",
    "merge_person",
];

/// Routes that change nothing, though not with `GET`.
const READS: &[&str] = &["estimate_compression", "parse_qr"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Read,
    Change,
    Delete,
}

impl Kind {
    /// The tool that runs it.
    pub fn tool(self) -> &'static str {
        match self {
            Kind::Read => "operation_read",
            Kind::Change => "operation_change",
            Kind::Delete => "operation_delete",
        }
    }
}

#[derive(Debug)]
pub struct Param {
    pub name: String,
    pub in_path: bool,
    pub required: bool,
    pub schema: Value,
}

#[derive(Debug)]
pub struct Body {
    pub required: bool,
    pub schema: Value,
    /// The field that takes a file, for a form.
    pub file: Option<String>,
    pub form: bool,
}

#[derive(Debug)]
pub struct Operation {
    pub id: String,
    pub method: String,
    pub path: String,
    pub area: &'static str,
    pub app: Option<AppId>,
    pub kind: Kind,
    pub about: String,
    pub params: Vec<Param>,
    pub body: Option<Body>,
}

impl Operation {
    /// In a list: enough to choose it.
    pub fn brief(&self) -> Value {
        let mut needs: Vec<&str> = self
            .params
            .iter()
            .filter(|p| p.required)
            .map(|p| p.name.as_str())
            .collect();
        if self.body.as_ref().is_some_and(|b| b.required) {
            needs.push("body");
        }
        json!({"operation": self.id, "tool": self.kind.tool(), "area": self.area,
            "about": self.about, "needs": needs})
    }

    /// Everything needed to run it.
    pub fn full(&self) -> Value {
        let params: serde_json::Map<String, Value> = self
            .params
            .iter()
            .map(|p| {
                let mut s = p.schema.clone();
                if p.required
                    && let Some(o) = s.as_object_mut()
                {
                    o.insert("required".into(), true.into());
                }
                (p.name.clone(), s)
            })
            .collect();
        let mut out = json!({"operation": self.id, "tool": self.kind.tool(), "area": self.area,
            "about": self.about, "params": params});
        if let Some(b) = &self.body {
            out["body"] = b.schema.clone();
            if b.file.is_some() {
                out["file"] = "Give the file in `file`, not in `body`.".into();
            }
        }
        out
    }

    /// How well it answers a search, 0 when not at all.
    fn score(&self, words: &[String]) -> usize {
        let id = self.id.to_lowercase();
        let rest = format!("{} {} {}", self.area, self.path, self.about).to_lowercase();
        words
            .iter()
            .map(|w| {
                if id.split('_').any(|part| stem(part) == *w) {
                    3
                } else if id.contains(w.as_str()) {
                    2
                } else {
                    usize::from(rest.contains(w.as_str()))
                }
            })
            .sum()
    }
}

/// `goals` and `goal`, `categories` and `category` are the same word.
fn stem(w: &str) -> String {
    match w {
        w if w.len() > 4 && w.ends_with("ies") => w[..w.len() - 3].into(),
        w if w.len() > 4 && w.ends_with('y') => w[..w.len() - 1].into(),
        w if w.len() > 3 && w.ends_with('s') => w[..w.len() - 1].into(),
        w => w.into(),
    }
}

pub struct Catalog(Vec<Operation>);

const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

fn kind(id: &str, method: &str) -> Kind {
    if DELETES.contains(&id) || (method == "delete") {
        Kind::Delete
    } else if method == "get" || READS.contains(&id) {
        Kind::Read
    } else {
        Kind::Change
    }
}

/// The app of an open route, or `None` when it isn't for agents.
fn open(tag: &str, id: &str) -> Option<(&'static str, Option<AppId>)> {
    let (name, area) = AREAS.iter().find(|(t, _)| *t == tag)?;
    match area {
        Open(app) if !KEPT.contains(&id) => Some((name, *app)),
        Closed(_) if ALSO.contains(&id) => Some((name, None)),
        _ => None,
    }
}

impl Catalog {
    /// From the OpenAPI document. A route in an area nobody decided on is left out.
    pub fn new(doc: &Value) -> Self {
        let parts = &doc["components"]["schemas"];
        let mut out = vec![];
        for (method, path, o) in routes(doc) {
            let id = o["operationId"].as_str().unwrap_or_default();
            let Some((area, app)) = open(o["tags"][0].as_str().unwrap_or_default(), id) else {
                continue;
            };
            out.push(Operation {
                id: id.into(),
                method: method.to_uppercase(),
                path: path.into(),
                area,
                app,
                kind: kind(id, method),
                about: about(id, o),
                params: params(o, parts),
                body: body(o, parts),
            });
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Catalog(out)
    }

    pub fn get(&self, id: &str) -> Option<&Operation> {
        self.0.iter().find(|o| o.id == id)
    }

    /// The operations `may` lets through that match, best first; all of them without words.
    pub fn find(&self, words: &str, may: impl Fn(&Operation) -> bool) -> Vec<&Operation> {
        let words: Vec<String> = words
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 1)
            .map(stem)
            .collect();
        let mut found: Vec<(usize, &Operation)> = self
            .0
            .iter()
            .filter(|o| may(o))
            .map(|o| (o.score(&words), o))
            .filter(|(s, _)| words.is_empty() || *s > 0)
            .collect();
        found.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
        found.into_iter().map(|(_, o)| o).collect()
    }
}

fn routes(doc: &Value) -> impl Iterator<Item = (&str, &str, &Value)> {
    doc["paths"]
        .as_object()
        .into_iter()
        .flatten()
        .flat_map(|(path, methods)| {
            METHODS
                .iter()
                .filter_map(move |m| Some((*m, path.as_str(), methods.get(m)?)))
        })
}

/// What it does, in one line: its documentation, else its name in words.
fn about(id: &str, o: &Value) -> String {
    let text = [&o["summary"], &o["description"]]
        .iter()
        .filter_map(|v| v.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        id.replace('_', " ")
    } else {
        text
    }
}

fn params(o: &Value, parts: &Value) -> Vec<Param> {
    o["parameters"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| matches!(p["in"].as_str(), Some("path" | "query")))
        .map(|p| {
            let mut schema = inline(&p["schema"], parts, 0);
            if let (Some(s), Some(d)) = (schema.as_object_mut(), p["description"].as_str()) {
                s.insert("description".into(), d.into());
            }
            Param {
                name: p["name"].as_str().unwrap_or_default().into(),
                in_path: p["in"] == "path",
                required: p["required"] == true,
                schema,
            }
        })
        .collect()
}

fn body(o: &Value, parts: &Value) -> Option<Body> {
    let b = &o["requestBody"];
    let (kind, content) = b["content"].as_object()?.iter().next()?;
    let form = kind == "multipart/form-data";
    let mut schema = inline(&content["schema"], parts, 0);
    let file = if form { take_file(&mut schema) } else { None };
    Some(Body {
        required: file.is_none() && b["required"] == true,
        schema,
        file,
        form,
    })
}

/// Take the file out of a form's fields: it has an argument of its own.
fn take_file(form: &mut Value) -> Option<String> {
    let fields = form["properties"].as_object_mut()?;
    let name = fields
        .iter()
        .find(|(_, f)| f["format"] == "binary" || f["items"]["format"] == "binary")?
        .0
        .clone();
    fields.remove(&name);
    if let Some(r) = form["required"].as_array_mut() {
        r.retain(|n| n != name.as_str());
    }
    Some(name)
}

/// Schemas inside one another, at most.
const DEPTH: usize = 6;

/// A schema with the shared ones it names put in place.
fn inline(v: &Value, parts: &Value, depth: usize) -> Value {
    match v {
        Value::Object(o) => {
            let named = o
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|r| r.rsplit('/').next());
            if let Some(name) = named {
                if depth >= DEPTH {
                    return json!({"type": "object", "description": name});
                }
                let mut s = inline(&parts[name], parts, depth + 1);
                // What the field says about itself is closer than what its type says.
                if let (Some(d), Some(s)) = (o.get("description"), s.as_object_mut()) {
                    s.insert("description".into(), d.clone());
                }
                return s;
            }
            o.iter()
                .map(|(k, v)| (k.clone(), inline(v, parts, depth)))
                .collect::<serde_json::Map<_, _>>()
                .into()
        }
        Value::Array(a) => a.iter().map(|v| inline(v, parts, depth)).collect(),
        v => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn doc() -> Value {
        serde_json::to_value(crate::openapi()).unwrap()
    }

    /// Words of a route that may reach people, secrets or places outside the household.
    const DELICATE: &[&str] = &[
        "password",
        "token",
        "secret",
        "key",
        "share",
        "link",
        "invit",
        "approv",
        "decid",
        "decision",
        "oauth",
        "sign",
        "feed",
        "profile",
        "send",
        "mail",
        "visitor",
        "export",
        "connect",
        "member",
        "allowance",
        "webhook",
        "publish",
    ];

    /// Delicate words, and yet fine for an agent.
    const LOOKED_AT: &[&str] = &[
        // Money between members, kept in Homy.
        "create_shared_expense",
        "delete_shared_expense",
        "settle_shared",
        "set_allowance",
        "shared_summary",
        "stop_allowance",
        // A parent confirms a chore, or what a child did for a reward: only a parent's agent can.
        "decide_chore",
        "decide_reward",
        // An entry's link to its document.
        "unlink_entry",
        "list_members",
    ];

    /// Words of a route that may take something away.
    const DESTRUCTIVE: &[&str] = &[
        "delete", "purge", "empty", "clear", "merge", "remove", "compress",
    ];
    /// Destructive words, and yet nothing goes.
    const HARMLESS: &[&str] = &[
        "compression_status",
        "estimate_compression",
        // Packs a copy.
        "files_compress",
    ];

    #[test]
    fn every_area_is_decided() {
        let doc = doc();
        let known: BTreeSet<&str> = AREAS.iter().map(|(t, _)| *t).collect();
        let used: BTreeSet<&str> = routes(&doc)
            .map(|(_, _, o)| o["tags"][0].as_str().unwrap_or("(no tag)"))
            .collect();
        assert_eq!(
            used, known,
            "an area of the API is new or gone: decide in AREAS (mcp/catalog.rs) whether agents may use it"
        );
    }

    #[test]
    fn every_app_reaches_agents() {
        for app in AppId::ALL {
            let routes = AREAS
                .iter()
                .any(|(_, a)| matches!(a, Open(Some(x)) if *x == app));
            let tools = !homy_core::apps::tools(app).is_empty();
            assert!(
                routes || tools,
                "agents can do nothing with {}",
                app.as_str()
            );
        }
    }

    #[test]
    fn delicate_routes_are_decided() {
        let c = Catalog::new(&doc());
        let has = |o: &Operation, words: &[&str]| {
            let text = format!("{} {}", o.id, o.path);
            words.iter().any(|w| text.contains(w))
        };
        let undecided: Vec<&str> =
            c.0.iter()
                .filter(|o| has(o, DELICATE) && !LOOKED_AT.contains(&o.id.as_str()))
                .map(|o| o.id.as_str())
                .collect();
        assert!(
            undecided.is_empty(),
            "may agents use {undecided:?}? Put each in KEPT or LOOKED_AT (mcp/catalog.rs)"
        );
        let undecided: Vec<&str> = c
            .0
            .iter()
            .filter(|o| {
                o.kind != Kind::Delete && has(o, DESTRUCTIVE) && !HARMLESS.contains(&o.id.as_str())
            })
            .map(|o| o.id.as_str())
            .collect();
        assert!(
            undecided.is_empty(),
            "do {undecided:?} take something away? Put each in DELETES or HARMLESS (mcp/catalog.rs)"
        );
    }

    #[test]
    fn named_routes_exist() {
        let doc = doc();
        let ids: BTreeSet<&str> = routes(&doc)
            .filter_map(|(_, _, o)| o["operationId"].as_str())
            .collect();
        for id in [ALSO, KEPT, DELETES, READS, LOOKED_AT, HARMLESS].concat() {
            assert!(
                ids.contains(id),
                "{id} is gone: take it out of mcp/catalog.rs"
            );
        }
    }

    #[test]
    fn operations_say_how_to_run_them() {
        let c = Catalog::new(&doc());
        let o = c.get("create_chore").unwrap();
        assert_eq!((o.kind, o.app), (Kind::Change, Some(AppId::Chores)));
        let full = o.full();
        assert!(full["body"]["properties"].is_object(), "{full}");
        let o = c.get("upload_document").unwrap();
        assert_eq!(o.body.as_ref().unwrap().file.as_deref(), Some("file"));
        assert!(o.full()["body"]["properties"].get("file").is_none());
        for o in &c.0 {
            let text = o.full().to_string();
            assert!(!text.contains("$ref"), "{}", o.id);
            assert!(text.len() < 40_000, "{} takes {} bytes", o.id, text.len());
        }
        assert!(c.get("files_share").is_none());
        assert!(c.get("create_token").is_none());
        assert_eq!(c.get("files_delete").unwrap().kind, Kind::Delete);
    }

    #[test]
    fn a_search_finds_what_is_meant() {
        let c = Catalog::new(&doc());
        let first = |q: &str| {
            c.find(q, |_| true)
                .iter()
                .take(5)
                .map(|o| o.id.clone())
                .collect::<Vec<_>>()
        };
        for (q, id) in [
            ("savings goals", "list_goals"),
            ("create album", "create_album"),
            ("mark a chore as done", "complete_chore"),
            ("budget category", "set_budget"),
            ("rename file", "files_rename"),
            ("trash", "files_trash"),
        ] {
            assert!(first(q).iter().any(|x| x == id), "{q}: {:?}", first(q));
        }
        assert!(c.find("zzzz", |_| true).is_empty());
    }
}
