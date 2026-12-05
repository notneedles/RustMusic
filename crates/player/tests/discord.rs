//! The connection to Discord against a fake Discord: a Unix socket in a temporary folder (macOS
//! and Linux), or a named pipe of the test's own (Windows), given to the client as its only
//! place. The real program always uses Discord's usual places and reads no variable for this.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustmusic_player::discord::{APPLICATION_ID, Activity, Presence, PresenceStatus, Timing};
use serde_json::{Value, json};

/// Quick timing, so that the test runs in seconds.
fn quick() -> Timing {
    Timing {
        settle: Duration::from_millis(50),
        interval: Duration::from_millis(100),
        retry: Duration::from_millis(200),
    }
}

fn polar_night(start: i64) -> Activity {
    Activity {
        title: "Polar Night".to_owned(),
        artist: Some("Aurora Fields".to_owned()),
        start: Some(start),
        end: Some(start + 187),
        album: Some("Northern Lights".to_owned()),
        image: "https://coverartarchive.org/release-group/x/front-500".to_owned(),
    }
}

fn wait_for_status(presence: &Presence, status: PresenceStatus) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while presence.status() != status {
        assert!(
            Instant::now() < deadline,
            "{status:?} expected, {:?}",
            presence.status()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// One connection of the fake Discord.
struct Peer {
    stream: Box<dyn ReadWrite>,
}

trait ReadWrite: Read + Write + Send {}
impl<T: Read + Write + Send> ReadWrite for T {}

impl Peer {
    /// The next frame: its opcode and its JSON payload (`None` when the client closed).
    fn read_frame(&mut self) -> Option<(u32, Value)> {
        let mut header = [0u8; 8];
        if self.stream.read_exact(&mut header).is_err() {
            return None;
        }
        let opcode = u32::from_le_bytes(header[..4].try_into().unwrap());
        let length = u32::from_le_bytes(header[4..].try_into().unwrap());
        let mut payload = vec![0u8; length as usize];
        self.stream.read_exact(&mut payload).unwrap();
        Some((opcode, serde_json::from_slice(&payload).unwrap()))
    }

    fn expect_frame(&mut self, what: &str) -> (u32, Value) {
        self.read_frame()
            .unwrap_or_else(|| panic!("the client closed instead of sending {what}"))
    }

    fn write_frame(&mut self, opcode: u32, payload: &Value) {
        let bytes = payload.to_string().into_bytes();
        let mut frame = opcode.to_le_bytes().to_vec();
        frame.extend_from_slice(&u32::try_from(bytes.len()).unwrap().to_le_bytes());
        frame.extend_from_slice(&bytes);
        self.stream.write_all(&frame).unwrap();
        self.stream.flush().unwrap();
    }

    /// Answers the handshake as Discord does, after checking it.
    fn handshake(&mut self) {
        let (opcode, hello) = self.expect_frame("the handshake");
        assert_eq!(opcode, 0, "{hello}");
        assert_eq!(hello, json!({ "v": 1, "client_id": APPLICATION_ID }));
        self.write_frame(
            1,
            &json!({
                "cmd": "DISPATCH",
                "evt": "READY",
                "data": { "v": 1, "config": {}, "user": { "id": "1", "username": "test" } },
                "nonce": null
            }),
        );
    }

    /// The next `SET_ACTIVITY` command's `args`.
    fn expect_activity(&mut self, what: &str) -> Value {
        let (opcode, command) = self.expect_frame(what);
        assert_eq!(opcode, 1, "{what}: {command}");
        assert_eq!(command["cmd"], "SET_ACTIVITY", "{what}: {command}");
        assert!(command["nonce"].is_string(), "{what}: {command}");
        assert_eq!(
            command["args"]["pid"],
            json!(std::process::id()),
            "{what}: {command}"
        );
        command["args"].clone()
    }

    /// The client clears the activity, says goodbye and closes.
    fn expect_clear_and_close(&mut self, what: &str) {
        let args = self.expect_activity(what);
        assert!(args.get("activity").is_none(), "{what}: {args}");
        let (opcode, _) = self.expect_frame(what);
        assert_eq!(opcode, 2, "{what}: a CLOSE frame");
        assert!(self.read_frame().is_none(), "{what}: then nothing");
    }
}

#[cfg(unix)]
mod fake {
    use std::os::unix::net::UnixListener;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use super::Peer;

    pub struct FakeDiscord {
        pub place: PathBuf,
        listener: Option<UnixListener>,
    }

    impl FakeDiscord {
        pub fn start(dir: &Path) -> Self {
            let place = dir.join("discord-ipc-0");
            let mut fake = Self {
                place,
                listener: None,
            };
            fake.listen();
            fake
        }

        fn listen(&mut self) {
            let listener = UnixListener::bind(&self.place).unwrap();
            listener.set_nonblocking(true).unwrap();
            self.listener = Some(listener);
        }

        pub fn accept(&mut self) -> Peer {
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                match self.listener.as_ref().unwrap().accept() {
                    Ok((stream, _)) => {
                        stream.set_nonblocking(false).unwrap();
                        stream
                            .set_read_timeout(Some(Duration::from_secs(10)))
                            .unwrap();
                        return Peer {
                            stream: Box::new(stream),
                        };
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "the client did not connect");
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("{error}"),
                }
            }
        }

        /// Discord quits and starts again.
        pub fn restart(&mut self) {
            self.listener = None;
            std::fs::remove_file(&self.place).unwrap();
            self.listen();
        }
    }
}

#[cfg(windows)]
mod fake {
    use std::fs::File;
    use std::os::windows::io::FromRawHandle;
    use std::path::{Path, PathBuf};

    use windows_sys::Win32::Foundation::{
        ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
        PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };

    use super::Peer;

    pub struct FakeDiscord {
        pub place: PathBuf,
    }

    impl FakeDiscord {
        pub fn start(dir: &Path) -> Self {
            // A pipe name of the test's own (the folder only makes it unique).
            let unique = dir
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            Self {
                place: PathBuf::from(format!(
                    r"\\.\pipe\rustmusic-test-discord-{}-{unique}",
                    std::process::id()
                )),
            }
        }

        /// Waits for the client on a new instance of the pipe.
        pub fn accept(&mut self) -> Peer {
            let name: Vec<u16> = self
                .place
                .to_string_lossy()
                .encode_utf16()
                .chain(Some(0))
                .collect();
            // SAFETY: `name` is a NUL-terminated UTF-16 string that outlives the call; no
            // security attributes are given.
            let handle = unsafe {
                CreateNamedPipeW(
                    name.as_ptr(),
                    PIPE_ACCESS_DUPLEX,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    PIPE_UNLIMITED_INSTANCES,
                    65536,
                    65536,
                    0,
                    std::ptr::null(),
                )
            };
            assert!(handle != INVALID_HANDLE_VALUE, "cannot create the pipe");
            // SAFETY: `handle` is the pipe just created; no overlapped structure is given, so
            // the call waits for the client.
            let connected = unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) };
            // SAFETY: reads the calling thread's last error, right after the call.
            if connected == 0 && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED {
                panic!("the client did not connect");
            }
            // SAFETY: the handle is open and owned from now on by the file alone.
            let file = unsafe { File::from_raw_handle(handle) };
            Peer {
                stream: Box::new(file),
            }
        }

        /// Discord quits and starts again (a new instance is made by the next `accept`).
        pub fn restart(&mut self) {}
    }
}

