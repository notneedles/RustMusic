//! The Linux release is an AppImage: one file that holds the program and mounts (or unpacks)
//! itself when started. Its runtime tells the program which file it was started from in the
//! `APPIMAGE` variable, and where its contents are in `APPDIR`.
//!
//! An update replaces that file. Since a variable can say anything, the file is only taken
//! when `APPIMAGE` is an absolute path to a regular file that really is an AppImage (an ELF
//! file with the AppImage marker) and the running program lives under `APPDIR`. A Linux
//! program started any other way does not update itself; it only says that a new version
//! exists.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The variable naming the AppImage file the program was started from.
pub const APPIMAGE_VARIABLE: &str = "APPIMAGE";
/// The variable naming where the AppImage's contents are while it runs.
pub const APPDIR_VARIABLE: &str = "APPDIR";
/// The first bytes of every ELF file.
pub const ELF_MAGIC: [u8; 4] = [0x7f, b'E', b'L', b'F'];
/// The marker of an AppImage of type 2, at byte 8 of the file.
pub const APPIMAGE_MAGIC: [u8; 3] = [b'A', b'I', 2];

/// Whether the file at `path` starts as an AppImage of type 2 does.
pub fn is_appimage(path: &Path) -> io::Result<bool> {
    let mut start = [0u8; 11];
    let mut file = File::open(path)?;
    let mut read = 0;
    while read < start.len() {
        match file.read(start.get_mut(read..).unwrap_or_default())? {
            0 => return Ok(false),
            count => read += count,
        }
    }
    Ok(start.get(..4) == Some(ELF_MAGIC.as_slice())
        && start.get(8..11) == Some(APPIMAGE_MAGIC.as_slice()))
}

/// The AppImage file the program at `program` (a canonical path) was started from, given the
/// values of `APPIMAGE` and `APPDIR`; otherwise why it was not taken.
pub fn running_appimage(
    appimage: Option<OsString>,
    appdir: Option<OsString>,
    program: &Path,
) -> Result<PathBuf, String> {
    let appimage = appimage
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| format!("{APPIMAGE_VARIABLE} is not set"))?;
    if !appimage.is_absolute() {
        return Err(format!(
            "{APPIMAGE_VARIABLE} is not an absolute path: {}",
            appimage.display()
        ));
    }
    let metadata = fs::symlink_metadata(&appimage).map_err(|error| {
        format!(
            "{APPIMAGE_VARIABLE} names {}, which cannot be read: {error}",
            appimage.display()
        )
    })?;
    if !metadata.file_type().is_file() {
        return Err(format!(
            "{APPIMAGE_VARIABLE} names {}, which is not a regular file",
            appimage.display()
        ));
    }
    match is_appimage(&appimage) {
        Ok(true) => {}
        Ok(false) => {
            return Err(format!(
                "{APPIMAGE_VARIABLE} names {}, which is not an AppImage",
                appimage.display()
            ));
        }
        Err(error) => {
            return Err(format!(
                "{APPIMAGE_VARIABLE} names {}, which cannot be read: {error}",
                appimage.display()
            ));
        }
    }
    let appdir = appdir
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| format!("{APPDIR_VARIABLE} is not set"))?;
    let appdir = dunce::canonicalize(&appdir).map_err(|error| {
        format!(
            "{APPDIR_VARIABLE} names {}, which cannot be found: {error}",
            appdir.display()
        )
    })?;
    if !program.starts_with(&appdir) || program == appdir {
        return Err(format!(
            "the program ({}) does not run from {APPDIR_VARIABLE} ({})",
            program.display(),
            appdir.display()
        ));
    }
    Ok(appimage)
}

/// [`running_appimage`] with the variables of this process.
pub fn this_appimage(program: &Path) -> Result<PathBuf, String> {
    running_appimage(
        std::env::var_os(APPIMAGE_VARIABLE),
        std::env::var_os(APPDIR_VARIABLE),
        program,
    )
}

/// Which file a path is (device and inode): the same file keeps it when renamed.
#[cfg(unix)]
fn identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt as _;
    fs::metadata(path)
        .ok()
        .map(|metadata| (metadata.dev(), metadata.ino()))
}

#[cfg(not(unix))]
fn identity(_path: &Path) -> Option<(u64, u64)> {
    None
}

/// The AppImage file this process was started from, as it was at the start.
static AT_START: OnceLock<(PathBuf, Option<(u64, u64)>)> = OnceLock::new();

