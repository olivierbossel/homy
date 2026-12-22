//! The installation as a whole: who may create households.

use crate::Result;
use sqlx::PgPool;
use uuid::Uuid;

/// Whether `user_id` may create a household on this installation.
pub async fn can_create(_db: &PgPool, _user_id: Uuid) -> Result<bool> {
    Ok(true)
}
