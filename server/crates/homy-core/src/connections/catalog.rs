//! The providers a member can connect, what each offers, and where their servers are. The
//! installation admin turns them on and off (`connection_providers`); the list itself is code.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// What a connected account gives Homy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    Mail,
    Calendar,
    Contacts,
}

impl Service {
    pub const ALL: [Service; 3] = [Service::Mail, Service::Calendar, Service::Contacts];

    pub fn as_str(self) -> &'static str {
        match self {
            Service::Mail => "mail",
            Service::Calendar => "calendar",
            Service::Contacts => "contacts",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Service::ALL.into_iter().find(|v| v.as_str() == s)
    }

    /// Homy can use it already.
    pub fn ready(self) -> bool {
        true
    }
}

/// How a member signs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuthKind {
    /// Google or Microsoft sign-in; the installation needs an OAuth client.
    Oauth,
    /// The member's login and an app password; servers are filled in.
    AppPassword,
    /// Nextcloud: the server makes an app password through its login page.
    LoginFlow,
    /// Any server: the member gives the addresses.
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Server {
    pub host: &'static str,
    pub port: u16,
}

impl Server {
    /// On the machine Homy runs on (Proton Mail Bridge): reached without TLS, or with STARTTLS
    /// when offered.
    pub fn local(&self) -> bool {
        matches!(self.host, "127.0.0.1" | "localhost" | "::1")
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Spec {
    pub id: &'static str,
    pub name: &'static str,
    pub auth: AuthKind,
    pub services: &'static [Service],
    pub imap: Option<Server>,
    pub smtp: Option<Server>,
    pub caldav: Option<&'static str>,
    pub carddav: Option<&'static str>,
    /// Where the provider explains app passwords.
    pub help_url: Option<&'static str>,
}

use Service::{Calendar, Contacts, Mail};

const fn s(host: &'static str, port: u16) -> Option<Server> {
    Some(Server { host, port })
}

pub const CATALOG: &[Spec] = &[
    Spec {
        id: "google",
        name: "Google",
        auth: AuthKind::Oauth,
        services: &[Mail, Calendar, Contacts],
        imap: s("imap.gmail.com", 993),
        smtp: s("smtp.gmail.com", 465),
        caldav: None,
        carddav: None,
        help_url: None,
    },
    Spec {
        id: "microsoft",
        name: "Microsoft",
        auth: AuthKind::Oauth,
        services: &[Mail, Calendar, Contacts],
        imap: s("outlook.office365.com", 993),
        smtp: s("smtp.office365.com", 587),
        caldav: None,
        carddav: None,
        help_url: None,
    },
    Spec {
        id: "icloud",
        name: "iCloud",
        auth: AuthKind::AppPassword,
        services: &[Mail, Calendar, Contacts],
        imap: s("imap.mail.me.com", 993),
        smtp: s("smtp.mail.me.com", 587),
        caldav: Some("https://caldav.icloud.com"),
        carddav: Some("https://contacts.icloud.com"),
        help_url: Some("https://support.apple.com/102654"),
    },
    Spec {
        id: "fastmail",
        name: "Fastmail",
        auth: AuthKind::AppPassword,
        services: &[Mail, Calendar, Contacts],
        imap: s("imap.fastmail.com", 993),
        smtp: s("smtp.fastmail.com", 465),
        caldav: Some("https://caldav.fastmail.com/dav/"),
        carddav: Some("https://carddav.fastmail.com/dav/"),
        help_url: Some("https://www.fastmail.help/hc/en-us/articles/360058752854"),
    },
    Spec {
        id: "yahoo",
        name: "Yahoo",
        auth: AuthKind::AppPassword,
        services: &[Mail, Calendar, Contacts],
        imap: s("imap.mail.yahoo.com", 993),
        smtp: s("smtp.mail.yahoo.com", 465),
        caldav: Some("https://caldav.calendar.yahoo.com"),
        carddav: Some("https://carddav.address.yahoo.com"),
        help_url: Some("https://help.yahoo.com/kb/SLN15241.html"),
    },
    Spec {
        id: "infomaniak",
        name: "Infomaniak",
        auth: AuthKind::AppPassword,
        services: &[Mail, Calendar, Contacts],
        imap: s("mail.infomaniak.com", 993),
        smtp: s("mail.infomaniak.com", 465),
        caldav: Some("https://sync.infomaniak.com"),
        carddav: Some("https://sync.infomaniak.com"),
        help_url: Some("https://www.infomaniak.com/en/support/faq/2216"),
    },
    Spec {
        id: "gmx",
        name: "GMX",
        auth: AuthKind::AppPassword,
        services: &[Mail],
        imap: s("imap.gmx.net", 993),
        smtp: s("mail.gmx.net", 465),
        caldav: None,
        carddav: None,
        help_url: Some("https://support.gmx.com/pop-imap/toggle.html"),
    },
    Spec {
        id: "zoho",
        name: "Zoho Mail",
        auth: AuthKind::AppPassword,
        services: &[Mail],
        imap: s("imap.zoho.com", 993),
        smtp: s("smtp.zoho.com", 465),
        caldav: None,
        carddav: None,
        help_url: Some(
            "https://www.zoho.com/mail/help/adminconsole/two-factor-authentication.html#alink5",
        ),
    },
    // Proton has no IMAP of its own: Proton Mail Bridge, on the machine Homy runs on, serves it
    // with a password of its own.
    Spec {
        id: "proton",
        name: "Proton Mail",
        auth: AuthKind::AppPassword,
        services: &[Mail],
        imap: s("127.0.0.1", 1143),
        smtp: s("127.0.0.1", 1025),
        caldav: None,
        carddav: None,
        help_url: Some("https://proton.me/support/protonmail-bridge-install"),
    },
    Spec {
        id: "nextcloud",
        name: "Nextcloud",
        auth: AuthKind::LoginFlow,
        services: &[Calendar, Contacts],
        imap: None,
        smtp: None,
        caldav: None,
        carddav: None,
        help_url: None,
    },
    Spec {
        id: "other",
        name: "Other server",
        auth: AuthKind::Manual,
        services: &[Mail, Calendar, Contacts],
        imap: None,
        smtp: None,
        caldav: None,
        carddav: None,
        help_url: None,
    },
];

pub fn get(id: &str) -> Option<&'static Spec> {
    CATALOG.iter().find(|s| s.id == id)
}

/// What a sign-in asks for. Google has one token for everything; Microsoft one per resource:
/// Outlook (IMAP, SMTP) and Graph (calendars, contacts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Resource {
    Google,
    Outlook,
    Graph,
}

