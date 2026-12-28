use mdns_sd::{ResolvedService, ServiceDaemon, ServiceEvent};
use serde::Serialize;
use std::error::Error;
use std::net::IpAddr;
use std::time::{Duration, Instant};

const SERVICE: &str = "_homy._tcp.local.";
/// Servers answer within a second; the app looks again while its list shows.
const LOOK: Duration = Duration::from_millis(1500);
const ANSWER: Duration = Duration::from_secs(6);

#[derive(Debug, Serialize, PartialEq)]
pub struct FoundServer {
    id: String,
    name: String,
    version: String,
    urls: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Found {
    servers: Vec<FoundServer>,
}

#[tauri::command]
pub async fn find() -> Result<Found, String> {
    let servers = tauri::async_runtime::spawn_blocking(look)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(Found { servers })
}

fn look() -> Result<Vec<FoundServer>, mdns_sd::Error> {
    let daemon = ServiceDaemon::new()?;
    let events = daemon.browse(SERVICE)?;
    let end = Instant::now() + LOOK;
    let mut servers: Vec<FoundServer> = Vec::new();
    while let Ok(event) = events.recv_timeout(end.saturating_duration_since(Instant::now())) {
        if let ServiceEvent::ServiceResolved(info) = event
            && let Some(found) = read(&info)
        {
            // Announced again with one more address.
            servers.retain(|s| s.id != found.id);
            servers.push(found);
        }
    }
    let _ = daemon.shutdown();
    servers.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    Ok(servers)
}

fn read(info: &ResolvedService) -> Option<FoundServer> {
    let get = |k: &str| info.get_property_val_str(k).map(str::to_string);
    let addresses = info.get_addresses().iter().map(|a| a.to_ip_addr());
    let urls = urls(info.get_hostname(), addresses, info.get_port());
    Some(FoundServer {
        id: get("id")?,
        name: get("name")?,
        version: get("version").unwrap_or_default(),
        urls,
    })
}

/// The name first: it stays when the router gives the server another address. IPv4 then, which
/// people recognise; IPv6 link-local addresses don't work in a URL.
fn urls(host: &str, addresses: impl Iterator<Item = IpAddr>, port: u16) -> Vec<String> {
    let mut v4: Vec<IpAddr> = addresses.filter(IpAddr::is_ipv4).collect();
    v4.sort();
    let name = host.trim_end_matches('.');
    std::iter::once(format!("http://{name}:{port}"))
        .chain(v4.iter().map(|ip| format!("http://{ip}:{port}")))
        .collect()
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Answer {
    Answer {
        status: u16,
        body: Option<serde_json::Value>,
    },
    Unreachable,
    Certificate,
}

#[tauri::command]
pub async fn probe(url: String) -> Answer {
    ask(&url).await.unwrap_or_else(|e| why(&e))
}

async fn ask(url: &str) -> Result<Answer, reqwest::Error> {
    let client = reqwest::Client::builder().timeout(ANSWER).build()?;
    let r = client.get(format!("{url}/api/health")).send().await?;
    Ok(Answer::Answer {
        status: r.status().as_u16(),
        body: r.json().await.ok(),
    })
}

fn why(e: &reqwest::Error) -> Answer {
    let mut cause: Option<&dyn Error> = Some(e);
    while let Some(c) = cause {
        if c.to_string().to_lowercase().contains("certificate") {
            return Answer::Certificate;
        }
        cause = c.source();
    }
    Answer::Unreachable
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn the_name_comes_before_the_addresses() {
        let ips = ["fe80::1", "192.168.1.9", "10.0.0.2"].map(|a| a.parse().unwrap());
        assert_eq!(
            urls("homy-abc.local.", ips.into_iter(), 8787),
            [
                "http://homy-abc.local:8787",
                "http://10.0.0.2:8787",
                "http://192.168.1.9:8787"
            ]
        );
    }

    #[test]
    fn an_answer_is_read_and_silence_is_named() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut s, _) = server.accept().unwrap();
            let _ = s.read(&mut [0; 1024]);
            let body = r#"{"app":"homy"}"#;
            let head = "HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length";
            write!(s, "{head}: {}\r\n\r\n{body}", body.len()).unwrap();
        });
        let ask = |u: String| tauri::async_runtime::block_on(probe(u));
        assert_eq!(
            serde_json::to_value(ask(url)).unwrap(),
            serde_json::json!({"kind": "answer", "status": 200, "body": {"app": "homy"}})
        );
        // Nothing listens on a port just freed.
        let free = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        assert_eq!(ask(format!("http://{free}")), Answer::Unreachable);
    }
}
