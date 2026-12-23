//! Access tokens of OAuth connections: one per resource (Google has one, Microsoft one for
//! Outlook and one for Graph), kept until a minute before they expire. A refresh holds the
//! connection's row so two of them can't race: Microsoft rotates refresh tokens, and the loser
//! would keep one that no longer works.

use super::catalog::{self, Resource, Service};
use super::oauth::{self, Providers, RemoteError};
use super::{Access, Credentials, Grant};
use crate::secret::ServerKey;
use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

fn db_err(e: impl std::fmt::Display) -> RemoteError {
    RemoteError::Other(e.to_string())
}

/// The grant serving `service`, and the resource its token is for.
fn find(creds: &Credentials, provider: &str, service: Service) -> Option<(usize, Resource)> {
    let Credentials::Oauth { grants } = creds else {
        return None;
    };
    let resource = Resource::of(provider, service)?;
    let i = grants.iter().position(|g| g.services.contains(&service))?;
    Some((i, resource))
}

fn cached(g: &Grant, resource: Resource) -> Option<String> {
    g.access
        .iter()
        .find(|a| a.resource == resource && a.expires_at > Utc::now().timestamp() + 60)
        .map(|a| a.token.clone())
}

/// The scope a refresh asks for: Microsoft needs one resource's scopes when a sign-in covers
/// several; otherwise the provider gives back what was granted.
pub(crate) fn refresh_scope(provider: &str, g: &Grant, resource: Resource) -> Option<String> {
    (provider == "microsoft" && catalog::resources(provider, &g.services).len() > 1)
        .then(|| catalog::resource_scopes(resource, &g.services, g.teams))
}

/// A valid access token of connection `id` for `service`. A refused refresh marks the
/// connection and its services as needing a new sign-in, and answers [`RemoteError::Auth`].
pub async fn access_token(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    id: Uuid,
    service: Service,
) -> Result<String, RemoteError> {
    let (provider, sealed): (String, Vec<u8>) =
        sqlx::query_as("SELECT provider, credentials FROM connections WHERE id = $1")
            .bind(id)
            .fetch_optional(db)
            .await
            .map_err(db_err)?
            .ok_or_else(|| RemoteError::Other("this account was disconnected".into()))?;
    let creds = Credentials::open(key, &sealed).map_err(db_err)?;
    let (i, resource) = find(&creds, &provider, service).ok_or(RemoteError::Auth)?;
    if let Credentials::Oauth { grants } = &creds
        && let Some(t) = cached(&grants[i], resource)
    {
        return Ok(t);
    }

    let mut tx = db.begin().await.map_err(db_err)?;
    let sealed: Vec<u8> =
        sqlx::query_scalar("SELECT credentials FROM connections WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
    let mut creds = Credentials::open(key, &sealed).map_err(db_err)?;
    let (i, resource) = find(&creds, &provider, service).ok_or(RemoteError::Auth)?;
    let Credentials::Oauth { grants } = &mut creds else {
        return Err(RemoteError::Auth);
    };
    // Someone refreshed it while this waited for the row.
    if let Some(t) = cached(&grants[i], resource) {
        return Ok(t);
    }
    let grant = &mut grants[i];
    let Some(refresh) = grant.refresh_token.clone() else {
        drop(tx);
        let _ = super::needs_sign_in(db, id, "sign in to this account again").await;
        return Err(RemoteError::Auth);
    };
    let app = p
        .oauth_app(db, key, &provider)
        .await
        .map_err(|e| RemoteError::Other(e.to_string()))?;
    let url = p.token_url(&provider, &app);
    let scope = refresh_scope(&provider, grant, resource);
    match oauth::refresh_for(&p.http, &url, &app, &refresh, scope.as_deref()).await {
        Ok(t) => {
            if let Some(new) = t.refresh_token {
                grant.refresh_token = Some(new);
            }
            grant.access.retain(|a| a.resource != resource);
            grant.access.push(Access {
                resource,
                token: t.access_token.clone(),
                expires_at: t.expires_at,
            });
            sqlx::query("UPDATE connections SET credentials = $2 WHERE id = $1")
                .bind(id)
                .bind(creds.seal(key))
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
            tx.commit().await.map_err(db_err)?;
            Ok(t.access_token)
        }
        Err(RemoteError::Auth) => {
            drop(tx);
            let _ = super::needs_sign_in(db, id, "the provider asks to sign in again").await;
            Err(RemoteError::Auth)
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microsoft_refreshes_one_resource_at_a_time() {
        let g = Grant {
            services: vec![Service::Mail, Service::Calendar],
            refresh_token: None,
            teams: true,
            access: vec![],
        };
        assert_eq!(
            refresh_scope("microsoft", &g, Resource::Graph).as_deref(),
            Some("User.Read Calendars.ReadWrite OnlineMeetings.ReadWrite offline_access")
        );
        assert!(refresh_scope("google", &g, Resource::Google).is_none());
        let one = Grant {
            services: vec![Service::Calendar],
            ..g
        };
        assert!(refresh_scope("microsoft", &one, Resource::Graph).is_none());
    }
}
