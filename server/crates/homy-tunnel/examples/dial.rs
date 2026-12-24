//! Reach a Homy server through its tunnel from the command line, like the desktop app does:
//! `cargo run -p homy-tunnel --example dial -- <pairing code> [port] [--relay-only]`.
//! It prints a loopback address; point a browser or curl at it. `--relay-only` drops the direct
//! addresses from the code, so the connection starts through the relay.

use homy_tunnel::{Relay, Ticket};
use iroh::EndpointAddr;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let relay_only = args.iter().any(|a| a == "--relay-only");
    let mut rest = args.iter().filter(|a| !a.starts_with("--"));
    let code = rest
        .next()
        .expect("usage: dial <pairing code> [port] [--relay-only]");
    let port: u16 = rest.next().map(|p| p.parse().expect("port")).unwrap_or(0);
    let mut ticket: Ticket = code.parse().expect("pairing code");
    if relay_only {
        let relays: Vec<_> = ticket.0.relay_urls().cloned().collect();
        let mut addr = EndpointAddr::new(ticket.0.id);
        for r in relays {
            addr = addr.with_relay_url(r);
        }
        ticket = Ticket(addr);
    }
    println!("dialing {} ({:?})", ticket.id(), ticket.0);
    let dialer = homy_tunnel::dial(&ticket, &Relay::N0, port)
        .await
        .expect("reach Homy");
    println!("Homy is at {}", dialer.url());
    std::future::pending::<()>().await;
}
