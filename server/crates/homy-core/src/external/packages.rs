//! The packages that come with Homy: a manifest and web files, in `apps/external/<id>/`.
//! Nothing here comes from outside, but the code of a package is treated as if it did.

use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::LazyLock;
use utoipa::ToSchema;

/// The format of `homy-app.json` and the version of the SDK that this server knows.
pub const MANIFEST: u32 = 1;
pub const SDK: u32 = 1;

/// What an app may ask for, beside its own records.
pub const PERMISSIONS: &[&str] = &[
    "calendar:read",
    "calendar:write",
    "calendar:delete",
    "todo:read",
    "todo:write",
    "todo:delete",
    "contacts:read",
    "contacts:write",
    "contacts:delete",
    "shopping:read",
    "shopping:write",
    "shopping:delete",
];

/// A text in the languages of the app; English is always there.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AppWords {
    pub en: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fr: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum FieldType {
    Text,
    Number,
    Boolean,
    /// `2026-12-30`
    Date,
    /// With its offset, as RFC 3339.
    Datetime,
    /// `{ "amount_minor": 1250, "currency": "CHF" }`
    Money,
    /// A list of texts.
    Texts,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Field {
    #[serde(rename = "type")]
    pub kind: FieldType,
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Collection {
    pub fields: BTreeMap<String, Field>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ExternalManifest {
    pub manifest: u32,
    pub id: String,
    pub version: String,
    pub sdk: u32,
    pub name: AppWords,
    pub description: AppWords,
    pub icon: String,
    pub page: String,
    /// A smaller page, shown as a card on Today.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub today: Option<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub collections: BTreeMap<String, Collection>,
    /// What the assistant can do with the records. Homy runs them, no code of the app does.
    #[serde(default)]
    pub tools: Vec<AppTool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ToolKind {
    List,
    Add,
    Update,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AppTool {
    pub name: String,
    #[serde(rename = "does")]
    pub kind: ToolKind,
    pub collection: String,
    /// For the model, in the words of the app: at most 200 characters.
    pub description: String,
}

impl Collection {
    /// Check a record against the fields; the error names the field that is wrong.
    pub fn check(&self, data: &Value) -> Result<()> {
        let map = data
            .as_object()
            .ok_or_else(|| Error::validation("a record is an object"))?;
        for (name, value) in map {
            let field = self
                .fields
                .get(name)
                .ok_or_else(|| Error::validation(format!("unknown field: {name}")))?;
            if !(value.is_null() && !field.required || field.kind.accepts(value)) {
                return Err(Error::validation(format!("wrong value for field: {name}")));
            }
        }
        match self
            .fields
            .iter()
            .find(|(name, f)| f.required && !map.contains_key(*name))
        {
            Some((name, _)) => Err(Error::validation(format!("missing field: {name}"))),
            None => Ok(()),
        }
    }
}

impl FieldType {
    fn accepts(self, v: &Value) -> bool {
        match self {
            FieldType::Text => v.is_string(),
            FieldType::Number => v.is_number(),
            FieldType::Boolean => v.is_boolean(),
            FieldType::Date => v
                .as_str()
                .is_some_and(|s| s.len() == 10 && s.parse::<chrono::NaiveDate>().is_ok()),
            FieldType::Datetime => v
                .as_str()
                .is_some_and(|s| chrono::DateTime::parse_from_rfc3339(s).is_ok()),
            FieldType::Money => v.as_object().is_some_and(|m| {
                m.len() == 2
                    && m.get("amount_minor").is_some_and(Value::is_i64)
                    && m.get("currency")
                        .and_then(Value::as_str)
                        .is_some_and(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()))
            }),
            FieldType::Texts => v.as_array().is_some_and(|a| a.iter().all(Value::is_string)),
        }
    }
}

pub struct Package {
    pub manifest: ExternalManifest,
    files: &'static [(&'static str, &'static [u8])],
}

impl Package {
    pub fn file(&self, path: &str) -> Option<&'static [u8]> {
        self.files.iter().find(|(p, _)| *p == path).map(|(_, f)| *f)
    }

    pub fn collection(&self, name: &str) -> Result<&Collection> {
        self.manifest
            .collections
            .get(name)
            .ok_or_else(|| Error::not_found("collection"))
    }
}

macro_rules! package {
    ($dir:literal: $($file:literal),+ $(,)?) => {
        (
            include_str!(concat!("../../../../../apps/external/", $dir, "/homy-app.json")),
            &[
                ("homy.js", include_bytes!("../../../../../packages/app-sdk/homy.js") as &[u8]),
                $(($file, include_bytes!(concat!("../../../../../apps/external/", $dir, "/", $file)) as &[u8])),+
            ] as &[File],
        )
    };
}

/// A file's name and its content.
type File = (&'static str, &'static [u8]);

/// Every package: its manifest and its files. A new one is a folder in `apps/external/` and its line here.
const SOURCES: &[(&str, &[File])] =
    &[package!("homy.meters": "index.html", "app.js", "app.css", "today.html", "today.js")];

static PACKAGES: LazyLock<Vec<Package>> = LazyLock::new(|| {
    SOURCES
        .iter()
        .filter_map(|(manifest, files)| match serde_json::from_str(manifest) {
            Ok(manifest) => Some(Package { manifest, files }),
            // The tests refuse such a package before it ships.
            Err(e) => {
                tracing::error!("unreadable package: {e}");
                None
            }
        })
        .collect()
});

pub fn all() -> &'static [Package] {
    &PACKAGES
}

/// Asks for everything, for the server's tests: no released server holds it, and no list shows it.
#[cfg(debug_assertions)]
static PROBE: LazyLock<Package> = LazyLock::new(|| {
    let words = |en: &str| AppWords {
        en: en.into(),
        fr: None,
    };
    Package {
        manifest: ExternalManifest {
            manifest: MANIFEST,
            id: "homy.probe".into(),
            version: "1.0.0".into(),
            sdk: SDK,
            name: words("Probe"),
            description: words("Asks for everything"),
            icon: String::new(),
            page: "index.html".into(),
            today: None,
            permissions: PERMISSIONS.iter().map(|p| p.to_string()).collect(),
            // The same name as in another package: their records must still not meet.
            collections: PACKAGES[0].manifest.collections.clone(),
            tools: vec![],
        },
        files: &[],
    }
});

pub fn get(id: &str) -> Result<&'static Package> {
    #[cfg(debug_assertions)]
    if id == PROBE.manifest.id {
        return Ok(&PROBE);
    }
    PACKAGES
        .iter()
        .find(|p| p.manifest.id == id)
        .ok_or_else(|| Error::not_found("app"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn name(s: &str) -> bool {
        (2..=32).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    }

    #[test]
    fn packages_follow_the_rules() {
        assert_eq!(all().len(), SOURCES.len(), "a manifest can't be read");
        for p in all() {
            let m = &p.manifest;
            assert_eq!((m.manifest, m.sdk), (MANIFEST, SDK), "{}", m.id);
            // The dot keeps it apart from the ids of the built-in apps.
            let parts: Vec<_> = m.id.split('.').collect();
            assert!(
                parts.len() == 2 && parts.iter().all(|s| name(s)),
                "{}",
                m.id
            );
            for wanted in &m.permissions {
                assert!(PERMISSIONS.contains(&wanted.as_str()), "{wanted}");
            }
            for (c, fields) in &m.collections {
                assert!(name(c) && fields.fields.keys().all(|f| name(f)), "{c}");
            }
            for t in &m.tools {
                assert!(name(&t.name), "{}", t.name);
                assert!(m.collections.contains_key(&t.collection), "{}", t.name);
                assert!(t.description.chars().count() <= 200, "{}: too long", t.name);
                // What models accept as a name.
                assert!(crate::external::tools::name(&m.id, t).len() <= 64);
            }
            let tools: std::collections::BTreeSet<_> = m.tools.iter().map(|t| &t.name).collect();
            assert_eq!(tools.len(), m.tools.len(), "{}: a tool twice", m.id);
            // Scripts written in a page would run without the line that shuts WebRTC.
            for path in std::iter::once(&m.page).chain(&m.today) {
                let file = p.file(path);
                let file = file.unwrap_or_else(|| panic!("{}: no {path}", m.id));
                let page = String::from_utf8_lossy(file).to_lowercase();
                assert_eq!(
                    page.matches("<script").count(),
                    page.matches("src=").count()
                );
            }
        }
    }

    #[test]
    fn records_follow_their_fields() {
        let c: Collection = serde_json::from_value(json!({"fields": {
            "meter": {"type": "text", "required": true}, "value": {"type": "number"},
            "read_on": {"type": "date"}, "cost": {"type": "money"}
        }}))
        .unwrap();
        let ok = |v| c.check(&v).is_ok();
        assert!(ok(
            json!({"meter": "Water", "value": 12.5, "read_on": "2026-12-30"})
        ));
        assert!(ok(json!({"meter": "Water", "value": null})));
        assert!(ok(
            json!({"meter": "W", "cost": {"amount_minor": 100, "currency": "CHF"}})
        ));
        assert!(!ok(json!({"value": 1})), "required");
        assert!(!ok(json!({"meter": null})), "required");
        assert!(!ok(json!({"meter": "W", "value": "1"})), "type");
        assert!(
            !ok(json!({"meter": "W", "read_on": "2026-02-30"})),
            "no such day"
        );
        assert!(!ok(json!({"meter": "W", "other": 1})), "unknown");
        assert!(!ok(
            json!({"meter": "W", "cost": {"amount_minor": 1.5, "currency": "CHF"}})
        ));
        assert!(!ok(json!([])));
    }
}
