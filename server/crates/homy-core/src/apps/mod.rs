//! The household apps on top of the core, and which of them a household has turned on.
//!
//! Each app lives in its own folder here (its services, and `tools.rs` for the assistant). The core
//! (auth, households, inbox, files, AI, assistant, channels) only reaches apps through this registry.

pub mod accounts;
pub mod budget;
pub mod calendar;
pub mod chores;
pub mod contacts;
pub mod documents;
pub mod invoices;
pub mod money;
pub mod photos;
pub mod rewards;
pub mod shopping;
pub mod subscriptions;
pub mod todo;

use crate::assistant::ToolCtx;
use crate::{Error, Result};
use homy_ai::ToolSpec;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgPool;
use std::str::FromStr;
use utoipa::ToSchema;
use uuid::Uuid;

/// An app a household can turn on or off. Order is the navigation order.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum AppId {
    /// Accounts, transactions, budget, bills and recurring charges.
    Money,
    Documents,
    Calendar,
    Contacts,
    Shopping,
    Photos,
    Chores,
    /// Lists of tasks.
    Todo,
    /// What members can win and have won, and pocket money.
    Rewards,
}

impl AppId {
    pub const ALL: [AppId; 9] = [
        AppId::Money,
        AppId::Documents,
        AppId::Calendar,
        AppId::Contacts,
        AppId::Shopping,
        AppId::Photos,
        AppId::Chores,
        AppId::Todo,
        AppId::Rewards,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            AppId::Money => "money",
            AppId::Documents => "documents",
            AppId::Calendar => "calendar",
            AppId::Contacts => "contacts",
            AppId::Shopping => "shopping",
            AppId::Photos => "photos",
            AppId::Chores => "chores",
            AppId::Todo => "todo",
            AppId::Rewards => "rewards",
        }
    }

    /// Apps that must be on for this one to work.
    pub fn requires(self) -> &'static [AppId] {
        // No app depends on another today; links between apps show only when both are on.
        &[]
    }
}

impl FromStr for AppId {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        AppId::ALL
            .into_iter()
            .find(|a| a.as_str() == s)
            .ok_or_else(|| Error::validation(format!("unknown app: {s}")))
    }
}

/// The apps turned on for one household.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppSet(u16);

impl AppSet {
    fn bit(app: AppId) -> u16 {
        1 << (app as u16)
    }

    pub fn all() -> Self {
        AppSet::from_iter(AppId::ALL)
    }

    pub fn none() -> Self {
        AppSet(0)
    }

    /// Everything except the stored `disabled_apps` (unknown names are ignored).
    pub fn from_disabled<S: AsRef<str>>(disabled: &[S]) -> Self {
        let mut set = AppSet::all();
        for d in disabled {
            if let Ok(app) = d.as_ref().parse::<AppId>() {
                set.0 &= !Self::bit(app);
            }
        }
        set
    }

    /// This set minus `disabled` (a member's own list), then minus apps whose requirements are
    /// no longer on.
    pub fn without<S: AsRef<str>>(self, disabled: &[S]) -> Self {
        let mut set = AppSet(self.0 & AppSet::from_disabled(disabled).0);
        for app in AppId::ALL {
            if app.requires().iter().any(|r| !set.contains(*r)) {
                set.0 &= !Self::bit(app);
            }
        }
        set
    }

    pub fn contains(self, app: AppId) -> bool {
        self.0 & Self::bit(app) != 0
    }

    pub fn iter(self) -> impl Iterator<Item = AppId> {
        AppId::ALL.into_iter().filter(move |a| self.contains(*a))
    }

    pub fn disabled(self) -> Vec<&'static str> {
        AppId::ALL
            .into_iter()
            .filter(|a| !self.contains(*a))
            .map(AppId::as_str)
            .collect()
    }

    /// Fails when an enabled app is missing one it requires.
    pub fn validate(self) -> Result<()> {
        for app in self.iter() {
            for req in app.requires() {
                if !self.contains(*req) {
                    return Err(Error::validation(format!(
                        "{} requires {}",
                        app.as_str(),
                        req.as_str()
                    )));
                }
            }
        }
        Ok(())
    }

    /// 404 when `app` is off: a disabled app behaves as if it did not exist.
    pub fn require(self, app: AppId) -> Result<()> {
        if self.contains(app) {
            Ok(())
        } else {
            Err(Error::NotFound(format!(
                "the {} app is turned off",
                app.as_str()
            )))
        }
    }
}

impl FromIterator<AppId> for AppSet {
    fn from_iter<I: IntoIterator<Item = AppId>>(iter: I) -> Self {
        AppSet(iter.into_iter().fold(0, |acc, a| acc | Self::bit(a)))
    }
}

// ---------------------------------------------------------------- assistant tools

