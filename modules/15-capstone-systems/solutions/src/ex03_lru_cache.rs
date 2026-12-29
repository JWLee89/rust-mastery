//! # ex03 — LRU cache with O(1) operations (HashMap + index-linked list in a Vec)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** the most-asked "system component" interview question, done the Rust way. A
//! doubly linked list gives O(1) "move to front" and "pop back"; a hash map gives O(1) lookup
//! of the list node. In C you would store node *pointers* in the map. In safe Rust we store
//! nodes in a `Vec` and link them by **index** (`usize`), which sidesteps `Rc<RefCell<..>>`
//! entirely, is cache-friendly, and needs no `unsafe`.
//!
//! ```text
//!   map: HashMap<K, usize>          nodes: Vec<Node>   (head = MRU, tail = LRU)
//!   "a" -> 2                         [0] {k:"c", prev:2, next:NIL}   <- tail
//!   "b" -> 1                         [1] {k:"b", prev:NIL, next:2}   <- head
//!   "c" -> 0                         [2] {k:"a", prev:1, next:0}
//! ```
//!
//! **Concepts:** arena + indices instead of pointers, sentinel `NIL`, unlink/push-front
//! helpers, free-list slot reuse, `K: Clone` because the key lives in both map and node.
//!
//! **Hints (progressive):**
//! 1. Write two private helpers first: `unlink(i)` and `push_front(i)`. Everything else is
//!    composed from them.
//! 2. `get` = lookup index, `unlink`, `push_front`, return `&nodes[i].value`.
//! 3. `put` on a full cache: evict `tail` (remove its key from the map) and **reuse its slot**
//!    for the new entry, so the Vec never grows past `capacity`.
//! 4. `remove`: unlink, take the slot, push its index onto a `free` list for reuse.
//!
//! **Run:** `cargo test -p m15-exercises ex03`

use std::collections::HashMap;
use std::hash::Hash;

const NIL: usize = usize::MAX;

#[derive(Debug)]
struct Node<K, V> {
    key: K,
    value: V,
    prev: usize,
    next: usize,
}

#[derive(Debug)]
pub struct LruCache<K, V> {
    capacity: usize,
    map: HashMap<K, usize>,
    // `Option` so removed slots can be vacated (dropping the value promptly) and reused.
    nodes: Vec<Option<Node<K, V>>>,
    free: Vec<usize>,
    head: usize, // most recently used
    tail: usize, // least recently used
}

impl<K: Hash + Eq + Clone, V> LruCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "LRU capacity must be > 0");
        Self {
            capacity,
            map: HashMap::with_capacity(capacity),
            nodes: Vec::with_capacity(capacity),
            free: Vec::new(),
            head: NIL,
            tail: NIL,
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    fn node(&self, i: usize) -> &Node<K, V> {
        self.nodes[i]
            .as_ref()
            .expect("linked index must be occupied")
    }

    fn node_mut(&mut self, i: usize) -> &mut Node<K, V> {
        self.nodes[i]
            .as_mut()
            .expect("linked index must be occupied")
    }

    /// Detaches node `i` from the list, fixing neighbours and head/tail.
    fn unlink(&mut self, i: usize) {
        let (prev, next) = {
            let n = self.node(i);
            (n.prev, n.next)
        };
        if prev == NIL {
            self.head = next;
        } else {
            self.node_mut(prev).next = next;
        }
        if next == NIL {
            self.tail = prev;
        } else {
            self.node_mut(next).prev = prev;
        }
    }

    /// Inserts a detached node `i` at the head (MRU position).
    fn push_front(&mut self, i: usize) {
        let old_head = self.head;
        {
            let n = self.node_mut(i);
            n.prev = NIL;
            n.next = old_head;
        }
        if old_head == NIL {
            self.tail = i;
        } else {
            self.node_mut(old_head).prev = i;
        }
        self.head = i;
    }

    /// Looks up `key` and marks it most-recently-used. Needs `&mut self` because a read
    /// *mutates* recency, which is why a shared LRU needs a `Mutex`, not an `RwLock`.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        let i = *self.map.get(key)?;
        if i != self.head {
            self.unlink(i);
            self.push_front(i);
        }
        Some(&self.node(i).value)
    }

    /// Looks up without touching recency.
    pub fn peek(&self, key: &K) -> Option<&V> {
        self.map.get(key).map(|&i| &self.node(i).value)
    }

    /// Inserts or updates. Returns the evicted `(key, value)` if inserting a new key into a
    /// full cache displaced the LRU entry. Updating an existing key never evicts.
    pub fn put(&mut self, key: K, value: V) -> Option<(K, V)> {
        if let Some(&i) = self.map.get(&key) {
            self.node_mut(i).value = value;
            if i != self.head {
                self.unlink(i);
                self.push_front(i);
            }
            return None;
        }

        let mut evicted = None;
        let slot = if self.map.len() == self.capacity {
            // Reuse the LRU slot in place: no allocation in steady state.
            let lru = self.tail;
            self.unlink(lru);
            let old = self.nodes[lru].take().expect("tail is occupied");
            self.map.remove(&old.key);
            evicted = Some((old.key, old.value));
            lru
        } else if let Some(i) = self.free.pop() {
            i
        } else {
            self.nodes.push(None);
            self.nodes.len() - 1
        };

        self.nodes[slot] = Some(Node {
            key: key.clone(),
            value,
            prev: NIL,
            next: NIL,
        });
        self.push_front(slot);
        self.map.insert(key, slot);
        evicted
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let i = self.map.remove(key)?;
        self.unlink(i);
        let node = self.nodes[i].take().expect("mapped index is occupied");
        self.free.push(i);
        Some(node.value)
    }

    /// Keys from most- to least-recently used.
    pub fn keys_mru(&self) -> Vec<K> {
        let mut out = Vec::with_capacity(self.len());
        let mut cur = self.head;
        while cur != NIL {
            let n = self.node(cur);
            out.push(n.key.clone());
            cur = n.next;
        }
        out
    }

    /// Number of slots ever allocated (tests use it to prove slot reuse).
    pub fn slots_allocated(&self) -> usize {
        self.nodes.len()
    }
}

