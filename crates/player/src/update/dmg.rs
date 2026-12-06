//! The macOS release is a disk image holding `RustMusic.app`. An update attaches it with
//! `/usr/bin/hdiutil` (read-only, hidden from the Finder, not opened, at a mount point inside
//! the staging folder), copies what it needs out of it with `/usr/bin/ditto` (which keeps the
//! signature, the extended attributes and the symbolic links of the bundle), and always
//! detaches it again, also after an error.

use std::fs;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The disk image tool of macOS.
pub const HDIUTIL: &str = "/usr/bin/hdiutil";
/// The copying tool of macOS.
pub const DITTO: &str = "/usr/bin/ditto";
/// The application bundle in the disk image.
pub const BUNDLE: &str = "RustMusic.app";
/// Largest total size of the files copied out of a disk image.
pub const MAX_COPIED_BYTES: u64 = 500 * 1024 * 1024;
/// Most files and folders copied out of a disk image.
pub const MAX_COPIED_ENTRIES: u64 = 10_000;
/// Time allowed for attaching, copying or detaching.
const TOOL_TIME_LIMIT: Duration = Duration::from_secs(180);
/// Most bytes kept of what a tool says.
const MAX_MESSAGE: u64 = 4096;

/// Runs a tool (no shell), with nothing on its input, at most [`TOOL_TIME_LIMIT`]; an error
/// with what it said on failure.
fn run_tool(command: &mut Command, what: &str) -> Result<(), String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("{what}: the tool cannot be started: {error}"))?;
    let stderr = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(stderr) = stderr {
            let _ = stderr.take(MAX_MESSAGE).read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).trim().to_owned()
    });
    let deadline = Instant::now() + TOOL_TIME_LIMIT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "{what}: no answer within {} seconds",
                    TOOL_TIME_LIMIT.as_secs()
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(error) => return Err(format!("{what}: {error}")),
        }
    };
    let message = reader.join().unwrap_or_default();
    if status.success() {
        Ok(())
    } else if message.is_empty() {
        Err(format!("{what} ({status})"))
    } else {
        Err(format!("{what} ({status}): {message}"))
    }
}

/// An attached disk image, detached when dropped.
struct Attached {
    mount: PathBuf,
}

impl Attached {
    fn attach(image: &Path, mount: &Path) -> Result<Self, String> {
        fs::create_dir(mount)
            .map_err(|error| format!("cannot make the mount point of the disk image: {error}"))?;
        run_tool(
            Command::new(HDIUTIL)
                .arg("attach")
                .arg("-readonly")
                .arg("-nobrowse")
                .arg("-noautoopen")
                .arg("-mountpoint")
                .arg(mount)
                .arg(image),
            "the disk image cannot be opened",
        )?;
        Ok(Self {
            mount: mount.to_path_buf(),
        })
    }
}

impl Drop for Attached {
    fn drop(&mut self) {
        let detach = |force: bool| {
            let mut command = Command::new(HDIUTIL);
            command.arg("detach");
            if force {
                command.arg("-force");
            }
            command.arg(&self.mount);
            run_tool(&mut command, "the disk image cannot be detached")
        };
        if let Err(error) = detach(false).or_else(|_| detach(true)) {
            log::warn!("{error}");
        }
    }
}

/// The total size and number of entries under `path` (symbolic links counted, never
/// followed), giving up past the limits.
fn measure(path: &Path) -> Result<(u64, u64), String> {
    let mut bytes: u64 = 0;
    let mut entries: u64 = 0;
    let mut pending = vec![path.to_path_buf()];
    while let Some(item) = pending.pop() {
        let metadata = fs::symlink_metadata(&item)
            .map_err(|error| format!("{} cannot be read: {error}", item.display()))?;
        entries += 1;
        bytes = bytes.saturating_add(metadata.len());
        if entries > MAX_COPIED_ENTRIES {
            return Err(format!(
                "the disk image holds more than {MAX_COPIED_ENTRIES} files"
            ));
        }
        if bytes > MAX_COPIED_BYTES {
            return Err(format!(
                "the disk image holds more than {} MB",
                MAX_COPIED_BYTES / (1024 * 1024)
            ));
        }
        if metadata.is_dir() {
            let listing = fs::read_dir(&item)
                .map_err(|error| format!("{} cannot be read: {error}", item.display()))?;
            for entry in listing {
                let entry = entry.map_err(|error| format!("{}: {error}", item.display()))?;
                pending.push(entry.path());
            }
        }
    }
    Ok((bytes, entries))
}

/// Attaches the disk image `image` at `mount` (a new folder), copies `wanted` (a path under
/// the image's top, such as `RustMusic.app`) to `destination` (which must not exist), and
/// detaches the image, whatever happened.
pub fn copy_out(
    image: &Path,
    mount: &Path,
    wanted: &Path,
    destination: &Path,
) -> Result<(), String> {
    let attached = Attached::attach(image, mount)?;
    let source = attached.mount.join(wanted);
    let metadata = fs::symlink_metadata(&source).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            format!("the disk image does not hold {}", wanted.display())
        } else {
            format!("{} cannot be read: {error}", source.display())
        }
    })?;
    if metadata.file_type().is_symlink() {
        return Err(format!(
            "{} in the disk image is a symbolic link",
            wanted.display()
        ));
    }
    measure(&source)?;
    run_tool(
        Command::new(DITTO).arg(&source).arg(destination),
        "the new version cannot be copied out of the disk image",
    )?;
    drop(attached);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_of_what_is_copied_is_limited() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join("RustMusic.app/Contents/MacOS");
        fs::create_dir_all(&bundle).unwrap();
        fs::write(bundle.join("rustmusic"), vec![0u8; 1000]).unwrap();
        let (bytes, entries) = measure(&dir.path().join("RustMusic.app")).unwrap();
        assert!(bytes >= 1000);
        assert_eq!(entries, 4);
        // A sparse file that says it is larger than the limit.
        let large = fs::File::create(bundle.join("large")).unwrap();
        large.set_len(MAX_COPIED_BYTES + 1).unwrap();
        let error = measure(&dir.path().join("RustMusic.app")).unwrap_err();
        assert!(error.contains("more than 500 MB"), "{error}");
        assert!(measure(&dir.path().join("missing")).is_err());
    }

    #[test]
    fn a_tool_that_fails_is_reported_with_what_it_said() {
        let program = if cfg!(windows) { "cmd" } else { "sh" };
        let mut command = Command::new(program);
        if cfg!(windows) {
            command.args(["/C", "echo broken 1>&2 & exit 3"]);
        } else {
            command.args(["-c", "echo broken >&2; exit 3"]);
        }
        let error = run_tool(&mut command, "the test tool").unwrap_err();
        assert!(error.starts_with("the test tool ("), "{error}");
        assert!(error.contains("broken"), "{error}");
        let mut missing = Command::new("/nonexistent/rustmusic-tool");
        assert!(
            run_tool(&mut missing, "a missing tool")
                .unwrap_err()
                .contains("cannot be started")
        );
    }
}
