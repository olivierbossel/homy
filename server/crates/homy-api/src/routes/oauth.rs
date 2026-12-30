//! Sign-in for AI agents: OAuth 2.1 with discovery, registration and PKCE, for `/mcp` only.

use super::connections::server_base;
use crate::{
    extract::{Auth, bearer},
    state::AppState,
};
use axum::{
    Form, Json, Router,
    extract::{
        DefaultBodyLimit, FromRequestParts, Path, Query, Request, State, rejection::FormRejection,
    },
    http::{HeaderMap, HeaderValue, StatusCode, header, request::Parts},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use homy_core::Result as CoreResult;
use homy_core::{
    Error,
    auth::AuthContext,
    oauth_server::{
        self, AgentRequest, Allow, Allowed, AuthorizeRequest, ConnectedAgent, OAuthError,
        Registration, TokenRequest,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// What the app calls.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(describe_agent_request))
        .routes(routes!(allow_agent, list_agents))
        .routes(routes!(disconnect_agent))
}

/// Who asks to connect, for the member to decide.
#[utoipa::path(get, path = "/agents/request", tag = "agents", params(AuthorizeRequest),
    responses((status = 200, body = AgentRequest), (status = 400)))]
async fn describe_agent_request(
    State(s): State<AppState>,
    a: Auth,
    headers: HeaderMap,
    Query(r): Query<AuthorizeRequest>,
) -> CoreResult<Json<AgentRequest>> {
    let issuer = server_base(&s, &headers);
    Ok(Json(oauth_server::describe(&s.db, &a, &issuer, &r).await?))
}

/// Let an agent act for me in this household.
#[utoipa::path(post, path = "/agents", tag = "agents", request_body = Allow,
    responses((status = 200, body = Allowed), (status = 400), (status = 403)))]
async fn allow_agent(
    State(s): State<AppState>,
    a: Auth,
    headers: HeaderMap,
    Json(input): Json<Allow>,
) -> CoreResult<Json<Allowed>> {
    let issuer = server_base(&s, &headers);
    Ok(Json(oauth_server::allow(&s.db, &a, &issuer, input).await?))
}

/// The agents that act for me in this household.
#[utoipa::path(get, path = "/agents", tag = "agents",
    responses((status = 200, body = Vec<ConnectedAgent>)))]
async fn list_agents(State(s): State<AppState>, a: Auth) -> CoreResult<Json<Vec<ConnectedAgent>>> {
    Ok(Json(oauth_server::list(&s.db, &a).await?))
}

#[utoipa::path(delete, path = "/agents/{id}", tag = "agents",
    responses((status = 204), (status = 404)))]
async fn disconnect_agent(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<Uuid>,
) -> CoreResult<StatusCode> {
    oauth_server::disconnect(&s.db, &a, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------- what agents call

/// The routes agents call, at the paths the standards name.
pub fn public() -> Router<AppState> {
    Router::new()
        // For a resource at /mcp, clients look here first (RFC 9728), then at the root.
        .route(
            "/.well-known/oauth-protected-resource/mcp",
            get(protected_resource),
        )
        .route(
            "/.well-known/oauth-protected-resource",
            get(protected_resource),
        )
        .route(
            "/.well-known/oauth-authorization-server",
            get(authorization_server),
        )
        .route("/oauth/register", post(register))
        .route("/oauth/token", post(token))
        .route("/oauth/revoke", post(revoke))
        .layer(DefaultBodyLimit::max(64 * 1024))
}

/// The approval page never shows inside another site, which could trick a member into allowing.
pub async fn never_framed(r: Request, next: Next) -> Response {
    let approval = r.uri().path().trim_end_matches('/') == "/authorize";
    let mut answer = next.run(r).await;
    if approval {
        let h = answer.headers_mut();
        h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
        h.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("frame-ancestors 'none'"),
        );
    }
    answer
}

/// An agent acting for a member on `/mcp`: with an API token, or signed in with OAuth. Without
/// one, the answer says where to sign in.
pub struct Agent(pub AuthContext);

/// Programs send no origin; a web page does, and must be one of Homy's own (against DNS rebinding).
fn origin_allowed(s: &AppState, headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    let own = s.public_url();
    origin.to_str().is_ok_and(|o| {
        s.config.allowed_origins.iter().any(|a| a == o)
            || own.is_some_and(|u| u.trim_end_matches('/') == o)
    })
}

impl FromRequestParts<AppState> for Agent {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, s: &AppState) -> Result<Self, Response> {
        if !origin_allowed(s, &parts.headers) {
            return Err(StatusCode::FORBIDDEN.into_response());
        }
        let token = bearer(parts).unwrap_or_default();
        let ctx = if token.starts_with(oauth_server::ACCESS_PREFIX) {
            oauth_server::authenticate(&s.db, &token).await
        } else {
            Auth::from_request_parts(parts, s).await.map(|a| a.0)
        };
        ctx.map(Agent).map_err(|e| {
            let unknown = matches!(e, Error::Unauthorized(_));
            let mut answer = e.into_response();
            let base = server_base(s, &parts.headers);
            let mut how = format!(
                "Bearer resource_metadata=\"{base}/.well-known/oauth-protected-resource/mcp\""
            );
            if !token.is_empty() {
                how.push_str(", error=\"invalid_token\"");
            }
            if unknown && let Ok(v) = how.parse() {
                answer.headers_mut().insert(header::WWW_AUTHENTICATE, v);
            }
            answer
        })
    }
}

