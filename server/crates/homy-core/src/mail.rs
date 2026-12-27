//! Sending email over SMTP: `HOMY_SMTP_URL` and `HOMY_SMTP_FROM`.
//!
//! `HOMY_SMTP_URL` follows lettre's URL form:
//! - `smtps://user:pass@host:465` (TLS);
//! - `smtp://user:pass@host:587?tls=required` (STARTTLS);
//! - `smtp://host:25` (no TLS, for a relay on the same machine or network).

use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Attachment, Mailbox, MultiPart, SinglePart, header::ContentType},
};

/// An email to send.
#[derive(Debug, Clone, Default)]
pub struct Mail {
    pub to_email: String,
    pub to_name: String,
    /// Shown before the server's address: "Ana Keller (via Homy)".
    pub from_name: Option<String>,
    /// Where replies go (the organizer).
    pub reply_to: Option<(String, String)>,
    pub subject: String,
    pub text: String,
    pub html: String,
    /// An iCalendar part: (`REQUEST` or `CANCEL`, the VCALENDAR text).
    pub calendar: Option<(String, String)>,
}

#[derive(Clone)]
pub struct Mailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl std::fmt::Debug for Mailer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mailer").field("from", &self.from).finish()
    }
}

fn mailbox(name: &str, email: &str) -> Result<Mailbox, String> {
    let addr = email
        .parse()
        .map_err(|_| format!("not an email address: {email}"))?;
    let name = name.trim();
    Ok(Mailbox::new(
        (!name.is_empty()).then(|| name.replace(['\r', '\n'], " ")),
        addr,
    ))
}

impl Mailer {
    /// The mailer the environment sets up, `None` without `HOMY_SMTP_URL`.
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Result<Option<Self>, String> {
        let Some(url) = get("HOMY_SMTP_URL").filter(|u| !u.trim().is_empty()) else {
            return Ok(None);
        };
        let from = get("HOMY_SMTP_FROM")
            .filter(|f| !f.trim().is_empty())
            .ok_or("HOMY_SMTP_FROM is required with HOMY_SMTP_URL")?;
        let from: Mailbox = from
            .parse()
            .map_err(|e| format!("HOMY_SMTP_FROM isn't an address: {e}"))?;
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(url.trim())
            .map_err(|e| format!("HOMY_SMTP_URL: {e}"))?
            .timeout(Some(std::time::Duration::from_secs(30)))
            .build();
        Ok(Some(Mailer { transport, from }))
    }

    /// The sender's address (for Message-IDs and tests).
    pub fn from_address(&self) -> String {
        self.from.email.to_string()
    }

    pub fn build(&self, m: &Mail) -> Result<Message, String> {
        let from = match &m.from_name {
            Some(n) => Mailbox::new(Some(n.replace(['\r', '\n'], " ")), self.from.email.clone()),
            None => self.from.clone(),
        };
        let mut b = Message::builder()
            .from(from)
            .to(mailbox(&m.to_name, &m.to_email)?)
            .subject(m.subject.replace(['\r', '\n'], " "));
        if let Some((name, email)) = &m.reply_to {
            b = b.reply_to(mailbox(name, email)?);
        }
        let alternative = MultiPart::alternative()
            .singlepart(SinglePart::plain(m.text.clone()))
            .singlepart(SinglePart::html(m.html.clone()));
        let body = match &m.calendar {
            None => alternative,
            Some((method, ics)) => {
                let ct = format!("text/calendar; charset=utf-8; method={method}");
                // Mail apps show accept / decline from the inline part; some want the file.
                let inline = SinglePart::builder()
                    .header(ContentType::parse(&ct).map_err(|e| e.to_string())?)
                    .body(ics.clone());
                let file = Attachment::new("invite.ics".into()).body(
                    ics.clone(),
                    ContentType::parse("application/ics").map_err(|e| e.to_string())?,
                );
                MultiPart::mixed()
                    .multipart(alternative.singlepart(inline))
                    .singlepart(file)
            }
        };
        b.multipart(body).map_err(|e| e.to_string())
    }

    pub async fn send(&self, m: &Mail) -> Result<(), String> {
        let msg = self.build(m)?;
        homy_logs::outbound("smtp", "send mail", self.transport.send(msg))
            .await
            .map(|_| ())
            .map_err(|e| format!("couldn't send the email: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_a_sender() {
        assert!(Mailer::from_env(|_| None).unwrap().is_none());
        let only_url = |k: &str| (k == "HOMY_SMTP_URL").then(|| "smtp://localhost:25".to_string());
        assert!(Mailer::from_env(only_url).is_err());
    }

    #[tokio::test]
    async fn invitations_carry_the_calendar_part() {
        let env = |k: &str| match k {
            "HOMY_SMTP_URL" => Some("smtp://localhost:2525".to_string()),
            "HOMY_SMTP_FROM" => Some("Homy <homy@example.org>".to_string()),
            _ => None,
        };
        let m = Mailer::from_env(env).unwrap().unwrap();
        let msg = m
            .build(&Mail {
                to_email: "bea@example.com".into(),
                to_name: "Bea".into(),
                from_name: Some("Ana Keller (via Homy)".into()),
                reply_to: Some(("Ana Keller".into(), "ana@example.com".into())),
                subject: "Invitation: Dinner".into(),
                text: "Dinner".into(),
                html: "<p>Dinner</p>".into(),
                calendar: Some((
                    "REQUEST".into(),
                    "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n".into(),
                )),
            })
            .unwrap();
        let raw = String::from_utf8(msg.formatted()).unwrap();
        assert!(
            raw.contains("text/calendar; charset=utf-8; method=REQUEST"),
            "{raw}"
        );
        assert!(
            raw.contains("Reply-To: \"Ana Keller\" <ana@example.com>")
                || raw.contains("Reply-To: Ana Keller <ana@example.com>"),
            "{raw}"
        );
        assert!(raw.contains("homy@example.org"));
    }
}
