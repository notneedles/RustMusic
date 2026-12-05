//! The library cache file, which makes the next start instant: the tags read from each file
//! of the music folder, with the file's size and modification time. An entry is only used
//! while both are unchanged (the shared [`TagCache`](rustmusic_core::library::TagCache) checks
//! that). A missing, damaged or old-format file, or one written for another folder, is
//! ignored and rebuilt by the next scan.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use rustmusic_core::library::{CacheEntry, FileInfo};
use serde::{Deserialize, Serialize};

use crate::settings::write_atomically;

/// Written in every cache file, so another file is never taken for one.
const KIND: &str = "rustmusic-library-cache";
/// Changed whenever the layout changes; a file of another version is ignored.
pub const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct CacheFile {
    kind: String,
    version: u32,
    root: String,
    entries: Vec<SavedEntry>,
}

#[derive(Serialize, Deserialize)]
struct SavedEntry {
    path: String,
    size: u64,
    /// Modification time since the Unix epoch.
    modified_secs: u64,
    modified_nanos: u32,
    /// The tags, or why the file could not be read.
    info: Result<FileInfo, String>,
}

impl SavedEntry {
    fn from_entry(entry: &CacheEntry) -> Option<Self> {
        let since_epoch = entry.modified.duration_since(UNIX_EPOCH).ok()?;
        Some(Self {
            // Paths that are not valid Unicode cannot be written as JSON text; they are simply
            // read again on the next start.
            path: entry.path.to_str()?.to_owned(),
            size: entry.size,
            modified_secs: since_epoch.as_secs(),
            modified_nanos: since_epoch.subsec_nanos(),
            info: entry
                .info
                .as_ref()
                .map(|info| FileInfo::clone(info))
                .map_err(String::clone),
        })
    }

    fn into_entry(self) -> Option<CacheEntry> {
        // `Duration::new` would carry nanoseconds into seconds; a damaged value is refused.
        if self.modified_nanos >= 1_000_000_000 {
            return None;
        }
        let modified =
            UNIX_EPOCH.checked_add(Duration::new(self.modified_secs, self.modified_nanos))?;
        Some(CacheEntry {
            path: PathBuf::from(self.path),
            size: self.size,
            modified,
            info: self.info.map(Arc::new),
        })
    }
}

/// The entries saved for `root`, or none when the file is missing, damaged, of another version
/// or written for another folder.
pub fn load(path: &Path, root: &Path) -> Vec<CacheEntry> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                log::warn!("cannot read the library cache {}: {error}", path.display());
            }
            return Vec::new();
        }
    };
    let file: CacheFile = match serde_json::from_slice(&bytes) {
        Ok(file) => file,
        Err(error) => {
            log::warn!(
                "ignoring the damaged library cache {}: {error}",
                path.display()
            );
            return Vec::new();
        }
    };
    if file.kind != KIND || file.version != VERSION {
        log::info!("ignoring a library cache of another format");
        return Vec::new();
    }
    if Path::new(&file.root) != root {
        log::info!("ignoring the library cache of another folder");
        return Vec::new();
    }
    file.entries
        .into_iter()
        .filter_map(SavedEntry::into_entry)
        .filter(|entry| entry.path.starts_with(root))
        .collect()
}

