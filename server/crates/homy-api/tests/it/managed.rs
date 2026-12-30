//! `homy-server serve --managed`, as Homy Server runs it: the real program, its pipes, one port.

use sqlx::{ConnectOptions, PgPool};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    events: mpsc::Receiver<serde_json::Value>,
    data: PathBuf,
}

/// The URL of a test's database, with the password of `DATABASE_URL`.
fn url_of(db: &PgPool) -> String {
    let mut u = db.connect_options().to_url_lossy();
    let base = std::env::var("DATABASE_URL").unwrap();
    let auth = base
        .split_once("://")
        .and_then(|(_, r)| r.split('@').next());
    if let Some((_, password)) = auth.and_then(|a| a.split_once(':')) {
        let _ = u.set_password(Some(password));
    }
    u.to_string()
}

impl Server {
    fn start(db: &PgPool, port: u16) -> Server {
        let data = std::env::temp_dir().join(format!("homy-managed-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&data).unwrap();
        let config = data.join("homy.toml");
        // The wrong port here: the command line wins.
        let text = "port = 1\nlisten = \"computer\"\nname = \"Maison\"\n";
        std::fs::write(&config, text).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_homy-server"))
            .args(["serve", "--managed", "--port", &port.to_string()])
            .arg("--config")
            .arg(&config)
            .arg("--data-dir")
            .arg(&data)
            .current_dir(&data)
            .env("DATABASE_URL", url_of(db))
            .env("HOMY_MODEL_AUTO_DOWNLOAD", "off")
            .env_remove("HOMY_BIND")
            .env_remove("HOMY_NAME")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let (tx, events) = mpsc::channel();
        let out = BufReader::new(child.stdout.take().unwrap());
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                // Only events come on stdout, one a line.
                let _ = tx.send(serde_json::from_str(&line).expect(&line));
            }
        });
        Server {
            stdin: child.stdin.take(),
            child,
            events,
            data,
        }
    }

    /// The next event of this kind.
    fn wait(&self, kind: &str) -> serde_json::Value {
        loop {
            let e = self
                .events
                .recv_timeout(Duration::from_secs(60))
                .unwrap_or_else(|_| panic!("no {kind}"));
            if e["event"] == kind {
                return e;
            }
        }
    }

    fn say(&mut self, line: &str) {
        writeln!(self.stdin.as_mut().unwrap(), "{line}").unwrap();
    }

    fn exit_code(&mut self) -> Option<i32> {
        for _ in 0..600 {
            if let Some(s) = self.child.try_wait().unwrap() {
                return s.code();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("the server did not stop");
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.data);
    }
}

fn free_port() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn a_program_runs_the_server(db: PgPool) {
    let port = free_port();
    let mut server = Server::start(&db, port);
    server.wait("starting");
    let ready = server.wait("ready");
    assert_eq!(ready["name"], "Maison");
    assert_eq!(ready["port"], port);
    assert_eq!(ready["first_run"], true);
    // Only for this computer: one address, and it answers.
    let url = format!("http://127.0.0.1:{port}");
    assert_eq!(ready["addresses"], serde_json::json!([url]));
    let health: serde_json::Value = reqwest::get(format!("{url}/api/health"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        (&health["app"], &health["name"]),
        (&"homy".into(), &"Maison".into())
    );
    assert_eq!(server.wait("tunnel")["running"], false);

    // Whether someone is working: reading doesn't count, changing does, even when it is refused.
    server.say(r#"{"command":"activity"}"#);
    assert_eq!(
        server.wait("activity")["quiet_for"],
        serde_json::Value::Null
    );
    reqwest::Client::new()
        .post(format!("{url}/api/auth/login"))
        .json(&serde_json::json!({"email": "no@example.com", "password": "wrong"}))
        .send()
        .await
        .unwrap();
    server.say(r#"{"command":"activity"}"#);
    assert!(server.wait("activity")["quiet_for"].as_u64().unwrap() < 60);

    // A command it doesn't know changes nothing.
    server.say(r#"{"command":"dance"}"#);
    server.wait("refused");

    // The port is taken: said at once, with a reason the program can translate.
    let mut second = Server::start(&db, port);
    assert_eq!(second.wait("failed")["reason"], "port");
    assert_eq!(second.exit_code(), Some(4));

    server.say(r#"{"command":"stop"}"#);
    server.wait("stopping");
    assert_eq!(server.exit_code(), Some(0));
}

#[sqlx::test(migrator = "homy_db::MIGRATOR")]
async fn the_server_stops_with_the_program_that_runs_it(db: PgPool) {
    let mut server = Server::start(&db, free_port());
    server.wait("ready");
    drop(server.stdin.take());
    assert_eq!(server.exit_code(), Some(0));
}

/// An app of the network finds the server, with its port, its name and nothing about households.
#[test]
fn the_server_is_found_on_the_network() {
    let id = uuid::Uuid::new_v4().simple().to_string();
    let bind = "0.0.0.0:18799".parse().unwrap();
    let announced = homy_api::discovery::announce(bind, "Maison é", &id).unwrap();
    let daemon = mdns_sd::ServiceDaemon::new().unwrap();
    let found = daemon.browse(homy_api::discovery::SERVICE).unwrap();
    let until = std::time::Instant::now() + Duration::from_secs(15);
    let mut seen = false;
    while let Ok(event) = found.recv_deadline(until) {
        if let mdns_sd::ServiceEvent::ServiceResolved(s) = event
            && s.get_property_val_str("id") == Some(&id)
        {
            assert_eq!(s.get_port(), 18799);
            assert_eq!(s.get_property_val_str("name"), Some("Maison é"));
            assert!(!s.get_addresses().is_empty());
            seen = true;
            break;
        }
    }
    assert!(seen, "the server was not found");
    drop(announced);
    let _ = daemon.shutdown();
}
