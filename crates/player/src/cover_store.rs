//! Covers found online, kept on disk so that the next start does not ask MusicBrainz again.
//!
//! Each album (by its artist and name, compared without case) has a file in the `covers`
//! folder of the app's cache folder: `<id>.img` holds the downloaded image, `<id>.none`
//! remembers that the services have no cover, and is trusted for [`NOT_FOUND_FOR`]. The folder
//! is kept under [`MAX_BYTES`] by deleting the files used least recently. A damaged or
//! unreadable file is ignored (and removed). Network failures are never written down.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rustmusic_core::covers::sniff_image_type;
use rustmusic_core::text::{cache_key, stable_id};

use crate::settings::write_atomically;

/// Most bytes kept in the folder.
pub const MAX_BYTES: u64 = 200 * 1024 * 1024;
/// How long a "no cover" answer is trusted.
pub const NOT_FOUND_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// What the folder knows about an album's cover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stored {
    /// The image bytes (a recognised image format).
    Image(Vec<u8>),
    /// The services answered that there is no cover, less than [`NOT_FOUND_FOR`] ago.
    NotFound,
    /// Nothing usable: ask the services.
    Unknown,
}

/// The folder of downloaded covers.
#[derive(Debug, Clone)]
pub struct CoverStore {
    folder: PathBuf,
    max_bytes: u64,
    not_found_for: Duration,
}

impl CoverStore {
    pub fn new(folder: PathBuf) -> Self {
        Self::with_limits(folder, MAX_BYTES, NOT_FOUND_FOR)
    }

    pub fn with_limits(folder: PathBuf, max_bytes: u64, not_found_for: Duration) -> Self {
        Self {
            folder,
            max_bytes,
            not_found_for,
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn path(&self, artist: &str, album: &str, extension: &str) -> PathBuf {
        let id = stable_id(&cache_key(&[artist, album]));
        self.folder.join(format!("{id}.{extension}"))
    }

    /// What is known about the cover of `album` by `artist`.
    pub fn lookup(&self, artist: &str, album: &str) -> Stored {
        let image = self.path(artist, album, "img");
        if let Ok(bytes) = fs::read(&image) {
            if sniff_image_type(&bytes).is_some() {
                touch(&image);
                return Stored::Image(bytes);
            }
            log::debug!("removing the damaged cover {}", image.display());
            let _ = fs::remove_file(&image);
        }
        let none = self.path(artist, album, "none");
        if let Ok(metadata) = fs::metadata(&none) {
            let fresh = metadata
                .modified()
                .ok()
                .and_then(|modified| SystemTime::now().duration_since(modified).ok())
                .is_some_and(|age| age < self.not_found_for);
            if fresh {
                return Stored::NotFound;
            }
            let _ = fs::remove_file(&none);
        }
        Stored::Unknown
    }

    /// Keeps a downloaded image.
    pub fn store_image(&self, artist: &str, album: &str, bytes: &[u8]) {
        if sniff_image_type(bytes).is_none() {
            return;
        }
        let path = self.path(artist, album, "img");
        if let Err(error) = write_atomically(&path, bytes) {
            log::warn!("cannot keep the cover {}: {error}", path.display());
            return;
        }
        let _ = fs::remove_file(self.path(artist, album, "none"));
        self.trim();
    }

    /// Remembers that the services have no cover for this album.
    pub fn store_not_found(&self, artist: &str, album: &str) {
        let path = self.path(artist, album, "none");
        if let Err(error) = write_atomically(&path, b"") {
            log::warn!("cannot write {}: {error}", path.display());
        }
    }

    /// Deletes the least recently used files until the folder holds at most the limit.
    pub fn trim(&self) {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return;
        };
        let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let metadata = entry.metadata().ok()?;
                metadata.is_file().then(|| {
                    let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                    (modified, metadata.len(), entry.path())
                })
            })
            .collect();
        let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
        if total <= self.max_bytes {
            return;
        }
        files.sort();
        for (_, size, path) in files {
            if total <= self.max_bytes {
                break;
            }
            if fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(size);
            }
        }
    }
}

/// Marks a file as just used, so that trimming keeps it.
fn touch(path: &Path) {
    if let Ok(file) = fs::OpenOptions::new().write(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageFormat;

    fn png(seed: f32) -> Vec<u8> {
        crate::fixture::cover_bytes(seed, 0, 32, ImageFormat::Png).unwrap()
    }

    fn age(path: &Path, by: Duration) {
        let file = fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_modified(SystemTime::now() - by).unwrap();
    }

    #[test]
    fn images_and_missing_covers_are_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let store = CoverStore::new(dir.path().join("covers"));
        assert_eq!(store.lookup("Band", "Album"), Stored::Unknown);
        let bytes = png(10.0);
        store.store_image("Band", "Album", &bytes);
        assert_eq!(
            store.lookup("band", "  ALBUM"),
            Stored::Image(bytes),
            "compared without case"
        );
        store.store_not_found("Other", "Record");
        assert_eq!(store.lookup("Other", "Record"), Stored::NotFound);
        store.store_image("Other", "Record", &png(20.0));
        assert!(matches!(store.lookup("Other", "Record"), Stored::Image(_)));
        assert!(!store.path("Other", "Record", "none").exists());
    }

    #[test]
    fn a_missing_cover_is_asked_again_after_thirty_days() {
        let dir = tempfile::tempdir().unwrap();
        let store = CoverStore::new(dir.path().to_path_buf());
        store.store_not_found("Band", "Album");
        age(
            &store.path("Band", "Album", "none"),
            Duration::from_secs(29 * 24 * 3600),
        );
        assert_eq!(store.lookup("Band", "Album"), Stored::NotFound);
        age(
            &store.path("Band", "Album", "none"),
            Duration::from_secs(31 * 24 * 3600),
        );
        assert_eq!(store.lookup("Band", "Album"), Stored::Unknown);
        assert!(!store.path("Band", "Album", "none").exists());
    }

    #[test]
    fn damaged_files_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let store = CoverStore::new(dir.path().to_path_buf());
        fs::write(
            store.path("Band", "Album", "img"),
            b"<html>not an image</html>",
        )
        .unwrap();
        assert_eq!(store.lookup("Band", "Album"), Stored::Unknown);
        store.store_image("Band", "Album", b"not an image either");
        assert_eq!(
            store.lookup("Band", "Album"),
            Stored::Unknown,
            "only images are kept"
        );
        let missing = CoverStore::new(dir.path().join("no/such/folder"));
        assert_eq!(missing.lookup("Band", "Album"), Stored::Unknown);
        missing.trim();
    }

    #[test]
    fn the_folder_is_trimmed_oldest_first() {
        let dir = tempfile::tempdir().unwrap();
        let one = png(1.0);
        let limit = one.len() as u64 * 2 + 10;
        let store = CoverStore::with_limits(dir.path().to_path_buf(), limit, NOT_FOUND_FOR);
        store.store_image("A", "1", &one);
        age(&store.path("A", "1", "img"), Duration::from_secs(300));
        store.store_image("B", "2", &png(1.0));
        age(&store.path("B", "2", "img"), Duration::from_secs(200));
        // Reading A makes it the most recently used.
        assert!(matches!(store.lookup("A", "1"), Stored::Image(_)));
        store.store_image("C", "3", &png(1.0));
        assert!(matches!(store.lookup("A", "1"), Stored::Image(_)));
        assert_eq!(
            store.lookup("B", "2"),
            Stored::Unknown,
            "the oldest was deleted"
        );
        assert!(matches!(store.lookup("C", "3"), Stored::Image(_)));
    }
}
