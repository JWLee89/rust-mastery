//! b05 — E0502 in "get, else insert, return a reference" (NLL problem case #3).
//!
//! **Why it fails:** the reference returned from `cache.get` flows into the return value, so the
//! borrow checker must keep `*cache` borrowed for the whole `'a` — *on every path*, including
//! the path where we didn't return. Today's borrow checker (NLL) can't see that the borrow is
//! only needed on the `Some` path. (The next-generation checker, Polonius, accepts this code.)
//!
//! **Fix:** the entry API does the lookup once and hands back a `&mut V` either way. It is also
//! faster: one hash + probe instead of up to three.

use std::collections::HashMap;

pub fn get_or_compute(cache: &mut HashMap<u64, String>, key: u64) -> &String {
    cache.entry(key).or_insert_with(|| format!("value-{key}"))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    #[test]
    fn computes_once() {
        let mut c = HashMap::new();
        assert_eq!(super::get_or_compute(&mut c, 7), "value-7");
        c.insert(7, "changed".to_string());
        assert_eq!(super::get_or_compute(&mut c, 7), "changed");
    }
}
