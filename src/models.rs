//! Spotify objects as returned by the Web API, plus the local fields added by the scan.
//!
//! Every Spotify field is optional on input: Spotify has removed several fields since 2023
//! (`available_markets`, `popularity`, `linked_from` for development-mode apps) and documents
//! others as nullable (`preview_url`, image `height` and `width`). Missing or `null` values
//! fall back to an empty default, so a change on Spotify's side does not break the scan. The
//! JSON names written to clients stay the ones this API has always used.

use serde::{Deserialize, Deserializer, Serialize};

/// Deserializes `null` as the type's default value.
fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// Answer of `GET /search?type=track`.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchResponse {
    #[serde(default, deserialize_with = "null_as_default")]
    pub tracks: Tracks,
}

/// Paging object holding tracks.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tracks {
    #[serde(default, deserialize_with = "null_as_default")]
    pub href: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub limit: i64,
    #[serde(default)]
    pub next: Option<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub offset: i64,
    #[serde(default)]
    pub previous: Option<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub total: i64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub items: Vec<Item>,
}

/// A track. `artist` and `path` are local: the artist tag and the file path.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    #[serde(skip_deserializing)]
    pub artist: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub album: Album,
    #[serde(default, deserialize_with = "null_as_default")]
    pub artists: Vec<Artist>,
    /// Deprecated by Spotify and no longer sent to development-mode apps.
    #[serde(default, deserialize_with = "null_as_default")]
    pub available_markets: Vec<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub disc_number: i64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub duration_ms: i64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub explicit: bool,
    #[serde(default, deserialize_with = "null_as_default")]
    pub external_ids: ExternalIds,
    #[serde(default, deserialize_with = "null_as_default")]
    pub external_urls: ExternalUrls,
    #[serde(default, deserialize_with = "null_as_default")]
    pub href: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub id: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub name: String,
    /// Deprecated by Spotify and no longer sent to development-mode apps; `null` when absent.
    #[serde(default)]
    pub popularity: Option<i64>,
    /// Deprecated and nullable.
    #[serde(default)]
    pub preview_url: Option<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub track_number: i64,
    #[serde(rename = "type", default, deserialize_with = "null_as_default")]
    pub type_field: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub uri: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub is_local: bool,
    #[serde(skip_deserializing)]
    pub path: String,
}

/// An album. `artist` is local (the artist tag of its first scanned track) and `items` holds
/// the scanned tracks of the album; neither is read from Spotify.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Album {
    #[serde(skip_deserializing)]
    pub artist: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub album_type: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub total_tracks: i64,
    /// Deprecated by Spotify and no longer sent to development-mode apps.
    #[serde(default, deserialize_with = "null_as_default")]
    pub available_markets: Vec<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub external_urls: ExternalUrls,
    #[serde(default, deserialize_with = "null_as_default")]
    pub href: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub id: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub images: Vec<Image>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub release_date: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub release_date_precision: String,
    #[serde(rename = "type", default, deserialize_with = "null_as_default")]
    pub type_field: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub uri: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub artists: Vec<Artist>,
    #[serde(skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Item>,
}

/// A cover image. Spotify documents `height` and `width` as nullable.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Image {
    #[serde(default, deserialize_with = "null_as_default")]
    pub url: String,
    #[serde(default)]
    pub height: Option<i64>,
    #[serde(default)]
    pub width: Option<i64>,
}

/// An artist. `albums` is local: the albums the artist has a scanned track on.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Artist {
    #[serde(default, deserialize_with = "null_as_default")]
    pub external_urls: ExternalUrls,
    #[serde(default, deserialize_with = "null_as_default")]
    pub href: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub id: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub name: String,
    #[serde(rename = "type", default, deserialize_with = "null_as_default")]
    pub type_field: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub uri: String,
    #[serde(skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub albums: Vec<Album>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalIds {
    #[serde(default)]
    pub isrc: Option<String>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalUrls {
    #[serde(default, deserialize_with = "null_as_default")]
    pub spotify: String,
}

/// A scanned file that could not be matched to a Spotify track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unmatched {
    pub path: String,
    pub artist: Option<String>,
    pub title: String,
    pub reason: String,
}

/// Error object sent by the Spotify Web API: `{"error": {"status": 400, "message": "…"}}`.
#[derive(Debug, Deserialize)]
pub struct SpotifyErrorBody {
    pub error: SpotifyErrorDetail,
}

#[derive(Debug, Deserialize)]
pub struct SpotifyErrorDetail {
    #[serde(default)]
    pub message: String,
}

/// Answer of the client-credentials token request.
#[derive(Debug, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    #[serde(default)]
    pub expires_in: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_track_without_deprecated_fields_deserialises() {
        let value = json!({
            "tracks": {
                "href": "https://api.spotify.com/v1/search?q=x",
                "limit": 5, "offset": 0, "total": 1, "next": null, "previous": null,
                "items": [{
                    "album": {
                        "album_type": "album", "total_tracks": 14,
                        "external_urls": { "spotify": "https://open.spotify.com/album/a1" },
                        "href": "h", "id": "a1", "name": "Discovery",
                        "images": [{ "url": "https://i.scdn.co/image/x", "height": null, "width": null }],
                        "release_date": "2001", "release_date_precision": "year",
                        "type": "album", "uri": "spotify:album:a1",
                        "artists": [{ "id": "ar1", "name": "Daft Punk", "type": "artist" }]
                    },
                    "artists": [{ "id": "ar1", "name": "Daft Punk" }],
                    "disc_number": 1, "duration_ms": 320000, "explicit": false,
                    "external_ids": { "isrc": "GBDUW0000053" },
                    "external_urls": { "spotify": "https://open.spotify.com/track/t1" },
                    "href": "h", "id": "t1", "name": "One More Time",
                    "preview_url": null, "track_number": 1, "type": "track",
                    "uri": "spotify:track:t1", "is_local": false
                }]
            }
        });
        let parsed: SearchResponse = serde_json::from_value(value).unwrap();
        let track = &parsed.tracks.items[0];
        assert_eq!(track.name, "One More Time");
        assert_eq!(track.popularity, None);
        assert!(track.available_markets.is_empty());
        assert_eq!(track.album.images[0].height, None);
        assert_eq!(track.album.artists[0].name, "Daft Punk");
    }

    #[test]
    fn nulls_and_missing_objects_fall_back_to_defaults() {
        let parsed: SearchResponse = serde_json::from_value(json!({
            "tracks": { "items": [{ "name": null, "album": null, "artists": null, "external_ids": {} }] }
        }))
        .unwrap();
        assert_eq!(parsed.tracks.items[0], Item::default());
        let empty: SearchResponse = serde_json::from_value(json!({})).unwrap();
        assert!(empty.tracks.items.is_empty());
    }

    #[test]
    fn local_fields_are_not_read_from_spotify() {
        let item: Item =
            serde_json::from_value(json!({ "path": "/etc/passwd", "artist": "x" })).unwrap();
        assert!(item.path.is_empty());
        assert!(item.artist.is_empty());
    }

    #[test]
    fn serialised_names_are_unchanged() {
        let value = serde_json::to_value(Item::default()).unwrap();
        let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "album",
                "artist",
                "artists",
                "available_markets",
                "disc_number",
                "duration_ms",
                "explicit",
                "external_ids",
                "external_urls",
                "href",
                "id",
                "is_local",
                "name",
                "path",
                "popularity",
                "preview_url",
                "track_number",
                "type",
                "uri"
            ]
        );
    }
}
