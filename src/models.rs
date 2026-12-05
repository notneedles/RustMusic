//! Objects answered to clients as JSON (`snake_case` field names).

use serde::Serialize;

/// One audio file with its tags and audio properties.
///
/// Tag fields are `null` when the tag is missing; `title` falls back to the file name without
/// its extension. Audio properties are `null` when the file does not say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Track {
    pub id: String,
    pub path: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub duration_ms: Option<u64>,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate_hz: Option<u32>,
    pub channels: Option<u8>,
    /// Lower-case file extension, such as `flac`.
    pub format: String,
    pub size_bytes: u64,
    /// Relative address of `GET /stream` for this file.
    pub stream_url: String,
    /// Relative address of `GET /cover` for this file.
    pub cover_url: String,
    /// Relative address of `GET /lookup` for this file.
    pub lookup_url: String,
}

/// An album: tracks sharing an album name and album artist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Album {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub year: Option<u32>,
    pub track_count: usize,
    pub duration_ms: u64,
    pub cover_url: String,
    pub tracks: Vec<Track>,
}

/// An artist: a track artist or album artist name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub track_count: usize,
    pub album_count: usize,
    pub albums: Vec<Album>,
    pub loose_tracks: Vec<Track>,
}

/// An audio file that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    pub path: String,
    pub reason: String,
}

/// Details of a track found on MusicBrainz, answered by `GET /lookup`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrackDetails {
    /// Always `musicbrainz`.
    pub source: String,
    pub recording_id: String,
    pub title: String,
    pub length_ms: Option<u64>,
    pub artists: Vec<CreditedArtist>,
    pub first_release_date: Option<String>,
    pub releases: Vec<ReleaseSummary>,
    /// Address of the recording's page on musicbrainz.org.
    pub url: String,
}

/// An artist credited on a MusicBrainz recording.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CreditedArtist {
    pub id: String,
    pub name: String,
}

/// A MusicBrainz release that contains the recording.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReleaseSummary {
    pub id: String,
    pub title: String,
    pub date: Option<String>,
    pub country: Option<String>,
    pub release_group_id: Option<String>,
    pub release_group_type: Option<String>,
}
