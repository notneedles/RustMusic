//! Grouping matched tracks into albums and artists.
//!
//! * `tracks`: every matched file, ordered by path.
//! * `albums`: each album once, ordered by name then id; `items` holds every scanned track of
//!   the album, ordered by disc, track number, then path.
//! * `artists`: each track artist once, ordered by name then id; `albums` holds the albums the
//!   artist has a scanned track on, in album order.
//!
//! Nesting stops there: a track inside `album.items` has an album without items, and the
//! artists listed inside tracks and albums carry no albums.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

use crate::models::{Album, Artist, Item};

/// Tracks, albums and artists built from the matched tracks.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Grouped {
    pub tracks: Vec<Item>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
}

/// Identity of an album: its Spotify id, or its name when the id is missing.
fn album_key(album: &Album) -> String {
    if album.id.is_empty() {
        format!("name:{}", album.name.to_lowercase())
    } else {
        format!("id:{}", album.id)
    }
}

/// Identity of an artist: its Spotify id, or its name when the id is missing.
fn artist_key(artist: &Artist) -> String {
    if artist.id.is_empty() {
        format!("name:{}", artist.name.to_lowercase())
    } else {
        format!("id:{}", artist.id)
    }
}

fn by_name_then_id(a_name: &str, a_id: &str, b_name: &str, b_id: &str) -> Ordering {
    a_name
        .to_lowercase()
        .cmp(&b_name.to_lowercase())
        .then_with(|| a_name.cmp(b_name))
        .then_with(|| a_id.cmp(b_id))
}

/// Removes the local nesting from a track so it can be embedded anywhere.
fn flat_track(mut track: Item) -> Item {
    track.album.items.clear();
    for artist in &mut track.artists {
        artist.albums.clear();
    }
    for artist in &mut track.album.artists {
        artist.albums.clear();
    }
    track
}

