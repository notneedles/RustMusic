//! Normalising tag values and matching them against Spotify search results.

use crate::models::Item;

/// Removes backslashes and collapses runs of whitespace.
pub fn normalize(text: &str) -> String {
    text.replace('\\', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Normalised and lower-cased form used for comparisons.
pub fn comparable(text: &str) -> String {
    normalize(text).to_lowercase()
}

/// Key of the search cache for one artist and title.
pub fn cache_key(artist: &str, title: &str) -> String {
    format!("{}\u{1f}{}", comparable(artist), comparable(title))
}

/// Text sent to the Spotify search for one artist and title.
pub fn search_text(artist: &str, title: &str) -> String {
    normalize(&format!("{artist} {title}"))
}

/// The matching rule, compared case-insensitively: one of the track's artists is the tagged
/// artist or is contained in it (`"Daft Punk & Friends"` contains `"Daft Punk"`), and the tagged
/// title contains the Spotify track name (`"One More Time (Remastered)"` contains
/// `"One More Time"`). Empty names never match.
pub fn is_match(artist: &str, title: &str, track: &Item) -> bool {
    let artist = comparable(artist);
    let title = comparable(title);
    let name = comparable(&track.name);
    if artist.is_empty() || name.is_empty() || !title.contains(&name) {
        return false;
    }
    track.artists.iter().any(|candidate| {
        let candidate = comparable(&candidate.name);
        !candidate.is_empty() && (candidate == artist || artist.contains(&candidate))
    })
}

/// The first candidate that satisfies [`is_match`].
pub fn best_match<'a>(artist: &str, title: &str, candidates: &'a [Item]) -> Option<&'a Item> {
    candidates
        .iter()
        .find(|track| is_match(artist, title, track))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Artist;

    fn track(name: &str, artists: &[&str]) -> Item {
        Item {
            name: name.to_owned(),
            artists: artists
                .iter()
                .map(|artist| Artist {
                    name: (*artist).to_owned(),
                    ..Artist::default()
                })
                .collect(),
            ..Item::default()
        }
    }

    #[test]
    fn normalize_removes_backslashes_and_extra_spaces() {
        assert_eq!(
            normalize("  Rock \\'n\\' Roll   Band "),
            "Rock 'n' Roll Band"
        );
        assert_eq!(comparable("ÉTÉ  Indien"), "été indien");
        assert_eq!(
            cache_key(" Daft  Punk", "ONE more time"),
            "daft punk\u{1f}one more time"
        );
        assert_eq!(
            search_text("Daft Punk ", " One More Time"),
            "Daft Punk One More Time"
        );
    }

    #[test]
    fn exact_and_contained_names_match() {
        let candidate = track("One More Time", &["Daft Punk"]);
        assert!(is_match("Daft Punk", "One More Time", &candidate));
        assert!(is_match("daft punk", "ONE MORE TIME", &candidate));
        assert!(is_match(
            "Daft Punk feat. Romanthony",
            "One More Time (Radio Edit)",
            &candidate
        ));
    }

    #[test]
    fn other_artists_or_titles_do_not_match() {
        let candidate = track("One More Time", &["Daft Punk"]);
        assert!(!is_match("Punk", "One More Time", &candidate));
        assert!(!is_match("Daft Punk", "One More", &candidate));
        assert!(!is_match("", "One More Time", &candidate));
        assert!(!is_match(
            "Daft Punk",
            "One More Time",
            &track("", &["Daft Punk"])
        ));
        assert!(!is_match(
            "Daft Punk",
            "One More Time",
            &track("One More Time", &[""])
        ));
        assert!(!is_match(
            "Daft Punk",
            "One More Time",
            &track("One More Time", &[])
        ));
    }

    #[test]
    fn any_listed_artist_can_match() {
        let candidate = track("Get Lucky", &["Daft Punk", "Pharrell Williams"]);
        assert!(is_match("Pharrell Williams", "Get Lucky", &candidate));
    }

    #[test]
    fn best_match_skips_non_matching_candidates() {
        let candidates = vec![
            track("One More Time - Cover", &["Someone Else"]),
            track("One More Time", &["Daft Punk"]),
            track("One More Time", &["Daft Punk"]),
        ];
        let found = best_match("Daft Punk", "One More Time", &candidates).unwrap();
        assert!(std::ptr::eq(found, &candidates[1]));
        assert!(best_match("Nobody", "Nothing", &candidates).is_none());
    }
}
