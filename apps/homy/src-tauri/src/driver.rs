//! Lets the tests of the installed apps (e2e/apps) use the page as a person would. Only in builds
//! with the `e2e` feature, which nothing that ships has.
//!
//! A request's body is a script; the answer is what it evaluates to, as JSON. Only this device can
//! connect: a simulator shares it with its Mac, and `adb forward` leads to an emulator's.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::mpsc;
use std::time::Duration;
use tauri::{AppHandle, Manager};

const PORT: u16 = 4445;

pub fn start(app: AppHandle) {
    let port = std::env::var("HOMY_E2E_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(PORT);
    std::thread::spawn(move || {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).expect("the tests' port");
        for stream in listener.incoming().flatten() {
            let _ = answer(&app, stream);
        }
    });
}

fn answer(app: &AppHandle, stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(stream);
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line.trim().is_empty() {
            break;
        }
        if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
            length = n.trim().parse().unwrap_or(0);
        }
    }
    let mut script = vec![0; length];
    reader.read_exact(&mut script)?;
    let result = evaluate(app, String::from_utf8_lossy(&script).into_owned());
    let (status, body) = match result {
        Some(json) => ("200 OK", json),
        None => ("503 Service Unavailable", String::new()),
    };
    write!(
        reader.into_inner(),
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn evaluate(app: &AppHandle, script: String) -> Option<String> {
    let window = app.webview_windows().into_values().next()?;
    let (say, hear) = mpsc::channel();
    window
        .eval_with_callback(script, move |json| {
            let _ = say.send(json);
        })
        .ok()?;
    hear.recv_timeout(Duration::from_secs(10)).ok()
}
