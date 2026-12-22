//! Domain types, services and the shared error model.

pub mod ai;
pub mod auth;
pub mod documents;
pub mod error;
pub mod files;
pub mod households;
pub mod inbox;

pub use error::{Error, Result};

/// Create a new time-ordered id.
pub fn new_id() -> uuid::Uuid {
    uuid::Uuid::now_v7()
}
