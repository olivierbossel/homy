//! A tiny IMAP server for tests: one user, one folder, plain TCP on 127.0.0.1. It speaks just what
//! Homy uses: LOGIN, AUTHENTICATE XOAUTH2, SELECT, UID SEARCH (UID n:*, SINCE, TEXT, FROM,
//! SUBJECT), UID FETCH BODY.PEEK[], LIST, APPEND (to Drafts), LOGOUT.
#![allow(dead_code)]

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use chrono::NaiveDate;
use std::sync::{Arc, Mutex};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

#[derive(Clone)]
struct Mail {
    uid: u32,
    date: NaiveDate,
    raw: Vec<u8>,
}

/// A message appended to a folder: (folder, flags, raw).
type Appended = (String, String, Vec<u8>);

#[derive(Clone)]
pub struct FakeImap {
    pub port: u16,
    pub user: String,
    pub password: String,
    mails: Arc<Mutex<Vec<Mail>>>,
    validity: Arc<Mutex<u32>>,
    /// Messages appended to a folder: (folder, flags, raw).
    appended: Arc<Mutex<Vec<Appended>>>,
    /// Folders opened, as named on the wire.
    selected: Arc<Mutex<Vec<String>>>,
}

impl FakeImap {
    pub async fn start(user: &str, password: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let me = FakeImap {
            port: listener.local_addr().unwrap().port(),
            user: user.into(),
            password: password.into(),
            mails: Arc::default(),
            validity: Arc::new(Mutex::new(1)),
            appended: Arc::default(),
            selected: Arc::default(),
        };
        let server = me.clone();
        tokio::spawn(async move {
            while let Ok((sock, _)) = listener.accept().await {
                let s = server.clone();
                tokio::spawn(async move {
                    let _ = s.serve(sock).await;
                });
            }
        });
        me
    }

    /// Deliver a message received on `date`.
    pub fn deliver(&self, raw: Vec<u8>, date: NaiveDate) -> u32 {
        let mut mails = self.mails.lock().unwrap();
        let uid = mails.last().map_or(1, |m| m.uid + 1);
        mails.push(Mail { uid, date, raw });
        uid
    }

    /// The folder opened last, as named on the wire.
    pub fn last_selected(&self) -> Option<String> {
        self.selected.lock().unwrap().last().cloned()
    }

    /// What was appended to folders: (folder, flags, raw message).
    pub fn appended(&self) -> Vec<(String, String, String)> {
        self.appended
            .lock()
            .unwrap()
            .iter()
            .map(|(f, fl, raw)| {
                (
                    f.clone(),
                    fl.clone(),
                    String::from_utf8_lossy(raw).into_owned(),
                )
            })
            .collect()
    }

    /// Rebuild the folder: new UIDVALIDITY.
    pub fn rebuild(&self) {
        *self.validity.lock().unwrap() += 1;
    }