/// The assistant tools an app brings.
pub fn tools(app: AppId) -> Vec<ToolSpec> {
    match app {
        AppId::Money => money::tools(),
        AppId::Documents => documents::tools::tools(),
        AppId::Calendar => calendar::tools::tools(),
        AppId::Contacts => contacts::tools::tools(),
        AppId::Shopping => shopping::tools::tools(),
        AppId::Photos => photos::tools::tools(),
        AppId::Chores => chores::tools::tools(),
        AppId::Todo => todo::tools::tools(),
        AppId::Rewards => rewards::tools::tools(),
    }
}

/// Whether a tool creates or changes data.
pub fn is_write(name: &str) -> bool {
    [
        invoices::tools::WRITES,
        subscriptions::tools::WRITES,
        budget::tools::WRITES,
        accounts::tools::WRITES,
        documents::tools::WRITES,
        calendar::tools::WRITES,
        contacts::tools::WRITES,
        shopping::tools::WRITES,
        photos::tools::WRITES,
        chores::tools::WRITES,
        todo::tools::WRITES,
        rewards::tools::WRITES,
    ]
    .iter()
    .any(|w| w.contains(&name))
}

/// The app a tool belongs to.
pub fn tool_owner(name: &str) -> Option<AppId> {
    AppId::ALL
        .into_iter()
        .find(|a| tools(*a).iter().any(|t| t.name == name))
}

/// Run one of `app`'s tools.
pub async fn call_tool(app: AppId, ctx: &ToolCtx<'_>, name: &str, input: Value) -> Result<Value> {
    match app {
        AppId::Money => money::call_tool(ctx, name, input).await,
        AppId::Documents => documents::tools::call(ctx, name, input).await,
        AppId::Calendar => calendar::tools::call(ctx, name, input).await,
        AppId::Contacts => contacts::tools::call(ctx, name, input).await,
        AppId::Shopping => shopping::tools::call(ctx, name, input).await,
        AppId::Photos => photos::tools::call(ctx, name, input).await,
        AppId::Chores => chores::tools::call(ctx, name, input).await,
        AppId::Todo => todo::tools::call(ctx, name, input).await,
        AppId::Rewards => rewards::tools::call(ctx, name, input).await,
    }
}

/// What an app adds to the assistant's overview, under one key per entry.
pub async fn overview(app: AppId, ctx: &ToolCtx<'_>) -> Result<Vec<(&'static str, Value)>> {
    Ok(match app {
        AppId::Money => money::overview(ctx).await?,
        AppId::Calendar => vec![("next_7_days", calendar::tools::overview(ctx).await?)],
        AppId::Shopping => vec![(
            "shopping_items_to_buy",
            shopping::tools::overview(ctx).await?,
        )],
        AppId::Chores => vec![("chores", chores::tools::overview(ctx).await?)],
        AppId::Todo => vec![("todo", todo::tools::overview(ctx).await?)],
        AppId::Rewards => vec![("rewards", rewards::tools::overview(ctx).await?)],
        AppId::Documents | AppId::Contacts | AppId::Photos => vec![],
    })
}

/// One entry of the app catalog.
#[derive(Debug, Serialize, ToSchema)]
pub struct AppInfo {
    pub id: AppId,
    pub requires: Vec<AppId>,
}

pub fn catalog() -> Vec<AppInfo> {
    AppId::ALL
        .into_iter()
        .map(|id| AppInfo {
            id,
            requires: id.requires().to_vec(),
        })
        .collect()
}

/// The apps turned on for a household.
pub async fn enabled(db: &PgPool, household_id: Uuid) -> Result<AppSet> {
    let disabled: Vec<String> =
        sqlx::query_scalar("SELECT disabled_apps FROM households WHERE id = $1")
            .bind(household_id)
            .fetch_optional(db)
            .await?
            .ok_or_else(|| Error::not_found("household"))?;
    Ok(AppSet::from_disabled(&disabled))
}

/// Save the household's apps (the caller checks the owner role) and mark the choice as made.
pub async fn set(db: &PgPool, household_id: Uuid, apps: AppSet) -> Result<()> {
    apps.validate()?;
    sqlx::query("UPDATE households SET disabled_apps = $2, apps_setup_done = true WHERE id = $1")
        .bind(household_id)
        .bind(apps.disabled())
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_set() {
        let s = AppSet::all().without(&["money", "calendar"]);
        assert!(!s.contains(AppId::Money));
        assert!(!s.contains(AppId::Calendar));
        assert!(s.contains(AppId::Shopping));
        assert_eq!(AppSet::none().without::<&str>(&[]), AppSet::none());
    }

    #[test]
    fn disabled_roundtrip() {
        // Ids of apps that no longer exist (the four that became Money) are ignored.
        let set = AppSet::from_disabled(&["shopping", "nope", "budget"]);
        assert!(!set.contains(AppId::Shopping));
        assert!(set.contains(AppId::Money));
        assert_eq!(set.disabled(), vec!["shopping"]);
        assert!(set.validate().is_ok());
        assert!(
            AppSet::from_disabled(&["money"])
                .require(AppId::Money)
                .is_err()
        );
    }
}
