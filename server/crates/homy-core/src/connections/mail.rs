//! A member's mail through their connected accounts, for the assistant: the inbox is searched and
//! read live over IMAP (nothing is stored), drafts are appended to the Drafts folder, and messages
//! are sent over SMTP with the account's password or its OAuth token.

use super::{Credentials, MailAccess, MailServer, Servers, catalog::Service, oauth::Providers};
use crate::{
    Error, Result,
    mailboxes::{self, imap},
    secret::ServerKey,
};
use chrono::{DateTime, Utc};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, MultiPart, SinglePart, header::ContentType},
    transport::smtp::{
        authentication::{Credentials as SmtpCredentials, Mechanism},
        client::{Tls, TlsParameters},
    },
};
use serde::Serialize;
use sqlx::{PgPool, types::Json};
use std::time::Duration;
use uuid::Uuid;

/// A mail account the assistant may use, with what it may do there.
#[derive(Debug, Clone)]
pub(crate) struct Account {
    pub id: Uuid,
    pub provider: String,
    /// The login, usually the email address.
    pub address: String,
    pub servers: Servers,
    pub access: MailAccess,
}

/// The member's accounts with mail that allow the assistant anything, oldest first. A read-only
/// assistant gets read access at most.
pub(crate) async fn accounts(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
    can_write: bool,
) -> Result<Vec<Account>> {
    let rows: Vec<(Uuid, String, String, Json<Servers>, String)> = sqlx::query_as(
        "SELECT id, provider, account, servers, mail_agent_access FROM connections
         WHERE household_id = $1 AND user_id = $2 AND 'mail' = ANY(services)
           AND mail_agent_access <> 'none'
         ORDER BY created_at, id",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, provider, address, servers, access)| {
            let access = MailAccess::parse(&access);
            Account {
                id,
                provider,
                address,
                servers: servers.0,
                access: if can_write {
                    access
                } else {
                    access.min(MailAccess::Read)
                },
            }
        })
        .filter(|a| a.access > MailAccess::None)
        .collect())
}

/// The member's accounts that can send mail, whatever the assistant may do with them: for what
/// the member sends themselves.
pub(crate) async fn senders(
    db: &PgPool,
    household_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<Account>> {
    let rows: Vec<(Uuid, String, String, Json<Servers>)> = sqlx::query_as(
        "SELECT id, provider, account, servers FROM connections
         WHERE household_id = $1 AND user_id = $2 AND 'mail' = ANY(services)
           AND (provider IN ('google', 'microsoft') OR servers -> 'smtp' ->> 'host' IS NOT NULL)
         ORDER BY created_at, id",
    )
    .bind(household_id)
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, provider, address, servers)| Account {
            id,
            provider,
            address,
            servers: servers.0,
            access: MailAccess::Send,
        })
        .collect())
}

/// How to log in to the account's servers.
enum Secret {
    Password { user: String, password: String },
    Token(String),
}

async fn secret(db: &PgPool, p: &Providers, key: &ServerKey, acc: &Account) -> Result<Secret> {
    let loaded = super::load(db, key, acc.id).await?;
    Ok(match loaded.creds {
        Credentials::Password { username, password } => Secret::Password {
            user: username,
            password,
        },
        Credentials::Oauth { .. } => Secret::Token(
            super::tokens::access_token(db, p, key, acc.id, Service::Mail)
                .await
                .map_err(|e| Error::validation(format!("sign in again to {}: {e}", acc.address)))?,
        ),
    })
}

fn server(
    s: Option<&MailServer>,
    fallback: Option<(String, u16, bool)>,
) -> Option<(String, u16, bool)> {
    match s {
        Some(s) => Some((s.host.clone(), u16::try_from(s.port).ok()?, s.tls)),
        None => fallback,
    }
}