    async fn serve(&self, sock: tokio::net::TcpStream) -> std::io::Result<()> {
        let (r, mut w) = sock.into_split();
        let mut lines = BufReader::new(r).lines();
        w.write_all(b"* OK [CAPABILITY IMAP4rev1] fake ready\r\n")
            .await?;
        let mut authed = false;
        while let Some(line) = lines.next_line().await? {
            let (tag, rest) = line.split_once(' ').unwrap_or((&line, ""));
            let (cmd, args) = rest.split_once(' ').unwrap_or((rest, ""));
            let mut out = Vec::new();
            match cmd.to_uppercase().as_str() {
                "CAPABILITY" => out.extend(b"* CAPABILITY IMAP4rev1\r\n"),
                "LOGIN" => {
                    let parts: Vec<String> = args
                        .split(' ')
                        .map(|p| p.trim_matches('"').replace("\\\"", "\""))
                        .collect();
                    if parts.len() == 2 && parts[0] == self.user && parts[1] == self.password {
                        authed = true;
                    } else {
                        w.write_all(
                            format!("{tag} NO [AUTHENTICATIONFAILED] Invalid credentials\r\n")
                                .as_bytes(),
                        )
                        .await?;
                        continue;
                    }
                }
                // XOAUTH2: the password plays the access token.
                "AUTHENTICATE" => {
                    w.write_all(b"+ \r\n").await?;
                    let resp = lines.next_line().await?.unwrap_or_default();
                    let sasl = B64
                        .decode(resp.trim())
                        .map(|b| String::from_utf8_lossy(&b).into_owned())
                        .unwrap_or_default();
                    if sasl
                        == format!(
                            "user={}\x01auth=Bearer {}\x01\x01",
                            self.user, self.password
                        )
                    {
                        authed = true;
                    } else {
                        w.write_all(
                            format!("{tag} NO [AUTHENTICATIONFAILED] Invalid token\r\n").as_bytes(),
                        )
                        .await?;
                        continue;
                    }
                }
                "SELECT" if authed => {
                    self.selected
                        .lock()
                        .unwrap()
                        .push(args.trim_matches('"').to_string());
                    let mails = self.mails.lock().unwrap().clone();
                    let next = mails.last().map_or(1, |m| m.uid + 1);
                    let v = *self.validity.lock().unwrap();
                    out.extend(
                        format!(
                            "* {} EXISTS\r\n* 0 RECENT\r\n* FLAGS (\\Seen)\r\n* OK [UIDVALIDITY {v}] ok\r\n* OK [UIDNEXT {next}] ok\r\n",
                            mails.len()
                        )
                        .as_bytes(),
                    );
                }
                "UID" if authed => {
                    let (sub, q) = args.split_once(' ').unwrap_or((args, ""));
                    let mails = self.mails.lock().unwrap().clone();
                    match sub.to_uppercase().as_str() {
                        "SEARCH" => {
                            let q = q.trim();
                            let uids: Vec<u32> = if let Some(range) = q.strip_prefix("UID ") {
                                let from: u32 = range.trim_end_matches(":*").parse().unwrap_or(1);
                                let found: Vec<u32> =
                                    mails.iter().map(|m| m.uid).filter(|u| *u >= from).collect();
                                // Like real servers: `n:*` past the end matches the newest.
                                if found.is_empty() {
                                    mails.last().map(|m| vec![m.uid]).unwrap_or_default()
                                } else {
                                    found
                                }
                            } else if let Some(d) = q.strip_prefix("SINCE ") {
                                let d = d.split(' ').next().unwrap_or(d);
                                let since = NaiveDate::parse_from_str(d, "%d-%b-%Y").unwrap();
                                mails
                                    .iter()
                                    .filter(|m| m.date >= since)
                                    .map(|m| m.uid)
                                    .collect()
                            } else {
                                mails
                                    .iter()
                                    .filter(|m| matches_query(q, m))
                                    .map(|m| m.uid)
                                    .collect()
                            };
                            let list: Vec<String> = uids.iter().map(u32::to_string).collect();
                            out.extend(
                                format!("* SEARCH {}\r\n", list.join(" "))
                                    .trim_end()
                                    .as_bytes(),
                            );
                            out.extend(b"\r\n");
                        }
                        "FETCH" => {
                            let uid: u32 = q.split(' ').next().unwrap_or("0").parse().unwrap_or(0);
                            if let Some((seq, m)) =
                                mails.iter().enumerate().find(|(_, m)| m.uid == uid)
                            {
                                out.extend(
                                    format!(
                                        "* {} FETCH (UID {} BODY[] {{{}}}\r\n",
                                        seq + 1,
                                        m.uid,
                                        m.raw.len()
                                    )
                                    .as_bytes(),
                                );
                                out.extend(&m.raw);
                                out.extend(b")\r\n");
                            }
                        }
                        _ => {
                            w.write_all(format!("{tag} BAD unknown\r\n").as_bytes())
                                .await?;
                            continue;
                        }
                    }
                }
                "LIST" if authed => out.extend(
                    b"* LIST (\\HasNoChildren) \"/\" \"INBOX\"\r\n* LIST (\\HasNoChildren \\Drafts) \"/\" \"Brouillons\"\r\n* LIST (\\HasNoChildren \\Sent) \"/\" \"Sent\"\r\n* LIST (\\Noselect \\HasChildren) \"/\" \"Maison\"\r\n* LIST (\\HasNoChildren) \"/\" \"Maison/Re&AOc-us\"\r\n",
                ),
                // APPEND folder (flags) {n}: the message follows as a literal.
                "APPEND" if authed => {
                    let folder = args.split(' ').next().unwrap_or("").trim_matches('"').to_string();
                    let flags = args
                        .split_once('(')
                        .and_then(|(_, r)| r.split_once(')'))
                        .map(|(f, _)| f.to_string())
                        .unwrap_or_default();
                    let n: usize = args
                        .rsplit_once('{')
                        .and_then(|(_, r)| r.trim_end_matches('}').parse().ok())
                        .unwrap_or(0);
                    w.write_all(b"+ go ahead\r\n").await?;
                    let mut raw = vec![0u8; n];
                    tokio::io::AsyncReadExt::read_exact(lines.get_mut(), &mut raw).await?;
                    // The CRLF after the literal.
                    let _ = lines.next_line().await?;
                    self.appended.lock().unwrap().push((folder, flags, raw));
                }
                "LOGOUT" => {
                    w.write_all(format!("* BYE\r\n{tag} OK done\r\n").as_bytes())
                        .await?;
                    return Ok(());
                }
                "NOOP" => {}
                _ => {
                    w.write_all(format!("{tag} BAD unknown\r\n").as_bytes())
                        .await?;
                    continue;
                }
            }
            out.extend(format!("{tag} OK done\r\n").as_bytes());
            w.write_all(&out).await?;
        }
        Ok(())
    }
}