#[test]
fn the_client_shows_updates_clears_and_reconnects() {
    let dir = tempfile::tempdir().unwrap();
    let mut discord = fake::FakeDiscord::start(dir.path());
    let places: Vec<PathBuf> = vec![discord.place.clone()];
    let mut presence = Presence::start_with(places, quick(), true, Arc::new(|| {}));

    // The handshake.
    let mut peer = discord.accept();
    peer.handshake();
    wait_for_status(&presence, PresenceStatus::Connected);

    // A playing track: a Listening activity with a time bar, the cover, and the album's title
    // as the cover's text.
    let start = 1_800_000_000;
    presence.want(Some(polar_night(start)));
    let args = peer.expect_activity("the activity of a playing track");
    println!("activity as sent: {args}");
    assert_eq!(
        args["activity"],
        json!({
            "type": 2,
            "details": "Polar Night",
            "state": "Aurora Fields",
            "timestamps": { "start": start, "end": start + 187 },
            "assets": {
                "large_image": "https://coverartarchive.org/release-group/x/front-500",
                "large_text": "Northern Lights"
            }
        })
    );
    // Discord's answer, and a ping: the client answers the ping with the same payload.
    peer.write_frame(
        1,
        &json!({ "cmd": "SET_ACTIVITY", "data": {}, "evt": null, "nonce": "1" }),
    );
    peer.write_frame(3, &json!({ "ping": 42 }));
    let (opcode, pong) = peer.expect_frame("the pong");
    assert_eq!(opcode, 4);
    assert_eq!(pong, json!({ "ping": 42 }));

    // A seek: the same track with new times.
    presence.want(Some(polar_night(start - 60)));
    let args = peer.expect_activity("the activity after a seek");
    assert_eq!(
        args["activity"]["timestamps"],
        json!({ "start": start - 60, "end": start + 127 })
    );

    // Paused: cleared.
    presence.want(None);
    let args = peer.expect_activity("the clear on pause");
    assert!(args.get("activity").is_none(), "{args}");

    // Switched off: cleared and closed.
    presence.want(Some(polar_night(start)));
    let _ = peer.expect_activity("playing again");
    presence.set_enabled(false);
    peer.expect_clear_and_close("switching off");
    wait_for_status(&presence, PresenceStatus::Off);

    // Switched on again: connected again, and the track playing is shown again.
    discord.restart();
    presence.set_enabled(true);
    let mut peer = discord.accept();
    peer.handshake();
    wait_for_status(&presence, PresenceStatus::Connected);
    let args = peer.expect_activity("the activity after switching on");
    assert_eq!(args["activity"]["details"], "Polar Night");

    // Discord quits and starts again: the client connects again and shows the track again.
    drop(peer);
    discord.restart();
    let mut peer = discord.accept();
    peer.handshake();
    let args = peer.expect_activity("the activity after Discord restarted");
    assert_eq!(args["activity"]["details"], "Polar Night");
    wait_for_status(&presence, PresenceStatus::Connected);

    // The program exits: cleared and closed, quickly.
    let started = Instant::now();
    presence.shutdown();
    assert!(started.elapsed() < Duration::from_secs(2));
    peer.expect_clear_and_close("quitting");
}
