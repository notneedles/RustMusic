//! The web address of each album's cover for Discord, remembered in the cache folder so that
//! each album is asked about once: the Cover Art Archive's address, or "none" (which is asked
//! again after 30 days).

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::settings::write_atomically;

/// Name of the file, in the cache folder.
pub const FILE: &str = "discord-covers.json";
/// How long "this album has no cover" is believed.
pub const NONE_EXPIRES: u64 = 30 * 24 * 60 * 60;
/// How long to wait before asking again about an album whose question got no answer (the
/// services could not be reached).
const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);
/// Most albums remembered.
const MAX_ENTRIES: usize = 10_000;

/// What is known about one album.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Known {
    Address(String),
    None,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    /// The address, or `None` when the album has no cover there.
    address: Option<String>,
    /// When it was learnt (Unix time in seconds).
    checked: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    albums: HashMap<String, Entry>,
}

/// The remembered addresses, and the questions waiting for an answer.
#[derive(Debug, Default)]
pub struct CoverAddresses {
    file: Option<PathBuf>,
    albums: HashMap<String, Entry>,
    asked: HashMap<String, Instant>,
}

/// The key of an album.
pub fn key(artist: &str, album: &str) -> String {
    format!(
        "{}\u{1f}{}",
        artist.trim().to_lowercase(),
        album.trim().to_lowercase()
    )
}

impl CoverAddresses {
    /// Reads `file` (nothing is kept without one). A missing or damaged file starts empty.
    pub fn load(file: Option<PathBuf>) -> Self {
        let albums = file
            .as_deref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<Saved>(&bytes).ok())
            .map(|saved| saved.albums)
            .unwrap_or_default();
        Self {
            file,
            albums,
            asked: HashMap::new(),
        }
    }

    /// What is known about the album `key` at `now` (Unix time in seconds).
    pub fn get(&self, key: &str, now: u64) -> Known {
        match self.albums.get(key) {
            Some(Entry {
                address: Some(address),
                ..
            }) => Known::Address(address.clone()),
            Some(Entry {
                address: None,
                checked,
            }) if now.saturating_sub(*checked) < NONE_EXPIRES => Known::None,
            _ => Known::Unknown,
        }
    }

    /// Whether to ask about the album `key` now: not while an earlier question waits for its
    /// answer (or, when it got none, for a while).
    pub fn should_ask(&mut self, key: &str, now: Instant) -> bool {
        if self
            .asked
            .get(key)
            .is_some_and(|asked| now.duration_since(*asked) < RETRY_AFTER)
        {
            return false;
        }
        self.asked.insert(key.to_owned(), now);
        true
    }

    /// The answer about `key`: `Ok` is remembered (and saved), `Err` (no answer) is not.
    pub fn record(&mut self, key: &str, answer: Result<Option<String>, ()>, now: u64) {
        let Ok(address) = answer else {
            return;
        };
        self.asked.remove(key);
        if self.albums.len() >= MAX_ENTRIES && !self.albums.contains_key(key) {
            // The oldest answers go first.
            let mut by_age: Vec<(u64, String)> = self
                .albums
                .iter()
                .map(|(key, entry)| (entry.checked, key.clone()))
                .collect();
            by_age.sort_unstable();
            for (_, old) in by_age.into_iter().take(MAX_ENTRIES / 10) {
                self.albums.remove(&old);
            }
        }
        self.albums.insert(
            key.to_owned(),
            Entry {
                address,
                checked: now,
            },
        );
        self.save();
    }

    fn save(&self) {
        let Some(path) = &self.file else {
            return;
        };
        let saved = Saved {
            albums: self.albums.clone(),
        };
        match serde_json::to_vec(&saved) {
            Ok(bytes) => {
                if let Err(error) = write_atomically(path, &bytes) {
                    log::debug!("cannot save {}: {error}", path.display());
                }
            }
            Err(error) => log::debug!("cannot write the Discord covers: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;

    #[test]
    fn answers_are_remembered_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        let mut covers = CoverAddresses::load(Some(file.clone()));
        let album = key(" Aurora Fields", "Northern LIGHTS ");
        assert_eq!(album, key("aurora fields", "northern lights"));
        assert_eq!(covers.get(&album, NOW), Known::Unknown);
        covers.record(&album, Ok(Some("https://x/front-500".to_owned())), NOW);
        assert_eq!(
            covers.get(&album, NOW),
            Known::Address("https://x/front-500".to_owned())
        );
        let other = key("Lena Marlowe", "Paper Boats");
        covers.record(&other, Ok(None), NOW);
        assert_eq!(covers.get(&other, NOW), Known::None);

        // Read back at the next start.
        let again = CoverAddresses::load(Some(file));
        assert_eq!(
            again.get(&album, NOW + 400 * 86_400),
            Known::Address("https://x/front-500".to_owned()),
            "an address does not expire"
        );
        assert_eq!(again.get(&other, NOW + 29 * 86_400), Known::None);
        assert_eq!(
            again.get(&other, NOW + 31 * 86_400),
            Known::Unknown,
            "\"none\" expires after 30 days"
        );
    }

    #[test]
    fn a_question_is_asked_once_and_no_answer_is_not_remembered() {
        let mut covers = CoverAddresses::load(None);
        let album = key("A", "B");
        let t = Instant::now();
        assert!(covers.should_ask(&album, t));
        assert!(!covers.should_ask(&album, t + Duration::from_secs(5)));
        covers.record(&album, Err(()), NOW);
        assert_eq!(covers.get(&album, NOW), Known::Unknown);
        assert!(!covers.should_ask(&album, t + Duration::from_secs(60)));
        assert!(covers.should_ask(&album, t + Duration::from_secs(11 * 60)));
    }

    #[test]
    fn a_damaged_file_starts_empty() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        std::fs::write(&file, b"{ not json").unwrap();
        let covers = CoverAddresses::load(Some(file));
        assert_eq!(covers.get(&key("A", "B"), NOW), Known::Unknown);
    }
}