/// Log in to the account's IMAP server.
pub(crate) async fn open(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    acc: &Account,
) -> Result<imap::Session> {
    let (host, port, tls) = server(acc.servers.imap.as_ref(), p.imap(&acc.provider))
        .ok_or_else(|| Error::validation(format!("{} has no IMAP server", acc.address)))?;
    mailboxes::check_host(db, &host, port, tls).await?;
    let secret = secret(db, p, key, acc).await?;
    let login = match &secret {
        Secret::Password { user, password } => imap::Login::Password { user, password },
        Secret::Token(token) => imap::Login::XOAuth2 {
            user: &acc.address,
            token,
        },
    };
    tokio::time::timeout(imap::TIMEOUT, imap::connect(&host, port, tls, login))
        .await
        .map_err(|_| Error::Unavailable(format!("{host} didn't answer in time")))?
        .map_err(Error::Unavailable)
}

/// Send a message through the account's SMTP server: port 465 over TLS, other ports with
/// STARTTLS, plain only to this machine.
pub(crate) async fn deliver(
    db: &PgPool,
    p: &Providers,
    key: &ServerKey,
    acc: &Account,
    msg: Message,
) -> Result<()> {
    let (host, port, tls) =
        server(acc.servers.smtp.as_ref(), p.smtp(&acc.provider)).ok_or_else(|| {
            Error::validation(format!(
                "{} has no outgoing (SMTP) server: add it to the connected account",
                acc.address
            ))
        })?;
    mailboxes::check_host(db, &host, port, tls).await?;
    let (creds, mechanisms) = match secret(db, p, key, acc).await? {
        Secret::Password { user, password } => (
            SmtpCredentials::new(user, password),
            vec![Mechanism::Plain, Mechanism::Login],
        ),
        Secret::Token(token) => (
            SmtpCredentials::new(acc.address.clone(), token),
            vec![Mechanism::Xoauth2],
        ),
    };
    let unreachable = |e: lettre::transport::smtp::Error| {
        Error::Unavailable(format!("can't reach {host}:{port}: {e}"))
    };
    let builder = if !tls {
        // Only to this machine (`check_host`): STARTTLS when the local server offers it (Proton
        // Mail Bridge, with its own certificate), else plain.
        let local = TlsParameters::builder(host.clone())
            .dangerous_accept_invalid_certs(true)
            .dangerous_accept_invalid_hostnames(true)
            .build_rustls()
            .map_err(unreachable)?;
        AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&host)
            .tls(Tls::Opportunistic(local))
    } else if port == 465 {
        AsyncSmtpTransport::<Tokio1Executor>::relay(&host).map_err(unreachable)?
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host).map_err(unreachable)?
    };
    let transport = builder
        .port(port)
        .credentials(creds)
        .authentication(mechanisms)
        .timeout(Some(Duration::from_secs(60)))
        .build();
    homy_logs::outbound("smtp", "send mail", transport.send(msg))
        .await
        .map_err(|e| Error::Unavailable(format!("the mail server didn't take the message: {e}")))?;
    Ok(())
}

// ---------------------------------------------------------------- messages

/// A message to write: a draft or a message to send.
#[derive(Debug, Clone)]
pub(crate) struct Outgoing {
    pub from: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub subject: String,
    pub body: String,
    pub in_reply_to: Option<String>,
    pub references: Option<String>,
}

fn mailbox(addr: &str) -> Result<Mailbox> {
    addr.trim()
        .parse()
        .map_err(|_| Error::validation(format!("not an email address: {addr}")))
}

impl Outgoing {
    /// Recipients and lengths a member would expect.
    pub fn check(&self) -> Result<()> {
        if self.to.is_empty() {
            return Err(Error::validation("give at least one recipient"));
        }
        if self.to.len() + self.cc.len() > 20 {
            return Err(Error::validation("at most 20 recipients"));
        }
        for a in self.to.iter().chain(&self.cc) {
            mailbox(a)?;
        }
        if self.subject.chars().count() > 300 {
            return Err(Error::validation("the subject is too long"));
        }
        if self.body.chars().count() > 50_000 {
            return Err(Error::validation("the message is too long"));
        }
        Ok(())
    }

