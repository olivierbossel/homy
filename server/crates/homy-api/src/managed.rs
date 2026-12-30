//! `homy-server serve --managed`: run by a program (Homy Server) that shows how it is and gives it
//! orders. One JSON object a line: events on stdout, commands on stdin; logs go to stderr.
//! No port is opened for this: only the program that started the server holds these pipes. The
//! server stops when stdin closes, so it never outlives that program.

use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use tokio::sync::mpsc;

#[derive(Debug, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    /// The settings are read, the database is being opened.
    Starting {
        version: &'static str,
    },
    /// The server answers.
    Ready {
        version: &'static str,
        name: String,
        port: u16,
        /// Where browsers and apps reach it, this computer first.
        addresses: Vec<String>,
        data_dir: PathBuf,
        /// No account exists yet.
        first_run: bool,
    },
    Tunnel {
        running: bool,
        ticket: Option<String>,
        connected: bool,
        error: Option<String>,
    },
    Backup {
        file: PathBuf,
        error: Option<String>,
    },
    /// The answer to `Command::Activity`: seconds since someone last changed something, `None` when
    /// nobody did since the start.
    Activity {
        quiet_for: Option<u64>,
    },
    /// A command that could not be read.
    Refused {
        error: String,
    },
    /// It could not start: `reason` is a stable word, `message` says it in English.
    Failed {
        reason: Reason,
        message: String,
    },
    Stopping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Settings,
    /// Another program has the port.
    Port,
    /// Another Homy runs on this data folder.
    Locked,
    /// The data folder can't be written.
    Folder,
    /// The disk is full.
    Space,
    Database,
    Update,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Stop,
    Tunnel {
        on: bool,
    },
    Backup {
        file: PathBuf,
    },
    /// Whether someone is working: asked before an update.
    Activity,
}

/// Say `event` to the program that runs this server.
pub fn tell(event: &Event) {
    let mut line = serde_json::to_string(event).unwrap_or_default();
    line.push('\n');
    let mut out = std::io::stdout().lock();
    // Nobody left to hear it: stdin closes too, and the server stops.
    let _ = out.write_all(line.as_bytes()).and_then(|()| out.flush());
}

/// The commands that come in; the channel closes with stdin. Read by a thread of its own: a
/// pending read of tokio's stdin would keep the runtime from ending.
pub fn commands() -> mpsc::UnboundedReceiver<Command> {
    let (tx, rx) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str(&line) {
                Ok(command) => {
                    if tx.send(command).is_err() {
                        break;
                    }
                }
                Err(e) => tell(&Event::Refused {
                    error: e.to_string(),
                }),
            }
        }
    });
    rx
}

/// Carries out commands until one says to stop, or nobody is there to give any.
pub async fn obey(mut commands: mpsc::UnboundedReceiver<Command>, state: AppState) {
    // Reported when it changes: the relay connects a few seconds after the tunnel starts.
    let mut tunnel = String::new();
    let mut every = tokio::time::interval(std::time::Duration::from_secs(2));
    loop {
        tokio::select! {
            command = commands.recv() => match command {
                None | Some(Command::Stop) => break,
                Some(Command::Activity) => tell(&Event::Activity {
                    quiet_for: crate::trace::quiet_for(),
                }),
                Some(Command::Tunnel { on }) => set_tunnel(&state, on).await,
                Some(Command::Backup { file }) => {
                    let state = state.clone();
                    // Not in the way of `stop`.
                    homy_logs::spawn(async move {
                        let done = crate::backup::backup(&state.config, &file).await;
                        tell(&Event::Backup { file, error: done.err().map(|e| e.to_string()) });
                    });
                }
            },
            _ = every.tick() => {
                let s = state.remote.status().await;
                let event = Event::Tunnel {
                    running: s.running,
                    ticket: s.ticket,
                    connected: s.relay_connected,
                    error: s.error,
                };
                let now = serde_json::to_string(&event).unwrap_or_default();
                if now != tunnel {
                    tell(&event);
                    tunnel = now;
                }
            }
        }
    }
    tell(&Event::Stopping);
}

/// As an admin does in Installation → Remote access.
async fn set_tunnel(state: &AppState, on: bool) {
    let input = homy_core::remote::UpdateRemoteSettings {
        tunnel_enabled: Some(on),
        ..Default::default()
    };
    match homy_core::remote::update(&state.db, state.remote.defaults(), input).await {
        Ok(settings) => state.remote.apply(state, &settings).await,
        Err(e) => tracing::warn!("cannot change the tunnel: {e}"),
    }
}

/// Where a server bound to `bind` is reached, this computer first.
pub fn addresses(bind: std::net::SocketAddr) -> Vec<String> {
    let port = bind.port();
    if !bind.ip().is_unspecified() {
        return vec![format!("http://{bind}")];
    }
    let mut out = vec![format!("http://localhost:{port}")];
    let mut lan: Vec<_> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.ip() {
            std::net::IpAddr::V4(ip) if ip.is_private() => Some(ip),
            _ => None,
        })
        .collect();
    lan.sort();
    lan.dedup();
    out.extend(lan.into_iter().map(|ip| format!("http://{ip}:{port}")));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_strict() {
        let parse = |s: &str| serde_json::from_str::<Command>(s);
        assert_eq!(parse(r#"{"command":"stop"}"#).unwrap(), Command::Stop);
        assert_eq!(
            parse(r#"{"command":"tunnel","on":true}"#).unwrap(),
            Command::Tunnel { on: true }
        );
        assert!(parse(r#"{"command":"delete"}"#).is_err());
        assert!(parse("stop").is_err());
    }

    #[test]
    fn events_are_one_line() {
        let line = serde_json::to_string(&Event::Failed {
            reason: Reason::Port,
            message: "a\nb".into(),
        })
        .unwrap();
        assert_eq!(
            line,
            r#"{"event":"failed","reason":"port","message":"a\nb"}"#
        );
    }

    #[test]
    fn a_server_for_this_computer_has_one_address() {
        assert_eq!(
            addresses("127.0.0.1:81".parse().unwrap()),
            ["http://127.0.0.1:81"]
        );
        assert_eq!(
            addresses("0.0.0.0:81".parse().unwrap())[0],
            "http://localhost:81"
        );
    }
}
