//! Resolving the requested folder, walking it and reading audio tags.
//!
//! Everything here is blocking filesystem work; callers run it on a blocking thread.

use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use lofty::config::ParseOptions;
use lofty::prelude::{Accessor, TaggedFileExt};
use lofty::probe::Probe;

use crate::error::AppError;

/// File extensions (lower case) whose tags can be read. Each one is a format the `lofty` crate
/// reads: MPEG audio, FLAC, WAV, AIFF, MP4/M4A, AAC (ADTS), Ogg Vorbis, Opus, Speex, Monkey's
/// Audio, WavPack and Musepack. WMA is not supported.
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "aac", "aif", "aiff", "ape", "flac", "m4a", "mp3", "mpc", "ogg", "opus", "spx", "wav", "wv",
];

/// Whether the file's extension is one of [`SUPPORTED_EXTENSIONS`] (case-insensitive).
pub fn is_supported_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            SUPPORTED_EXTENSIONS
                .iter()
                .any(|supported| ext.eq_ignore_ascii_case(supported))
        })
}

/// Tags read from one file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileTags {
    pub artist: Option<String>,
    pub title: Option<String>,
}

/// A supported audio file found by the scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFile {
    pub path: PathBuf,
    /// The tags, or `None` when the file could not be parsed.
    pub tags: Option<FileTags>,
}

impl AudioFile {
    /// The path as a string for JSON output.
    pub fn display_path(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }

    /// The title tag, or the file name without its extension.
    pub fn title(&self) -> String {
        self.tags
            .as_ref()
            .and_then(|tags| tags.title.clone())
            .unwrap_or_else(|| file_stem(&self.path))
    }

    /// The artist tag, if any.
    pub fn artist(&self) -> Option<String> {
        self.tags.as_ref().and_then(|tags| tags.artist.clone())
    }
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Resolves a path without touching the filesystem: removes `.` and applies `..`.
pub fn lexical_normalize(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match result.components().next_back() {
                Some(Component::Normal(_)) => {
                    result.pop();
                }
                // `..` at the root stays at the root.
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => result.push(component),
            },
            other => result.push(other),
        }
    }
    result
}

/// Whether `path` is `root` or lies inside it. Both must be in the same form (canonical or
/// lexically normalised absolute paths).
pub fn is_inside(path: &Path, root: &Path) -> bool {
    path.starts_with(root)
}

/// Turns the `path` query parameter into the canonical folder to scan.
///
/// Canonicalisation uses [`dunce::canonicalize`]: on Windows it gives the usual `C:\Music` form
/// instead of the verbatim `\\?\C:\Music` form, like the library root from the configuration.
///
/// A relative path is taken relative to the library root when one is set. With a library root,
/// a path outside it is refused (403) even when it does not exist, so the answer does not reveal
/// which folders exist elsewhere.
pub fn resolve_folder(raw: &str, library_root: Option<&Path>) -> Result<PathBuf, AppError> {
    if raw.trim().is_empty() {
        return Err(AppError::bad_request("missing parameter: path"));
    }
    if raw.contains('\0') {
        return Err(AppError::bad_request("invalid parameter: path"));
    }
    let requested = Path::new(raw);
    let candidate = match library_root {
        Some(root) if requested.is_relative() => root.join(requested),
        _ => requested.to_path_buf(),
    };
    let outside = AppError::forbidden("path is outside the library root");

    match dunce::canonicalize(&candidate) {
        Ok(canonical) => {
            if library_root.is_some_and(|root| !is_inside(&canonical, root)) {
                return Err(outside);
            }
            if canonical.is_dir() {
                Ok(canonical)
            } else {
                Err(AppError::bad_request("path is not a folder"))
            }
        }
        Err(error) => {
            if let Some(root) = library_root
                && !is_inside(&lexical_normalize(&candidate), root)
            {
                return Err(outside);
            }
            if error.kind() == ErrorKind::NotFound {
                Err(AppError::not_found("folder not found"))
            } else {
                log::error!("cannot resolve {}: {error}", candidate.display());
                Err(AppError::Internal)
            }
        }
    }
}

/// Walks `root` recursively and returns the supported audio files with their tags, ordered by
/// path. Other files are skipped. Symbolic links are not followed, so the scan cannot leave the
/// folder or loop. Unreadable sub-folders are skipped with a warning; an unreadable `root` is an
/// error.
pub fn scan(root: &Path) -> Result<Vec<AudioFile>, AppError> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    let mut first = true;

    while let Some(dir) = pending.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if first => {
                log::error!("cannot read folder {}: {error}", dir.display());
                return Err(AppError::Internal);
            }
            Err(error) => {
                log::warn!("skipping folder {}: {error}", dir.display());
                continue;
            }
        };
        first = false;

        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    log::warn!("skipping an entry of {}: {error}", dir.display());
                    continue;
                }
            };
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else {
                log::warn!("skipping {}: unknown file type", path.display());
                continue;
            };
            if file_type.is_dir() {
                pending.push(path);
            } else if file_type.is_file() && is_supported_audio(&path) {
                let tags = read_tags(&path);
                files.push(AudioFile { path, tags });
            } else {
                log::debug!("skipping {}", path.display());
            }
        }
    }

    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

