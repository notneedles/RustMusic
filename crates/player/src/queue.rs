//! The play queue as a plain state machine: which item plays, in which order, and what happens
//! at the ends. It knows nothing about sound or the window.
//!
//! * The queue holds the list a track was started from, in list order, and a play order over
//!   it: the list order, or a shuffled order when shuffle is on.
//! * Turning shuffle on keeps the current item and shuffles the others after it; turning it off
//!   goes back to the list order at the current item.
//! * At the end of the order, repeat `Off` stops, `All` starts again from the first item, and
//!   `One` repeats the current item when it ends by itself. Pressing next with `One` moves on
//!   like `All`.
//! * Previous at the first item stays there with `Off`, and goes to the last item otherwise.

use serde::{Deserialize, Serialize};

/// What happens when the queue reaches its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    /// Stop after the last item.
    #[default]
    Off,
    /// Start again from the first item.
    All,
    /// Play the current item again when it ends.
    One,
}

impl RepeatMode {
    /// The next mode in the order the repeat button cycles through: off, all, one.
    pub fn cycled(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    /// A short description for the repeat button.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Repeat: off",
            Self::All => "Repeat: all",
            Self::One => "Repeat: one",
        }
    }
}

/// Why the queue moves to the next item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advance {
    /// The current item played to its end.
    Ended,
    /// The listener asked for the next item, or the current one could not be played.
    Skip,
}

/// A small pseudo-random generator (xorshift64*), good enough to shuffle a play list and
/// reproducible from a seed in tests.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Zero is the one state xorshift never leaves.
        Self(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }

    /// A seed from the clock, different on every start.
    pub fn from_time() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |elapsed| elapsed.as_nanos());
        // Only the low bits matter for a seed.
        Self::new(nanos as u64)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number in `0..bound`, or 0 when `bound` is 0.
    pub fn below(&mut self, bound: usize) -> usize {
        let bound = bound as u64;
        if bound == 0 {
            0
        } else {
            // The remainder is below `bound`, which came from a `usize`.
            (self.next_u64() % bound) as usize
        }
    }

    /// Shuffles `items` in place (Fisher–Yates).
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            let other = self.below(last + 1);
            items.swap(last, other);
        }
    }
}

/// The play queue. See the module documentation for the rules.
#[derive(Debug, Clone)]
pub struct Queue<T> {
    items: Vec<T>,
    /// Play order: indexes into `items`.
    order: Vec<usize>,
    /// Index into `order` of the current item; `None` when the queue is empty.
    position: Option<usize>,
    shuffle: bool,
    repeat: RepeatMode,
    rng: Rng,
}

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self::new(Rng::from_time())
    }
}

impl<T> Queue<T> {
    pub fn new(rng: Rng) -> Self {
        Self {
            items: Vec::new(),
            order: Vec::new(),
            position: None,
            shuffle: false,
            repeat: RepeatMode::Off,
            rng,
        }
    }

    /// Replaces the queue with `items` and makes the item at `start` (in list order) current.
    /// A `start` past the end is clamped to the last item.
    pub fn set_items(&mut self, items: Vec<T>, start: usize) {
        self.items = items;
        if self.items.is_empty() {
            self.order.clear();
            self.position = None;
            return;
        }
        let start = start.min(self.items.len() - 1);
        self.order = (0..self.items.len()).collect();
        if self.shuffle {
            self.shuffle_after(start);
        } else {
            self.position = Some(start);
        }
    }

    /// Empties the queue.
    pub fn clear(&mut self) {
        self.items.clear();
        self.order.clear();
        self.position = None;
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = repeat;
    }

    /// Turns shuffle on or off, keeping the current item current.
    pub fn set_shuffle(&mut self, shuffle: bool) {
        if shuffle == self.shuffle {
            return;
        }
        self.shuffle = shuffle;
        let Some(current) = self.current_list_index() else {
            return;
        };
        self.order = (0..self.items.len()).collect();
        if shuffle {
            self.shuffle_after(current);
        } else {
            self.position = Some(current);
        }
    }

