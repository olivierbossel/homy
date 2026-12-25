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

/// A plain connection only goes to this machine (`check_host`). Local servers such as Proton
/// Mail Bridge offer STARTTLS with a certificate of their own: take it when offered, without
/// checking the certificate, as the traffic never leaves the machine. A server that refuses
/// STARTTLS stays plain.
async fn local_starttls(
    mut client: async_imap::Client<Conn>,
    host: &str,
) -> Result<async_imap::Client<Conn>, String> {
    match client.run_command_and_check_ok("STARTTLS", None).await {
        Ok(()) => {}
        Err(async_imap::error::Error::No(_) | async_imap::error::Error::Bad(_)) => {
            return Ok(client);
        }
        Err(e) => return Err(err(e)),
    }
    let Conn::Plain(tcp) = client.into_inner() else {
        return Err("STARTTLS on a secure connection".into());
    };
    let name = ServerName::try_from(host.to_string())
        .map_err(|_| format!("{host} isn't a valid host name"))?;
    let stream = TlsConnector::from(local_tls_config())
        .connect(name, tcp)
        .await
        .map_err(|e| format!("secure connection to {host} failed: {e}"))?;
    Ok(async_imap::Client::new(Conn::Tls(Box::new(stream))))
}

/// TLS that takes any certificate: only for servers on this machine.
fn local_tls_config() -> Arc<ClientConfig> {
    let provider = Arc::new(aws_lc_rs::default_provider());
    let mut config = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .expect("aws-lc-rs supports the default versions")
        .with_root_certificates(RootCertStore::empty())
        .with_no_client_auth();
    config
        .dangerous()
        .set_certificate_verifier(Arc::new(AnyCertificate(provider)));
    Arc::new(config)
}

#[derive(Debug)]
struct AnyCertificate(Arc<tokio_rustls::rustls::crypto::CryptoProvider>);