fn no_store(status: StatusCode, body: Value) -> Response {
    (status, [(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

fn refused(e: OAuthError) -> Response {
    let status = match e.code {
        "server_error" => StatusCode::INTERNAL_SERVER_ERROR,
        "temporarily_unavailable" => StatusCode::SERVICE_UNAVAILABLE,
        _ => StatusCode::BAD_REQUEST,
    };
    no_store(
        status,
        json!({"error": e.code, "error_description": e.description}),
    )
}

/// `/.well-known/oauth-protected-resource[/mcp]`: where to sign in for `/mcp`.
pub async fn protected_resource(State(s): State<AppState>, headers: HeaderMap) -> Json<Value> {
    let base = server_base(&s, &headers);
    Json(json!({
        "resource": format!("{base}/mcp"),
        "resource_name": "Homy",
        "authorization_servers": [base],
        "bearer_methods_supported": ["header"],
    }))
}

/// `/.well-known/oauth-authorization-server`
pub async fn authorization_server(State(s): State<AppState>, headers: HeaderMap) -> Json<Value> {
    let base = server_base(&s, &headers);
    Json(json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/authorize"),
        "token_endpoint": format!("{base}/oauth/token"),
        "registration_endpoint": format!("{base}/oauth/register"),
        "revocation_endpoint": format!("{base}/oauth/revoke"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "token_endpoint_auth_methods_supported": ["none"],
        "revocation_endpoint_auth_methods_supported": ["none"],
        "code_challenge_methods_supported": ["S256"],
        "authorization_response_iss_parameter_supported": true,
    }))
}

/// `POST /oauth/register` (RFC 7591)
pub async fn register(State(s): State<AppState>, body: axum::body::Bytes) -> Response {
    let Ok(r) = serde_json::from_slice::<Registration>(&body) else {
        return refused(OAuthError::new("invalid_client_metadata", "JSON expected"));
    };
    match oauth_server::register(&s.db, r).await {
        Ok((id, name, uris)) => no_store(
            StatusCode::CREATED,
            json!({
                "client_id": id,
                "client_id_issued_at": chrono::Utc::now().timestamp(),
                "client_name": name,
                "redirect_uris": uris,
                "grant_types": ["authorization_code", "refresh_token"],
                "response_types": ["code"],
                "token_endpoint_auth_method": "none",
            }),
        ),
        Err(e) => refused(e),
    }
}

/// `POST /oauth/token`
pub async fn token(
    State(s): State<AppState>,
    headers: HeaderMap,
    form: Result<Form<TokenRequest>, FormRejection>,
) -> Response {
    let Ok(Form(r)) = form else {
        return refused(OAuthError::new("invalid_request", "a form is expected"));
    };
    match oauth_server::token(&s.db, &server_base(&s, &headers), r).await {
        Ok(t) => no_store(StatusCode::OK, json!(t)),
        Err(e) => refused(e),
    }
}

#[derive(Deserialize)]
pub struct Revoke {
    token: String,
}

/// `POST /oauth/revoke` (RFC 7009)
pub async fn revoke(State(s): State<AppState>, Form(r): Form<Revoke>) -> Response {
    match oauth_server::revoke(&s.db, &r.token).await {
        Ok(()) => no_store(StatusCode::OK, json!({})),
        Err(e) => refused(e),
    }
}
