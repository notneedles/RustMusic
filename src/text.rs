//! Text helpers: normalising tag values, comparing names, stable ids and URL encoding.

/// Trims and collapses runs of whitespace into one space.
pub fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Normalised and lower-cased form, used for case-insensitive identities and searches.
pub fn comparable(text: &str) -> String {
    normalize(text).to_lowercase()
}

/// Lower-cased letters, digits and single spaces only: `"AC/DC — Live!"` gives `"acdc live"`.
/// Used to compare names while ignoring case and punctuation.
pub fn folded(text: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let kept: String = word
            .chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect();
        if !kept.is_empty() {
            words.push(kept);
        }
    }
    words.join(" ")
}

/// Whether `outer` contains `inner` as whole words, both in [`folded`] form.
pub fn contains_words(outer: &str, inner: &str) -> bool {
    !inner.is_empty() && format!(" {outer} ").contains(&format!(" {inner} "))
}

/// A key made of several values in [`comparable`] form, for caches.
pub fn cache_key(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|part| comparable(part))
        .collect::<Vec<_>>()
        .join("\u{1f}")
}

/// A stable id for `text`: its 64-bit FNV-1a hash in 16 lower-case hexadecimal digits. The
/// result is the same on every run and every platform.
pub fn stable_id(text: &str) -> String {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let hash = text.bytes().fold(OFFSET_BASIS, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIME)
    });
    format!("{hash:016x}")
}

/// Percent-encodes a query parameter value: every byte except ASCII letters, digits and
/// `-._~` becomes `%XX`.
pub fn encode_query_value(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// Shortens `text` to at most `max_chars` characters, adding `…` when it was cut.
pub fn truncate(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let mut short: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        short.push('…');
    }
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_collapses_whitespace() {
        assert_eq!(normalize("  Daft \t Punk  "), "Daft Punk");
        assert_eq!(comparable("ÉTÉ  Indien"), "été indien");
    }

    #[test]
    fn folded_ignores_case_and_punctuation() {
        assert_eq!(folded("AC/DC — Live!"), "acdc live");
        assert_eq!(folded("Don't Stop"), "dont stop");
        assert_eq!(folded("Björk"), "björk");
        assert_eq!(folded("  ...  "), "");
    }

    #[test]
    fn contains_words_respects_word_boundaries() {
        assert!(contains_words("daft punk and friends", "daft punk"));
        assert!(contains_words("daft punk", "daft punk"));
        assert!(!contains_words("daft punks", "daft punk"));
        assert!(!contains_words("daft punk", ""));
    }

    #[test]
    fn cache_keys_ignore_case_and_spaces() {
        assert_eq!(
            cache_key(&[" Daft  Punk", "DISCOVERY"]),
            cache_key(&["daft punk", "discovery"])
        );
        assert_ne!(cache_key(&["a b", "c"]), cache_key(&["a", "b c"]));
    }

    #[test]
    fn stable_ids_are_fnv1a_hashes() {
        // Reference values of 64-bit FNV-1a.
        assert_eq!(stable_id(""), "cbf29ce484222325");
        assert_eq!(stable_id("a"), "af63dc4c8601ec8c");
        assert_eq!(stable_id("foobar"), "85944171f73967e8");
        assert_eq!(stable_id("album:x"), stable_id("album:x"));
        assert_ne!(stable_id("album:x"), stable_id("album:y"));
    }

    #[test]
    fn query_values_are_percent_encoded() {
        assert_eq!(encode_query_value("abc-._~XYZ09"), "abc-._~XYZ09");
        assert_eq!(
            encode_query_value("/music/A & B/01 #1?.mp3"),
            "%2Fmusic%2FA%20%26%20B%2F01%20%231%3F.mp3"
        );
        assert_eq!(
            encode_query_value(r"C:\Musique\été"),
            "C%3A%5CMusique%5C%C3%A9t%C3%A9"
        );
    }

    #[test]
    fn long_text_is_truncated() {
        assert_eq!(truncate("abc", 5), "abc");
        assert_eq!(truncate("abcdef", 3), "abc…");
    }
}
