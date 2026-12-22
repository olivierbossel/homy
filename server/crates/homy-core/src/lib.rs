//! Domain types, services and the shared error model.

pub mod accounts;
pub mod ai;
pub mod assistant;
pub mod auth;
pub mod budget;
pub mod calendar;
pub mod channels;
pub mod contacts;
pub mod documents;
pub mod error;
pub mod files;
pub mod households;
pub mod ics;
pub mod inbox;
pub mod invoices;
pub mod money;
pub mod qrbill;
pub mod shopping;
pub mod statements;
pub mod subscriptions;
pub mod vcard;

pub use error::{Error, Result};

/// Create a new time-ordered id.
pub fn new_id() -> uuid::Uuid {
    uuid::Uuid::now_v7()
}
