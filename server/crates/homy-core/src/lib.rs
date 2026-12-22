//! Domain types, services and the shared error model.

pub mod ai;
pub mod auth;
pub mod documents;
pub mod error;
pub mod households;

pub use error::{Error, Result};

/// Create a new time-ordered id.
pub fn new_id() -> uuid::Uuid {
    uuid::Uuid::now_v7()
}