    /// Puts the list item `first` first in the order, followed by the others shuffled.
    fn shuffle_after(&mut self, first: usize) {
        let mut rest: Vec<usize> = (0..self.items.len()).filter(|&i| i != first).collect();
        self.rng.shuffle(&mut rest);
        self.order = std::iter::once(first).chain(rest).collect();
        self.position = Some(0);
    }

    /// The current item.
    pub fn current(&self) -> Option<&T> {
        self.items.get(self.current_list_index()?)
    }

    /// The list index of the current item.
    pub fn current_list_index(&self) -> Option<usize> {
        self.order.get(self.position?).copied()
    }

    /// The position of the current item in the play order.
    pub fn position(&self) -> Option<usize> {
        self.position
    }

    /// The items after the current one, in play order (without wrapping around).
    pub fn upcoming(&self) -> impl Iterator<Item = &T> {
        let start = self
            .position
            .map_or(self.order.len(), |position| position + 1);
        self.order
            .get(start..)
            .unwrap_or_default()
            .iter()
            .filter_map(|&index| self.items.get(index))
    }

    /// Moves to the next item and returns it, or `None` when the queue stops (at the end with
    /// repeat off, or when it is empty). When it stops, the last item stays current.
    pub fn advance(&mut self, reason: Advance) -> Option<&T> {
        let position = self.position?;
        if reason == Advance::Ended && self.repeat == RepeatMode::One {
            return self.current();
        }
        if position + 1 < self.order.len() {
            self.position = Some(position + 1);
        } else if self.repeat == RepeatMode::Off {
            return None;
        } else {
            self.position = Some(0);
        }
        self.current()
    }

    /// Moves to the previous item and returns it. At the first item it stays there with repeat
    /// off, and goes to the last item otherwise.
    pub fn previous(&mut self) -> Option<&T> {
        let position = self.position?;
        if position > 0 {
            self.position = Some(position - 1);
        } else if self.repeat != RepeatMode::Off {
            self.position = Some(self.order.len().saturating_sub(1));
        }
        self.current()
    }

    /// Puts `item` right after the current item, so that it plays next, with shuffle on or off.
    /// In list order it is placed after the current item too, so it still comes next when
    /// shuffle is turned off. An empty queue simply gets `item` as its current item.
    pub fn insert_next(&mut self, item: T) {
        let (Some(position), Some(current)) = (self.position, self.current_list_index()) else {
            self.set_items(vec![item], 0);
            return;
        };
        let at = (current + 1).min(self.items.len());
        self.items.insert(at, item);
        for index in &mut self.order {
            if *index >= at {
                *index += 1;
            }
        }
        let slot = (position + 1).min(self.order.len());
        self.order.insert(slot, at);
    }

    /// Adds `item` at the end of the play order (and of the list), with shuffle on or off. An
    /// empty queue simply gets `item` as its current item.
    pub fn push_back(&mut self, item: T) {
        if self.position.is_none() {
            self.set_items(vec![item], 0);
            return;
        }
        self.items.push(item);
        self.order.push(self.items.len() - 1);
    }

