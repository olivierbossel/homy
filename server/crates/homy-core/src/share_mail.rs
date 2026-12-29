//! Sending a share link by email, whatever it opens. The member names a link of theirs that works
//! and says who to write to; its address and what it shares come from the server, so nobody can have
//! Homy send an address of their own. The email never holds the password.

use crate::apps::{calendar, contacts, todo};
use crate::auth::AuthContext;
use crate::mail::{Mail, Mailer};
use crate::secret::ServerKey;
use crate::{Error, Result, files_share, members};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use utoipa::ToSchema;
use uuid::Uuid;

/// People one email goes to.
const MAX_TO: usize = 20;
const MAX_MESSAGE: usize = 2000;
/// People a member writes to in an hour.
const MAX_HOURLY: usize = 60;
const HOUR: Duration = Duration::from_secs(3600);

/// What a link opens, which says where to look for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    /// Files, folders, documents and albums.
    Files,
    /// Address books.
    Contacts,
    /// Calendars.
    Calendar,
    /// Lists of tasks.
    Todo,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ShareEmail {
    pub kind: LinkKind,
    pub link_id: Uuid,
    /// Email addresses. Each gets an email of their own, without the others'.
    pub to: Vec<String>,
    /// A few words of the member, over the link.
    pub message: Option<String>,
}

/// How a member can share, besides what the item itself allows.
#[derive(Debug, Serialize, ToSchema)]
pub struct ShareWays {
    /// Links can be sent by email.
    pub email: bool,
    /// Why not: `smtp` (the server can't send emails) or `address` (no public address to put in
    /// them).
    pub email_needs: Option<String>,
}

pub fn ways(mailer: Option<&Mailer>, public_url: Option<&str>) -> ShareWays {
    let needs = match (mailer, public_url) {
        (None, _) => Some("smtp"),
        (_, None) => Some("address"),
        _ => None,
    };
    ShareWays {
        email: needs.is_none(),
        email_needs: needs.map(String::from),
    }
}

/// What the email says of a link.
struct Link {
    name: String,
    url: Option<String>,
    status: String,
    has_password: bool,
    expires_at: Option<DateTime<Utc>>,
}