/// Groups matched tracks into albums and artists. The result is deterministic.
pub fn group(tracks: Vec<Item>) -> Grouped {
    let mut tracks: Vec<Item> = tracks
        .into_iter()
        .map(|mut track| {
            track.album.artist.clone_from(&track.artist);
            flat_track(track)
        })
        .collect();
    tracks.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.id.cmp(&b.id)));

    // Albums, each with all of its scanned tracks.
    let mut albums: Vec<Album> = Vec::new();
    let mut album_index: HashMap<String, usize> = HashMap::new();
    for track in &tracks {
        let key = album_key(&track.album);
        let index = *album_index.entry(key).or_insert_with(|| {
            albums.push(track.album.clone());
            albums.len() - 1
        });
        if let Some(album) = albums.get_mut(index) {
            album.items.push(track.clone());
        }
    }
    for album in &mut albums {
        album.items.sort_by(|a, b| {
            a.disc_number
                .cmp(&b.disc_number)
                .then_with(|| a.track_number.cmp(&b.track_number))
                .then_with(|| a.path.cmp(&b.path))
        });
    }
    albums.sort_by(|a, b| by_name_then_id(&a.name, &a.id, &b.name, &b.id));

    // Artists, each with the albums they have a scanned track on.
    let mut artists: Vec<Artist> = Vec::new();
    let mut artist_albums: Vec<BTreeSet<String>> = Vec::new();
    let mut artist_index: HashMap<String, usize> = HashMap::new();
    for track in &tracks {
        let album = album_key(&track.album);
        for artist in &track.artists {
            let index = *artist_index.entry(artist_key(artist)).or_insert_with(|| {
                artists.push(artist.clone());
                artist_albums.push(BTreeSet::new());
                artists.len() - 1
            });
            if let Some(keys) = artist_albums.get_mut(index) {
                keys.insert(album.clone());
            }
        }
    }
    for (artist, keys) in artists.iter_mut().zip(&artist_albums) {
        artist.albums = albums
            .iter()
            .filter(|album| keys.contains(&album_key(album)))
            .cloned()
            .collect();
    }
    artists.sort_by(|a, b| by_name_then_id(&a.name, &a.id, &b.name, &b.id));

    Grouped {
        tracks,
        albums,
        artists,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artist(id: &str, name: &str) -> Artist {
        Artist {
            id: id.to_owned(),
            name: name.to_owned(),
            ..Artist::default()
        }
    }

    fn track(path: &str, id: &str, number: i64, album: (&str, &str), artists: &[Artist]) -> Item {
        Item {
            artist: artists.first().map(|a| a.name.clone()).unwrap_or_default(),
            path: path.to_owned(),
            id: id.to_owned(),
            name: id.to_owned(),
            disc_number: 1,
            track_number: number,
            album: Album {
                id: album.0.to_owned(),
                name: album.1.to_owned(),
                artists: artists.to_vec(),
                ..Album::default()
            },
            artists: artists.to_vec(),
            ..Item::default()
        }
    }

    fn sample() -> Vec<Item> {
        let daft = artist("ar1", "Daft Punk");
        let guest = artist("ar2", "Guest");
        vec![
            track("/m/z.wav", "t3", 1, ("a2", "Alive"), &[daft.clone(), guest]),
            track(
                "/m/b.wav",
                "t2",
                3,
                ("a1", "Discovery"),
                std::slice::from_ref(&daft),
            ),
            track("/m/a.wav", "t1", 1, ("a1", "Discovery"), &[daft]),
        ]
    }

    #[test]
    fn tracks_are_ordered_by_path() {
        let grouped = group(sample());
        let paths: Vec<_> = grouped.tracks.iter().map(|t| t.path.as_str()).collect();
        assert_eq!(paths, ["/m/a.wav", "/m/b.wav", "/m/z.wav"]);
    }

    #[test]
    fn every_track_of_an_album_is_listed_once() {
        let grouped = group(sample());
        let names: Vec<_> = grouped.albums.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Alive", "Discovery"]);
        let discovery: Vec<_> = grouped.albums[1]
            .items
            .iter()
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(discovery, ["t1", "t2"]);
        assert_eq!(grouped.albums[1].artist, "Daft Punk");
        assert_eq!(grouped.albums[0].items.len(), 1);
    }

    #[test]
    fn artists_list_the_albums_they_appear_on() {
        let grouped = group(sample());
        let names: Vec<_> = grouped.artists.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Daft Punk", "Guest"]);
        let daft: Vec<_> = grouped.artists[0]
            .albums
            .iter()
            .map(|a| a.name.as_str())
            .collect();
        assert_eq!(daft, ["Alive", "Discovery"]);
        let guest: Vec<_> = grouped.artists[1]
            .albums
            .iter()
            .map(|a| a.name.as_str())
            .collect();
        assert_eq!(guest, ["Alive"]);
    }

    #[test]
    fn nesting_is_bounded() {
        let grouped = group(sample());
        for album in &grouped.albums {
            for item in &album.items {
                assert!(item.album.items.is_empty());
                assert!(item.artists.iter().all(|a| a.albums.is_empty()));
            }
            assert!(album.artists.iter().all(|a| a.albums.is_empty()));
        }
        for track in &grouped.tracks {
            assert!(track.album.items.is_empty());
        }
    }

    #[test]
    fn grouping_does_not_depend_on_input_order() {
        let mut reversed = sample();
        reversed.reverse();
        assert_eq!(group(sample()), group(reversed));
    }

    #[test]
    fn missing_ids_fall_back_to_names() {
        let nameless = artist("", "Solo");
        let tracks = vec![
            track(
                "/a.wav",
                "t1",
                1,
                ("", "Demo"),
                std::slice::from_ref(&nameless),
            ),
            track("/b.wav", "t2", 2, ("", "Demo"), &[nameless]),
        ];
        let grouped = group(tracks);
        assert_eq!(grouped.albums.len(), 1);
        assert_eq!(grouped.albums[0].items.len(), 2);
        assert_eq!(grouped.artists.len(), 1);
    }

    #[test]
    fn empty_input_gives_empty_groups() {
        assert_eq!(group(Vec::new()), Grouped::default());
    }
}