/// Saves the entries of files inside `root`.
pub fn save(path: &Path, root: &Path, entries: &[CacheEntry]) -> io::Result<()> {
    let root_text = root
        .to_str()
        .ok_or_else(|| io::Error::other("the music folder path is not valid Unicode"))?;
    let mut saved: Vec<SavedEntry> = entries
        .iter()
        .filter(|entry| entry.path.starts_with(root))
        .filter_map(SavedEntry::from_entry)
        .collect();
    saved.sort_by(|a, b| a.path.cmp(&b.path));
    let file = CacheFile {
        kind: KIND.to_owned(),
        version: VERSION,
        root: root_text.to_owned(),
        entries: saved,
    };
    let bytes = serde_json::to_vec(&file).map_err(io::Error::other)?;
    write_atomically(path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustmusic_core::library::{TagCache, scan};
    use std::time::SystemTime;

    fn write_wav(path: &Path, title: &str) {
        crate::fixture::write_track(
            path,
            &crate::fixture::TrackSpec {
                title,
                artist: "Artist",
                album: "Album",
                album_artist: None,
                number: 1,
                year: 2020,
                genre: "Test",
                seconds: 1,
                picture: None,
            },
        )
        .unwrap();
    }

    #[test]
    fn saved_entries_are_reused_on_the_next_start() {
        let music = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(music.path()).unwrap();
        write_wav(&root.join("a.wav"), "First");
        write_wav(&root.join("b.wav"), "Second");
        std::fs::write(root.join("broken.mp3"), b"not audio").unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache_file = cache_dir.path().join("library-cache.json");

        let first = TagCache::new(100);
        scan(&root, &first).unwrap();
        assert_eq!(first.parse_count(), 3);
        save(&cache_file, &root, &first.entries()).unwrap();

        let loaded = load(&cache_file, &root);
        assert_eq!(loaded.len(), 3);
        assert!(
            loaded.iter().any(|entry| entry.info.is_err()),
            "failures are kept"
        );
        let second = TagCache::new(100);
        second.insert_entries(loaded);
        let files = scan(&root, &second).unwrap();
        assert_eq!(second.parse_count(), 0, "nothing was read again");
        let titles: Vec<_> = files
            .iter()
            .filter_map(|file| file.info.as_ref().ok())
            .filter_map(|info| info.title.clone())
            .collect();
        assert_eq!(titles, ["First", "Second"]);
    }

    #[test]
    fn a_changed_file_is_read_again() {
        let music = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(music.path()).unwrap();
        let song = root.join("a.wav");
        write_wav(&song, "Old");
        let cache_file = music.path().join("cache/library-cache.json");
        let first = TagCache::new(100);
        scan(&root, &first).unwrap();
        save(&cache_file, &root, &first.entries()).unwrap();

        write_wav(&song, "A new and much longer title");
        let second = TagCache::new(100);
        second.insert_entries(load(&cache_file, &root));
        let files = scan(&root, &second).unwrap();
        assert_eq!(second.parse_count(), 1);
        assert_eq!(
            files[0].info.as_ref().unwrap().title.as_deref(),
            Some("A new and much longer title")
        );
    }

    #[test]
    fn damaged_old_or_foreign_files_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        let cache_file = root.join("library-cache.json");
        assert!(load(&cache_file, &root).is_empty(), "missing");

        for damaged in [
            "{ not json".to_owned(),
            String::new(),
            "[]".to_owned(),
            format!(
                r#"{{"kind":"{KIND}","version":999,"root":"{}","entries":[]}}"#,
                root.display()
            ),
            r#"{"kind":"something-else","version":1,"root":"/","entries":[]}"#.to_owned(),
        ] {
            std::fs::write(&cache_file, damaged.as_bytes()).unwrap();
            assert!(load(&cache_file, &root).is_empty(), "{damaged}");
        }

        let entry = CacheEntry {
            path: root.join("a.wav"),
            size: 1,
            modified: SystemTime::now(),
            info: Ok(Arc::new(FileInfo::default())),
        };
        save(&cache_file, &root, std::slice::from_ref(&entry)).unwrap();
        assert_eq!(load(&cache_file, &root), [entry]);
        assert!(
            load(&cache_file, &root.join("other")).is_empty(),
            "written for another folder"
        );
    }

    #[test]
    fn entries_outside_the_folder_are_not_saved() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("music");
        let inside = CacheEntry {
            path: root.join("a.wav"),
            size: 1,
            modified: UNIX_EPOCH + Duration::from_secs(1_000_000),
            info: Err("bad".to_owned()),
        };
        let outside = CacheEntry {
            path: dir.path().join("elsewhere.wav"),
            ..inside.clone()
        };
        let cache_file = dir.path().join("cache.json");
        save(&cache_file, &root, &[inside.clone(), outside]).unwrap();
        assert_eq!(load(&cache_file, &root), [inside]);
    }
}
