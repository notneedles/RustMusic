//! A small bounded in-memory cache with an expiry per entry.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Bounded cache keyed by text. Each entry has its own lifetime and a weight (for example a
/// size in bytes); the cache keeps at most `capacity` entries and a total weight of at most
/// `max_weight`. When it is full, expired entries go first, then the oldest ones.
pub struct TtlCache<V> {
    entries: Mutex<HashMap<String, Entry<V>>>,
    capacity: usize,
    max_weight: u64,
}

struct Entry<V> {
    stored_at: Instant,
    ttl: Duration,
    weight: u64,
    value: V,
}

impl<V> Entry<V> {
    fn is_fresh(&self) -> bool {
        self.stored_at.elapsed() < self.ttl
    }
}

impl<V: Clone> TtlCache<V> {
    /// A cache of at most `capacity` entries, whatever their weight.
    pub fn new(capacity: usize) -> Self {
        Self::with_max_weight(capacity, u64::MAX)
    }

    /// A cache of at most `capacity` entries and a total weight of at most `max_weight`.
    pub fn with_max_weight(capacity: usize, max_weight: u64) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            capacity: capacity.max(1),
            max_weight,
        }
    }

    /// The cached value, if present and not expired.
    pub fn get(&self, key: &str) -> Option<V> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        match entries.get(key) {
            Some(entry) if entry.is_fresh() => Some(entry.value.clone()),
            Some(_) => {
                entries.remove(key);
                None
            }
            None => None,
        }
    }

    /// Stores a value of weight 0 for `ttl`.
    pub fn insert(&self, key: String, value: V, ttl: Duration) {
        self.insert_weighted(key, value, ttl, 0);
    }

    /// Stores a value for `ttl`. A value heavier than the whole cache is not stored.
    pub fn insert_weighted(&self, key: String, value: V, ttl: Duration, weight: u64) {
        if weight > self.max_weight {
            return;
        }
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.remove(&key);
        let fits = |entries: &HashMap<String, Entry<V>>| {
            let total: u64 = entries.values().map(|entry| entry.weight).sum();
            entries.len() < self.capacity && total.saturating_add(weight) <= self.max_weight
        };
        if !fits(&entries) {
            entries.retain(|_, entry| entry.is_fresh());
        }
        while !fits(&entries) {
            let oldest = entries
                .iter()
                .min_by_key(|(_, entry)| entry.stored_at)
                .map(|(key, _)| key.clone());
            match oldest {
                Some(oldest) => {
                    entries.remove(&oldest);
                }
                None => break,
            }
        }
        entries.insert(
            key,
            Entry {
                stored_at: Instant::now(),
                ttl,
                weight,
                value,
            },
        );
    }

    /// Number of entries, expired ones included.
    pub fn len(&self) -> usize {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn fresh_entries_are_returned() {
        let cache = TtlCache::new(10);
        assert_eq!(cache.get("k"), None);
        cache.insert("k".into(), 1, MINUTE);
        assert_eq!(cache.get("k"), Some(1));
        cache.insert("k".into(), 2, MINUTE);
        assert_eq!(cache.get("k"), Some(2));
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn entries_expire() {
        let cache = TtlCache::new(10);
        cache.insert("k".into(), 1, Duration::ZERO);
        assert_eq!(cache.get("k"), None);
        assert!(cache.is_empty());
    }

    #[test]
    fn the_number_of_entries_is_bounded() {
        let cache = TtlCache::new(2);
        cache.insert("a".into(), 1, MINUTE);
        std::thread::sleep(Duration::from_millis(2));
        cache.insert("b".into(), 2, MINUTE);
        std::thread::sleep(Duration::from_millis(2));
        cache.insert("c".into(), 3, MINUTE);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get("a"), None, "the oldest entry is dropped");
        assert_eq!(cache.get("b"), Some(2));
        assert_eq!(cache.get("c"), Some(3));
    }

    #[test]
    fn expired_entries_are_dropped_before_older_fresh_ones() {
        let cache = TtlCache::new(2);
        cache.insert("old".into(), 1, MINUTE);
        std::thread::sleep(Duration::from_millis(2));
        cache.insert("expired".into(), 2, Duration::ZERO);
        cache.insert("new".into(), 3, MINUTE);
        assert_eq!(cache.get("old"), Some(1));
        assert_eq!(cache.get("new"), Some(3));
    }

    #[test]
    fn the_total_weight_is_bounded() {
        let cache = TtlCache::with_max_weight(10, 100);
        cache.insert_weighted("a".into(), 1, MINUTE, 60);
        std::thread::sleep(Duration::from_millis(2));
        cache.insert_weighted("b".into(), 2, MINUTE, 30);
        std::thread::sleep(Duration::from_millis(2));
        cache.insert_weighted("c".into(), 3, MINUTE, 30);
        assert_eq!(cache.get("a"), None);
        assert_eq!(cache.get("b"), Some(2));
        assert_eq!(cache.get("c"), Some(3));
        cache.insert_weighted("huge".into(), 4, MINUTE, 101);
        assert_eq!(cache.get("huge"), None, "too heavy to be stored");
        assert_eq!(cache.len(), 2);
    }
}
