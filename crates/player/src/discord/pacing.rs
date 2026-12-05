//! When to send the activity: changes are gathered for a short settle time after the last one,
//! and sends are spaced at least an interval apart (Discord limits how often an activity may
//! change); the newest wanted state always wins.

use std::time::{Duration, Instant};

/// The pacing of the updates for values of type `T` (here the wanted activity, or `None` to
/// clear it). The clock is passed in, so that the rule can be tested.
#[derive(Debug)]
pub struct Pacer<T> {
    settle: Duration,
    interval: Duration,
    /// The newest wanted value not sent yet, and when it was last changed.
    pending: Option<(T, Instant)>,
    /// The last value sent, if it is still known to be shown.
    sent: Option<T>,
    last_send: Option<Instant>,
}

impl<T: Clone + PartialEq> Pacer<T> {
    pub fn new(settle: Duration, interval: Duration) -> Self {
        Self {
            settle,
            interval,
            pending: None,
            sent: None,
            last_send: None,
        }
    }

    /// A new wanted value at `now`. A value equal to the one already shown is dropped.
    pub fn offer(&mut self, value: T, now: Instant) {
        if self.sent.as_ref() == Some(&value) {
            self.pending = None;
            return;
        }
        if let Some((pending, _)) = &self.pending
            && *pending == value
        {
            return;
        }
        self.pending = Some((value, now));
    }

    /// When the pending value may be sent, if there is one.
    pub fn due_at(&self) -> Option<Instant> {
        let (_, changed) = self.pending.as_ref()?;
        let settled = *changed + self.settle;
        Some(match self.last_send {
            Some(last) => settled.max(last + self.interval),
            None => settled,
        })
    }

    /// The value to send at `now`, if one is due; it then counts as shown.
    pub fn take(&mut self, now: Instant) -> Option<T> {
        if self.due_at()? > now {
            return None;
        }
        let (value, _) = self.pending.take()?;
        self.sent = Some(value.clone());
        self.last_send = Some(now);
        Some(value)
    }

    /// Nothing is known to be shown any more (the connection was lost or closed): `value`,
    /// the state wanted now, is pending again, to be sent once connected.
    pub fn resend(&mut self, value: T, now: Instant) {
        self.sent = None;
        self.pending = Some((value, now));
    }

    /// Forgets everything (the feature was switched off).
    pub fn reset(&mut self) {
        self.pending = None;
        self.sent = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTLE: Duration = Duration::from_secs(1);
    const INTERVAL: Duration = Duration::from_secs(4);

    fn secs(start: Instant, seconds: f32) -> Instant {
        start + Duration::from_secs_f32(seconds)
    }

    #[test]
    fn a_change_is_sent_once_it_has_settled() {
        let t = Instant::now();
        let mut pacer = Pacer::new(SETTLE, INTERVAL);
        assert_eq!(pacer.due_at(), None);
        pacer.offer("a", t);
        assert_eq!(pacer.due_at(), Some(secs(t, 1.0)));
        assert_eq!(pacer.take(secs(t, 0.5)), None);
        assert_eq!(pacer.take(secs(t, 1.0)), Some("a"));
        assert_eq!(pacer.take(secs(t, 2.0)), None, "sent once");
        // The same value again changes nothing.
        pacer.offer("a", secs(t, 3.0));
        assert_eq!(pacer.due_at(), None);
    }

    #[test]
    fn quick_changes_are_gathered_and_the_newest_wins() {
        let t = Instant::now();
        let mut pacer = Pacer::new(SETTLE, INTERVAL);
        pacer.offer("a", t);
        pacer.offer("b", secs(t, 0.6));
        pacer.offer("c", secs(t, 0.9));
        assert_eq!(pacer.take(secs(t, 1.5)), None, "still settling after c");
        assert_eq!(pacer.take(secs(t, 1.9)), Some("c"));
    }

    #[test]
    fn sends_are_spaced_by_the_interval() {
        let t = Instant::now();
        let mut pacer = Pacer::new(SETTLE, INTERVAL);
        pacer.offer("a", t);
        assert_eq!(pacer.take(secs(t, 1.0)), Some("a"));
        pacer.offer("b", secs(t, 1.2));
        assert_eq!(pacer.due_at(), Some(secs(t, 5.0)));
        assert_eq!(pacer.take(secs(t, 3.0)), None);
        assert_eq!(pacer.take(secs(t, 5.0)), Some("b"));
        // Back to what is shown before it was sent: nothing to send.
        pacer.offer("c", secs(t, 5.5));
        pacer.offer("b", secs(t, 5.8));
        assert_eq!(pacer.due_at(), None);
    }

    #[test]
    fn after_a_lost_connection_the_wanted_value_is_sent_again() {
        let t = Instant::now();
        let mut pacer = Pacer::new(SETTLE, INTERVAL);
        pacer.offer("a", t);
        assert_eq!(pacer.take(secs(t, 1.0)), Some("a"));
        pacer.resend("a", secs(t, 10.0));
        assert_eq!(pacer.take(secs(t, 11.0)), Some("a"));
        pacer.reset();
        assert_eq!(pacer.due_at(), None);
        pacer.offer("a", secs(t, 20.0));
        assert!(
            pacer.due_at().is_some(),
            "nothing is known to be shown after a reset"
        );
    }
}
