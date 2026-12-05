//! The local connection to the Discord program ("RPC over IPC" in Discord's documentation):
//! where it listens, how its frames are written, and a transport that never blocks for long.
//!
//! A frame is the opcode (a little-endian `u32`), the length of the payload (a little-endian
//! `u32`) and the payload, JSON in UTF-8.

use std::io;
use std::path::{Path, PathBuf};

/// Longest payload accepted from Discord; a longer frame ends the connection.
pub const MAX_PAYLOAD: u32 = 64 * 1024;
/// Most bytes kept waiting for the rest of a frame.
const MAX_BUFFERED: usize = MAX_PAYLOAD as usize + 8;
/// How many numbered places Discord may listen at (`discord-ipc-0` to `discord-ipc-9`).
const PLACES: u32 = 10;

/// The opcodes of the frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcode {
    Handshake,
    Frame,
    Close,
    Ping,
    Pong,
}

impl Opcode {
    fn code(self) -> u32 {
        match self {
            Self::Handshake => 0,
            Self::Frame => 1,
            Self::Close => 2,
            Self::Ping => 3,
            Self::Pong => 4,
        }
    }

    fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Handshake,
            1 => Self::Frame,
            2 => Self::Close,
            3 => Self::Ping,
            4 => Self::Pong,
            _ => return None,
        })
    }
}

/// A frame ready to be sent.
pub fn encode(opcode: Opcode, payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    let mut frame = Vec::with_capacity(8 + payload.len());
    frame.extend_from_slice(&opcode.code().to_le_bytes());
    frame.extend_from_slice(&length.to_le_bytes());
    frame.extend_from_slice(payload);
    frame
}

/// Why what Discord sent cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    UnknownOpcode(u32),
    TooLong(u32),
}

/// Takes the first complete frame out of `buffer`: `Ok(None)` while more bytes are needed.
pub fn take_frame(buffer: &mut Vec<u8>) -> Result<Option<(Opcode, Vec<u8>)>, FrameError> {
    let Some(header) = buffer.get(..8) else {
        return Ok(None);
    };
    let word = |at: usize| {
        let mut bytes = [0u8; 4];
        if let Some(part) = header.get(at..at + 4) {
            bytes.copy_from_slice(part);
        }
        u32::from_le_bytes(bytes)
    };
    let (code, length) = (word(0), word(4));
    let opcode = Opcode::from_code(code).ok_or(FrameError::UnknownOpcode(code))?;
    if length > MAX_PAYLOAD {
        return Err(FrameError::TooLong(length));
    }
    let end = 8 + length as usize;
    if buffer.len() < end {
        return Ok(None);
    }
    let payload = buffer.get(8..end).map(<[u8]>::to_vec).unwrap_or_default();
    buffer.drain(..end);
    Ok(Some((opcode, payload)))
}

/// The systems with their own places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Windows,
    MacOs,
    /// Linux and the other Unix systems.
    Linux,
}

impl System {
    pub fn this() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

/// Where the Discord program may listen, in the order they are tried, read from the
/// environment through `env`:
///
/// * Windows: the named pipes `\\?\pipe\discord-ipc-0` to `-9`;
/// * macOS and Linux: `discord-ipc-0` to `-9` in the first of `XDG_RUNTIME_DIR`, `TMPDIR`,
///   `TMP`, `TEMP` that is set, else in `/tmp` (the order Discord's documentation gives);
/// * Linux also: the same names in `app/com.discordapp.Discord/` (the Flatpak of Discord) and
///   `snap.discord/` (its Snap) under that folder, which Discord's documentation does not list.
pub fn candidate_paths(env: &dyn Fn(&str) -> Option<String>, system: System) -> Vec<PathBuf> {
    if system == System::Windows {
        return (0..PLACES)
            .map(|n| PathBuf::from(format!(r"\\?\pipe\discord-ipc-{n}")))
            .collect();
    }
    let base = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .find_map(|name| env(name).filter(|value| !value.is_empty()))
        .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
    let mut folders = vec![base.clone()];
    if system == System::Linux {
        folders.push(base.join("app").join("com.discordapp.Discord"));
        folders.push(base.join("snap.discord"));
    }
    let mut paths = Vec::new();
    for folder in &folders {
        for n in 0..PLACES {
            paths.push(folder.join(format!("discord-ipc-{n}")));
        }
    }
    paths
}

/// A connection to Discord that sends whole frames and reads only what has arrived.
pub trait Transport: Send {
    fn send(&mut self, bytes: &[u8]) -> io::Result<()>;
    /// Appends what has arrived to `buffer`, without waiting more than a moment. An error
    /// with [`io::ErrorKind::UnexpectedEof`] means that Discord closed the connection.
    fn receive(&mut self, buffer: &mut Vec<u8>) -> io::Result<()>;
}

fn closed() -> io::Error {
    io::Error::new(
        io::ErrorKind::UnexpectedEof,
        "Discord closed the connection",
    )
}

fn too_much() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Discord sent too much")
}

