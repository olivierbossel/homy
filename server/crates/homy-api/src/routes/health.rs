use crate::state::AppState;
use axum::{Json, extract::State, http::StatusCode};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct Health {
    /// Always `homy`: tells an app that this is a Homy server, not another program.
    pub app: &'static str,
    pub status: &'static str,
    /// What its owner calls this server, when they chose a name (`HOMY_NAME`).
    pub name: Option<String>,
    pub version: &'static str,
    pub database: &'static str,
    /// Whether anyone can create an account, or only with an invite code.
    pub signup: homy_core::instance::Signup,
    /// No account exists yet: the first one to register sets the server up.
    pub first_run: bool,
}

/// Server and database health.
#[utoipa::path(get, path = "/health", tag = "system",
    responses((status = 200, body = Health), (status = 503, body = Health)))]
pub async fn health(State(state): State<AppState>) -> (StatusCode, Json<Health>) {
    let settings = homy_core::instance::settings(&state.db, state.config.allow_signup).await;
    let db_ok = settings.is_ok();
    let first_run = sqlx::query_scalar::<_, bool>("SELECT NOT EXISTS (SELECT 1 FROM users)")
        .fetch_one(&state.db)
        .await
        .unwrap_or(false);
    let signup = settings
        .map(|s| s.signup)
        .unwrap_or(if state.config.allow_signup {
            homy_core::instance::Signup::Open
        } else {
            homy_core::instance::Signup::InviteOnly
        });
    let status = if db_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        Json(Health {
            app: "homy",
            name: state.config.name.clone(),
            status: if db_ok { "ok" } else { "degraded" },
            version: env!("CARGO_PKG_VERSION"),
            database: if db_ok { "ok" } else { "unreachable" },
            signup,
            first_run,
        }),
    )
}