/// Notes which file the AppImage is at the start (called once, at a normal start), so that a
/// later check can tell that another copy has replaced it meanwhile.
pub fn remember_at_start(appimage: &Path) {
    let _ = AT_START.set((appimage.to_path_buf(), identity(appimage)));
}

/// Whether the file at `appimage` is no longer the one this process was started from: an
/// update (by another copy) renamed the old file and put a new one under its name.
pub fn replaced_since_start(appimage: &Path) -> bool {
    AT_START.get().is_some_and(|(path, at_start)| {
        path == appimage && at_start.is_some() && identity(appimage) != *at_start
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file that starts as an AppImage does (or not, with `marker` false).
    fn fake(dir: &Path, name: &str, marker: bool) -> PathBuf {
        let path = dir.join(name);
        let mut bytes = vec![0x7f, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        if marker {
            bytes[8..11].copy_from_slice(&APPIMAGE_MAGIC);
        }
        bytes.extend_from_slice(b"rest of the program");
        fs::write(&path, bytes).unwrap();
        path
    }

    fn os(path: &Path) -> Option<OsString> {
        Some(path.as_os_str().to_owned())
    }

    #[test]
    fn only_an_elf_file_with_the_marker_is_an_appimage() {
        let dir = tempfile::tempdir().unwrap();
        assert!(is_appimage(&fake(dir.path(), "a", true)).unwrap());
        assert!(!is_appimage(&fake(dir.path(), "b", false)).unwrap());
        let short = dir.path().join("short");
        fs::write(&short, b"\x7fELF\x02\x01\x01\x00AI").unwrap();
        assert!(!is_appimage(&short).unwrap());
        let script = dir.path().join("script");
        fs::write(&script, b"#!/bin/sh\necho AI\n").unwrap();
        assert!(!is_appimage(&script).unwrap());
        assert!(is_appimage(&dir.path().join("missing")).is_err());
    }

    #[test]
    fn the_appimage_is_taken_only_when_everything_agrees() {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        let appimage = fake(&root, "RustMusic.AppImage", true);
        let mount = root.join("mount");
        fs::create_dir_all(mount.join("usr/bin")).unwrap();
        let program = mount.join("usr/bin/rustmusic");
        fs::write(&program, b"program").unwrap();

        assert_eq!(
            running_appimage(os(&appimage), os(&mount), &program).unwrap(),
            appimage
        );

        let refused = |appimage: Option<OsString>, appdir: Option<OsString>, program: &Path| {
            running_appimage(appimage, appdir, program).unwrap_err()
        };
        assert!(refused(None, os(&mount), &program).contains("APPIMAGE is not set"));
        assert!(refused(Some(OsString::new()), os(&mount), &program).contains("not set"));
        assert!(
            refused(Some("RustMusic.AppImage".into()), os(&mount), &program)
                .contains("not an absolute path")
        );
        assert!(
            refused(os(&root.join("missing")), os(&mount), &program).contains("cannot be read")
        );
        assert!(refused(os(&mount), os(&mount), &program).contains("not a regular file"));
        let plain = fake(&root, "plain", false);
        assert!(refused(os(&plain), os(&mount), &program).contains("not an AppImage"));
        assert!(refused(os(&appimage), None, &program).contains("APPDIR is not set"));
        let elsewhere = root.join("elsewhere");
        fs::create_dir(&elsewhere).unwrap();
        assert!(
            refused(os(&appimage), os(&elsewhere), &program).contains("does not run from APPDIR")
        );
        assert!(
            refused(os(&appimage), os(&root.join("gone")), &program).contains("cannot be found")
        );
        #[cfg(unix)]
        {
            let link = root.join("link.AppImage");
            std::os::unix::fs::symlink(&appimage, &link).unwrap();
            assert!(refused(os(&link), os(&mount), &program).contains("not a regular file"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_file_put_in_place_of_the_appimage_is_noticed() {
        let dir = tempfile::tempdir().unwrap();
        let appimage = fake(dir.path(), "RustMusic.AppImage", true);
        // Nothing remembered for another path.
        assert!(!replaced_since_start(&dir.path().join("other.AppImage")));
        remember_at_start(&appimage);
        if AT_START.get().map(|(path, _)| path) != Some(&appimage) {
            // Another test of this process remembered first: nothing more to see here.
            return;
        }
        assert!(!replaced_since_start(&appimage));
        fs::rename(
            &appimage,
            dir.path().join("RustMusic.AppImage.before-update"),
        )
        .unwrap();
        fake(dir.path(), "RustMusic.AppImage", true);
        assert!(replaced_since_start(&appimage));
    }
}
