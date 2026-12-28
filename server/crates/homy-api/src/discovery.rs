//! Announces the server on the home network (mDNS, `_homy._tcp`), so that the apps list it and
//! nobody types an address. It says the server's name, version and id, never a household's name.
//! Not on when the server listens to this computer only, or with `HOMY_DISCOVERY=off`.

use mdns_sd::{ServiceDaemon, ServiceInfo};
use std::net::{IpAddr, SocketAddr};
use std::path::Path;

pub const SERVICE: &str = "_homy._tcp.local.";

/// The announcement; dropping it takes it back.
pub struct Announced {
    daemon: ServiceDaemon,
    fullname: String,
}

pub fn announce(bind: SocketAddr, name: &str, id: &str) -> Result<Announced, mdns_sd::Error> {
    let info = service(bind, name, id)?;
    let fullname = info.get_fullname().to_string();
    let daemon = ServiceDaemon::new()?;
    daemon.register(info)?;
    Ok(Announced { daemon, fullname })
}

fn service(bind: SocketAddr, name: &str, id: &str) -> Result<ServiceInfo, mdns_sd::Error> {
    // Host names are ASCII and must not meet another's: the id makes both.
    let host = format!("homy-{}.local.", &id[..id.len().min(12)]);
    let ip = match bind.ip() {
        ip if ip.is_unspecified() => String::new(),
        ip => ip.to_string(),
    };
    let version = env!("CARGO_PKG_VERSION");
    // The port too: iOS gives these without a second lookup (the app's homy-discovery plugin).
    let port = bind.port().to_string();
    let properties = [
        ("id", id),
        ("version", version),
        ("name", name),
        ("port", port.as_str()),
    ];
    let info = ServiceInfo::new(
        SERVICE,
        &label(name),
        &host,
        ip,
        bind.port(),
        &properties[..],
    )?;
    // The addresses of the computer, as they change (Wi-Fi, cable).
    Ok(if bind.ip().is_unspecified() {
        info.enable_addr_auto()
    } else {
        info
    })
}

/// A DNS label is at most 63 bytes.
fn label(name: &str) -> String {
    let mut end = name.len().min(63);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].trim().to_string()
}

impl Drop for Announced {
    fn drop(&mut self) {
        // Said to the network, so that the apps forget it at once.
        if let Ok(done) = self.daemon.unregister(&self.fullname) {
            let _ = done.recv_timeout(std::time::Duration::from_millis(500));
        }
        let _ = self.daemon.shutdown();
    }
}

/// Whether others could reach a server bound to this address at all.
pub fn makes_sense(ip: IpAddr) -> bool {
    !ip.is_loopback()
}

/// The id that tells this server from another with the same name, kept in the data folder.
pub fn server_id(data_dir: &Path) -> std::io::Result<String> {
    let path = data_dir.join("server.id");
    if let Ok(id) = std::fs::read_to_string(&path)
        && id.trim().len() == 32
        && id.trim().bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Ok(id.trim().into());
    }
    let id = uuid::Uuid::new_v4().simple().to_string();
    std::fs::write(&path, &id)?;
    Ok(id)
}

/// The computer's name, as people know it ("Mac-mini", not "Mac-mini.local").
pub fn computer_name() -> String {
    let host = gethostname::gethostname().to_string_lossy().into_owned();
    match host.split('.').next() {
        Some(n) if !n.is_empty() => n.into(),
        _ => "Homy".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_are_cut_between_characters() {
        assert_eq!(label("Maison"), "Maison");
        let long = label(&"é".repeat(40));
        assert_eq!(long, "é".repeat(31));
    }

    #[test]
    fn the_id_stays() {
        let dir = std::env::temp_dir().join(format!("homy-id-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let id = server_id(&dir).unwrap();
        assert_eq!(server_id(&dir).unwrap(), id);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn it_says_its_name_and_never_more() {
        let info = service("0.0.0.0:8787".parse().unwrap(), "Mac mini", &"a".repeat(32)).unwrap();
        assert_eq!(info.get_port(), 8787);
        let mut keys: Vec<_> = info.get_properties().iter().map(|p| p.key()).collect();
        keys.sort();
        assert_eq!(keys, ["id", "name", "port", "version"]);
        assert!(info.is_addr_auto());
    }
}
