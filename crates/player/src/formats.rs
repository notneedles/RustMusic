//! Which of the audio formats in the library the player can decode, and how times and names
//! are shown.

use std::borrow::Cow;

/// File extensions (lower case) of the formats the bundled pure-Rust decoders (Symphonia,
/// through rodio) can play: MP3, FLAC, WAV, AIFF, Ogg Vorbis, AAC in ADTS (`.aac`) and MP4
/// (`.m4a`, AAC or ALAC).
pub const PLAYABLE: &[&str] = &["aac", "aif", "aiff", "flac", "m4a", "mp3", "ogg", "wav"];

/// Formats the library lists but no bundled decoder can play: Monkey's Audio, Musepack,
/// Opus, Speex and WavPack.
pub const LISTED_ONLY: &[&str] = &["ape", "mpc", "opus", "spx", "wv"];

/// Whether a track of this format (a lower-case extension such as `flac`) can be played.
pub fn is_playable(format: &str) -> bool {
    PLAYABLE.contains(&format)
}

/// The hint shown for a track that can never be played.
pub fn unplayable_hint(format: &str) -> String {
    format!(
        "{} files are listed but cannot be played: RustMusic has no decoder for this format.",
        format.to_uppercase()
    )
}

/// A duration as `m:ss`, or `h:mm:ss` from one hour on.
pub fn format_duration(milliseconds: u64) -> String {
    let total = milliseconds / 1000;
    let (hours, minutes, seconds) = (total / 3600, (total / 60) % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// A duration given in seconds (as from a slider), formatted like [`format_duration`].
/// Negative or invalid values count as zero.
pub fn format_seconds(seconds: f64) -> String {
    // A float-to-integer `as` saturates, so a huge value cannot overflow.
    let milliseconds = if seconds.is_finite() && seconds > 0.0 {
        (seconds * 1000.0) as u64
    } else {
        0
    };
    format_duration(milliseconds)
}

/// A total running time in words, such as `42 min` or `1 h 05 min`.
pub fn format_total(milliseconds: u64) -> String {
    let minutes = (milliseconds + 30_000) / 60_000;
    if minutes >= 60 {
        format!("{} h {:02} min", minutes / 60, minutes % 60)
    } else {
        format!("{minutes} min")
    }
}

/// `1 track` or `12 tracks`.
pub fn count(n: usize, singular: &str, plural: &str) -> String {
    if n == 1 {
        format!("1 {singular}")
    } else {
        format!("{} {plural}", group_thousands(n))
    }
}

/// `12345` as `12,345`.
pub fn group_thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// Whether `c` belongs to a right-to-left letter sequence (letters and the marks on them).
fn is_rtl_letter(c: char) -> bool {
    use unicode_bidi::BidiClass;
    matches!(
        unicode_bidi::bidi_class(c),
        BidiClass::R | BidiClass::AL | BidiClass::NSM
    )
}

/// The mirrored form of a bracket in right-to-left text.
fn mirrored(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        '‹' => '›',
        '›' => '‹',
        other => other,
    }
}

/// Whether `text` reads right to left as a whole (its first letter with a direction is Hebrew,
/// Arabic or another right-to-left script).
pub fn reads_right_to_left(text: &str) -> bool {
    unicode_bidi::ParagraphBidiInfo::new(text, None)
        .paragraph_level
        .is_rtl()
}

/// The text rearranged so that egui draws it in reading order.
///
/// egui cuts a line into runs of one font, shapes each run (a Hebrew or Arabic run is shaped
/// right to left, with Arabic joining) and places the runs from left to right in logical
/// order. What it lacks is the order of the pieces inside a right-to-left stretch. So the text
/// is split into directional runs with the Unicode bidirectional algorithm (`unicode-bidi`),
/// the runs are put in visual order, and inside each right-to-left run the pieces (letter
/// sequences, spaces, punctuation) are put in reverse order. A letter sequence itself stays in
/// logical order (the shaper turns it around), punctuation is turned around and brackets are
/// mirrored, and numbers, which the algorithm keeps in left-to-right runs, are left alone.
/// Text without any right-to-left character is returned as it is.
pub fn visual_order(text: &str) -> Cow<'_, str> {
    let info = unicode_bidi::ParagraphBidiInfo::new(text, None);
    if !info.has_rtl() {
        return Cow::Borrowed(text);
    }
    let (levels, runs) = info.visual_runs(0..text.len());
    let mut out = String::with_capacity(text.len());
    for run in runs {
        let Some(piece) = text.get(run.clone()) else {
            continue;
        };
        let rtl = levels.get(run.start).is_some_and(|level| level.is_rtl());
        if !rtl {
            out.push_str(piece);
            continue;
        }
        // Split into letter sequences and other characters, then reverse their order.
        let mut segments: Vec<(bool, String)> = Vec::new();
        for c in piece.chars() {
            let letter = is_rtl_letter(c);
            match segments.last_mut() {
                Some((is_letter, segment)) if *is_letter == letter => segment.push(c),
                _ => segments.push((letter, c.to_string())),
            }
        }
        for (letter, segment) in segments.into_iter().rev() {
            if letter {
                out.push_str(&segment);
            } else {
                out.extend(segment.chars().rev().map(mirrored));
            }
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn right_to_left_pieces_are_put_in_visual_order() {
        // Words change places, the letters of each word stay in logical order.
        assert_eq!(visual_order("שירים מהים"), "מהים שירים");
        assert_eq!(visual_order("سمير نجم"), "نجم سمير");
        // Numbers stay left to right and go to the left.
        assert_eq!(visual_order("שיר 2012"), "2012 שיר");
        // Brackets are mirrored.
        assert_eq!(visual_order("(שיר) חדש"), "חדש (שיר)");
        // Left-to-right text with a Hebrew word keeps its order.
        assert_eq!(visual_order("Sea Glass גלים"), "Sea Glass גלים");
        assert!(matches!(visual_order("Abba"), Cow::Borrowed("Abba")));
        assert_eq!(visual_order(""), "");
    }

    #[test]
    fn the_direction_of_a_line_is_that_of_its_first_letter() {
        assert!(reads_right_to_left("להקת הים — שירים מהים"));
        assert!(reads_right_to_left("להקת הים — Sea Glass"));
        assert!(reads_right_to_left("سمير نجم"));
        assert!(!reads_right_to_left("Amira Haddad — ليالي القمر"));
        assert!(!reads_right_to_left("Sunset Drive — Golden Hour"));
        assert!(!reads_right_to_left(""));
    }

    #[test]
    fn durations_are_minutes_and_seconds() {
        assert_eq!(format_duration(0), "0:00");
        assert_eq!(format_duration(999), "0:00");
        assert_eq!(format_duration(1_000), "0:01");
        assert_eq!(format_duration(61_000), "1:01");
        assert_eq!(format_duration(599_999), "9:59");
        assert_eq!(format_duration(3_599_000), "59:59");
        assert_eq!(format_duration(3_600_000), "1:00:00");
        assert_eq!(format_duration(3_723_000), "1:02:03");
        assert_eq!(format_duration(36_000_000), "10:00:00");
    }

    #[test]
    fn slider_seconds_are_formatted_safely() {
        assert_eq!(format_seconds(65.4), "1:05");
        assert_eq!(format_seconds(-3.0), "0:00");
        assert_eq!(format_seconds(f64::NAN), "0:00");
        assert_eq!(format_seconds(f64::INFINITY), "0:00");
    }

    #[test]
    fn totals_are_rounded_to_minutes() {
        assert_eq!(format_total(0), "0 min");
        assert_eq!(format_total(29_999), "0 min");
        assert_eq!(format_total(30_000), "1 min");
        assert_eq!(format_total(42 * 60_000), "42 min");
        assert_eq!(format_total(65 * 60_000), "1 h 05 min");
    }

    #[test]
    fn counts_use_the_right_word() {
        assert_eq!(count(1, "track", "tracks"), "1 track");
        assert_eq!(count(0, "track", "tracks"), "0 tracks");
        assert_eq!(count(12_345, "track", "tracks"), "12,345 tracks");
        assert_eq!(group_thousands(999), "999");
        assert_eq!(group_thousands(1_000), "1,000");
        assert_eq!(group_thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn playable_formats_are_known_library_formats() {
        for format in PLAYABLE.iter().chain(LISTED_ONLY) {
            let path = std::path::PathBuf::from(format!("a.{format}"));
            assert!(
                rustmusic_core::library::is_supported_audio(&path),
                "{format} is not a library format"
            );
        }
        for (format, _) in rustmusic_core::library::SUPPORTED_FORMATS {
            assert!(
                is_playable(format) != LISTED_ONLY.contains(format),
                "{format} must be either playable or listed only"
            );
        }
        assert!(is_playable("flac"));
        assert!(!is_playable("opus"));
        assert!(unplayable_hint("wv").starts_with("WV files"));
    }
}