// Alternative approaches:
// - `Rc<RefCell<Node>>` + `Weak` back-pointers: works, but every access pays refcount and
//   borrow-flag checks, and cycles/leaks are easy to get wrong.
// - Raw pointers + `unsafe` (what the `lru` crate does): fastest, needs Miri-tested care
//   (Module 11).
// - "Clock" / second-chance approximation: a ring of entries with a referenced bit; `get`
//   becomes a read-only bit set, which makes concurrent reads cheap.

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
        assert_eq!(c.get(&"b"), Some(&2));
        assert_eq!(c.get(&"z"), None);
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn evicts_least_recently_used() {
        let mut c = LruCache::new(2);
        c.put("a", 1);
        c.put("b", 2);
        c.get(&"a"); // a is now MRU, b is LRU
        assert_eq!(c.put("c", 3), Some(("b", 2)));
        assert_eq!(c.get(&"b"), None);
        assert_eq!(c.keys_mru(), vec!["c", "a"]);
    }

    #[test]
    fn update_existing_moves_to_front_without_eviction() {
        let mut c = LruCache::new(2);
        c.put("a", 1);
        c.put("b", 2);
        assert_eq!(c.put("a", 10), None);
        assert_eq!(c.keys_mru(), vec!["a", "b"]);
        assert_eq!(c.put("c", 3), Some(("b", 2)));
        assert_eq!(c.peek(&"a"), Some(&10));
    }

    #[test]
    fn peek_does_not_change_order() {
        let mut c = LruCache::new(2);
        c.put(1, "x");
        c.put(2, "y");
        assert_eq!(c.peek(&1), Some(&"x"));
        assert_eq!(c.put(3, "z"), Some((1, "x")));
    }

    #[test]
    fn capacity_one() {
        let mut c = LruCache::new(1);
        c.put('a', 1);
        assert_eq!(c.put('b', 2), Some(('a', 1)));
        assert_eq!(c.get(&'b'), Some(&2));
        assert_eq!(c.keys_mru(), vec!['b']);
    }

    #[test]
    fn remove_and_reuse_slots() {
        let mut c = LruCache::new(3);
        c.put("a", 1);
        c.put("b", 2);
        c.put("c", 3);
        assert_eq!(c.remove(&"b"), Some(2));
        assert_eq!(c.remove(&"b"), None);
        assert_eq!(c.keys_mru(), vec!["c", "a"]);
        c.put("d", 4);
        assert_eq!(c.slots_allocated(), 3, "freed slot must be reused");
        assert_eq!(c.keys_mru(), vec!["d", "c", "a"]);
    }

    #[test]
    fn remove_head_and_tail() {
        let mut c = LruCache::new(3);
        c.put(1, ());
        c.put(2, ());
        c.put(3, ());
        c.remove(&3); // head
        c.remove(&1); // tail
        assert_eq!(c.keys_mru(), vec![2]);
        c.remove(&2);
        assert!(c.is_empty());
        assert_eq!(c.keys_mru(), Vec::<i32>::new());
        c.put(9, ());
        assert_eq!(c.keys_mru(), vec![9]);
    }

    #[test]
    fn steady_state_never_grows() {
        let mut c = LruCache::new(8);
        for i in 0..10_000u32 {
            c.put(i, i * 2);
            if i % 3 == 0 {
                c.get(&(i / 2));
            }
        }
        assert_eq!(c.len(), 8);
        assert_eq!(c.slots_allocated(), 8);
        assert_eq!(c.peek(&9_999), Some(&19_998));
    }

    #[test]
    fn matches_naive_model() {
        // Differential test: compare against an obviously-correct O(n) model.
        let mut c = LruCache::new(4);
        let mut model: Vec<(u8, u32)> = Vec::new(); // front = MRU
        let mut x: u32 = 12345;
        for step in 0..2_000u32 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let key = ((x >> 16) % 7) as u8;
            if x % 3 == 0 {
                let got = c.get(&key).copied();
                let pos = model.iter().position(|&(k, _)| k == key);
                let want = pos.map(|p| {
                    let e = model.remove(p);
                    model.insert(0, e);
                    e.1
                });
                assert_eq!(got, want, "step {step}");
            } else {
                let ev = c.put(key, step);
                let want_ev = if let Some(p) = model.iter().position(|&(k, _)| k == key) {
                    model.remove(p);
                    None
                } else if model.len() == 4 {
                    model.pop()
                } else {
                    None
                };
                model.insert(0, (key, step));
                assert_eq!(ev, want_ev, "step {step}");
            }
            let keys: Vec<u8> = model.iter().map(|&(k, _)| k).collect();
            assert_eq!(c.keys_mru(), keys, "step {step}");
        }
    }
}