/// Whether a message matches the TEXT/FROM/SUBJECT criteria of a search (case ignored, anywhere
/// in the raw message). Other keys (SINCE, UNSEEN, ALL, CHARSET) don't filter here.
fn matches_query(q: &str, m: &Mail) -> bool {
    let raw = String::from_utf8_lossy(&m.raw).to_lowercase();
    let mut rest = q;
    while let Some(i) = rest.find('"') {
        let after = &rest[i + 1..];
        let Some(end) = after.find('"') else { break };
        let needle = after[..end].to_lowercase();
        if !raw.contains(&needle) {
            return false;
        }
        rest = &after[end + 1..];
    }
    true
}

/// A message from `from` with a PDF attachment `filename` (or none).
pub fn mail(id: &str, from: &str, subject: &str, filename: Option<&str>) -> Vec<u8> {
    let mut m = format!(
        "From: {from}\r\nTo: me@example.com\r\nSubject: {subject}\r\nMessage-ID: <{id}@example.com>\r\n\
         Date: Tue, 22 Dec 2026 10:00:00 +0100\r\nMIME-Version: 1.0\r\n\
         Content-Type: multipart/mixed; boundary=\"b\"\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nHello\r\n"
    );
    if let Some(f) = filename {
        m.push_str(&format!(
            "--b\r\nContent-Type: application/pdf; name=\"{f}\"\r\nContent-Disposition: attachment; filename=\"{f}\"\r\n\
             Content-Transfer-Encoding: base64\r\n\r\nJVBERi0xLjQKJSVFT0YK\r\n"
        ));
    }
    m.push_str("--b--\r\n");
    m.into_bytes()
}

/// A message from `from` with text attachments `(filename, content type, content)`, sent as is.
pub fn mail_with(id: &str, from: &str, subject: &str, files: &[(&str, &str, &[u8])]) -> Vec<u8> {
    let mut m = format!(
        "From: {from}\r\nTo: me@example.com\r\nSubject: {subject}\r\nMessage-ID: <{id}@example.com>\r\n\
         Date: Tue, 22 Dec 2026 10:00:00 +0100\r\nMIME-Version: 1.0\r\n\
         Content-Type: multipart/mixed; boundary=\"b\"\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nHello\r\n"
    )
    .into_bytes();
    for (name, mime, content) in files {
        m.extend_from_slice(
            format!(
                "--b\r\nContent-Type: {mime}; name=\"{name}\"\r\nContent-Disposition: attachment; filename=\"{name}\"\r\n\
                 Content-Transfer-Encoding: 8bit\r\n\r\n"
            )
            .as_bytes(),
        );
        m.extend_from_slice(content);
        m.extend_from_slice(b"\r\n");
    }
    m.extend_from_slice(b"--b--\r\n");
    m
}
