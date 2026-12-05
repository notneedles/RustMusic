//! Unpacking the part of a release archive that the player needs: the program, or the
//! application bundle on macOS.
//!
//! Every entry of the archive is checked before anything is written, whether it is taken or
//! not: only regular files and folders are accepted (no symbolic links, hard links, devices
//! or pipes), with relative paths without any `..` part. What is unpacked is limited in size.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};

/// Largest total size of the files unpacked from one archive.
pub const MAX_UNPACKED_BYTES: u64 = 500 * 1024 * 1024;

/// The format of a release archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveKind {
    /// A zip file (Windows), compressed with Deflate.
    Zip,
    /// A gzip-compressed tar file (Linux and macOS).
    TarGz,
}

/// What to take out of an archive, by its path inside the archive (parts separated by `/`):
/// one file, or a folder and everything in it. It is written into the destination folder
/// under its own name (the folders above it in the archive are left out).
#[derive(Debug, Clone, Copy)]
pub struct Wanted<'a> {
    pub path: &'a str,
    pub folder: bool,
}

/// Why an archive was refused.
#[derive(Debug)]
pub enum ExtractError {
    /// An entry that is not a plain file or folder, or whose path leaves the archive.
    Unsafe(String),
    /// More than the size limit would be unpacked.
    TooLarge,
    /// The archive cannot be read.
    Damaged(String),
    /// The wanted file or folder is not in the archive.
    Missing(String),
    /// Writing the unpacked files failed.
    Io(io::Error),
}

impl fmt::Display for ExtractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsafe(entry) => write!(f, "the archive holds an unsafe entry: {entry}"),
            Self::TooLarge => write!(
                f,
                "the archive would unpack to more than {} MB",
                MAX_UNPACKED_BYTES / (1024 * 1024)
            ),
            Self::Damaged(error) => write!(f, "the archive is damaged: {error}"),
            Self::Missing(path) => write!(f, "the archive does not hold {path}"),
            Self::Io(error) => write!(f, "the archive cannot be unpacked: {error}"),
        }
    }
}

/// The parts of an entry's path, or an error when the path is absolute, names a drive, uses
/// backslashes, holds a `..` part or a NUL character. Empty and `.` parts are left out.
pub fn entry_parts(path: &str) -> Result<Vec<&str>, ExtractError> {
    let unsafe_path = || ExtractError::Unsafe(path.to_owned());
    if path.starts_with('/') || path.contains('\\') || path.contains('\0') {
        return Err(unsafe_path());
    }
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => return Err(unsafe_path()),
            // A drive (`C:`) or an alternate data stream on Windows.
            _ if part.contains(':') => return Err(unsafe_path()),
            _ => parts.push(part),
        }
    }
    if parts.is_empty() {
        return Err(unsafe_path());
    }
    Ok(parts)
}

impl Wanted<'_> {
    /// Where an entry goes in the destination folder, if it is wanted.
    fn destination(&self, parts: &[&str], is_folder: bool) -> Option<PathBuf> {
        let wanted: Vec<&str> = self
            .path
            .split('/')
            .filter(|part| !part.is_empty())
            .collect();
        let (_, base) = wanted.split_last()?;
        let exact = parts.len() == wanted.len() && is_folder == self.folder;
        let below = parts.len() > wanted.len() && self.folder;
        let inside = parts.starts_with(&wanted) && (exact || below);
        if !inside {
            return None;
        }
        Some(parts.iter().skip(base.len()).collect())
    }
}

/// Unpacks `wanted` from the archive at `archive` into the folder `destination`, which must
/// exist and be empty. Fails when anything in the archive is unsafe, when it is damaged, when
/// more than `limit` bytes would be unpacked, or when `wanted` is not in it.
pub fn extract(
    kind: ArchiveKind,
    archive: &Path,
    wanted: Wanted<'_>,
    destination: &Path,
    limit: u64,
) -> Result<(), ExtractError> {
    let file = File::open(archive).map_err(ExtractError::Io)?;
    let mut unpacker = Unpacker {
        wanted,
        destination,
        limit,
        written: 0,
        found: false,
    };
    match kind {
        ArchiveKind::Zip => unpack_zip(file, &mut unpacker)?,
        ArchiveKind::TarGz => unpack_tar_gz(file, &mut unpacker)?,
    }
    if unpacker.found {
        Ok(())
    } else {
        Err(ExtractError::Missing(wanted.path.to_owned()))
    }
}

