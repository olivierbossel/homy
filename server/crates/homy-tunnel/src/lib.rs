//! Homy over iroh. The server runs an endpoint that accepts HTTP over QUIC streams; the desktop
//! and mobile apps dial it from anywhere (directly when they can, through a relay otherwise) and
//! expose it on a loopback port their web view talks to. Each bidirectional stream carries one
//! HTTP/1.1 connection.

pub use iroh::Endpoint;
use iroh::{
    EndpointAddr, RelayMode, SecretKey, Watcher,
    endpoint::{Connection, RecvStream, SendStream, presets},
};
use std::{future::Future, net::SocketAddr, sync::Arc};
use tokio::{net::TcpListener, sync::Mutex, task::JoinHandle};

/// The protocol the server accepts: HTTP/1.1, one connection per stream.
pub const ALPN: &[u8] = b"homy/http/1";

/// Prefix of a pairing code.
const TICKET_PREFIX: &str = "homy";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("this pairing code is not valid")]
    InvalidTicket,
    #[error("invalid relay address: {0}")]
    InvalidRelay(String),
    #[error("cannot start the tunnel: {0}")]
    Bind(String),
    #[error("cannot reach Homy: {0}")]
    Connect(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Which relays an endpoint uses to get through firewalls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relay {
    /// The free public relays run by n0, the makers of iroh.
    N0,
    /// A relay server of the owner's (`iroh-relay`).
    Custom(String),
    /// None: only direct connections (same network or open port). Nothing is published.
    Disabled,
}

fn builder(relay: &Relay) -> Result<iroh::endpoint::Builder> {
    Ok(match relay {
        Relay::N0 => Endpoint::builder(presets::N0),
        Relay::Custom(url) => {
            let url: iroh::RelayUrl = url
                .parse()
                .map_err(|e: iroh::RelayUrlParseError| Error::InvalidRelay(e.to_string()))?;
            Endpoint::builder(presets::N0).relay_mode(RelayMode::custom([url]))
        }
        Relay::Disabled => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
    })
}

/// Check a relay address without binding anything.
pub fn check_relay_url(url: &str) -> Result<()> {
    builder(&Relay::Custom(url.into())).map(|_| ())
}

/// A new random endpoint key, as 32 bytes.
pub fn generate_key() -> [u8; 32] {
    SecretKey::generate().to_bytes()
}

/// The server's endpoint, with its persistent key.
pub async fn bind_server(key: [u8; 32], relay: &Relay) -> Result<Endpoint> {
    builder(relay)?
        .secret_key(SecretKey::from_bytes(&key))
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .map_err(|e| Error::Bind(e.to_string()))
}

/// An app's endpoint, with a fresh key each time.
pub async fn bind_client(relay: &Relay) -> Result<Endpoint> {
    builder(relay)?
        .bind()
        .await
        .map_err(|e| Error::Bind(e.to_string()))
}

/// A home relay of an endpoint and whether it is connected to it.
#[derive(Debug, Clone)]
pub struct RelayState {
    pub url: String,
    pub connected: bool,
    pub error: Option<String>,
}

/// The relays `endpoint` keeps a connection to.
pub fn relays(endpoint: &Endpoint) -> Vec<RelayState> {
    endpoint
        .home_relay_status()
        .get()
        .into_iter()
        .map(|r| RelayState {
            url: r.url().to_string(),
            connected: r.is_connected(),
            error: r.last_error().map(|e| e.to_string()),
        })
        .collect()
}

/// The addresses apps can reach `endpoint` at directly.
pub fn direct_addrs(endpoint: &Endpoint) -> Vec<SocketAddr> {
    endpoint.addr().ip_addrs().copied().collect()
}

/// The pairing code of `endpoint`. With a relay, only its id and relay: apps find the direct
/// addresses through it, and the code stays short enough for a readable QR code (a server often
/// has a dozen addresses, from Docker and VPN interfaces). Without one, its direct addresses.
pub fn ticket(endpoint: &Endpoint) -> Ticket {
    let addr = endpoint.addr();
    let relays: Vec<_> = addr.relay_urls().cloned().collect();
    if relays.is_empty() {
        return Ticket(addr);
    }
    Ticket(
        relays
            .into_iter()
            .fold(EndpointAddr::new(addr.id), EndpointAddr::with_relay_url),
    )
}

/// What an app needs to reach the server: its id, and the relay and addresses it last had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket(pub EndpointAddr);

impl Ticket {
    pub fn id(&self) -> String {
        self.0.id.to_string()
    }
}

impl std::fmt::Display for Ticket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let json = serde_json::to_vec(&self.0).map_err(|_| std::fmt::Error)?;
        let code = data_encoding::BASE32_NOPAD
            .encode(&json)
            .to_ascii_lowercase();
        write!(f, "{TICKET_PREFIX}{code}")
    }
}

