//! Documents settings: the household's (filing, tags, duplicates, scanning), chosen by the owner
//! and admins, and each member's own (chat photos, scanning, how the list looks).

use super::KINDS;
use crate::app_settings::{self, AppSettings};
use crate::apps::AppId;
use crate::scan::Mode;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::collections::BTreeMap;
use utoipa::ToSchema;
use uuid::Uuid;

/// A set of filing rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    /// A folder per kind of document (Bills/2026, Finance/Taxes/2026, Health/Ana…).
    #[default]
    Standard,
    /// One folder per year.
    Minimal,
    /// Documents stay where they are put.
    Off,
}

/// Folder names are in this language.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum FolderLanguage {
    #[default]
    En,
    Fr,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct Filing {
    pub preset: Preset,
    /// Rules that replace the preset's, by kind: a path such as `Finance/Taxes/{year}`, or an
    /// empty string to leave that kind where it is. Placeholders: `{year}`, `{person}`, `{issuer}`.
    pub rules: BTreeMap<String, String>,
    /// Create the folders a rule names when they don't exist yet.
    pub create_folders: bool,
    pub language: FolderLanguage,
}

impl Default for Filing {
    fn default() -> Self {
        Self {
            preset: Preset::Standard,
            rules: BTreeMap::new(),
            create_folders: true,
            language: FolderLanguage::En,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct AutoTags {
    /// Tag who issued the document (`swisscom`).
    pub issuer: bool,
    /// Tag the document's year (`2026`).
    pub year: bool,
    /// Most tags added to one document (1 to 10).
    pub max: u8,
    /// Ask the AI to reuse the household's tags.
    pub prefer_known: bool,
}

impl Default for AutoTags {
    fn default() -> Self {
        Self {
            issuer: true,
            year: false,
            max: 5,
            prefer_known: true,
        }
    }
}

/// When a document becomes an entry in another app without a member asking.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum AutoEntries {
    /// Only suggested.
    Off,
    /// Only when the data is exact: a Swiss QR-bill.
    #[default]
    Exact,
    /// Also when the AI is sure (confidence of at least 0.9).
    Confident,
}

/// Entries in other apps that documents give.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct Entries {
    pub auto: AutoEntries,
    /// Bills from invoices (Invoices).
    pub bills: bool,
    /// Expenses from receipts (Accounts).
    pub expenses: bool,
    /// Subscriptions from contracts (Subscriptions).
    pub subscriptions: bool,
    /// Appointments from letters (Calendar).
    pub events: bool,
}

impl Default for Entries {
    fn default() -> Self {
        Self {
            auto: AutoEntries::Exact,
            bills: true,
            expenses: true,
            subscriptions: true,
            events: true,
        }
    }
}

/// The household's Documents settings.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct DocumentSettings {
    pub filing: Filing,
    pub tags: AutoTags,
    pub entries: Entries,
    /// Say so when an uploaded file is already in Documents.
    pub warn_duplicates: bool,
    /// Colour mode of newly scanned pages, unless a member chose their own.
    pub scan_mode: Mode,
}

impl Default for DocumentSettings {
    fn default() -> Self {
        Self {
            filing: Filing::default(),
            tags: AutoTags::default(),
            entries: Entries::default(),
            warn_duplicates: true,
            scan_mode: Mode::Auto,
        }
    }
}

/// Placeholders a rule may use.
pub const PLACEHOLDERS: &[&str] = &["{year}", "{person}", "{issuer}"];