    /// Makes the item `offset` places after the current one (as listed by [`Self::upcoming`],
    /// counting from 0) current, and returns it.
    pub fn jump_ahead(&mut self, offset: usize) -> Option<&T> {
        let target = self.position?.checked_add(offset)?.checked_add(1)?;
        if target < self.order.len() {
            self.position = Some(target);
            self.current()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(items: &[&'static str], start: usize) -> Queue<&'static str> {
        let mut queue = Queue::new(Rng::new(7));
        queue.set_items(items.to_vec(), start);
        queue
    }

    fn upcoming(queue: &Queue<&'static str>) -> Vec<&'static str> {
        queue.upcoming().copied().collect()
    }

    #[test]
    fn an_empty_queue_has_nothing_to_play() {
        let mut queue: Queue<&str> = Queue::new(Rng::new(1));
        assert!(queue.is_empty());
        assert_eq!(queue.current(), None);
        assert_eq!(queue.advance(Advance::Skip), None);
        assert_eq!(queue.advance(Advance::Ended), None);
        assert_eq!(queue.previous(), None);
        assert_eq!(queue.jump_ahead(0), None);
        assert_eq!(upcoming(&queue), Vec::<&str>::new());
        queue.set_shuffle(true);
        queue.set_items(Vec::new(), 3);
        assert_eq!(queue.current(), None);
    }

    #[test]
    fn items_play_in_list_order_from_the_start_item() {
        let mut queue = queue(&["a", "b", "c", "d"], 1);
        assert_eq!(queue.current(), Some(&"b"));
        assert_eq!(upcoming(&queue), ["c", "d"]);
        assert_eq!(queue.advance(Advance::Ended), Some(&"c"));
        assert_eq!(queue.advance(Advance::Skip), Some(&"d"));
        assert_eq!(queue.position(), Some(3));
        assert_eq!(upcoming(&queue), Vec::<&str>::new());
    }

    #[test]
    fn a_start_past_the_end_is_clamped() {
        let queue = queue(&["a", "b"], 9);
        assert_eq!(queue.current(), Some(&"b"));
    }

    #[test]
    fn repeat_off_stops_at_the_end_and_keeps_the_last_item() {
        let mut queue = queue(&["a", "b"], 1);
        assert_eq!(queue.advance(Advance::Ended), None);
        assert_eq!(queue.current(), Some(&"b"));
        assert_eq!(queue.advance(Advance::Skip), None);
        assert_eq!(queue.current(), Some(&"b"));
    }

    #[test]
    fn repeat_all_wraps_around_both_ways() {
        let mut queue = queue(&["a", "b", "c"], 2);
        queue.set_repeat(RepeatMode::All);
        assert_eq!(queue.advance(Advance::Ended), Some(&"a"));
        assert_eq!(queue.previous(), Some(&"c"));
        assert_eq!(queue.advance(Advance::Skip), Some(&"a"));
    }

    #[test]
    fn repeat_one_replays_on_end_but_next_moves_on() {
        let mut queue = queue(&["a", "b"], 0);
        queue.set_repeat(RepeatMode::One);
        assert_eq!(queue.advance(Advance::Ended), Some(&"a"));
        assert_eq!(queue.advance(Advance::Ended), Some(&"a"));
        assert_eq!(queue.advance(Advance::Skip), Some(&"b"));
        assert_eq!(queue.advance(Advance::Skip), Some(&"a"), "wraps like all");
        assert_eq!(queue.previous(), Some(&"b"), "wraps backwards too");
    }

    #[test]
    fn previous_stays_at_the_first_item_with_repeat_off() {
        let mut queue = queue(&["a", "b", "c"], 1);
        assert_eq!(queue.previous(), Some(&"a"));
        assert_eq!(queue.previous(), Some(&"a"));
        assert_eq!(queue.position(), Some(0));
    }

    #[test]
    fn repeat_modes_cycle_off_all_one() {
        assert_eq!(RepeatMode::default(), RepeatMode::Off);
        assert_eq!(RepeatMode::Off.cycled(), RepeatMode::All);
        assert_eq!(RepeatMode::All.cycled(), RepeatMode::One);
        assert_eq!(RepeatMode::One.cycled(), RepeatMode::Off);
        assert_eq!(RepeatMode::One.label(), "Repeat: one");
    }

    #[test]
    fn shuffle_keeps_the_current_item_and_plays_every_item_once() {
        let items: Vec<&str> = vec!["a", "b", "c", "d", "e", "f", "g", "h"];
        let mut queue = queue(&items, 3);
        queue.set_shuffle(true);
        assert!(queue.shuffle());
        assert_eq!(queue.current(), Some(&"d"));
        assert_eq!(queue.position(), Some(0));
        let mut played = vec![*queue.current().unwrap()];
        while let Some(item) = queue.advance(Advance::Ended) {
            played.push(*item);
        }
        assert_eq!(played.len(), items.len());
        let mut sorted = played.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, items, "every item exactly once");
        assert_ne!(
            played,
            ["d", "e", "f", "g", "h", "a", "b", "c"],
            "not the list order"
        );
    }

    #[test]
    fn turning_shuffle_off_returns_to_list_order_at_the_current_item() {
        let mut queue = queue(&["a", "b", "c", "d", "e"], 0);
        queue.set_shuffle(true);
        queue.advance(Advance::Skip);
        let current = *queue.current().unwrap();
        queue.set_shuffle(false);
        assert_eq!(queue.current(), Some(&current));
        let index = ["a", "b", "c", "d", "e"]
            .iter()
            .position(|item| *item == current)
            .unwrap();
        assert_eq!(queue.position(), Some(index));
        assert_eq!(upcoming(&queue).len(), 4 - index);
    }

    #[test]
    fn a_new_list_is_shuffled_from_its_start_item_when_shuffle_is_on() {
        let mut queue: Queue<&str> = Queue::new(Rng::new(3));
        queue.set_shuffle(true);
        queue.set_items(vec!["a", "b", "c", "d"], 2);
        assert_eq!(queue.current(), Some(&"c"));
        assert_eq!(upcoming(&queue).len(), 3);
        assert!(!upcoming(&queue).contains(&"c"));
    }

    #[test]
    fn shuffle_is_reproducible_from_a_seed() {
        let order = |seed| {
            let mut queue: Queue<u32> = Queue::new(Rng::new(seed));
            queue.set_shuffle(true);
            queue.set_items((0..20).collect(), 0);
            queue.upcoming().copied().collect::<Vec<_>>()
        };
        assert_eq!(order(42), order(42));
        assert_ne!(order(42), order(43));
    }

    #[test]
    fn jumping_ahead_selects_an_upcoming_item() {
        let mut queue = queue(&["a", "b", "c", "d"], 0);
        assert_eq!(queue.jump_ahead(1), Some(&"c"));
        assert_eq!(upcoming(&queue), ["d"]);
        assert_eq!(queue.jump_ahead(1), None, "past the end");
        assert_eq!(queue.current(), Some(&"c"));
        assert_eq!(queue.jump_ahead(usize::MAX), None);
    }

    #[test]
    fn an_item_inserted_next_plays_next_in_list_order() {
        let mut queue = queue(&["a", "b", "c", "d"], 1);
        queue.insert_next("x");
        assert_eq!(queue.current(), Some(&"b"));
        assert_eq!(upcoming(&queue), ["x", "c", "d"]);
        queue.insert_next("y");
        assert_eq!(upcoming(&queue), ["y", "x", "c", "d"], "the newest first");
        assert_eq!(queue.len(), 6);
        assert_eq!(queue.advance(Advance::Skip), Some(&"y"));
        assert_eq!(queue.advance(Advance::Skip), Some(&"x"));
        assert_eq!(queue.advance(Advance::Skip), Some(&"c"));
        assert_eq!(queue.previous(), Some(&"x"));
        // Previous goes back over the earlier items in list order.
        queue.previous();
        queue.previous();
        assert_eq!(queue.current(), Some(&"b"));
        assert_eq!(queue.previous(), Some(&"a"));
    }

    #[test]
    fn an_item_inserted_next_plays_next_with_shuffle() {
        let items: Vec<&str> = vec!["a", "b", "c", "d", "e", "f"];
        let mut queue = queue(&items, 0);
        queue.set_shuffle(true);
        queue.advance(Advance::Skip);
        let current = *queue.current().unwrap();
        let before = upcoming(&queue);
        queue.insert_next("x");
        assert_eq!(queue.current(), Some(&current));
        let after = upcoming(&queue);
        assert_eq!(after[0], "x");
        assert_eq!(after[1..], before[..], "the rest keeps its shuffled order");
        assert_eq!(queue.advance(Advance::Ended), Some(&"x"));
        // Turning shuffle off keeps x where it is in list order: right after the item that
        // was current when it was added.
        queue.set_shuffle(false);
        assert_eq!(queue.current(), Some(&"x"));
        queue.previous();
        assert_eq!(queue.current(), Some(&current));
    }

    #[test]
    fn an_item_inserted_next_then_shuffle_off_still_comes_next() {
        let mut queue = queue(&["a", "b", "c", "d", "e"], 0);
        queue.set_shuffle(true);
        let current = *queue.current().unwrap();
        queue.insert_next("x");
        queue.set_shuffle(false);
        assert_eq!(queue.current(), Some(&current));
        assert_eq!(upcoming(&queue).first(), Some(&"x"));
    }

    #[test]
    fn an_item_added_to_the_queue_plays_last() {
        let mut queue = queue(&["a", "b", "c"], 0);
        queue.push_back("x");
        assert_eq!(upcoming(&queue), ["b", "c", "x"]);
        assert_eq!(queue.current(), Some(&"a"));

        let mut shuffled = queue_with_shuffle(&["a", "b", "c", "d", "e"], 2);
        let before = upcoming(&shuffled);
        shuffled.push_back("x");
        let after = upcoming(&shuffled);
        assert_eq!(after.last(), Some(&"x"));
        assert_eq!(after[..after.len() - 1], before[..]);
        shuffled.set_shuffle(false);
        assert_eq!(
            upcoming(&shuffled).last(),
            Some(&"x"),
            "last in list order too"
        );
    }

    #[test]
    fn an_empty_queue_starts_with_the_added_item() {
        for next in [true, false] {
            for shuffle in [true, false] {
                let mut queue: Queue<&str> = Queue::new(Rng::new(9));
                queue.set_shuffle(shuffle);
                if next {
                    queue.insert_next("x");
                } else {
                    queue.push_back("x");
                }
                assert_eq!(queue.current(), Some(&"x"));
                assert_eq!(queue.position(), Some(0));
                assert!(upcoming(&queue).is_empty());
            }
        }
    }

    #[test]
    fn items_added_at_the_last_item_are_reached_by_advancing() {
        let mut queue = queue(&["a", "b"], 1);
        queue.push_back("y");
        queue.insert_next("x");
        assert_eq!(upcoming(&queue), ["x", "y"]);
        assert_eq!(queue.advance(Advance::Ended), Some(&"x"));
        assert_eq!(queue.advance(Advance::Ended), Some(&"y"));
        assert_eq!(queue.advance(Advance::Ended), None);
    }

    fn queue_with_shuffle(items: &[&'static str], start: usize) -> Queue<&'static str> {
        let mut queue = Queue::new(Rng::new(11));
        queue.set_shuffle(true);
        queue.set_items(items.to_vec(), start);
        queue
    }

    #[test]
    fn clearing_empties_the_queue() {
        let mut queue = queue(&["a"], 0);
        queue.clear();
        assert!(queue.is_empty());
        assert_eq!(queue.len(), 0);
        assert_eq!(queue.current(), None);
    }

    #[test]
    fn the_generator_stays_in_bounds() {
        let mut rng = Rng::new(0);
        assert_eq!(rng.below(0), 0);
        for bound in 1..50 {
            assert!(rng.below(bound) < bound);
        }
        let mut empty: [u8; 0] = [];
        rng.shuffle(&mut empty);
        let mut one = [5];
        rng.shuffle(&mut one);
        assert_eq!(one, [5]);
    }
}
