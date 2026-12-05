//! What is sent to Discord: the handshake and the `SET_ACTIVITY` command, as JSON.

use serde_json::{Value, json};

/// Shortest and longest text Discord accepts for the details, the state and the picture's
/// text, counted in UTF-16 units to be safe (Discord's documentation gives 2 and 128
/// characters).
const MIN_TEXT: usize = 2;
const MAX_TEXT: usize = 128;
/// Longest address Discord accepts for the picture (its documentation gives 300).
const MAX_IMAGE: usize = 300;
/// Activity type "Listening": the header reads "Listening to RustMusic".
const LISTENING: u8 = 2;

/// A track being played, as Discord shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub title: String,
    pub artist: Option<String>,
    /// When the track would have started, had it played without a pause (Unix time in
    /// seconds), and when it ends; Discord draws the progress bar from the two.
    pub start: Option<i64>,
    pub end: Option<i64>,
    /// The album's title, shown on the picture and under the artist; nothing when unknown.
    pub album: Option<String>,
    /// The picture's web address: the album's cover, or the logo.
    pub image: String,
}

impl Activity {
    /// Whether `other` shows the same thing (the times may differ by a second or two, from
    /// rounding while the track plays).
    pub fn same_as(&self, other: &Self) -> bool {
        let close = |a: Option<i64>, b: Option<i64>| match (a, b) {
            (Some(a), Some(b)) => (a - b).abs() <= 2,
            (None, None) => true,
            _ => false,
        };
        self.title == other.title
            && self.artist == other.artist
            && self.album == other.album
            && self.image == other.image
            && close(self.start, other.start)
            && close(self.end, other.end)
    }
}

/// The handshake: the RPC version and the application's ID.
pub fn handshake(client_id: &str) -> String {
    json!({ "v": 1, "client_id": client_id }).to_string()
}

/// `text` within Discord's limits: `None` when it is empty; cut on a character with an
/// ellipsis when too long; a single character gets an invisible zero-width space after it,
/// since Discord refuses texts shorter than two characters.
pub fn fit(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let units = |text: &str| text.encode_utf16().count();
    if units(text) < MIN_TEXT {
        return Some(format!("{text}\u{200b}"));
    }
    if units(text) <= MAX_TEXT {
        return Some(text.to_owned());
    }
    let mut cut = String::new();
    for character in text.chars() {
        if units(&cut) + character.len_utf16() + 1 > MAX_TEXT {
            break;
        }
        cut.push(character);
    }
    Some(format!("{}…", cut.trim_end()))
}

/// The `SET_ACTIVITY` command for `activity`, or the one that clears it (`None`). `pid` is this
/// program's process ID and `nonce` a text used once.
pub fn set_activity(pid: u32, activity: Option<&Activity>, nonce: &str) -> String {
    let mut args = json!({ "pid": pid });
    if let Some(activity) = activity
        && let Some(map) = args.as_object_mut()
    {
        map.insert("activity".to_owned(), activity_json(activity));
    }
    json!({ "cmd": "SET_ACTIVITY", "args": args, "nonce": nonce }).to_string()
}