/// Opens the place at `path`.
pub fn connect(path: &Path) -> io::Result<Box<dyn Transport>> {
    platform::connect(path)
}

#[cfg(unix)]
mod platform {
    use std::io::{self, Read, Write};
    use std::os::unix::net::UnixStream;
    use std::path::Path;
    use std::time::Duration;

    use super::{MAX_BUFFERED, Transport, closed, too_much};

    struct Socket(UnixStream);

    pub fn connect(path: &Path) -> io::Result<Box<dyn Transport>> {
        let stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(Duration::from_millis(2)))?;
        stream.set_write_timeout(Some(Duration::from_secs(1)))?;
        Ok(Box::new(Socket(stream)))
    }

    impl Transport for Socket {
        fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
            self.0.write_all(bytes)?;
            self.0.flush()
        }

        fn receive(&mut self, buffer: &mut Vec<u8>) -> io::Result<()> {
            let mut chunk = [0u8; 4096];
            loop {
                match self.0.read(&mut chunk) {
                    Ok(0) => return Err(closed()),
                    Ok(read) => {
                        buffer.extend_from_slice(chunk.get(..read).unwrap_or_default());
                        if buffer.len() > MAX_BUFFERED {
                            return Err(too_much());
                        }
                    }
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                        ) =>
                    {
                        return Ok(());
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    Err(error) => return Err(error),
                }
            }
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::fs::{File, OpenOptions};
    use std::io::{self, Read, Write};
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;

    use windows_sys::Win32::System::Pipes::PeekNamedPipe;

    use super::{MAX_BUFFERED, Transport, closed, too_much};

    /// A named pipe opened as a file. Reading only what `PeekNamedPipe` says has arrived keeps
    /// the reads from blocking (a blocking read on this handle would also hold up writes).
    struct Pipe(File);

    pub fn connect(path: &Path) -> io::Result<Box<dyn Transport>> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        Ok(Box::new(Pipe(file)))
    }

    impl Pipe {
        /// The number of bytes waiting in the pipe.
        fn available(&self) -> io::Result<u32> {
            let mut available: u32 = 0;
            // SAFETY: the handle is the open pipe owned by `self.0`; no buffer is passed (size
            // 0), and `available` is a valid place for the count.
            let ok = unsafe {
                PeekNamedPipe(
                    self.0.as_raw_handle(),
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    &raw mut available,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                let error = io::Error::last_os_error();
                // The other end is gone.
                return Err(if error.raw_os_error() == Some(109) {
                    closed()
                } else {
                    error
                });
            }
            Ok(available)
        }
    }

    impl Transport for Pipe {
        fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
            self.0.write_all(bytes)?;
            self.0.flush()
        }

        fn receive(&mut self, buffer: &mut Vec<u8>) -> io::Result<()> {
            let mut chunk = [0u8; 4096];
            loop {
                let available = self.available()? as usize;
                if available == 0 {
                    return Ok(());
                }
                let wanted = available.min(chunk.len());
                let read = self.0.read(chunk.get_mut(..wanted).unwrap_or_default())?;
                if read == 0 {
                    return Err(closed());
                }
                buffer.extend_from_slice(chunk.get(..read).unwrap_or_default());
                if buffer.len() > MAX_BUFFERED {
                    return Err(too_much());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_written_and_read_back() {
        let frame = encode(Opcode::Handshake, br#"{"v":1}"#);
        assert_eq!(&frame[..8], &[0, 0, 0, 0, 7, 0, 0, 0]);
        let mut buffer = frame.clone();
        buffer.extend(encode(Opcode::Ping, b"{}"));
        assert_eq!(
            take_frame(&mut buffer).unwrap(),
            Some((Opcode::Handshake, br#"{"v":1}"#.to_vec()))
        );
        assert_eq!(
            take_frame(&mut buffer).unwrap(),
            Some((Opcode::Ping, b"{}".to_vec()))
        );
        assert!(buffer.is_empty());
        assert_eq!(take_frame(&mut buffer).unwrap(), None);
    }

    #[test]
    fn a_truncated_frame_waits_for_the_rest() {
        let frame = encode(Opcode::Frame, br#"{"evt":"READY"}"#);
        for cut in [0, 3, 8, 12] {
            let mut buffer = frame[..cut].to_vec();
            assert_eq!(take_frame(&mut buffer).unwrap(), None, "{cut}");
            assert_eq!(buffer.len(), cut, "nothing is taken");
            buffer.extend_from_slice(&frame[cut..]);
            assert!(take_frame(&mut buffer).unwrap().is_some(), "{cut}");
        }
    }

    #[test]
    fn a_frame_over_the_cap_or_with_an_unknown_opcode_is_refused() {
        let mut long = Vec::new();
        long.extend_from_slice(&1u32.to_le_bytes());
        long.extend_from_slice(&(MAX_PAYLOAD + 1).to_le_bytes());
        assert_eq!(
            take_frame(&mut long),
            Err(FrameError::TooLong(MAX_PAYLOAD + 1))
        );
        let mut odd = encode(Opcode::Frame, b"{}");
        odd[0] = 9;
        assert_eq!(take_frame(&mut odd), Err(FrameError::UnknownOpcode(9)));
    }

    #[test]
    fn the_places_follow_discord_on_each_system() {
        let none = |_: &str| None;
        let windows = candidate_paths(&none, System::Windows);
        assert_eq!(windows.len(), 10);
        assert_eq!(windows[0], PathBuf::from(r"\\?\pipe\discord-ipc-0"));
        assert_eq!(windows[9], PathBuf::from(r"\\?\pipe\discord-ipc-9"));

        let mac = candidate_paths(
            &|name: &str| (name == "TMPDIR").then(|| "/var/folders/xy/T".to_owned()),
            System::MacOs,
        );
        assert_eq!(mac.len(), 10);
        assert_eq!(mac[0], PathBuf::from("/var/folders/xy/T/discord-ipc-0"));
        assert_eq!(
            candidate_paths(&none, System::MacOs)[0],
            PathBuf::from("/tmp/discord-ipc-0")
        );

        let linux = candidate_paths(
            &|name: &str| match name {
                "XDG_RUNTIME_DIR" => Some("/run/user/1000".to_owned()),
                "TMPDIR" => Some("/somewhere/else".to_owned()),
                _ => None,
            },
            System::Linux,
        );
        assert_eq!(linux.len(), 30);
        assert_eq!(linux[0], PathBuf::from("/run/user/1000/discord-ipc-0"));
        assert_eq!(
            linux[10],
            PathBuf::from("/run/user/1000/app/com.discordapp.Discord/discord-ipc-0")
        );
        assert_eq!(
            linux[20],
            PathBuf::from("/run/user/1000/snap.discord/discord-ipc-0")
        );
        // An empty variable counts as not set.
        let empty = candidate_paths(
            &|name: &str| match name {
                "XDG_RUNTIME_DIR" => Some(String::new()),
                "TEMP" => Some("/var/tmp".to_owned()),
                _ => None,
            },
            System::Linux,
        );
        assert_eq!(empty[0], PathBuf::from("/var/tmp/discord-ipc-0"));
    }
}