impl tokio_rustls::rustls::client::danger::ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &tokio_rustls::rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[tokio_rustls::rustls::pki_types::CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: tokio_rustls::rustls::pki_types::UnixTime,
    ) -> Result<tokio_rustls::rustls::client::danger::ServerCertVerified, tokio_rustls::rustls::Error>
    {
        Ok(tokio_rustls::rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &tokio_rustls::rustls::pki_types::CertificateDer<'_>,
        dss: &tokio_rustls::rustls::DigitallySignedStruct,
    ) -> Result<
        tokio_rustls::rustls::client::danger::HandshakeSignatureValid,
        tokio_rustls::rustls::Error,
    > {
        tokio_rustls::rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &tokio_rustls::rustls::pki_types::CertificateDer<'_>,
        dss: &tokio_rustls::rustls::DigitallySignedStruct,
    ) -> Result<
        tokio_rustls::rustls::client::danger::HandshakeSignatureValid,
        tokio_rustls::rustls::Error,
    > {
        tokio_rustls::rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<tokio_rustls::rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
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
    if !tls {
        client = local_starttls(client, host).await?;
    }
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
        .select(super::folders::wire_name(folder))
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

/// What to look for in a folder (`UID SEARCH`). Empty criteria match every message.
#[derive(Debug, Default, Clone)]
pub struct Search {
    pub text: Option<String>,
    pub from: Option<String>,
    pub subject: Option<String>,
    pub since: Option<chrono::NaiveDate>,
    pub unread: bool,
}

/// An IMAP quoted string.
fn quoted(s: &str) -> String {
    let clean: String = s.chars().filter(|c| !matches!(c, '\r' | '\n')).collect();
    format!("\"{}\"", clean.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Search {
    /// The query of `UID SEARCH`.
    pub fn query(&self) -> String {
        let mut q = Vec::new();
        let mut utf8 = false;
        for (key, v) in [
            ("TEXT", &self.text),
            ("FROM", &self.from),
            ("SUBJECT", &self.subject),
        ] {
            if let Some(v) = v.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                utf8 |= !v.is_ascii();
                q.push(format!("{key} {}", quoted(v)));
            }
        }
        if let Some(d) = self.since {
            q.push(format!("SINCE {}", d.format("%d-%b-%Y")));
        }
        if self.unread {
            q.push("UNSEEN".into());
        }
        if q.is_empty() {
            q.push("ALL".into());
        }
        let q = q.join(" ");
        if utf8 {
            format!("CHARSET UTF-8 {q}")
        } else {
            q
        }
    }
}

/// UIDs matching `search` in the selected folder, newest first.
pub async fn search(session: &mut Session, search: &Search) -> Result<Vec<u32>, String> {
    let found = session.uid_search(search.query()).await.map_err(err)?;
    let mut uids: Vec<u32> = found.into_iter().collect();
    uids.sort_unstable_by_key(|u| std::cmp::Reverse(*u));
    Ok(uids)
}

/// Every folder of the account, as the server lists them.
pub async fn folders(session: &mut Session) -> Result<Vec<super::folders::Listed>, String> {
    use async_imap::types::NameAttribute;
    let names: Vec<_> = session
        .list(Some(""), Some("*"))
        .await
        .map_err(err)?
        .try_collect()
        .await
        .map_err(err)?;
    Ok(names
        .iter()
        .map(|n| super::folders::Listed {
            name: n.name().to_string(),
            delimiter: n.delimiter().and_then(|d| d.chars().next()),
            selectable: !n
                .attributes()
                .iter()
                .any(|a| matches!(a, NameAttribute::NoSelect)),
        })
        .collect())
}

/// The folder with this special use (`\\Drafts`, `\\Sent`), or the first of `fallback` that
/// exists.
pub async fn special_folder(
    session: &mut Session,
    drafts: bool,
    fallback: &[&str],
) -> Result<Option<String>, String> {
    use async_imap::types::NameAttribute;
    let names: Vec<_> = session
        .list(Some(""), Some("*"))
        .await
        .map_err(err)?
        .try_collect()
        .await
        .map_err(err)?;
    let used = names.iter().find(|n| {
        n.attributes().iter().any(|a| {
            if drafts {
                matches!(a, NameAttribute::Drafts)
            } else {
                matches!(a, NameAttribute::Sent)
            }
        })
    });
    if let Some(n) = used {
        return Ok(Some(n.name().to_string()));
    }
    Ok(fallback.iter().find_map(|f| {
        names
            .iter()
            .find(|n| n.name().eq_ignore_ascii_case(f))
            .map(|n| n.name().to_string())
    }))
}

/// Add a message to a folder with these flags (`(\\Draft)`).
pub async fn append(
    session: &mut Session,
    folder: &str,
    flags: Option<&str>,
    raw: &[u8],
) -> Result<(), String> {
    session
        .append(folder, flags, None, raw)
        .await
        .map_err(|e| format!("can't save to {folder}: {e}"))
}

pub async fn logout(mut session: Session) {
    let _ = session.logout().await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio_rustls::rustls::{
        ServerConfig,
        pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    };

    /// A local server like Proton Mail Bridge: STARTTLS (or not) with a self-signed
    /// certificate. Answers whether the login came over TLS.
    async fn local_server(starttls: bool) -> (u16, tokio::task::JoinHandle<bool>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let task = tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut r = BufReader::new(tcp);
            r.get_mut().write_all(b"* OK ready\r\n").await.unwrap();
            let mut line = String::new();
            r.read_line(&mut line).await.unwrap();
            let tag = line.split(' ').next().unwrap().to_string();
            assert!(line.contains("STARTTLS"), "{line}");
            let login_line = if starttls {
                r.get_mut()
                    .write_all(format!("{tag} OK begin TLS\r\n").as_bytes())
                    .await
                    .unwrap();
                let config =
                    ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
                        .with_safe_default_protocol_versions()
                        .unwrap()
                        .with_no_client_auth()
                        .with_single_cert(
                            vec![CertificateDer::from(
                                include_bytes!("testdata/local-cert.der").to_vec(),
                            )],
                            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(
                                include_bytes!("testdata/local-key.der").to_vec(),
                            )),
                        )
                        .unwrap();
                let tls = tokio_rustls::TlsAcceptor::from(Arc::new(config))
                    .accept(r.into_inner())
                    .await
                    .unwrap();
                let mut r = BufReader::new(tls);
                let mut line = String::new();
                r.read_line(&mut line).await.unwrap();
                let tag = line.split(' ').next().unwrap().to_string();
                r.get_mut()
                    .write_all(format!("{tag} OK logged in\r\n").as_bytes())
                    .await
                    .unwrap();
                r.get_mut().flush().await.unwrap();
                line
            } else {
                r.get_mut()
                    .write_all(format!("{tag} BAD unknown\r\n").as_bytes())
                    .await
                    .unwrap();
                let mut line = String::new();
                r.read_line(&mut line).await.unwrap();
                let tag = line.split(' ').next().unwrap().to_string();
                r.get_mut()
                    .write_all(format!("{tag} OK logged in\r\n").as_bytes())
                    .await
                    .unwrap();
                line
            };
            assert!(login_line.contains("LOGIN"), "{login_line}");
            starttls
        });
        (port, task)
    }

    #[tokio::test]
    async fn local_server_starttls_or_plain() {
        for starttls in [true, false] {
            let (port, server) = local_server(starttls).await;
            let login = Login::Password {
                user: "me@proton.me",
                password: "bridge-pass",
            };
            let session = connect("127.0.0.1", port, false, login).await.unwrap();
            assert_eq!(
                matches!(session.get_ref(), Conn::Tls(_)),
                starttls,
                "starttls {starttls}"
            );
            assert_eq!(server.await.unwrap(), starttls);
        }
    }

    #[test]
    fn search_query() {
        assert_eq!(Search::default().query(), "ALL");
        let s = Search {
            text: Some("plumber \"quote\"".into()),
            from: Some("anna@x.ch".into()),
            since: chrono::NaiveDate::from_ymd_opt(2026, 12, 1),
            unread: true,
            ..Default::default()
        };
        assert_eq!(
            s.query(),
            r#"TEXT "plumber \"quote\"" FROM "anna@x.ch" SINCE 01-Dec-2026 UNSEEN"#
        );
        let u = Search {
            subject: Some("Facture été".into()),
            ..Default::default()
        };
        assert_eq!(u.query(), r#"CHARSET UTF-8 SUBJECT "Facture été""#);
    }

    #[test]
    fn xoauth2_string() {
        assert_eq!(
            xoauth2("a@b.ch", "tok"),
            "user=a@b.ch\x01auth=Bearer tok\x01\x01"
        );
    }
}
