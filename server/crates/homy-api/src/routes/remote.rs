//! Remote access: the admin's settings and checks, what the apps need to reach Homy from
//! anywhere, and the small public routes a reverse proxy and the checks call.

use crate::{
    extract::{AdminAuth, SignedIn},
    remote::TunnelStatus,
    state::AppState,
};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use homy_core::{
    Error, Result,
    remote::{self, RemoteSettings, UpdateRemoteSettings},
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(remote_settings, update_remote_settings))
        .routes(routes!(check_remote))
        .routes(routes!(connect_info))
        .routes(routes!(tls_ask))
        .routes(routes!(echo))
}

/// Load the settings and start the tunnel when it is on. Called once at startup.
pub async fn start(s: &AppState) {
    match remote::settings(&s.db, s.remote.defaults()).await {
        Ok(settings) => s.remote.apply(s, &settings).await,
        Err(e) => tracing::warn!("cannot read remote access settings: {e}"),
    }
}

/// The settings, the tunnel as it runs, and what the setup guides need.
#[derive(Debug, Serialize, ToSchema)]
pub struct RemoteOverview {
    pub settings: RemoteSettings,
    pub tunnel: TunnelStatus,
    /// The port Homy listens on, for a reverse proxy.
    pub port: u16,
    /// Largest request a reverse proxy must let through (a video), in bytes.
    pub max_request_bytes: usize,
}

async fn overview(s: &AppState, settings: RemoteSettings) -> RemoteOverview {
    RemoteOverview {
        settings,
        tunnel: s.remote.status().await,
        port: s.config.bind.port(),
        max_request_bytes: s.config.max_video_bytes.max(s.config.max_import_bytes),
    }
}

#[utoipa::path(get, path = "/instance/remote", tag = "instance",
    responses((status = 200, body = RemoteOverview), (status = 403)))]
async fn remote_settings(State(s): State<AppState>, _a: AdminAuth) -> Result<Json<RemoteOverview>> {
    let settings = remote::settings(&s.db, s.remote.defaults()).await?;
    Ok(Json(overview(&s, settings).await))
}

#[utoipa::path(patch, path = "/instance/remote", tag = "instance",
    request_body = UpdateRemoteSettings,
    responses((status = 200, body = RemoteOverview), (status = 400), (status = 403)))]
async fn update_remote_settings(
    State(s): State<AppState>,
    _a: AdminAuth,
    Json(input): Json<UpdateRemoteSettings>,
) -> Result<Json<RemoteOverview>> {
    let settings = remote::update(&s.db, s.remote.defaults(), input).await?;
    s.remote.apply(&s, &settings).await;
    Ok(Json(overview(&s, settings).await))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Ok,
    Failed,
    Skipped,
}

/// One step of a check: `dns` (the domain resolves), `https` (a secure connection opens) and
/// `homy` (the request reaches this Homy, not another server).
#[derive(Debug, Serialize, ToSchema)]
pub struct CheckStep {
    pub id: String,
    pub status: CheckStatus,
    pub detail: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RemoteCheck {
    pub public_url: Option<String>,
    pub steps: Vec<CheckStep>,
}

fn step(id: &str, status: CheckStatus, detail: Option<String>) -> CheckStep {
    CheckStep {
        id: id.into(),
        status,
        detail,
    }
}

/// Try the public address from the server: resolve it, connect to it, and see a request of this
/// server's come back.
#[utoipa::path(post, path = "/instance/remote/check", tag = "instance",
    responses((status = 200, body = RemoteCheck), (status = 403)))]
