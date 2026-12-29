//! # ex06 — Consistent-hash ring with virtual nodes
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** map keys to servers so that adding/removing a server moves only ~1/N of the keys
//! (with `hash(key) % N`, changing N remaps almost *everything*). Each server is placed on a
//! 64-bit ring at many pseudo-random points ("virtual nodes"); a key belongs to the first
//! server point clockwise from `hash(key)`.
//!
//! ```text
//!                 0 / 2^64
//!             B#2 •
//!          A#0 •      • key k1 -> walks clockwise -> C#1
//!                        • C#1
//!          C#0 •
//!               • B#0   • A#1
//! ```
//!
//! **Concepts:** `BTreeMap::range(h..)` for "first entry ≥ h" with wrap-around, a stable
//! hash (FNV-1a + a finalizer) instead of `DefaultHasher` (whose algorithm is explicitly not
//! guaranteed to stay the same across Rust releases, so it must never decide data placement),
//! replication via "next N distinct nodes".
//!
//! **Hints (progressive):**
//! 1. `hash64(bytes)`: FNV-1a, then the `fmix64` finalizer below to spread similar inputs.
//! 2. Virtual node `i` of `"A"` lives at `hash64("A#i")`.
//! 3. Lookup: `self.ring.range(h..).next().or_else(|| self.ring.iter().next())`.
//! 4. `nodes_for(key, n)`: chain `range(h..)` with `range(..h)` and collect distinct names.
//!
//! **Run:** `cargo test -p m15-exercises ex06`

use std::collections::BTreeMap;

/// FNV-1a 64-bit followed by MurmurHash3's `fmix64` finalizer. FNV alone is fast and stable
/// but similar inputs (`"A#1"`, `"A#2"`) produce clustered outputs; the finalizer avalanches
/// them across the whole ring.
pub fn hash64(bytes: &[u8]) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut h = OFFSET;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(PRIME);
    }
    // fmix64
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    h = h.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    h ^= h >> 33;
    h
}

#[derive(Debug, Default)]
pub struct HashRing {
    /// ring position -> node name. A `BTreeMap` gives O(log n) successor queries.
    ring: BTreeMap<u64, String>,
    vnodes: usize,
}

impl HashRing {
    pub fn new(vnodes: usize) -> Self {
        assert!(vnodes > 0);
        Self {
            ring: BTreeMap::new(),
            vnodes,
        }
    }

    fn vnode_hash(node: &str, i: usize) -> u64 {
        hash64(format!("{node}#{i}").as_bytes())
    }

    pub fn add_node(&mut self, node: &str) {
        for i in 0..self.vnodes {
            self.ring.insert(Self::vnode_hash(node, i), node.to_owned());
        }
    }

    pub fn remove_node(&mut self, node: &str) {
        // Recompute positions instead of scanning the whole ring: O(v log n) vs O(n).
        for i in 0..self.vnodes {
            let h = Self::vnode_hash(node, i);
            if self.ring.get(&h).is_some_and(|n| n == node) {
                self.ring.remove(&h);
            }
        }
    }

    /// Number of distinct physical nodes.
    pub fn node_count(&self) -> usize {
        let mut names: Vec<&str> = self.ring.values().map(String::as_str).collect();
        names.sort_unstable();
        names.dedup();
        names.len()
    }

    /// The node owning `key`, or `None` for an empty ring.
    pub fn node_for(&self, key: &str) -> Option<&str> {
        let h = hash64(key.as_bytes());
        self.ring
            .range(h..)
            .next()
            .or_else(|| self.ring.iter().next()) // wrap around past 2^64-1
            .map(|(_, n)| n.as_str())
    }

    /// Up to `n` **distinct** nodes for `key`, in ring order: the replica set.
    pub fn nodes_for(&self, key: &str, n: usize) -> Vec<&str> {
        let h = hash64(key.as_bytes());
        let mut out: Vec<&str> = Vec::with_capacity(n);
        for (_, node) in self.ring.range(h..).chain(self.ring.range(..h)) {
            if out.len() == n {
                break;
            }
            // Linear `contains` is fine: replica counts are tiny (3-5).
            if !out.contains(&node.as_str()) {
                out.push(node);
            }
        }
        out
    }
}

