//! A tiny SMTP server that keeps every message it receives, for tests that send email.

use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

#[derive(Debug, Clone)]
pub struct Sent {
    pub to: Vec<String>,
    pub data: String,
    /// The AUTH line the client sent, if any.
    pub auth: Option<String>,
}

#[derive(Clone, Default)]
pub struct FakeSmtp {
    pub sent: Arc<Mutex<Vec<Sent>>>,
    pub url: String,
}

impl FakeSmtp {
    pub fn messages(&self) -> Vec<Sent> {
        self.sent.lock().unwrap().clone()
    }

    /// The config entries pointing Homy at this server.
    pub fn env(&self) -> [(&str, &str); 2] {
        [
            ("HOMY_SMTP_URL", self.url.as_str()),
            ("HOMY_SMTP_FROM", "Homy <homy@example.com>"),
        ]
    }
}

pub async fn start() -> FakeSmtp {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let smtp = FakeSmtp {
        sent: Arc::default(),
        url: format!("smtp://127.0.0.1:{port}"),
    };
    let sent = smtp.sent.clone();
    tokio::spawn(async move {
        loop {
            let Ok((sock, _)) = listener.accept().await else {
                return;
            };
            let sent = sent.clone();
            tokio::spawn(async move {
                let (r, mut w) = sock.into_split();
                let mut lines = BufReader::new(r).lines();
                let _ = w.write_all(b"220 fake ESMTP\r\n").await;
                let mut to = Vec::new();
                let mut auth = None;
                while let Ok(Some(line)) = lines.next_line().await {
                    let upper = line.to_ascii_uppercase();
                    let reply: &[u8] = if upper.starts_with("EHLO") {
                        b"250-fake\r\n250-AUTH PLAIN LOGIN XOAUTH2\r\n250 8BITMIME\r\n"
                    } else if upper.starts_with("AUTH ") {
                        auth = Some(line.clone());
                        b"235 accepted\r\n"
                    } else if upper.starts_with("RCPT TO:") {
                        let addr = line[8..]
                            .trim()
                            .trim_start_matches('<')
                            .trim_end_matches('>');
                        to.push(addr.to_string());
                        b"250 OK\r\n"
                    } else if upper.starts_with("DATA") {
                        let _ = w.write_all(b"354 go on\r\n").await;
                        let mut data = String::new();
                        while let Ok(Some(l)) = lines.next_line().await {
                            if l == "." {
                                break;
                            }
                            data.push_str(
                                l.strip_prefix('.')
                                    .filter(|_| l.starts_with(".."))
                                    .unwrap_or(&l),
                            );
                            data.push_str("\r\n");
                        }
                        sent.lock().unwrap().push(Sent {
                            to: std::mem::take(&mut to),
                            data,
                            auth: auth.clone(),
                        });
                        b"250 queued\r\n"
                    } else if upper.starts_with("QUIT") {
                        let _ = w.write_all(b"221 bye\r\n").await;
                        return;
                    } else {
                        b"250 OK\r\n"
                    };
                    if w.write_all(reply).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    smtp
}