impl std::str::FromStr for Ticket {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        let code: String = s
            .trim()
            .strip_prefix(TICKET_PREFIX)
            .ok_or(Error::InvalidTicket)?
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let json = data_encoding::BASE32_NOPAD
            .decode(code.to_ascii_uppercase().as_bytes())
            .map_err(|_| Error::InvalidTicket)?;
        serde_json::from_slice(&json)
            .map(Ticket)
            .map_err(|_| Error::InvalidTicket)
    }
}

/// Accept connections speaking [`ALPN`] and hand each bidirectional stream to `serve`, until
/// the endpoint closes.
pub async fn accept_loop<F, Fut>(endpoint: Endpoint, serve: F)
where
    F: Fn(SendStream, RecvStream) -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    while let Some(incoming) = endpoint.accept().await {
        let serve = serve.clone();
        tokio::spawn(async move {
            let conn = match incoming.await {
                Ok(c) => c,
                Err(e) => {
                    tracing::debug!("tunnel connection failed: {e}");
                    return;
                }
            };
            if conn.alpn() != ALPN {
                return;
            }
            while let Ok((send, recv)) = conn.accept_bi().await {
                tokio::spawn(serve.clone()(send, recv));
            }
        });
    }
}

/// An app's side of the tunnel: a loopback address forwarding to the server.
pub struct Dialer {
    pub local: SocketAddr,
    endpoint: Endpoint,
    task: JoinHandle<()>,
}

impl Dialer {
    /// `http://127.0.0.1:<port>`, the address the web view uses.
    pub fn url(&self) -> String {
        format!("http://{}", self.local)
    }

    pub async fn close(self) {
        self.task.abort();
        self.endpoint.close().await;
    }
}

/// Connect to the server and forward each connection made to the returned loopback address to it.
/// Reconnects when the connection drops. `port` 0 picks a free one.
pub async fn dial(ticket: &Ticket, relay: &Relay, port: u16) -> Result<Dialer> {
    let endpoint = bind_client(relay).await?;
    let addr = ticket.0.clone();
    // Connect once now so a wrong code or an unreachable server is reported at once.
    let first = endpoint
        .connect(addr.clone(), ALPN)
        .await
        .map_err(|e| Error::Connect(e.to_string()))?;
    let listener = match TcpListener::bind(("127.0.0.1", port)).await {
        Ok(l) => l,
        Err(_) if port != 0 => TcpListener::bind(("127.0.0.1", 0)).await?,
        Err(e) => return Err(e.into()),
    };
    let local = listener.local_addr()?;
    let current: Arc<Mutex<Option<Connection>>> = Arc::new(Mutex::new(Some(first)));
    let ep = endpoint.clone();
    let task = tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let (ep, addr, current) = (ep.clone(), addr.clone(), current.clone());
            tokio::spawn(async move {
                let conn = {
                    let mut slot = current.lock().await;
                    match slot.as_ref().filter(|c| c.close_reason().is_none()) {
                        Some(c) => c.clone(),
                        None => match ep.connect(addr, ALPN).await {
                            Ok(c) => {
                                *slot = Some(c.clone());
                                c
                            }
                            Err(e) => {
                                tracing::warn!("tunnel: cannot reach Homy: {e}");
                                return;
                            }
                        },
                    }
                };
                match conn.open_bi().await {
                    Ok((send, recv)) => pipe(tcp, send, recv).await,
                    Err(e) => tracing::debug!("tunnel: cannot open a stream: {e}"),
                }
            });
        }
    });
    Ok(Dialer {
        local,
        endpoint,
        task,
    })
}

/// Copy a TCP connection to a stream and back until both sides are done.
async fn pipe(tcp: tokio::net::TcpStream, mut send: SendStream, mut recv: RecvStream) {
    use tokio::io::AsyncWriteExt;
    let (mut tcp_read, mut tcp_write) = tcp.into_split();
    let up = async {
        let _ = tokio::io::copy(&mut tcp_read, &mut send).await;
        let _ = send.finish();
    };
    let down = async {
        let _ = tokio::io::copy(&mut recv, &mut tcp_write).await;
        let _ = tcp_write.shutdown().await;
    };
    tokio::join!(up, down);
}
