//! Domain types, services and the shared error model.

pub mod error;

pub use error::{Error, Result};

/// Create a new time-ordered id.
pub fn new_id() -> uuid::Uuid {
    uuid::Uuid::now_v7()
}
