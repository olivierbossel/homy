//! Apple configuration profiles (`.mobileconfig`) that add a member's calendars (CalDAV) and
//! address books (CardDAV) to an iPhone, iPad or Mac, each when its app is on. The app asks for a one-use link; opening it (in Safari or System
//! Settings, without the app's session) makes the app password and returns the profile.

use chrono::{Duration, Utc};
use sha2::Digest;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::{self, AuthContext},
    error::{Error, Result},
    members, new_id,
};

/// How long a profile link works.
pub const LINK_TTL_MINUTES: i64 = 15;
const LINK_PREFIX: &str = "hcp_";

/// Store a one-use link for this member; returns its token (shown once, in the link).
pub async fn create_link(
    db: &PgPool,
    ctx: &AuthContext,
    name: &str,
    server_url: &str,
) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::validation("name is required"));
    }
    Server::parse(server_url)?;
    let (token, hash) = auth::generate_token(LINK_PREFIX);
    sqlx::query(
        "INSERT INTO calendar_profile_links
            (id, household_id, user_id, token_hash, name, server_url, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(new_id())
    .bind(ctx.household_id)
    .bind(ctx.user_id)
    .bind(hash)
    .bind(name)
    .bind(server_url.trim())
    .bind(Utc::now() + Duration::minutes(LINK_TTL_MINUTES))
    .execute(db)
    .await?;
    // Links nobody opened don't need to stay.
    sqlx::query("DELETE FROM calendar_profile_links WHERE expires_at < now() - interval '1 day'")
        .execute(db)
        .await?;
    Ok(token)
}

/// Use a link: once, before it expires, while the member still has Calendar or Contacts. Makes
/// the app password and returns the profile.
pub async fn redeem(db: &PgPool, token: &str) -> Result<String> {
    let row: Option<(Uuid, Uuid, Uuid, String, String)> = sqlx::query_as(
        "UPDATE calendar_profile_links SET used_at = now()
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()
         RETURNING id, household_id, user_id, name, server_url",
    )
    .bind(auth::hash_token(token))
    .fetch_optional(db)
    .await?;
    let (link_id, hid, user_id, name, server_url) =
        row.ok_or_else(|| Error::not_found("profile link"))?;
    let ctx = members::context(db, hid, user_id).await?;
    let calendars = ctx.apps.contains(crate::apps::AppId::Calendar);
    let contacts = ctx.apps.contains(crate::apps::AppId::Contacts);
    if !calendars && !contacts {
        return Err(Error::not_found("profile link"));
    }
    let email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(db)
        .await?;
    let household: String = sqlx::query_scalar("SELECT name FROM households WHERE id = $1")
        .bind(hid)
        .fetch_one(db)
        .await?;
    let password = auth::create_app_password(db, &ctx, &name).await?;
    Ok(mobileconfig(&Profile {
        id: link_id,
        server: Server::parse(&server_url)?,
        household: &household,
        email: &email,
        password: &password.secret,
        calendars,
        contacts,
    }))
}

/// Where devices reach the server, from the address the app uses.
#[derive(Debug, PartialEq)]
pub struct Server {
    pub host: String,
    pub port: u16,
    pub ssl: bool,
    /// The path the server is served under, without a trailing slash ("" at the root).
    pub base: String,
}

impl Server {
    pub fn parse(url: &str) -> Result<Server> {
        let bad = || Error::validation("server_url must be an http(s) address");
        let url = url.trim();
        let (ssl, rest) = if let Some(r) = url.strip_prefix("https://") {
            (true, r)
        } else if let Some(r) = url.strip_prefix("http://") {
            (false, r)
        } else {
            return Err(bad());
        };
        let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) if !h.ends_with(']') || authority.starts_with('[') => {
                (h.to_string(), p.parse::<u16>().map_err(|_| bad())?)
            }
            _ => (authority.to_string(), if ssl { 443 } else { 80 }),
        };
        if host.is_empty() || host.contains(['@', ' ', '?', '#']) {
            return Err(bad());
        }
        let base = path
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .trim_end_matches('/');
        Ok(Server {
            host,
            port,
            ssl,
            base: base.to_string(),
        })
    }
}

pub struct Profile<'a> {
    /// Makes the payload identifiers stable for one link.
    pub id: Uuid,
    pub server: Server,
    pub household: &'a str,
    pub email: &'a str,
    pub password: &'a str,
    /// A CalDAV account (Calendar is on).
    pub calendars: bool,
    /// A CardDAV account (Contacts is on).
    pub contacts: bool,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A UUID derived from the link's, so reinstalling the same profile replaces its accounts.
fn derived(id: Uuid, kind: &[u8]) -> String {
    let digest = sha2::Sha256::digest([id.as_bytes().as_slice(), kind].concat());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    Uuid::from_bytes(bytes).to_string().to_uppercase()
}

