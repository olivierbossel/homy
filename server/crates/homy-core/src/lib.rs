//! Domain types, services and the shared error model.

pub mod activity;
pub mod ai;
pub mod app_settings;
pub mod approvals;
pub mod apps;
pub mod assistant;
pub mod auth;
pub mod channels;
pub mod compress;
pub mod connections;
pub mod digests;
pub mod error;
pub mod external;
pub mod files;
pub mod files_edit;
pub mod files_find;
pub mod files_ops;
pub mod files_share;
pub mod files_view;
pub mod heif;
pub mod households;
pub mod image_edit;
pub mod inbox;
pub mod instance;
pub mod local_llm;
pub mod location;
pub mod logs;
pub mod mail;
pub mod mailboxes;
pub mod members;
pub mod models;
pub mod money;
pub mod oauth_server;
pub mod palette;
pub mod places;
pub mod portable;
pub mod reader;
pub mod reading_rules;
pub mod remote;
pub mod scan;
pub mod secret;
mod share_links;
pub mod share_mail;
pub mod shared_items;
pub mod signatures;
pub mod spaces;
pub mod storage;
pub mod uploads;
pub mod video;
pub mod voice;

pub use apps::accounts::statements;
pub use apps::calendar::ics;
pub use apps::contacts::vcard;
pub use apps::invoices::qrbill;
pub use apps::{
    accounts, budget, calendar, chores, contacts, documents, invoices, photos, rewards, shopping,
    subscriptions, todo,
};
pub use error::{Error, Result};
pub use storage::Stores;

/// Create a new time-ordered id.
pub fn new_id() -> uuid::Uuid {
    uuid::Uuid::now_v7()
}
