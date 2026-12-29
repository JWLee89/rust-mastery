//! # ex17 — An LRU-ish cache with HashMap + VecDeque
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** design a small data structure from two std collections, keep their invariants in
//! sync, and reason about complexity honestly.
//!
//! **Design:** `map: HashMap<K, V>` stores values; `order: VecDeque<K>` stores keys from least
//! recently used (front) to most recently used (back). Touching a key moves it to the back:
//! that is O(n) here (find + remove in the deque) — hence "LRU-ish". A true O(1) LRU needs a
//! doubly linked list with node handles inside the map (module 08/11 build one).
//!
//! **Concepts:** coordinating two collections, `K: Clone + Eq + Hash` bounds, `VecDeque::remove`,
//! `iter().position`, `HashMap::insert` returning the old value, `get` returning `Option<&V>`
//! tied to `&mut self` (why `get` must take `&mut self` here), eviction policy.
//!
//! **Hints (progressive):**
//! 1. `touch(&mut self, k)`: `if let Some(i) = order.iter().position(|x| x == k) { order.remove(i); } order.push_back(k.clone())`.
//! 2. `get`: if the key exists, `touch` it, then return `self.map.get(k)`.
//! 3. `put`: if the key exists, update the value and touch. Otherwise, if at capacity, evict
//!    `order.pop_front()` from the map and return it; then insert.
//! 4. Capacity 0 means the cache stores nothing: `put` returns the item it just "evicted".
//!
//! **Run:** `cargo test -p m05-exercises ex17`

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

#[derive(Debug)]
pub struct LruCache<K, V> {
    capacity: usize,
    map: HashMap<K, V>,
    order: VecDeque<K>, // front = least recently used, back = most recently used
}

impl<K: Clone + Eq + Hash, V> LruCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        LruCache {
            capacity,
            map: HashMap::with_capacity(capacity),
            order: VecDeque::with_capacity(capacity),
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Move `k` to the most-recently-used position. O(n).
    fn touch(&mut self, k: &K) {
        if let Some(i) = self.order.iter().position(|x| x == k) {
            // remove(i) on a VecDeque shifts whichever side is shorter: up to n/2 moves.
            if let Some(key) = self.order.remove(i) {
                self.order.push_back(key); // reuse the existing key: no clone needed
            }
        }
    }

    /// Get and mark as recently used. Takes `&mut self` because a read changes recency.
    pub fn get(&mut self, k: &K) -> Option<&V> {
        if self.map.contains_key(k) {
            self.touch(k);
        }
        self.map.get(k)
    }

    /// Get without affecting recency.
    pub fn peek(&self, k: &K) -> Option<&V> {
        self.map.get(k)
    }

    /// Insert or update. Returns the evicted `(key, value)` if something had to go.
    pub fn put(&mut self, k: K, v: V) -> Option<(K, V)> {
        if self.capacity == 0 {
            return Some((k, v));
        }
        if let Some(slot) = self.map.get_mut(&k) {
            *slot = v; // update in place: no rehash, no new key allocation
            self.touch(&k);
            return None;
        }
        let evicted = if self.map.len() == self.capacity {
            // Invariant: order and map hold the same keys, so pop_front + remove both succeed.
            self.order
                .pop_front()
                .and_then(|old| self.map.remove_entry(&old))
        } else {
            None
        };
        self.order.push_back(k.clone());
        self.map.insert(k, v);
        evicted
    }

    /// Keys from least to most recently used.
    pub fn keys_lru_order(&self) -> Vec<&K> {
        self.order.iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_put_get() {
        let mut c = LruCache::new(2);
        assert!(c.is_empty());
        assert_eq!(c.put("a", 1), None);
        assert_eq!(c.put("b", 2), None);
        assert_eq!(c.get(&"a"), Some(&1));
        assert_eq!(c.get(&"z"), None);
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn evicts_least_recently_used() {
        let mut c = LruCache::new(2);
        c.put(1, "one");
        c.put(2, "two");
        c.get(&1); // 2 is now LRU
        assert_eq!(c.put(3, "three"), Some((2, "two")));
        assert_eq!(c.get(&2), None);
        assert_eq!(c.keys_lru_order(), vec![&1, &3]);
    }

    #[test]
    fn update_refreshes_and_does_not_evict() {
        let mut c = LruCache::new(2);
        c.put("a", 1);
        c.put("b", 2);
        assert_eq!(c.put("a", 10), None); // update, a becomes MRU
        assert_eq!(c.len(), 2);
        assert_eq!(c.put("c", 3), Some(("b", 2)));
        assert_eq!(c.peek(&"a"), Some(&10));
    }

    #[test]
    fn peek_does_not_change_order() {
        let mut c = LruCache::new(2);
        c.put(1, 1);
        c.put(2, 2);
        assert_eq!(c.peek(&1), Some(&1));
        assert_eq!(c.put(3, 3), Some((1, 1)));
    }

    #[test]
    fn capacity_one_and_zero() {
        let mut c = LruCache::new(1);
        assert_eq!(c.put('x', 1), None);
        assert_eq!(c.put('y', 2), Some(('x', 1)));
        assert_eq!(c.keys_lru_order(), vec![&'y']);

        let mut z: LruCache<i32, i32> = LruCache::new(0);
        assert_eq!(z.put(5, 50), Some((5, 50)));
        assert!(z.is_empty());
        assert_eq!(z.get(&5), None);
    }

    #[test]
    fn string_keys_and_long_sequence() {
        let mut c: LruCache<String, usize> = LruCache::new(3);
        let mut evicted = Vec::new();
        for (i, w) in ["a", "b", "c", "a", "d", "b", "e"].iter().enumerate() {
            if let Some((k, _)) = c.put(w.to_string(), i) {
                evicted.push(k);
            }
        }
        // a b c | a (refresh) -> order b c a | d evicts b -> c a d | b evicts c -> a d b
        // | e evicts a -> d b e
        assert_eq!(evicted, vec!["b", "c", "a"]);
        let keys: Vec<&str> = c.keys_lru_order().into_iter().map(String::as_str).collect();
        assert_eq!(keys, vec!["d", "b", "e"]);
    }

    #[test]
    fn order_and_map_stay_in_sync() {
        let mut c = LruCache::new(4);
        for i in 0..100u32 {
            c.put(i % 7, i);
            if i % 3 == 0 {
                c.get(&(i % 5));
            }
            assert_eq!(c.keys_lru_order().len(), c.len());
            assert!(c.len() <= 4);
        }
    }
}
