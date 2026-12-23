//! Nextcloud's login flow (v2): Homy asks the server for a login page, the member approves Homy
//! there, and the server hands Homy an app password. The member never types one.

use super::catalog::Service;
use super::oauth::Providers;
use super::{Connection, Credentials, LinkOptions, MailAccess, Servers};
use crate::calendar::providers as cal;
use crate::{Error, Result, auth, auth::AuthContext, secret::ServerKey};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, types::Json};
use utoipa::ToSchema;

#[derive(Debug, Deserialize, ToSchema)]
pub struct StartNextcloud {
    /// The Nextcloud address, e.g. `https://cloud.example.org`.
    pub server: String,
    pub services: Vec<Service>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NextcloudLogin {
    /// The page where the member approves Homy.
    pub login_url: String,
    /// Ask `/connections/nextcloud/{flow}` until it answers the connection.
    pub flow: String,
}

#[derive(Deserialize)]
struct Begin {
    poll: Poll,
    login: String,
}

#[derive(Deserialize)]
struct Poll {
    token: String,
    endpoint: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Granted {
    server: String,
    login_name: String,
    app_password: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Options {
    server: String,
}

fn clean(server: &str) -> Result<String> {
    let s = server.trim().trim_end_matches('/');
    let s = if s.contains("://") {
        s.to_string()
    } else {
        format!("https://{s}")
    };
    let u =
        reqwest::Url::parse(&s).map_err(|_| Error::validation("enter the Nextcloud address"))?;
    if !matches!(u.scheme(), "https" | "http") || u.host_str().is_none() {
        return Err(Error::validation("enter the Nextcloud address"));
    }
    Ok(s)
}

/// Where the DAV services of a Nextcloud are.
pub fn dav(server: &str) -> String {
    format!("{}/remote.php/dav", server.trim_end_matches('/'))
}

pub async fn start(
    db: &PgPool,
    p: &Providers,
    ctx: &AuthContext,
    input: StartNextcloud,
) -> Result<NextcloudLogin> {
    let services = super::ordered(&input.services);
    super::check_offer(db, ctx, "nextcloud", &services).await?;
    let server = clean(&input.server)?;
    cal::check_address(db, &server).await?;
    let resp = p
        .http
        .post(format!("{server}/index.php/login/v2"))
        .send()
        .await
        .map_err(|_| Error::validation(format!("{server} can't be reached")))?;
    if !resp.status().is_success() {
        return Err(Error::validation(format!(
            "{server} doesn't look like a Nextcloud ({})",
            resp.status()
        )));
    }
    let begin: Begin = resp
        .json()
        .await
        .map_err(|_| Error::validation(format!("{server} doesn't look like a Nextcloud")))?;
    // The poll address comes from the server: it must stay on it.
    if !begin.poll.endpoint.starts_with(&server) {
        return Err(Error::validation("the server answered another address"));
    }
    let (flow, hash) = auth::generate_token("hnc_");
    sqlx::query(
        "INSERT INTO connection_oauth_states (state_hash, household_id, user_id, provider,
             services, verifier, redirect_uri, options, expires_at)
         VALUES ($1, $2, $3, 'nextcloud', $4, $5, $6, $7, $8)",
    )
    .bind(hash)
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(services.iter().map(|s| s.as_str()).collect::<Vec<_>>())
    .bind(&begin.poll.token)
    .bind(&begin.poll.endpoint)
    .bind(Json(Options { server }))
    .bind(Utc::now() + Duration::minutes(20))
    .execute(db)
    .await?;
    Ok(NextcloudLogin {
        login_url: begin.login,
        flow,
    })
}

/// Ask whether the member approved Homy: `None` while they haven't.
pub async fn poll(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    ctx: &AuthContext,
    flow: &str,
) -> Result<Option<Connection>> {
    let row: Option<(Vec<String>, String, String, Json<Options>)> = sqlx::query_as(
        "SELECT services, verifier, redirect_uri, options FROM connection_oauth_states
         WHERE state_hash = $1 AND provider = 'nextcloud' AND household_id = $2 AND user_id = $3
           AND expires_at > now()",
    )
    .bind(auth::hash_token(flow))
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .fetch_optional(db)
    .await?;
    let (services, token, endpoint, options) =
        row.ok_or_else(|| Error::not_found("Nextcloud sign-in"))?;
    let resp = p
        .http
        .post(&endpoint)
        .form(&[("token", token.as_str())])
        .send()
        .await
        .map_err(|_| Error::validation("the Nextcloud can't be reached"))?;
    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(Error::validation(format!(
            "the Nextcloud answered {}",
            resp.status()
        )));
    }
    let granted: Granted = resp
        .json()
        .await
        .map_err(|_| Error::validation("unexpected answer from the Nextcloud"))?;
    sqlx::query("DELETE FROM connection_oauth_states WHERE state_hash = $1")
        .bind(auth::hash_token(flow))
        .execute(db)
        .await?;
    // The address the member gave, unless the server names itself on the same host.
    let server = clean(&granted.server)
        .ok()
        .filter(|s| {
            reqwest::Url::parse(s)
                .ok()
                .and_then(|u| u.host_str().map(String::from))
                == reqwest::Url::parse(&options.server)
                    .ok()
                    .and_then(|u| u.host_str().map(String::from))
        })
        .unwrap_or_else(|| options.0.server.clone());
    let services: Vec<Service> = services.iter().filter_map(|s| Service::parse(s)).collect();
    let servers = Servers {
        caldav: Some(dav(&server)),
        carddav: Some(dav(&server)),
        ..Default::default()
    };
    if services.contains(&Service::Calendar) {
        cal::check_caldav(
            db,
            p,
            servers.caldav.as_deref().unwrap_or_default(),
            &granted.login_name,
            &granted.app_password,
        )
        .await?;
    }
    let creds = Credentials::Password {
        username: granted.login_name.clone(),
        password: granted.app_password,
    };
    let account = format!(
        "{}@{}",
        granted.login_name,
        reqwest::Url::parse(&server)
            .ok()
            .and_then(|u| u.host_str().map(String::from))
            .unwrap_or_default()
    );
    let id = super::save(
        db,
        key,
        ctx,
        "nextcloud",
        &account,
        &servers,
        &creds,
        Some(MailAccess::None),
    )
    .await?;
    if let Err(e) = super::link(db, key, ctx, id, &services, &LinkOptions::default()).await {
        super::drop_if_empty(db, id).await?;
        return Err(e);
    }
    Ok(Some(super::get(db, ctx, id).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(
            clean("cloud.example.org/").unwrap(),
            "https://cloud.example.org"
        );
        assert_eq!(dav("https://x.org/nc/"), "https://x.org/nc/remote.php/dav");
        assert!(clean("ftp://x").is_err());
    }
}
