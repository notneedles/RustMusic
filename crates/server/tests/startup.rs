//! Start-up behaviour of the `rustmusic-server` binary.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// A command for the binary, started in an empty folder (so no `.env` is loaded), without any
/// `RUSTMUSIC_*` or `RUST_LOG` variable from the test environment. Other variables are kept:
/// on Windows, networking needs some of them.
fn binary(folder: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rustmusic-server"));
    command.current_dir(folder);
    for (name, _) in std::env::vars_os() {
        let name_text = name.to_string_lossy();
        if name_text.starts_with("RUSTMUSIC_") || name_text == "RUST_LOG" {
            command.env_remove(&name);
        }
    }
    command
}

fn run_to_end(vars: &[(&str, &str)]) -> Output {
    let folder = tempfile::tempdir().expect("temporary folder");
    binary(folder.path())
        .envs(vars.iter().copied())
        .output()
        .expect("run the binary")
}

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a free port");
    listener.local_addr().expect("local address").port()
}

/// A running server whose standard error is read line by line.
struct Server {
    child: Child,
    lines: mpsc::Receiver<String>,
}

impl Server {
    fn start(folder: &std::path::Path, vars: &[(&str, &str)]) -> Self {
        let mut child = binary(folder)
            .envs(vars.iter().copied())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start the binary");
        let stderr = child.stderr.take().expect("standard error");
        let (sender, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Self { child, lines }
    }

    /// Waits for a line containing one of `needles`; returns everything read so far.
    fn wait_for(&self, needles: &[&str]) -> String {
        let mut seen = String::new();
        while let Ok(line) = self.lines.recv_timeout(Duration::from_secs(30)) {
            seen.push_str(&line);
            seen.push('\n');
            if needles.iter().any(|needle| line.contains(needle)) {
                return seen;
            }
        }
        panic!("none of {needles:?} appeared:\n{seen}");
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Sends `GET <route>` with HTTP/1.0 and returns the whole answer.
fn http_get(port: u16, route: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect to the server");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("read timeout");
    write!(
        stream,
        "GET {route} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .expect("send the request");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("read the answer");
    answer
}

#[test]
fn starts_without_any_setting() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let server = Server::start(folder.path(), &[]);
    // The default port may be taken on the test machine; either way the configuration, which
    // is empty, was accepted.
    let seen = server.wait_for(&["listening on http://127.0.0.1:8080", "cannot listen on"]);
    assert!(!seen.contains("invalid configuration"), "{seen}");
    if seen.contains("listening on") {
        assert!(
            seen.contains(concat!("RustMusic ", env!("CARGO_PKG_VERSION"))),
            "{seen}"
        );
    } else {
        assert!(seen.contains("127.0.0.1:8080"), "{seen}");
    }
}

#[test]
fn serves_requests_with_online_extras_off() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let port = free_port();
    let port_text = port.to_string();
    let server = Server::start(
        folder.path(),
        &[
            ("RUSTMUSIC_PORT", port_text.as_str()),
            ("RUSTMUSIC_ONLINE", "false"),
        ],
    );
    let seen = server.wait_for(&["online extras are off"]);
    assert!(seen.contains("listening on"), "{seen}");

    let answer = http_get(port, "/health");
    assert!(
        answer.starts_with("HTTP/1.0 200") || answer.starts_with("HTTP/1.1 200"),
        "{answer}"
    );
    let version = env!("CARGO_PKG_VERSION");
    assert!(
        answer.ends_with(&format!(
            "{{\"status\":\"ok\",\"version\":\"{version}\",\"online\":false}}"
        )),
        "{answer}"
    );
}

#[test]
fn invalid_values_are_reported_at_start() {
    let output = run_to_end(&[
        ("RUSTMUSIC_PORT", "99999"),
        ("RUSTMUSIC_ALLOWED_ORIGINS", "http://localhost:3000,"),
        ("RUSTMUSIC_ONLINE", "sometimes"),
        ("RUSTMUSIC_MUSICBRAINZ_URL", "not a url"),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    for name in [
        "RUSTMUSIC_PORT is invalid",
        "RUSTMUSIC_ALLOWED_ORIGINS is invalid",
        "RUSTMUSIC_ONLINE is invalid",
        "RUSTMUSIC_MUSICBRAINZ_URL is invalid",
    ] {
        assert!(stderr.contains(name), "{name}: {stderr}");
    }
}

#[test]
fn settings_from_a_dotenv_file_are_used() {
    let folder = tempfile::tempdir().expect("temporary folder");
    std::fs::write(folder.path().join(".env"), "RUSTMUSIC_PORT=not-a-port\n").expect("write .env");
    let output = binary(folder.path()).output().expect("run the binary");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("RUSTMUSIC_PORT is invalid"), "{stderr}");
}