    pub fn build(&self) -> Result<Message> {
        self.check()?;
        let mut b = Message::builder()
            .from(mailbox(&self.from)?)
            .subject(self.subject.clone())
            .date_now()
            .message_id(None);
        for a in &self.to {
            b = b.to(mailbox(a)?);
        }
        for a in &self.cc {
            b = b.cc(mailbox(a)?);
        }
        if let Some(id) = &self.in_reply_to {
            b = b.in_reply_to(id.clone());
        }
        if let Some(r) = &self.references {
            b = b.references(r.clone());
        }
        b.header(ContentType::TEXT_PLAIN)
            .body(self.body.clone())
            .map_err(|e| Error::validation(e.to_string()))
    }
}

/// A message of the inbox, as the assistant sees it.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Read {
    /// `<connection id>:<uid>`.
    pub id: String,
    pub account: String,
    pub from: String,
    pub to: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cc: Vec<String>,
    pub subject: String,
    pub date: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<String>,
    /// The beginning of the text (search) or all of it, cut (read).
    pub text: String,
    #[serde(skip)]
    pub message_id: Option<String>,
    #[serde(skip)]
    pub references: Vec<String>,
    /// Where an answer goes: Reply-To, else From.
    #[serde(skip)]
    pub reply_address: Option<String>,
}

/// An answer to an invitation, as calendar apps read it (iMIP).
pub(crate) struct CalendarReply<'a> {
    pub from: (&'a str, &'a str),
    pub to: (&'a str, &'a str),
    pub subject: &'a str,
    pub text: &'a str,
    pub ics: &'a str,
}

pub(crate) fn calendar_reply(r: &CalendarReply<'_>) -> Result<Message> {
    let named = |(name, address): (&str, &str)| -> Result<Mailbox> {
        let name = name.replace(['\r', '\n'], " ");
        Ok(Mailbox::new(
            (!name.trim().is_empty()).then(|| name.trim().to_string()),
            mailbox(address)?.email,
        ))
    };
    let calendar = ContentType::parse("text/calendar; charset=utf-8; method=REPLY")
        .map_err(|e| Error::internal(e.to_string()))?;
    Message::builder()
        .from(named(r.from)?)
        .to(named(r.to)?)
        .subject(r.subject.replace(['\r', '\n'], " "))
        .date_now()
        .message_id(None)
        .multipart(
            MultiPart::alternative()
                .singlepart(SinglePart::plain(r.text.to_string()))
                .singlepart(
                    SinglePart::builder()
                        .header(calendar)
                        .body(r.ics.to_string()),
                ),
        )
        .map_err(|e| Error::validation(e.to_string()))
}

fn person(name: Option<&str>, address: Option<&str>) -> String {
    match (name.map(str::trim).filter(|n| !n.is_empty()), address) {
        (Some(n), Some(a)) => format!("{n} <{a}>"),
        (None, Some(a)) => a.to_string(),
        (Some(n), None) => n.to_string(),
        (None, None) => String::new(),
    }
}