async fn check_remote(State(s): State<AppState>, _a: AdminAuth) -> Result<Json<RemoteCheck>> {
    let public_url = s.public_url();
    let Some(base) = public_url.clone() else {
        return Ok(Json(RemoteCheck {
            public_url,
            steps: vec![],
        }));
    };
    let url = reqwest::Url::parse(&base).map_err(Error::internal)?;
    let host = url.host_str().unwrap_or_default().to_string();
    let port = url.port_or_known_default().unwrap_or(443);
    let mut steps = vec![];

    let resolved = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::net::lookup_host((host.as_str(), port)),
    )
    .await;
    match resolved {
        Ok(Ok(addrs)) => {
            let ips: Vec<String> = addrs.map(|a| a.ip().to_string()).collect();
            steps.push(step("dns", CheckStatus::Ok, Some(ips.join(", "))));
        }
        Ok(Err(e)) => steps.push(step("dns", CheckStatus::Failed, Some(e.to_string()))),
        Err(_) => steps.push(step("dns", CheckStatus::Failed, Some("timed out".into()))),
    }
    if steps[0].status != CheckStatus::Ok {
        steps.push(step("https", CheckStatus::Skipped, None));
        steps.push(step("homy", CheckStatus::Skipped, None));
        return Ok(Json(RemoteCheck { public_url, steps }));
    }

    let nonce = s.remote.new_nonce();
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(3))
        .build()
        .map_err(Error::internal)?;
    let res = http
        .get(format!("{base}/api/remote/echo/{nonce}"))
        .send()
        .await;
    s.remote.forget_nonce(&nonce);
    match res {
        Ok(r) => {
            steps.push(step("https", CheckStatus::Ok, None));
            if r.status().is_success() {
                steps.push(step("homy", CheckStatus::Ok, None));
            } else {
                steps.push(step(
                    "homy",
                    CheckStatus::Failed,
                    Some(format!("answered {}", r.status())),
                ));
            }
        }
        Err(e) => {
            // The error chain says why: refused, timed out, certificate…
            let mut detail = e.to_string();
            let mut source = std::error::Error::source(&e);
            while let Some(inner) = source {
                detail = format!("{detail}: {inner}");
                source = inner.source();
            }
            steps.push(step("https", CheckStatus::Failed, Some(detail)));
            steps.push(step("homy", CheckStatus::Skipped, None));
        }
    }
    Ok(Json(RemoteCheck { public_url, steps }))
}

/// What the apps need to reach Homy from anywhere.
#[derive(Debug, Serialize, ToSchema)]
pub struct ConnectInfo {
    pub public_url: Option<String>,
    /// The tunnel's pairing code, while the tunnel is on.
    pub ticket: Option<String>,
}

/// The public address and pairing code, so an app signed in at home keeps working away from it.
#[utoipa::path(get, path = "/remote/connect-info", tag = "remote",
    responses((status = 200, body = ConnectInfo), (status = 401)))]
async fn connect_info(State(s): State<AppState>, _u: SignedIn) -> Result<Json<ConnectInfo>> {
    Ok(Json(ConnectInfo {
        public_url: s.public_url(),
        ticket: s.remote.ticket().await,
    }))
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct TlsAsk {
    pub domain: String,
}

/// For a reverse proxy issuing certificates on demand (Caddy `on_demand_tls`): 200 only for the
/// domain of the public address.
#[utoipa::path(get, path = "/remote/tls-ask", tag = "remote", security(), params(TlsAsk),
    responses((status = 200), (status = 404)))]
async fn tls_ask(State(s): State<AppState>, Query(q): Query<TlsAsk>) -> StatusCode {
    let allowed = s
        .public_url()
        .and_then(|u| remote::host_of(&u))
        .is_some_and(|h| h == q.domain.trim().to_ascii_lowercase());
    if allowed {
        StatusCode::OK
    } else {
        StatusCode::NOT_FOUND
    }
}

/// Answers 200 for a check this server is running, so it knows the request reached it.
#[utoipa::path(get, path = "/remote/echo/{nonce}", tag = "remote", security(),
    responses((status = 200), (status = 404)))]
async fn echo(State(s): State<AppState>, Path(nonce): Path<String>) -> StatusCode {
    if s.remote.knows_nonce(&nonce) {
        StatusCode::OK
    } else {
        StatusCode::NOT_FOUND
    }
}
