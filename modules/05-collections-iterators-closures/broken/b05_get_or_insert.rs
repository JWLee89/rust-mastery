// Make it compile: return a reference to the cached value, computing it if missing.
// Run: rustc --edition 2024 --crate-type lib broken/b05_get_or_insert.rs
// Expected error: E0502 (cannot borrow `*cache` as mutable because it is also borrowed as immutable)
// This is the famous "NLL problem case #3". The idiomatic fix is one API call away.

use std::collections::HashMap;

pub fn get_or_compute<'a>(cache: &'a mut HashMap<u64, String>, key: u64) -> &'a String {
    if let Some(v) = cache.get(&key) {
        return v;
    }
    cache.insert(key, format!("value-{key}"));
    cache.get(&key).unwrap()
}