/// A link the member made themselves.
async fn mine(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    public_url: &str,
    kind: LinkKind,
    id: Uuid,
) -> Result<Link> {
    macro_rules! pick {
        ($links:expr) => {
            $links.into_iter().find(|l| l.id == id).map(|l| Link {
                name: l.name,
                url: l.url,
                status: l.status,
                has_password: l.has_password,
                expires_at: l.expires_at,
            })
        };
    }
    let url = Some(public_url);
    match kind {
        LinkKind::Files => {
            let of = files_share::LinksOf::default();
            pick!(files_share::list(db, key, ctx, url, of, false).await?)
        }
        LinkKind::Contacts => pick!(contacts::shares::list(db, key, ctx, url, false).await?),
        LinkKind::Calendar => pick!(calendar::shares::list(db, key, ctx, url, false).await?),
        LinkKind::Todo => pick!(todo::shares::list(db, key, ctx, url, false).await?),
    }
    .ok_or_else(|| Error::not_found("link"))
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The addresses, each once.
fn recipients(to: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for a in to.iter().map(|a| a.trim()).filter(|a| !a.is_empty()) {
        if a.parse::<lettre::Address>().is_err() {
            return Err(Error::validation(format!("{a} isn't an email address.")));
        }
        if !out.iter().any(|o| o.eq_ignore_ascii_case(a)) {
            out.push(a.to_string());
        }
    }
    if out.is_empty() {
        return Err(Error::validation("Write at least one email address."));
    }
    if out.len() > MAX_TO {
        return Err(Error::validation(format!(
            "Write to at most {MAX_TO} people at once."
        )));
    }
    Ok(out)
}

/// Count the people a member writes to; too many in an hour, and it is refused.
fn allow(user: Uuid, people: usize) -> bool {
    static SENT: LazyLock<Mutex<HashMap<Uuid, (Instant, usize)>>> = LazyLock::new(Default::default);
    let mut sent = SENT.lock().unwrap_or_else(|e| e.into_inner());
    sent.retain(|_, (since, _)| since.elapsed() < HOUR);
    let (_, n) = sent.entry(user).or_insert((Instant::now(), 0));
    if *n + people > MAX_HOURLY {
        return false;
    }
    *n += people;
    true
}

fn write(from: &str, link: &Link, url: &str, message: &str, fr: bool) -> (String, String, String) {
    let subject = if fr {
        format!("{from} partage « {} » avec vous", link.name)
    } else {
        format!("{from} shares “{}” with you", link.name)
    };
    let mut notes: Vec<String> = Vec::new();
    if link.has_password {
        notes.push(if fr {
            format!("Il demande un mot de passe, que {from} vous donnera.")
        } else {
            format!("It asks for a password, which {from} will give you.")
        });
    }
    if let Some(at) = link.expires_at {
        let day = at.format("%Y-%m-%d");
        notes.push(if fr {
            format!("Il fonctionne jusqu'au {day}.")
        } else {
            format!("It works until {day}.")
        });
    }
    let open = if fr { "Ouvrir" } else { "Open" };
    let mut text = format!("{subject}.\n");
    let mut html = format!("<p>{}.</p>", escape(&subject));
    if !message.is_empty() {
        text.push_str(&format!("\n{message}\n"));
        html.push_str(&format!("<p>{}</p>", escape(message).replace('\n', "<br>")));
    }
    text.push_str(&format!("\n{open}: {url}\n"));
    html.push_str(&format!(
        "<p><a href=\"{0}\">{open}</a><br><small>{0}</small></p>",
        escape(url)
    ));
    if !notes.is_empty() {
        let notes = notes.join(" ");
        text.push_str(&format!("\n{notes}\n"));
        html.push_str(&format!("<p>{}</p>", escape(&notes)));
    }
    (subject, text, html)
}

/// Send a link to people by email. Answers how many got one.
pub async fn send(
    db: &PgPool,
    key: &ServerKey,
    ctx: &AuthContext,
    mailer: Option<&Mailer>,
    public_url: Option<&str>,
    input: ShareEmail,
) -> Result<usize> {
    let Some(mailer) = mailer else {
        return Err(Error::validation("This server can't send emails."));
    };
    let Some(public_url) = public_url else {
        return Err(Error::validation(
            "Homy has no public address, so a link in an email wouldn't open.",
        ));
    };
    let to = recipients(&input.to)?;
    let message = input.message.unwrap_or_default();
    let message = message.trim();
    if message.chars().count() > MAX_MESSAGE {
        return Err(Error::validation(format!(
            "Use at most {MAX_MESSAGE} characters for the message."
        )));
    }
    let link = mine(db, key, ctx, public_url, input.kind, input.link_id).await?;
    let url = match &link.url {
        Some(url) if link.status == "active" => url.clone(),
        _ => return Err(Error::validation("This link doesn't work now.")),
    };
    if !allow(ctx.user_id, to.len()) {
        return Err(Error::TooMany(
            "You sent many emails. Try again in an hour.".into(),
        ));
    }
    let (name, email): (String, String) =
        sqlx::query_as("SELECT name, email FROM users WHERE id = $1")
            .bind(ctx.user_id)
            .fetch_one(db)
            .await?;
    let lang = members::preferences(db, ctx.user_id).await?.language;
    let fr = lang.as_deref() == Some("fr");
    let (subject, text, html) = write(&name, &link, &url, message, fr);
    let mut sent = 0;
    let mut failed = None;
    for address in to {
        let mail = Mail {
            to_email: address,
            to_name: String::new(),
            from_name: Some(format!("{name} (via Homy)")),
            reply_to: Some((name.clone(), email.clone())),
            subject: subject.clone(),
            text: text.clone(),
            html: html.clone(),
            calendar: None,
        };
        match mailer.send(&mail).await {
            Ok(()) => sent += 1,
            Err(e) => failed = Some(e),
        }
    }
    homy_logs::Entry::new(
        homy_logs::Level::Info,
        "share.emailed",
        "a member sent a link by email",
    )
    .with("link", input.link_id.to_string())
    .with("sent", sent)
    .record();
    match failed {
        // None got it: say so. When some did, the count tells.
        Some(e) if sent == 0 => Err(Error::internal(e)),
        _ => Ok(sent),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link() -> Link {
        Link {
            name: "Plans <b>".into(),
            url: None,
            status: "active".into(),
            has_password: true,
            expires_at: None,
        }
    }

    #[test]
    fn an_email_says_who_and_what_and_never_runs_html() {
        let (subject, text, html) = write(
            "Ana",
            &link(),
            "https://h.example/s/x",
            "Hi <i>\nBye",
            false,
        );
        assert_eq!(subject, "Ana shares “Plans <b>” with you");
        assert!(text.contains("https://h.example/s/x") && text.contains("Hi <i>\nBye"));
        assert!(text.contains("asks for a password"));
        assert!(html.contains("Hi &lt;i&gt;<br>Bye") && !html.contains("<b>"));
    }

    #[test]
    fn addresses_are_checked_and_kept_once() {
        let to = |l: &[&str]| recipients(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(to(&[" a@b.ch ", "A@b.ch", ""]).unwrap(), vec!["a@b.ch"]);
        assert!(to(&["  "]).is_err());
        assert!(to(&["nope"]).is_err());
        assert!(to(&["a@b.ch\r\nBcc: c@d.ch"]).is_err());
        let many: Vec<String> = (0..21).map(|i| format!("a{i}@b.ch")).collect();
        assert!(recipients(&many).is_err());
    }

    #[test]
    fn a_member_writes_to_so_many_people_an_hour() {
        let (one, other) = (Uuid::new_v4(), Uuid::new_v4());
        assert!(allow(one, MAX_HOURLY) && !allow(one, 1));
        assert!(allow(other, 1));
    }
}