/// Text from HTML, roughly: tags dropped, whitespace folded.
fn strip_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn cut(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

/// Read a raw message; `max_text` characters of its text are kept.
pub(crate) fn read(
    conn: Uuid,
    account: &str,
    uid: u32,
    raw: &[u8],
    max_text: usize,
) -> Option<Read> {
    let msg = mail_parser::MessageParser::default().parse(raw)?;
    let list = |l: Option<mail_parser::AddressList<'_>>| -> Vec<String> {
        l.map(|l| {
            l.mailboxes()
                .map(|m| person(m.name(), m.address()))
                .collect()
        })
        .unwrap_or_default()
    };
    let text = msg
        .body_text(0)
        .map(|t| t.into_owned())
        .or_else(|| msg.body_html(0).map(|h| strip_html(&h)))
        .unwrap_or_default();
    let text = if max_text < 1000 {
        cut(
            &text.split_whitespace().collect::<Vec<_>>().join(" "),
            max_text,
        )
    } else {
        cut(text.trim(), max_text)
    };
    let reply_address = msg
        .reply_to()
        .and_then(|l| l.first())
        .or_else(|| msg.from().and_then(|l| l.first()))
        .and_then(|m| m.address().map(str::to_string));
    Some(Read {
        id: format!("{conn}:{uid}"),
        account: account.to_string(),
        from: msg
            .from()
            .and_then(|l| l.first())
            .map(|m| person(m.name(), m.address()))
            .unwrap_or_default(),
        to: list(msg.to()),
        cc: list(msg.cc()),
        subject: msg.subject().unwrap_or("").trim().to_string(),
        date: msg
            .date()
            .and_then(|d| DateTime::from_timestamp(d.to_timestamp(), 0)),
        attachments: msg
            .attachments()
            .filter_map(|a| a.attachment_name().map(str::to_string))
            .collect(),
        text,
        message_id: msg
            .message_id()
            .map(|m| format!("<{}>", m.trim_matches(['<', '>']))),
        references: msg
            .references()
            .map(|r| {
                r.iter()
                    .map(|m| format!("<{}>", m.trim_matches(['<', '>'])))
                    .collect()
            })
            .unwrap_or_default(),
        reply_address,
    })
}

/// The id of a message: its account and UID.
pub(crate) fn parse_id(id: &str) -> Result<(Uuid, u32)> {
    let bad = || Error::validation("not a message id: use the id from mail_search");
    let (conn, uid) = id.trim().split_once(':').ok_or_else(bad)?;
    Ok((
        conn.parse().map_err(|_| bad())?,
        uid.parse().map_err(|_| bad())?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = "From: Anna Muster <anna@example.com>\r\n\
        Reply-To: anna.private@example.com\r\n\
        To: me@example.com\r\n\
        Subject: Samedi\r\n\
        Message-ID: <abc@example.com>\r\n\
        References: <first@example.com>\r\n\
        Date: Mon, 21 Dec 2026 10:00:00 +0000\r\n\
        Content-Type: text/html\r\n\r\n\
        <p>Hello&nbsp;there,</p><p>does   Saturday work?</p>\r\n";

    #[test]
    fn reads_a_message() {
        let id = Uuid::nil();
        let r = read(id, "me@example.com", 7, RAW.as_bytes(), 200).unwrap();
        assert_eq!(r.id, format!("{id}:7"));
        assert_eq!(r.from, "Anna Muster <anna@example.com>");
        assert_eq!(r.to, vec!["me@example.com"]);
        assert_eq!(r.subject, "Samedi");
        assert_eq!(r.text, "Hello there, does Saturday work?");
        assert_eq!(r.message_id.as_deref(), Some("<abc@example.com>"));
        assert_eq!(r.references, vec!["<first@example.com>"]);
        assert_eq!(r.reply_address.as_deref(), Some("anna.private@example.com"));
        assert_eq!(parse_id(&r.id).unwrap(), (id, 7));
        assert!(parse_id("nope").is_err());
    }

    #[test]
    fn builds_a_reply() {
        let o = Outgoing {
            from: "me@example.com".into(),
            to: vec!["anna@example.com".into()],
            cc: vec![],
            subject: "Re: Samedi".into(),
            body: "Saturday works.".into(),
            in_reply_to: Some("<abc@example.com>".into()),
            references: Some("<first@example.com> <abc@example.com>".into()),
        };
        let raw = String::from_utf8(o.build().unwrap().formatted()).unwrap();
        assert!(raw.contains("In-Reply-To: <abc@example.com>"));
        assert!(raw.contains("Saturday works."));
        let bad = Outgoing {
            to: vec!["not an address".into()],
            ..o
        };
        assert!(bad.build().is_err());
    }

    #[test]
    fn cuts_text() {
        assert_eq!(cut("abcdef", 3), "abc…");
        assert_eq!(cut("abc", 3), "abc");
    }
}