fn non_empty(value: Option<std::borrow::Cow<'_, str>>) -> Option<String> {
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

/// Reads the artist and title tags. Returns `None` when the file cannot be parsed, and empty
/// tags when it has none.
pub fn read_tags(path: &Path) -> Option<FileTags> {
    // Reading the audio properties too makes the parser reject files that only carry an audio
    // extension.
    let options = ParseOptions::new().read_cover_art(false);
    let tagged = match Probe::open(path).and_then(|probe| probe.options(options).read()) {
        Ok(tagged) => tagged,
        Err(error) => {
            log::debug!("cannot read tags of {}: {error}", path.display());
            return None;
        }
    };
    let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) else {
        return Some(FileTags::default());
    };
    Some(FileTags {
        artist: non_empty(tag.artist()),
        title: non_empty(tag.title()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_extensions_are_known_to_lofty() {
        for ext in SUPPORTED_EXTENSIONS {
            assert!(
                lofty::file::FileType::from_ext(ext).is_some(),
                "{ext} is not a lofty format"
            );
            assert_eq!(*ext, ext.to_lowercase());
        }
    }

    #[test]
    fn audio_files_are_recognised_by_extension() {
        assert!(is_supported_audio(Path::new("/m/song.mp3")));
        assert!(is_supported_audio(Path::new("/m/song.FLAC")));
        assert!(is_supported_audio(Path::new("song.Opus")));
        assert!(!is_supported_audio(Path::new("/m/song.wma")));
        assert!(!is_supported_audio(Path::new("/m/cover.jpg")));
        assert!(!is_supported_audio(Path::new("/m/mp3")));
    }

    #[test]
    fn title_falls_back_to_the_file_name() {
        let file = AudioFile {
            path: PathBuf::from("/m/My Song.final.mp3"),
            tags: None,
        };
        assert_eq!(file.title(), "My Song.final");
        assert_eq!(file.artist(), None);
        let tagged = AudioFile {
            path: PathBuf::from("/m/x.mp3"),
            tags: Some(FileTags {
                artist: Some("A".into()),
                title: Some("T".into()),
            }),
        };
        assert_eq!(tagged.title(), "T");
        assert_eq!(tagged.artist().as_deref(), Some("A"));
    }

    #[test]
    fn lexical_normalize_applies_dot_dot() {
        assert_eq!(
            lexical_normalize(Path::new("/music/./a/../b")),
            PathBuf::from("/music/b")
        );
        assert_eq!(
            lexical_normalize(Path::new("/music/../../etc")),
            PathBuf::from("/etc")
        );
    }

    #[test]
    fn inside_check_compares_components() {
        assert!(is_inside(Path::new("/music"), Path::new("/music")));
        assert!(is_inside(Path::new("/music/a"), Path::new("/music")));
        assert!(!is_inside(Path::new("/musicx"), Path::new("/music")));
        assert!(!is_inside(Path::new("/etc"), Path::new("/music")));
    }

    #[test]
    fn resolve_folder_checks_the_library_root() {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join("library");
        let inside = root.join("album");
        let outside = base.path().join("other");
        fs::create_dir_all(&inside).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(root.join("file.mp3"), b"x").unwrap();
        let root = dunce::canonicalize(&root).unwrap();

        let resolved = resolve_folder(inside.to_str().unwrap(), Some(&root)).unwrap();
        assert_eq!(resolved, root.join("album"));
        assert_eq!(
            resolve_folder("album", Some(&root)).unwrap(),
            root.join("album")
        );
        assert_eq!(resolve_folder(".", Some(&root)).unwrap(), root);

        let forbidden = AppError::forbidden("path is outside the library root");
        assert_eq!(
            resolve_folder(outside.to_str().unwrap(), Some(&root)),
            Err(forbidden.clone())
        );
        assert_eq!(
            resolve_folder("../other", Some(&root)),
            Err(forbidden.clone())
        );
        assert_eq!(
            resolve_folder("../missing", Some(&root)),
            Err(forbidden.clone())
        );
        assert_eq!(
            resolve_folder("/definitely/not/here", Some(&root)),
            Err(forbidden)
        );

        assert_eq!(
            resolve_folder("missing", Some(&root)),
            Err(AppError::not_found("folder not found"))
        );
        assert_eq!(
            resolve_folder("file.mp3", Some(&root)),
            Err(AppError::bad_request("path is not a folder"))
        );
        assert_eq!(
            resolve_folder("  ", Some(&root)),
            Err(AppError::bad_request("missing parameter: path"))
        );
        assert_eq!(
            resolve_folder(outside.to_str().unwrap(), None).unwrap(),
            dunce::canonicalize(&outside).unwrap()
        );
        for path in [
            resolved,
            resolve_folder(outside.to_str().unwrap(), None).unwrap(),
        ] {
            assert!(
                !path.to_string_lossy().starts_with(r"\\?\"),
                "{}",
                path.display()
            );
        }
    }

    #[test]
    fn scan_skips_other_files_and_sorts_by_path() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("b/c")).unwrap();
        fs::write(dir.path().join("b/c/z.mp3"), b"not audio").unwrap();
        fs::write(dir.path().join("a.flac"), b"not audio").unwrap();
        fs::write(dir.path().join("notes.txt"), b"text").unwrap();

        let files = scan(dir.path()).unwrap();
        let names: Vec<_> = files
            .iter()
            .map(|f| f.path.strip_prefix(dir.path()).unwrap().to_owned())
            .collect();
        assert_eq!(names, [PathBuf::from("a.flac"), PathBuf::from("b/c/z.mp3")]);
        assert!(files.iter().all(|f| f.tags.is_none()));
    }
}