/// The writing side, shared by both formats.
struct Unpacker<'a> {
    wanted: Wanted<'a>,
    destination: &'a Path,
    limit: u64,
    written: u64,
    found: bool,
}

impl Unpacker<'_> {
    /// Takes one entry: checks its path, and writes it when it is wanted. `size` is the size
    /// the archive gives; `executable` whether its mode has an execute bit.
    fn entry(
        &mut self,
        path: &str,
        is_folder: bool,
        size: u64,
        executable: bool,
        data: &mut dyn Read,
    ) -> Result<(), ExtractError> {
        let parts = entry_parts(path)?;
        let Some(relative) = self.wanted.destination(&parts, is_folder) else {
            return Ok(());
        };
        let target = self.destination.join(relative);
        self.found = true;
        if is_folder {
            return fs::create_dir_all(&target).map_err(ExtractError::Io);
        }
        if self.written.saturating_add(size) > self.limit {
            return Err(ExtractError::TooLarge);
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(ExtractError::Io)?;
        }
        // A new file: an entry given twice is refused.
        let mut file = File::create_new(&target).map_err(ExtractError::Io)?;
        let copied = io::copy(&mut data.take(size.saturating_add(1)), &mut file)
            .map_err(|error| ExtractError::Damaged(format!("{path}: {error}")))?;
        if copied != size {
            return Err(ExtractError::Damaged(format!(
                "{path} has {copied} bytes instead of {size}"
            )));
        }
        self.written = self.written.saturating_add(copied);
        if self.written > self.limit {
            return Err(ExtractError::TooLarge);
        }
        set_mode(&file, executable).map_err(ExtractError::Io)?;
        Ok(())
    }
}

/// Unix: `rwxr-xr-x` for programs, `rw-r--r--` for other files.
#[cfg(unix)]
fn set_mode(file: &File, executable: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = if executable { 0o755 } else { 0o644 };
    file.set_permissions(fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn set_mode(_file: &File, _executable: bool) -> io::Result<()> {
    Ok(())
}

#[cfg(any(windows, test))]
fn unpack_zip(file: File, unpacker: &mut Unpacker<'_>) -> Result<(), ExtractError> {
    /// The kind bits of a Unix mode, and the kinds accepted.
    const KIND_MASK: u32 = 0o170_000;
    const KIND_FILE: u32 = 0o100_000;
    const KIND_FOLDER: u32 = 0o040_000;
    let damaged = |error: zip::result::ZipError| ExtractError::Damaged(error.to_string());
    let mut archive = zip::ZipArchive::new(BufReader::new(file)).map_err(damaged)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(damaged)?;
        let name = entry.name().map_err(damaged)?.into_owned();
        if entry.is_symlink() {
            return Err(ExtractError::Unsafe(name));
        }
        let mode = entry.unix_mode().unwrap_or(0);
        let kind = mode & KIND_MASK;
        if kind != 0 && kind != KIND_FILE && kind != KIND_FOLDER {
            return Err(ExtractError::Unsafe(name));
        }
        let is_folder = entry.is_dir() || kind == KIND_FOLDER;
        let size = entry.size();
        let executable = mode & 0o111 != 0;
        unpacker.entry(&name, is_folder, size, executable, &mut entry)?;
    }
    Ok(())
}

#[cfg(not(any(windows, test)))]
fn unpack_zip(_file: File, _unpacker: &mut Unpacker<'_>) -> Result<(), ExtractError> {
    Err(ExtractError::Damaged(
        "zip archives are only read on Windows".to_owned(),
    ))
}

#[cfg(any(not(windows), test))]
fn unpack_tar_gz(file: File, unpacker: &mut Unpacker<'_>) -> Result<(), ExtractError> {
    use tar::EntryType;
    let damaged = |error: io::Error| ExtractError::Damaged(error.to_string());
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(BufReader::new(file)));
    for entry in archive.entries().map_err(damaged)? {
        let mut entry = entry.map_err(damaged)?;
        let path = String::from_utf8(entry.path_bytes().into_owned())
            .map_err(|error| ExtractError::Unsafe(format!("{:?}", error.as_bytes())))?;
        let header = entry.header();
        let is_folder = match header.entry_type() {
            EntryType::Regular | EntryType::Continuous => false,
            EntryType::Directory => true,
            // Extended headers only describe the next entry (tar reads them itself).
            EntryType::XHeader | EntryType::XGlobalHeader => continue,
            _ => return Err(ExtractError::Unsafe(path)),
        };
        let size = header.size().map_err(damaged)?;
        let executable = header.mode().map_err(damaged)? & 0o111 != 0;
        unpacker.entry(&path, is_folder, size, executable, &mut entry)?;
    }
    Ok(())
}

