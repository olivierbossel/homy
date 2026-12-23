//! A small IMAP client: connect (TLS, or plain to a loopback host), log in with a password or
//! XOAUTH2, and read the messages after a UID.

use futures::TryStreamExt;
use std::{
    collections::HashSet,
    io,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
};
use tokio_rustls::{
    TlsConnector,
    client::TlsStream,
    rustls::{ClientConfig, RootCertStore, crypto::aws_lc_rs, pki_types::ServerName},
};

/// How long a whole check may take.
pub const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub enum Conn {
    Plain(TcpStream),
    Tls(Box<TlsStream<TcpStream>>),
}

impl AsyncRead for Conn {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Conn::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Conn::Tls(s) => Pin::new(s.as_mut()).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Conn {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Conn::Plain(s) => Pin::new(s).poll_write(cx, buf),
            Conn::Tls(s) => Pin::new(s.as_mut()).poll_write(cx, buf),
        }
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Conn::Plain(s) => Pin::new(s).poll_flush(cx),
            Conn::Tls(s) => Pin::new(s.as_mut()).poll_flush(cx),
        }
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Conn::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Conn::Tls(s) => Pin::new(s.as_mut()).poll_shutdown(cx),
        }
    }
}

pub type Session = async_imap::Session<Conn>;

/// How to log in.
pub enum Login<'a> {
    Password {
        user: &'a str,
        password: &'a str,
    },
    /// An OAuth access token (Gmail, Outlook).
    XOAuth2 {
        user: &'a str,
        token: &'a str,
    },
}

struct XOAuth2(String);

impl async_imap::Authenticator for XOAuth2 {
    type Response = String;
    fn process(&mut self, _challenge: &[u8]) -> String {
        self.0.clone()
    }
}

/// The SASL XOAUTH2 initial response (before base64, which async-imap adds).
pub fn xoauth2(user: &str, token: &str) -> String {
    format!("user={user}\x01auth=Bearer {token}\x01\x01")
}

fn tls_config() -> Arc<ClientConfig> {
    let roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    Arc::new(
        ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("aws-lc-rs supports the default versions")
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Connect and log in. Errors are messages for the member.
pub async fn connect(
    host: &str,
    port: u16,
    tls: bool,
    login: Login<'_>,
) -> Result<Session, String> {
    let tcp = TcpStream::connect((host, port))
        .await
        .map_err(|e| format!("can't reach {host}:{port}: {e}"))?;
    let conn = if tls {
        let name = ServerName::try_from(host.to_string())
            .map_err(|_| format!("{host} isn't a valid host name"))?;
        let stream = TlsConnector::from(tls_config())
            .connect(name, tcp)
            .await
            .map_err(|e| format!("secure connection to {host} failed: {e}"))?;
        Conn::Tls(Box::new(stream))
    } else {
        Conn::Plain(tcp)
    };
    let mut client = async_imap::Client::new(conn);
    client
        .read_response()
        .await
        .map_err(err)?
        .ok_or_else(|| format!("{host} closed the connection"))?;
    let session = match login {
        Login::Password { user, password } => client.login(user, password).await,
        Login::XOAuth2 { user, token } => {
            client
                .authenticate("XOAUTH2", XOAuth2(xoauth2(user, token)))
                .await
        }
    };
    session.map_err(|(e, _)| match e {
        async_imap::error::Error::No(m) | async_imap::error::Error::Bad(m) => {
            format!("the server refused the login: {m}")
        }
        other => format!("login failed: {other}"),
    })
}

/// The folder's UIDVALIDITY and the newest UID (`UIDNEXT - 1`).
#[derive(Debug, Clone, Copy)]
pub struct Folder {
    pub uid_validity: u32,
    pub newest: u32,
}

pub async fn select(session: &mut Session, folder: &str) -> Result<Folder, String> {
    let m = session
        .select(folder)
        .await
        .map_err(|e| format!("can't open the folder {folder}: {e}"))?;
    let newest = match m.uid_next {
        Some(next) => next.saturating_sub(1),
        // Without UIDNEXT, the highest UID in the folder.
        None if m.exists == 0 => 0,
        None => session
            .uid_search("ALL")
            .await
            .map_err(err)?
            .into_iter()
            .max()
            .unwrap_or(0),
    };
    Ok(Folder {
        uid_validity: m.uid_validity.unwrap_or(0),
        newest,
    })
}

/// UIDs after `after`, oldest first.
pub async fn uids_after(session: &mut Session, after: u32) -> Result<Vec<u32>, String> {
    let found: HashSet<u32> = session
        .uid_search(format!("UID {}:*", after.saturating_add(1)))
        .await
        .map_err(err)?;
    // `n:*` also matches the newest message when n is past it.
    let mut uids: Vec<u32> = found.into_iter().filter(|u| *u > after).collect();
    uids.sort_unstable();
    Ok(uids)
}

/// UIDs of messages received since `date`, oldest first.
pub async fn uids_since(
    session: &mut Session,
    date: chrono::NaiveDate,
) -> Result<Vec<u32>, String> {
    let found = session
        .uid_search(format!("SINCE {}", date.format("%d-%b-%Y")))
        .await
        .map_err(err)?;
    let mut uids: Vec<u32> = found.into_iter().collect();
    uids.sort_unstable();
    Ok(uids)
}

/// The raw message of one UID, without marking it read.
pub async fn fetch(session: &mut Session, uid: u32) -> Result<Option<Vec<u8>>, String> {
    let fetches: Vec<_> = session
        .uid_fetch(uid.to_string(), "(UID BODY.PEEK[])")
        .await
        .map_err(err)?
        .try_collect()
        .await
        .map_err(err)?;
    Ok(fetches
        .iter()
        .find(|f| f.uid == Some(uid))
        .and_then(|f| f.body())
        .map(<[u8]>::to_vec))
}

pub async fn logout(mut session: Session) {
    let _ = session.logout().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xoauth2_string() {
        assert_eq!(
            xoauth2("a@b.ch", "tok"),
            "user=a@b.ch\x01auth=Bearer tok\x01\x01"
        );
    }
}
