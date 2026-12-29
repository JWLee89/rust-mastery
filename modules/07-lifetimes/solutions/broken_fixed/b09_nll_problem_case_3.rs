//! b09 fixed. NLL infers ONE region for the `get_mut` borrow. Because it is returned on one path
//! it must outlive `'m`, i.e. cover the rest of the function on EVERY path, so the later
//! `insert` conflicts. Polonius reasons per path and accepts the original.

use std::collections::HashMap;

/// Best: the entry API does the branching inside std and hands back a single `&'m mut`.
/// One hash computation instead of up to three.
pub fn get_default(map: &mut HashMap<u32, String>, key: u32) -> &mut String {
    map.entry(key).or_default()
}

/// General workaround when no entry-like API exists: test with a SHORT borrow, then take the
/// long borrow only on the path that returns it. Costs a second lookup. (For HashMap,
/// `clippy::map_entry` flags exactly this shape and tells you to use `entry` — we allow it here
/// only because the point is to show the general pattern for APIs without an entry method.)
#[allow(clippy::map_entry)]
pub fn get_default_double_lookup(map: &mut HashMap<u32, String>, key: u32) -> &mut String {
    if !map.contains_key(&key) {
        map.insert(key, String::new());
    }
    map.get_mut(&key).expect("just inserted")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works() {
        let mut m = HashMap::new();
        get_default(&mut m, 1).push('a');
        get_default_double_lookup(&mut m, 1).push('b');
        assert_eq!(m[&1], "ab");
    }
}