#[cfg(all(windows, not(test)))]
fn unpack_tar_gz(_file: File, _unpacker: &mut Unpacker<'_>) -> Result<(), ExtractError> {
    Err(ExtractError::Damaged(
        "tar archives are not read on Windows".to_owned(),
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    /// One entry of a test archive.
    pub(crate) enum Item<'a> {
        File(&'a str, &'a [u8], u32),
        Folder(&'a str),
        Symlink(&'a str, &'a str),
        HardLink(&'a str, &'a str),
    }

    /// A tar.gz archive; entry names are written as given, even unsafe ones.
    pub(crate) fn tar_gz(items: &[Item<'_>]) -> Vec<u8> {
        let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut builder = tar::Builder::new(encoder);
        for item in items {
            let mut header = tar::Header::new_gnu();
            let (name, data, kind, mode, link): (&str, &[u8], _, u32, Option<&str>) = match item {
                Item::File(name, data, mode) => (name, data, tar::EntryType::Regular, *mode, None),
                Item::Folder(name) => (name, &[], tar::EntryType::Directory, 0o755, None),
                Item::Symlink(name, to) => (name, &[], tar::EntryType::Symlink, 0o777, Some(to)),
                Item::HardLink(name, to) => (name, &[], tar::EntryType::Link, 0o644, Some(to)),
            };
            let field = &mut header.as_old_mut().name;
            field.fill(0);
            field[..name.len()].copy_from_slice(name.as_bytes());
            header.set_entry_type(kind);
            header.set_mode(mode);
            header.set_size(data.len() as u64);
            if let Some(to) = link {
                header.set_link_name_literal(to).unwrap();
            }
            header.set_cksum();
            builder.append(&header, data).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap()
    }

    /// A zip archive compressed with Deflate; entry names are written as given.
    pub(crate) fn zip(items: &[Item<'_>]) -> Vec<u8> {
        use zip::write::SimpleFileOptions;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for item in items {
            match item {
                Item::File(name, data, mode) => {
                    let options = SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Deflated)
                        .unix_permissions(*mode);
                    writer.start_file(*name, options).unwrap();
                    writer.write_all(data).unwrap();
                }
                Item::Folder(name) => writer
                    .add_directory(*name, SimpleFileOptions::default())
                    .unwrap(),
                Item::Symlink(name, to) | Item::HardLink(name, to) => writer
                    .add_symlink(*name, *to, SimpleFileOptions::default())
                    .unwrap(),
            }
        }
        writer.finish().unwrap().into_inner()
    }

    fn unpack(
        kind: ArchiveKind,
        bytes: &[u8],
        wanted: Wanted<'_>,
        limit: u64,
    ) -> (tempfile::TempDir, Result<(), ExtractError>) {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("archive");
        std::fs::write(&archive, bytes).unwrap();
        let out = dir.path().join("out");
        std::fs::create_dir(&out).unwrap();
        let result = extract(kind, &archive, wanted, &out, limit);
        (dir, result)
    }

    const PROGRAM: &[u8] = b"new program";

    /// The layout of the real 5.2.0 archives (see `release.yml`): one top folder named like
    /// the archive, the programs, the documents, and on macOS the application bundle.
    fn linux_layout() -> Vec<Item<'static>> {
        vec![
            Item::Folder("rustmusic-5.4.0-x86_64-unknown-linux-gnu/"),
            Item::File(
                "rustmusic-5.4.0-x86_64-unknown-linux-gnu/CHANGELOG.md",
                b"notes",
                0o644,
            ),
            Item::File(
                "rustmusic-5.4.0-x86_64-unknown-linux-gnu/rustmusic",
                PROGRAM,
                0o755,
            ),
            Item::File(
                "rustmusic-5.4.0-x86_64-unknown-linux-gnu/rustmusic-server",
                b"server",
                0o755,
            ),
            Item::File(
                "rustmusic-5.4.0-x86_64-unknown-linux-gnu/.env.example",
                b"x",
                0o644,
            ),
        ]
    }

    fn windows_layout() -> Vec<Item<'static>> {
        vec![
            Item::Folder("rustmusic-5.4.0-x86_64-pc-windows-msvc/"),
            Item::File(
                "rustmusic-5.4.0-x86_64-pc-windows-msvc/README.md",
                b"readme",
                0o644,
            ),
            Item::File(
                "rustmusic-5.4.0-x86_64-pc-windows-msvc/rustmusic-server.exe",
                b"server",
                0o755,
            ),
            Item::File(
                "rustmusic-5.4.0-x86_64-pc-windows-msvc/rustmusic.exe",
                PROGRAM,
                0o755,
            ),
        ]
    }

    fn macos_layout() -> Vec<Item<'static>> {
        vec![
            Item::Folder("rustmusic-5.4.0-aarch64-apple-darwin/"),
            Item::File(
                "rustmusic-5.4.0-aarch64-apple-darwin/rustmusic-server",
                b"server",
                0o755,
            ),
            Item::Folder("rustmusic-5.4.0-aarch64-apple-darwin/RustMusic.app/"),
            Item::Folder("rustmusic-5.4.0-aarch64-apple-darwin/RustMusic.app/Contents/"),
            Item::Folder(
                "rustmusic-5.4.0-aarch64-apple-darwin/RustMusic.app/Contents/_CodeSignature/",
            ),
            Item::Folder("rustmusic-5.4.0-aarch64-apple-darwin/RustMusic.app/Contents/MacOS/"),
            Item::Folder("rustmusic-5.4.0-aarch64-apple-darwin/RustMusic.app/Contents/Resources/"),
            Item::File(
                "rustmusic-5.4.0-aarch64-apple-darwin/RustMusic.app/Contents/Info.plist",
                b"<plist/>",
                0o644,
            ),
            Item::File(
                "rustmusic-5.4.0-aarch64-apple-darwin/RustMusic.app/Contents/Resources/RustMusic.icns",
                b"icon",
                0o644,
            ),
            Item::File(
                "rustmusic-5.4.0-aarch64-apple-darwin/RustMusic.app/Contents/MacOS/rustmusic",
                PROGRAM,
                0o755,
            ),
            Item::File(
                "rustmusic-5.4.0-aarch64-apple-darwin/RustMusic.app/Contents/_CodeSignature/CodeResources",
                b"seal",
                0o644,
            ),
            Item::File(
                "rustmusic-5.4.0-aarch64-apple-darwin/README.md",
                b"readme",
                0o644,
            ),
        ]
    }

    fn build(kind: ArchiveKind, items: &[Item<'_>]) -> Vec<u8> {
        match kind {
            ArchiveKind::Zip => zip(items),
            ArchiveKind::TarGz => tar_gz(items),
        }
    }

    #[cfg(unix)]
    fn mode_of(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn the_program_is_taken_from_the_real_layouts() {
        for kind in [ArchiveKind::TarGz, ArchiveKind::Zip] {
            let wanted = Wanted {
                path: "rustmusic-5.4.0-x86_64-unknown-linux-gnu/rustmusic",
                folder: false,
            };
            let (dir, result) = unpack(kind, &build(kind, &linux_layout()), wanted, 1 << 20);
            result.unwrap();
            let out = dir.path().join("out");
            assert_eq!(std::fs::read(out.join("rustmusic")).unwrap(), PROGRAM);
            // Only the program: not the server, not the documents.
            assert_eq!(std::fs::read_dir(&out).unwrap().count(), 1, "{kind:?}");
            #[cfg(unix)]
            assert_eq!(mode_of(&out.join("rustmusic")), 0o755);

            let wanted = Wanted {
                path: "rustmusic-5.4.0-x86_64-pc-windows-msvc/rustmusic.exe",
                folder: false,
            };
            let (dir, result) = unpack(kind, &build(kind, &windows_layout()), wanted, 1 << 20);
            result.unwrap();
            let out = dir.path().join("out");
            assert_eq!(std::fs::read(out.join("rustmusic.exe")).unwrap(), PROGRAM);
            assert_eq!(std::fs::read_dir(&out).unwrap().count(), 1, "{kind:?}");
        }
    }

    #[test]
    fn the_bundle_or_its_program_is_taken_from_the_macos_layout() {
        let kind = ArchiveKind::TarGz;
        let bytes = build(kind, &macos_layout());
        let wanted = Wanted {
            path: "rustmusic-5.4.0-aarch64-apple-darwin/RustMusic.app",
            folder: true,
        };
        let (dir, result) = unpack(kind, &bytes, wanted, 1 << 20);
        result.unwrap();
        let out = dir.path().join("out");
        let names: Vec<_> = std::fs::read_dir(&out)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["RustMusic.app"]);
        let app = out.join("RustMusic.app/Contents");
        assert_eq!(std::fs::read(app.join("MacOS/rustmusic")).unwrap(), PROGRAM);
        assert_eq!(std::fs::read(app.join("Info.plist")).unwrap(), b"<plist/>");
        assert!(app.join("_CodeSignature/CodeResources").is_file());
        assert!(app.join("Resources/RustMusic.icns").is_file());
        #[cfg(unix)]
        {
            assert_eq!(mode_of(&app.join("MacOS/rustmusic")), 0o755);
            assert_eq!(mode_of(&app.join("Info.plist")), 0o644);
        }

        // A program outside a bundle: only the executable inside it.
        let wanted = Wanted {
            path: "rustmusic-5.4.0-aarch64-apple-darwin/RustMusic.app/Contents/MacOS/rustmusic",
            folder: false,
        };
        let (dir, result) = unpack(kind, &bytes, wanted, 1 << 20);
        result.unwrap();
        let out = dir.path().join("out");
        assert_eq!(std::fs::read(out.join("rustmusic")).unwrap(), PROGRAM);
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 1);
    }

    #[test]
    fn a_missing_program_is_reported() {
        for kind in [ArchiveKind::TarGz, ArchiveKind::Zip] {
            let wanted = Wanted {
                path: "rustmusic-5.4.0-x86_64-unknown-linux-gnu/rustmusic.exe",
                folder: false,
            };
            let (_dir, result) = unpack(kind, &build(kind, &linux_layout()), wanted, 1 << 20);
            assert!(
                matches!(result, Err(ExtractError::Missing(_))),
                "{result:?}"
            );
            // A folder with the program's name is not the program.
            let items = [Item::Folder("top/rustmusic/")];
            let wanted = Wanted {
                path: "top/rustmusic",
                folder: false,
            };
            let (_dir, result) = unpack(kind, &build(kind, &items), wanted, 1 << 20);
            assert!(
                matches!(result, Err(ExtractError::Missing(_))),
                "{result:?}"
            );
        }
    }

    #[test]
    fn unsafe_entries_are_refused_wherever_they_are() {
        let wanted = Wanted {
            path: "top/rustmusic",
            folder: false,
        };
        let cases: Vec<(&str, Vec<Item<'_>>)> = vec![
            ("parent", vec![Item::File("top/../../evil", b"x", 0o644)]),
            (
                "parent first",
                vec![Item::File("../top/rustmusic", b"x", 0o755)],
            ),
            ("absolute", vec![Item::File("/tmp/evil", b"x", 0o644)]),
            ("backslash", vec![Item::File("top\\..\\evil", b"x", 0o644)]),
            ("drive", vec![Item::File("C:/evil", b"x", 0o644)]),
            ("symlink", vec![Item::Symlink("top/link", "/etc/passwd")]),
            (
                "symlink upwards",
                vec![Item::Symlink("top/sub/up", "../..")],
            ),
        ];
        for kind in [ArchiveKind::TarGz, ArchiveKind::Zip] {
            for (what, items) in &cases {
                let mut all = vec![Item::File("top/rustmusic", PROGRAM, 0o755)];
                all.extend(items.iter().map(|item| match item {
                    Item::File(a, b, c) => Item::File(a, b, *c),
                    Item::Folder(a) => Item::Folder(a),
                    Item::Symlink(a, b) => Item::Symlink(a, b),
                    Item::HardLink(a, b) => Item::HardLink(a, b),
                }));
                let (dir, result) = unpack(kind, &build(kind, &all), wanted, 1 << 20);
                assert!(
                    matches!(result, Err(ExtractError::Unsafe(_))),
                    "{kind:?} {what}: {result:?}"
                );
                assert!(!dir.path().join("evil").exists());
            }
        }
        // A symbolic link in place of the program.
        let items = [Item::Symlink("top/rustmusic", "/bin/sh")];
        for kind in [ArchiveKind::TarGz, ArchiveKind::Zip] {
            let (_dir, result) = unpack(kind, &build(kind, &items), wanted, 1 << 20);
            assert!(matches!(result, Err(ExtractError::Unsafe(_))), "{result:?}");
        }
        // Hard links exist in tar only.
        let items = [
            Item::File("top/rustmusic", PROGRAM, 0o755),
            Item::HardLink("top/other", "top/rustmusic"),
        ];
        let (_dir, result) = unpack(ArchiveKind::TarGz, &tar_gz(&items), wanted, 1 << 20);
        assert!(matches!(result, Err(ExtractError::Unsafe(_))), "{result:?}");
    }

    #[test]
    fn entry_paths_are_checked_part_by_part() {
        assert_eq!(entry_parts("top/./a//b").unwrap(), ["top", "a", "b"]);
        assert_eq!(entry_parts("top/").unwrap(), ["top"]);
        for path in [
            "", "/", ".", "../a", "a/../b", "/a", "a\\b", "C:/a", "a/b:c", "a\0b",
        ] {
            assert!(entry_parts(path).is_err(), "{path:?}");
        }
    }

    #[test]
    fn more_than_the_limit_is_refused() {
        let big = vec![7u8; 4096];
        let wanted = Wanted {
            path: "top/RustMusic.app",
            folder: true,
        };
        for kind in [ArchiveKind::TarGz, ArchiveKind::Zip] {
            let items = [
                Item::File("top/RustMusic.app/a", &big, 0o644),
                Item::File("top/RustMusic.app/b", &big, 0o644),
            ];
            let bytes = build(kind, &items);
            let (_dir, result) = unpack(kind, &bytes, wanted, 6000);
            assert!(matches!(result, Err(ExtractError::TooLarge)), "{result:?}");
            let (_dir, result) = unpack(kind, &bytes, wanted, 8192);
            result.unwrap();
        }
    }

    #[test]
    fn damaged_archives_are_refused() {
        let wanted = Wanted {
            path: "rustmusic-5.4.0-x86_64-unknown-linux-gnu/rustmusic",
            folder: false,
        };
        for kind in [ArchiveKind::TarGz, ArchiveKind::Zip] {
            let bytes = build(kind, &linux_layout());
            let cut = &bytes[..bytes.len() / 2];
            let (_dir, result) = unpack(kind, cut, wanted, 1 << 20);
            assert!(result.is_err(), "{kind:?}: {result:?}");
            let (_dir, result) = unpack(kind, b"not an archive at all", wanted, 1 << 20);
            assert!(result.is_err(), "{kind:?}: {result:?}");
        }
        // A zip whose compressed data was changed fails its check.
        // (Data that does not compress, so that byte 500 is inside it.)
        let mut seed: u32 = 12345;
        let noise: Vec<u8> = (0..2000)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                (seed >> 16) as u8
            })
            .collect();
        let mut bytes = zip(&[Item::File("top/rustmusic", &noise, 0o755)]);
        bytes[500] ^= 0xff;
        let wanted = Wanted {
            path: "top/rustmusic",
            folder: false,
        };
        let (_dir, result) = unpack(ArchiveKind::Zip, &bytes, wanted, 1 << 20);
        assert!(result.is_err(), "{result:?}");
    }
}