// Alternative approaches:
// - Jump consistent hash (Lamping & Veach): no memory, perfect balance, but only supports
//   adding/removing the *last* bucket.
// - Rendezvous (highest-random-weight) hashing: score every node per key, pick the max; O(N)
//   per lookup, no ring, trivially supports weights.

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn hash_is_stable() {
        // Known FNV-1a("") is the offset basis; after fmix it must still be deterministic.
        assert_eq!(hash64(b"hello"), hash64(b"hello"));
        assert_ne!(hash64(b"node#1"), hash64(b"node#2"));
        assert_eq!(hash64(b""), {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            h ^= h >> 33;
            h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
            h ^= h >> 33;
            h = h.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
            h ^ (h >> 33)
        });
    }

    #[test]
    fn empty_ring() {
        let r = HashRing::new(10);
        assert_eq!(r.node_for("k"), None);
        assert!(r.nodes_for("k", 3).is_empty());
        assert_eq!(r.node_count(), 0);
    }

    #[test]
    fn single_node_owns_everything() {
        let mut r = HashRing::new(10);
        r.add_node("A");
        for i in 0..100 {
            assert_eq!(r.node_for(&format!("key{i}")), Some("A"));
        }
    }

    #[test]
    fn lookup_is_deterministic() {
        let mut r1 = HashRing::new(50);
        let mut r2 = HashRing::new(50);
        for n in ["A", "B", "C"] {
            r1.add_node(n);
        }
        for n in ["C", "A", "B"] {
            r2.add_node(n); // insertion order must not matter
        }
        for i in 0..500 {
            let k = format!("user:{i}");
            assert_eq!(r1.node_for(&k), r2.node_for(&k));
        }
    }

    #[test]
    fn distribution_is_roughly_balanced() {
        let mut r = HashRing::new(200);
        for n in ["A", "B", "C", "D"] {
            r.add_node(n);
        }
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for i in 0..20_000 {
            *counts
                .entry(r.node_for(&format!("k{i}")).unwrap())
                .or_default() += 1;
        }
        assert_eq!(counts.len(), 4);
        for (node, c) in counts {
            assert!((3_000..=7_000).contains(&c), "{node} got {c} of 20000");
        }
    }

    #[test]
    fn adding_a_node_moves_only_keys_to_it() {
        let mut r = HashRing::new(100);
        for n in ["A", "B", "C"] {
            r.add_node(n);
        }
        let keys: Vec<String> = (0..10_000).map(|i| format!("k{i}")).collect();
        let before: Vec<String> = keys
            .iter()
            .map(|k| r.node_for(k).unwrap().to_owned())
            .collect();
        r.add_node("D");
        let mut moved = 0;
        for (k, old) in keys.iter().zip(&before) {
            let new = r.node_for(k).unwrap();
            if new != old {
                assert_eq!(new, "D", "keys may only move to the new node");
                moved += 1;
            }
        }
        // Ideal is 1/4 = 2500.
        assert!((1_500..=3_500).contains(&moved), "moved {moved}");
    }

    #[test]
    fn removing_a_node_reassigns_only_its_keys() {
        let mut r = HashRing::new(100);
        for n in ["A", "B", "C", "D"] {
            r.add_node(n);
        }
        let keys: Vec<String> = (0..5_000).map(|i| format!("k{i}")).collect();
        let before: Vec<String> = keys
            .iter()
            .map(|k| r.node_for(k).unwrap().to_owned())
            .collect();
        r.remove_node("B");
        assert_eq!(r.node_count(), 3);
        for (k, old) in keys.iter().zip(&before) {
            let new = r.node_for(k).unwrap();
            assert_ne!(new, "B");
            if old != "B" {
                assert_eq!(new, old, "keys not owned by B must stay put");
            }
        }
    }

    #[test]
    fn replicas_are_distinct_and_start_with_owner() {
        let mut r = HashRing::new(20);
        for n in ["A", "B", "C"] {
            r.add_node(n);
        }
        for i in 0..200 {
            let k = format!("x{i}");
            let reps = r.nodes_for(&k, 2);
            assert_eq!(reps.len(), 2);
            assert_ne!(reps[0], reps[1]);
            assert_eq!(Some(reps[0]), r.node_for(&k));
            let mut all = r.nodes_for(&k, 10);
            assert_eq!(all.len(), 3, "cannot have more replicas than nodes");
            all.sort_unstable();
            assert_eq!(all, vec!["A", "B", "C"]);
        }
    }
}