/// One account payload: `kind` is `CalDAV` or `CardDAV`.
fn account(p: &Profile, kind: &str, what: &str) -> String {
    let lower = kind.to_lowercase();
    let uuid = derived(p.id, lower.as_bytes());
    let s = &p.server;
    let desc = esc(&format!("Homy · {}", p.household));
    format!(
        r#"		<dict>
			<key>{kind}AccountDescription</key>
			<string>{desc}</string>
			<key>{kind}HostName</key>
			<string>{host}</string>
			<key>{kind}Port</key>
			<integer>{port}</integer>
			<key>{kind}PrincipalURL</key>
			<string>{base}/dav/principal/</string>
			<key>{kind}UseSSL</key>
			<{ssl}/>
			<key>{kind}Username</key>
			<string>{user}</string>
			<key>{kind}Password</key>
			<string>{password}</string>
			<key>PayloadDescription</key>
			<string>Your Homy {what}</string>
			<key>PayloadDisplayName</key>
			<string>{desc}</string>
			<key>PayloadIdentifier</key>
			<string>app.homy.{lower}.{uuid}</string>
			<key>PayloadType</key>
			<string>com.apple.{lower}.account</string>
			<key>PayloadUUID</key>
			<string>{uuid}</string>
			<key>PayloadVersion</key>
			<integer>1</integer>
		</dict>
"#,
        host = esc(&s.host),
        port = s.port,
        base = esc(&s.base),
        ssl = if s.ssl { "true" } else { "false" },
        user = esc(p.email),
        password = esc(p.password),
    )
}

/// A configuration profile with a CalDAV account, a CardDAV account, or both.
pub fn mobileconfig(p: &Profile) -> String {
    let outer = p.id.to_string().to_uppercase();
    let description = esc(&format!("Homy · {}", p.household));
    let mut payloads = String::new();
    if p.calendars {
        payloads.push_str(&account(p, "CalDAV", "calendars"));
    }
    if p.contacts {
        payloads.push_str(&account(p, "CardDAV", "contacts"));
    }
    let adds = match (p.calendars, p.contacts) {
        (true, true) => "calendars and contacts",
        (false, true) => "contacts",
        _ => "calendars",
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>PayloadContent</key>
	<array>
{payloads}	</array>
	<key>PayloadDescription</key>
	<string>Adds your Homy {adds} to this device.</string>
	<key>PayloadDisplayName</key>
	<string>{description}</string>
	<key>PayloadIdentifier</key>
	<string>app.homy.calendars.{outer}</string>
	<key>PayloadOrganization</key>
	<string>Homy</string>
	<key>PayloadRemovalDisallowed</key>
	<false/>
	<key>PayloadType</key>
	<string>Configuration</string>
	<key>PayloadUUID</key>
	<string>{outer}</string>
	<key>PayloadVersion</key>
	<integer>1</integer>
</dict>
</plist>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_server_urls() {
        assert_eq!(
            Server::parse("https://homy.example.org").unwrap(),
            Server {
                host: "homy.example.org".into(),
                port: 443,
                ssl: true,
                base: "".into()
            }
        );
        assert_eq!(
            Server::parse("http://192.168.1.10:8787/homy/").unwrap(),
            Server {
                host: "192.168.1.10".into(),
                port: 8787,
                ssl: false,
                base: "/homy".into()
            }
        );
        assert!(Server::parse("ftp://x").is_err());
        assert!(Server::parse("https://").is_err());
        assert!(Server::parse("https://a:b@host").is_err());
    }

    #[test]
    fn profile_has_the_account() {
        let p = mobileconfig(&Profile {
            id: Uuid::nil(),
            server: Server::parse("https://h.example:8443").unwrap(),
            household: "Keller & co",
            email: "ana@example.org",
            password: "hdav_x",
            calendars: true,
            contacts: false,
        });
        assert!(p.contains("<string>com.apple.caldav.account</string>"));
        assert!(!p.contains("carddav"));
        assert!(p.contains("<string>h.example</string>"));
        assert!(p.contains("<integer>8443</integer>"));
        assert!(p.contains("<true/>"));
        assert!(p.contains("<string>/dav/principal/</string>"));
        assert!(p.contains("Homy · Keller &amp; co"));
        assert!(p.contains("<string>hdav_x</string>"));
    }

    #[test]
    fn profile_with_contacts() {
        let p = |calendars, contacts| {
            mobileconfig(&Profile {
                id: Uuid::nil(),
                server: Server::parse("https://h.example").unwrap(),
                household: "Keller",
                email: "ana@example.org",
                password: "hdav_x",
                calendars,
                contacts,
            })
        };
        let both = p(true, true);
        assert!(both.contains("<string>com.apple.caldav.account</string>"));
        assert!(both.contains("<string>com.apple.carddav.account</string>"));
        assert!(both.contains("<key>CardDAVUsername</key>"));
        assert!(both.contains("calendars and contacts"));
        let only = p(false, true);
        assert!(!only.contains("caldav.account"));
        assert!(only.contains("<key>CardDAVPrincipalURL</key>"));
    }
}