/// Check a rule's path: folders separated by `/`, each 1 to 80 characters, at most 5 deep, with
/// only known placeholders. An empty rule is allowed (don't file).
pub fn check_rule(path: &str) -> std::result::Result<(), String> {
    if path.trim().is_empty() {
        return Ok(());
    }
    let parts: Vec<&str> = path.split('/').map(str::trim).collect();
    if parts.len() > 5 {
        return Err(format!("{path}: at most 5 folders deep"));
    }
    for p in &parts {
        if p.is_empty() || p.chars().count() > 80 {
            return Err(format!("{path}: each folder is 1 to 80 characters"));
        }
        let mut rest = p.to_string();
        for ph in PLACEHOLDERS {
            rest = rest.replace(ph, "");
        }
        if rest.contains(['{', '}']) {
            return Err(format!(
                "{path}: placeholders are {}",
                PLACEHOLDERS.join(", ")
            ));
        }
    }
    Ok(())
}

impl AppSettings for DocumentSettings {
    const APP: AppId = AppId::Documents;

    fn validate(&self) -> Result<()> {
        for (kind, path) in &self.filing.rules {
            if !KINDS.contains(&kind.as_str()) {
                return Err(Error::validation(format!("unknown kind {kind}")));
            }
            check_rule(path).map_err(Error::validation)?;
        }
        if !(1..=10).contains(&self.tags.max) {
            return Err(Error::validation("1 to 10 automatic tags"));
        }
        Ok(())
    }
}

/// What happens to photos of documents a member sends in a chat or to the Inbox.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ChatFiling {
    /// Filed on their own when the reader is sure.
    #[default]
    Auto,
    /// Always wait in the member's Inbox.
    Review,
}

/// How the document list is sorted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum DocumentSort {
    /// Newest document date first.
    #[default]
    Date,
    /// Last added first.
    Added,
    /// By title.
    Title,
}

/// A member's own Documents preferences.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct DocumentPreferences {
    pub chat_filing: ChatFiling,
    /// Colour mode of pages this member scans; `None` uses the household's.
    pub scan_mode: Option<Mode>,
    /// Look for each page's outline (off: the whole photo is the page).
    pub auto_crop: bool,
    pub sort: DocumentSort,
    /// Show the folder tree next to the list.
    pub show_folders: bool,
}

impl Default for DocumentPreferences {
    fn default() -> Self {
        Self {
            chat_filing: ChatFiling::Auto,
            scan_mode: None,
            auto_crop: true,
            sort: DocumentSort::Date,
            show_folders: true,
        }
    }
}

impl AppSettings for DocumentPreferences {
    const APP: AppId = AppId::Documents;
}

pub async fn get(db: &PgPool, household_id: Uuid) -> Result<DocumentSettings> {
    app_settings::household(db, household_id).await
}

pub async fn set(db: &PgPool, household_id: Uuid, s: &DocumentSettings) -> Result<()> {
    app_settings::set_household(db, household_id, s).await
}

pub async fn preferences(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
) -> Result<DocumentPreferences> {
    app_settings::member(db, household_id, user_id).await
}

pub async fn set_preferences(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    p: &DocumentPreferences,
) -> Result<()> {
    app_settings::set_member(db, household_id, user_id, p).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_checked() {
        assert!(check_rule("Finance/Taxes/{year}").is_ok());
        assert!(check_rule("").is_ok());
        assert!(check_rule("Health/{person}/Prescriptions").is_ok());
        assert!(check_rule("A//B").is_err());
        assert!(check_rule("Bills/{month}").is_err());
        assert!(check_rule("a/b/c/d/e/f").is_err());
        let mut s = DocumentSettings::default();
        s.filing.rules.insert("tax".into(), "Impôts/{year}".into());
        assert!(s.validate().is_ok());
        s.filing.rules.insert("spaceship".into(), "X".into());
        assert!(s.validate().is_err());
    }

    #[test]
    fn missing_fields_take_defaults() {
        let s: DocumentSettings = serde_json::from_value(serde_json::json!({
            "filing": { "preset": "minimal" }
        }))
        .unwrap();
        assert_eq!(s.filing.preset, Preset::Minimal);
        assert!(s.filing.create_folders);
        assert!(s.warn_duplicates);
        assert_eq!(s.tags.max, 5);
    }
}
