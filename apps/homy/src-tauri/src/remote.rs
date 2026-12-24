//! The server's tunnel: reach Homy from anywhere with its pairing code. The web view talks to a
//! loopback address that forwards to the server, directly or through a relay.

use homy_tunnel::{Dialer, Relay, Ticket};
use tauri::State;
use tokio::sync::Mutex;

#[derive(Default)]
pub struct Tunnel(Mutex<Option<(String, Dialer)>>);

/// Open the tunnel for `ticket` (or keep the one open for it) and return its loopback address.
#[tauri::command]
pub async fn remote_open(state: State<'_, Tunnel>, ticket: String) -> Result<String, String> {
    let mut slot = state.0.lock().await;
    if let Some((open, dialer)) = slot.as_ref()
        && *open == ticket
    {
        return Ok(dialer.url());
    }
    if let Some((_, old)) = slot.take() {
        old.close().await;
    }
    let parsed: Ticket = ticket
        .parse()
        .map_err(|e: homy_tunnel::Error| e.to_string())?;
    // The server's relay and addresses are in the code; n0's relays and lookup find it otherwise.
    let dialer = homy_tunnel::dial(&parsed, &Relay::N0, 0)
        .await
        .map_err(|e| e.to_string())?;
    let url = dialer.url();
    *slot = Some((ticket, dialer));
    Ok(url)
}

/// Close the tunnel (the app reaches the server directly again).
#[tauri::command]
pub async fn remote_close(state: State<'_, Tunnel>) -> Result<(), String> {
    if let Some((_, dialer)) = state.0.lock().await.take() {
        dialer.close().await;
    }
    Ok(())
}
