//! Holding back the first activity of a track for a moment while its cover is looked up, so
//! that Discord does not show the logo for a second and then the cover.

use std::time::{Duration, Instant};

/// Longest wait for the cover before the activity is sent with what is known.
pub const HOLD: Duration = Duration::from_secs(3);

/// The hold of the track playing now. The clock is passed in, so that the rule can be tested.
#[derive(Debug, Default)]
pub struct Hold {
    /// The track, when it started to be held, and whether it was released.
    track: Option<(String, Instant, bool)>,
}

impl Hold {
    /// Whether the activity of `track` may be sent at `now`: at once when its cover is not
    /// being looked up (`looking_up` false: found, known to be missing, or not asked);
    /// otherwise once the cover's answer has arrived or [`HOLD`] has passed. Once released, a
    /// track stays released (a cover arriving later updates the activity as usual).
    pub fn allows(&mut self, track: &str, looking_up: bool, now: Instant) -> bool {
        match &mut self.track {
            Some((held, since, released)) if held == track => {
                if !*released && (!looking_up || now >= *since + HOLD) {
                    *released = true;
                }
                *released
            }
            _ => {
                let released = !looking_up;
                self.track = Some((track.to_owned(), now, released));
                released
            }
        }
    }

    /// How long until the hold of the current track ends, while it is held.
    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        match &self.track {
            Some((_, since, false)) => Some((*since + HOLD).saturating_duration_since(now)),
            _ => None,
        }
    }

    /// Nothing plays: the next track starts a new hold.
    pub fn clear(&mut self) {
        self.track = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, seconds: f32) -> Instant {
        start + Duration::from_secs_f32(seconds)
    }

    #[test]
    fn a_cover_arriving_within_the_hold_is_in_the_first_activity() {
        let t = Instant::now();
        let mut hold = Hold::default();
        assert!(
            !hold.allows("a", true, t),
            "held while the cover is looked up"
        );
        assert!(!hold.allows("a", true, at(t, 0.5)));
        assert_eq!(
            hold.remaining(at(t, 0.5)),
            Some(Duration::from_secs_f32(2.5))
        );
        // The cover arrives after a second: sent then (with the cover), not before.
        assert!(hold.allows("a", false, at(t, 1.0)));
        assert_eq!(hold.remaining(at(t, 1.0)), None);
    }

    #[test]
    fn without_a_cover_the_logo_is_sent_after_three_seconds() {
        let t = Instant::now();
        let mut hold = Hold::default();
        assert!(!hold.allows("a", true, t));
        assert!(!hold.allows("a", true, at(t, 2.9)));
        assert!(hold.allows("a", true, at(t, 3.0)));
        // Released for good: a later answer just updates the activity.
        assert!(hold.allows("a", true, at(t, 3.5)));
    }

    #[test]
    fn a_known_cover_is_sent_at_once_and_each_track_has_its_own_hold() {
        let t = Instant::now();
        let mut hold = Hold::default();
        assert!(hold.allows("cached", false, t));
        assert!(
            !hold.allows("next", true, at(t, 10.0)),
            "a new track is held again"
        );
        assert!(hold.allows("next", true, at(t, 13.0)));
        hold.clear();
        assert!(
            !hold.allows("next", true, at(t, 20.0)),
            "played again after a stop"
        );
    }
}
