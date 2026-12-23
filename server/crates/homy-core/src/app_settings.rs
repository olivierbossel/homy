//! Settings of an app, for the whole household or for one member. Each app defines a typed struct
//! with defaults; what is stored is merged over them, so new settings need no migration.

use crate::apps::AppId;
use crate::{Error, Result};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

/// An app's settings. Every field has a default (`#[serde(default)]` on the struct).
pub trait AppSettings: Serialize + DeserializeOwned + Default {
    const APP: AppId;
    /// Check values a client sent; the error says which one is wrong.
    fn validate(&self) -> Result<()> {
        Ok(())
    }
}

async fn load(db: &PgPool, household_id: Uuid, app: AppId, user: Option<Uuid>) -> Result<Value> {
    let v: Option<Value> = sqlx::query_scalar(
        "SELECT settings FROM app_settings
         WHERE household_id = $1 AND app = $2 AND user_id IS NOT DISTINCT FROM $3",
    )
    .bind(household_id)
    .bind(app.as_str())
    .bind(user)
    .fetch_optional(db)
    .await?;
    Ok(v.unwrap_or_else(|| Value::Object(Default::default())))
}

fn parse<T: AppSettings>(v: Value) -> T {
    // Settings saved by an older or newer server: keep what still parses, default the rest.
    serde_json::from_value(v).unwrap_or_else(|e| {
        tracing::warn!(
            app = T::APP.as_str(),
            "unreadable settings, using defaults: {e}"
        );
        T::default()
    })
}

async fn save<T: AppSettings>(
    db: &PgPool,
    household_id: Uuid,
    user: Option<Uuid>,
    settings: &T,
) -> Result<()> {
    settings.validate()?;
    let json = serde_json::to_value(settings).map_err(Error::internal)?;
    sqlx::query(
        "INSERT INTO app_settings (household_id, app, user_id, settings) VALUES ($1, $2, $3, $4)
         ON CONFLICT (household_id, app, coalesce(user_id, '00000000-0000-0000-0000-000000000000'))
         DO UPDATE SET settings = EXCLUDED.settings, updated_at = now()",
    )
    .bind(household_id)
    .bind(T::APP.as_str())
    .bind(user)
    .bind(json)
    .execute(db)
    .await?;
    Ok(())
}

/// The household's settings of an app.
pub async fn household<T: AppSettings>(db: &PgPool, household_id: Uuid) -> Result<T> {
    Ok(parse(load(db, household_id, T::APP, None).await?))
}

pub async fn set_household<T: AppSettings>(db: &PgPool, household_id: Uuid, s: &T) -> Result<()> {
    save(db, household_id, None, s).await
}

/// A member's own settings of an app.
pub async fn member<T: AppSettings>(db: &PgPool, household_id: Uuid, user_id: Uuid) -> Result<T> {
    Ok(parse(load(db, household_id, T::APP, Some(user_id)).await?))
}

pub async fn set_member<T: AppSettings>(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    s: &T,
) -> Result<()> {
    save(db, household_id, Some(user_id), s).await
}