impl Resource {
    pub fn of(provider: &str, service: Service) -> Option<Resource> {
        match (provider, service) {
            ("google", _) => Some(Resource::Google),
            ("microsoft", Service::Mail) => Some(Resource::Outlook),
            ("microsoft", _) => Some(Resource::Graph),
            _ => None,
        }
    }
}

const GOOGLE_MAIL: &str = "https://mail.google.com/";
const GOOGLE_CALENDAR: &str = "https://www.googleapis.com/auth/calendar \
                               https://www.googleapis.com/auth/meetings.space.created";
/// Google CardDAV.
const GOOGLE_CONTACTS: &str = "https://www.googleapis.com/auth/carddav";
const MS_MAIL: &str =
    "https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send";
const MS_CALENDAR: &str = "User.Read Calendars.ReadWrite";
const MS_CONTACTS: &str = "Contacts.ReadWrite";
/// Asked on top of the calendar scopes to create Teams meetings (work and school accounts).
pub const MS_TEAMS: &str = "OnlineMeetings.ReadWrite";

/// The scopes one resource needs for these services (`offline_access` for Microsoft).
pub fn resource_scopes(resource: Resource, services: &[Service], teams: bool) -> String {
    let mut out: Vec<&str> = vec![];
    for s in services {
        match (resource, s) {
            (Resource::Google, Service::Mail) => out.push(GOOGLE_MAIL),
            (Resource::Google, Service::Calendar) => out.push(GOOGLE_CALENDAR),
            (Resource::Google, Service::Contacts) => out.push(GOOGLE_CONTACTS),
            (Resource::Outlook, Service::Mail) => out.push(MS_MAIL),
            (Resource::Graph, Service::Calendar) => {
                out.push(MS_CALENDAR);
                if teams {
                    out.push(MS_TEAMS);
                }
            }
            (Resource::Graph, Service::Contacts) => out.push(MS_CONTACTS),
            _ => {}
        }
    }
    if matches!(resource, Resource::Outlook | Resource::Graph) {
        out.push("offline_access");
    }
    out.join(" ")
}

/// The resources a sign-in for these services needs, in the order they are redeemed.
pub fn resources(provider: &str, services: &[Service]) -> Vec<Resource> {
    let mut out = vec![];
    for s in services {
        if let Some(r) = Resource::of(provider, *s)
            && !out.contains(&r)
        {
            out.push(r);
        }
    }
    out
}

/// Everything the sign-in page asks consent for: who the member is, then each service.
pub fn authorize_scopes(provider: &str, services: &[Service], teams: bool) -> String {
    let mut parts = vec!["openid email".to_string()];
    for r in resources(provider, services) {
        parts.push(resource_scopes(r, services, teams));
    }
    let mut seen = std::collections::HashSet::new();
    parts
        .join(" ")
        .split_whitespace()
        .filter(|s| seen.insert(*s))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_follow_services() {
        let g = authorize_scopes("google", &[Service::Mail], false);
        assert_eq!(g, "openid email https://mail.google.com/");
        let g = authorize_scopes("google", &[Service::Mail, Service::Calendar], false);
        assert!(g.contains("auth/calendar") && g.contains("mail.google.com"));
        let m = authorize_scopes("microsoft", &[Service::Calendar], true);
        assert_eq!(
            m,
            "openid email User.Read Calendars.ReadWrite OnlineMeetings.ReadWrite offline_access"
        );
        assert_eq!(
            resources(
                "microsoft",
                &[Service::Mail, Service::Calendar, Service::Contacts]
            ),
            [Resource::Outlook, Resource::Graph]
        );
        assert_eq!(
            resource_scopes(Resource::Graph, &[Service::Mail, Service::Contacts], false),
            "Contacts.ReadWrite offline_access"
        );
    }

    #[test]
    fn catalog_is_consistent() {
        for spec in CATALOG {
            if spec.services.contains(&Service::Mail) && spec.auth == AuthKind::AppPassword {
                assert!(spec.imap.is_some(), "{} needs an IMAP server", spec.id);
            }
            if spec.services.contains(&Service::Calendar) && spec.auth == AuthKind::AppPassword {
                assert!(spec.caldav.is_some(), "{} needs a CalDAV address", spec.id);
            }
        }
        assert!(get("icloud").is_some() && get("nope").is_none());
        let proton = get("proton").unwrap();
        assert_eq!(proton.services, [Service::Mail]);
        assert!(proton.imap.unwrap().local() && proton.smtp.unwrap().local());
        assert!(!get("icloud").unwrap().imap.unwrap().local());
    }
}