fn activity_json(activity: &Activity) -> Value {
    let mut value = json!({
        "type": LISTENING,
        "details": fit(&activity.title).unwrap_or_else(|| "Unknown title".to_owned()),
    });
    let Some(map) = value.as_object_mut() else {
        return value;
    };
    if let Some(artist) = activity.artist.as_deref().and_then(fit) {
        map.insert("state".to_owned(), Value::String(artist));
    }
    if let Some(start) = activity.start {
        let mut timestamps = json!({ "start": start });
        if let (Some(end), Some(times)) = (activity.end, timestamps.as_object_mut()) {
            times.insert("end".to_owned(), json!(end));
        }
        map.insert("timestamps".to_owned(), timestamps);
    }
    let mut assets = serde_json::Map::new();
    if !activity.image.is_empty() && activity.image.len() <= MAX_IMAGE {
        assets.insert(
            "large_image".to_owned(),
            Value::String(activity.image.clone()),
        );
    }
    // The album's title: Discord shows it on the cover and under the artist.
    if let Some(album) = activity.album.as_deref().and_then(fit) {
        assets.insert("large_text".to_owned(), Value::String(album));
    }
    if !assets.is_empty() {
        map.insert("assets".to_owned(), Value::Object(assets));
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing() -> Activity {
        Activity {
            title: "Polar Night".to_owned(),
            artist: Some("Aurora Fields".to_owned()),
            start: Some(1_800_000_000),
            end: Some(1_800_000_187),
            album: Some("Northern Lights".to_owned()),
            image: "https://coverartarchive.org/release-group/x/front-500".to_owned(),
        }
    }

    fn parse(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn the_handshake_names_the_application() {
        assert_eq!(
            parse(&handshake("1578867972728946688")),
            json!({ "v": 1, "client_id": "1578867972728946688" })
        );
    }

    #[test]
    fn a_playing_track_is_a_listening_activity_with_a_time_bar() {
        let sent = parse(&set_activity(4242, Some(&playing()), "7"));
        assert_eq!(
            sent,
            json!({
                "cmd": "SET_ACTIVITY",
                "nonce": "7",
                "args": {
                    "pid": 4242,
                    "activity": {
                        "type": 2,
                        "details": "Polar Night",
                        "state": "Aurora Fields",
                        "timestamps": { "start": 1_800_000_000_i64, "end": 1_800_000_187_i64 },
                        "assets": {
                            "large_image": "https://coverartarchive.org/release-group/x/front-500",
                            "large_text": "Northern Lights"
                        }
                    }
                }
            })
        );
        // No buttons, party, small picture or status display type.
        let activity = &sent["args"]["activity"];
        for absent in ["buttons", "party", "status_display_type", "name"] {
            assert!(activity.get(absent).is_none(), "{absent}");
        }
        assert!(activity["assets"].get("small_image").is_none());
    }

    #[test]
    fn unknown_artist_and_duration_are_left_out() {
        let activity = Activity {
            artist: None,
            end: None,
            ..playing()
        };
        let sent = parse(&set_activity(1, Some(&activity), "1"));
        let activity = &sent["args"]["activity"];
        assert!(activity.get("state").is_none());
        assert_eq!(
            activity["timestamps"],
            json!({ "start": 1_800_000_000_i64 })
        );
        let blank = Activity {
            artist: Some("  ".to_owned()),
            start: None,
            end: None,
            ..playing()
        };
        let sent = parse(&set_activity(1, Some(&blank), "1"));
        assert!(sent["args"]["activity"].get("state").is_none());
        assert!(sent["args"]["activity"].get("timestamps").is_none());
    }

    #[test]
    fn without_an_activity_the_command_clears_it() {
        assert_eq!(
            parse(&set_activity(4242, None, "9")),
            json!({ "cmd": "SET_ACTIVITY", "nonce": "9", "args": { "pid": 4242 } })
        );
    }

    #[test]
    fn texts_are_fitted_to_discord_limits() {
        assert_eq!(fit("  Polar Night "), Some("Polar Night".to_owned()));
        assert_eq!(fit(""), None);
        assert_eq!(fit("   "), None);
        assert_eq!(fit("X"), Some("X\u{200b}".to_owned()));
        let exact = "a".repeat(128);
        assert_eq!(fit(&exact), Some(exact.clone()));
        let long = "word ".repeat(40);
        let fitted = fit(&long).unwrap();
        assert!(fitted.encode_utf16().count() <= 128, "{fitted}");
        assert!(fitted.ends_with('…'));
        // Cut on a character, never inside one, counting UTF-16 units.
        let wide = "夜明けの街🌃".repeat(30);
        let fitted = fit(&wide).unwrap();
        assert!(fitted.encode_utf16().count() <= 128);
        assert!(fitted.ends_with('…'));
    }

    #[test]
    fn same_activity_ignores_a_second_of_rounding() {
        let a = playing();
        let mut b = playing();
        b.start = a.start.map(|start| start + 1);
        b.end = a.end.map(|end| end + 1);
        assert!(a.same_as(&b));
        b.start = a.start.map(|start| start + 30);
        assert!(!a.same_as(&b));
        let mut c = playing();
        c.title = "Glass Harbour".to_owned();
        assert!(!a.same_as(&c));
    }

    #[test]
    fn the_album_title_is_the_text_of_the_cover_and_nothing_else_is() {
        // Without an album title: no text at all (no third line, no hover text).
        let without = Activity {
            album: None,
            ..playing()
        };
        let sent = parse(&set_activity(1, Some(&without), "1"));
        let assets = &sent["args"]["activity"]["assets"];
        assert!(assets.get("large_text").is_none(), "{assets}");
        assert!(assets.get("large_image").is_some());
        assert!(!sent.to_string().contains("RustMusic"), "{sent}");
        // A one-character album title is made long enough for Discord.
        let short = Activity {
            album: Some("X".to_owned()),
            ..playing()
        };
        let sent = parse(&set_activity(1, Some(&short), "1"));
        assert_eq!(
            sent["args"]["activity"]["assets"]["large_text"],
            "X\u{200b}"
        );
        // A long one is cut like the other texts.
        let long = Activity {
            album: Some("Album ".repeat(40)),
            ..playing()
        };
        let sent = parse(&set_activity(1, Some(&long), "1"));
        let text = sent["args"]["activity"]["assets"]["large_text"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            text.encode_utf16().count() <= 128 && text.ends_with('…'),
            "{text}"
        );
        // Neither picture nor text: no assets at all.
        let bare = Activity {
            album: None,
            image: String::new(),
            ..playing()
        };
        let sent = parse(&set_activity(1, Some(&bare), "1"));
        assert!(sent["args"]["activity"].get("assets").is_none());
    }
}
