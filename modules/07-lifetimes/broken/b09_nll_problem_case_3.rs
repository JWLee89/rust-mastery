//! b09 — NLL problem case #3: conditionally returning a borrow (E0499)
//!
//! This code is actually SOUND, and the next-generation borrow checker (Polonius) accepts it.
//! Today's NLL checker rejects it. Find a workaround that compiles on stable.
//! Run:  rustc --edition 2024 --crate-type lib broken/b09_nll_problem_case_3.rs
//!
//! Hint 1: Because the `&mut` is returned on one path, NLL extends the borrow to the END of the function on ALL paths.
//! Hint 2: Use the entry API, or check with a SHARED/short borrow first (`contains_key`) and borrow again.

use std::collections::HashMap;

pub fn get_default<'m>(map: &'m mut HashMap<u32, String>, key: u32) -> &'m mut String {
    if let Some(v) = map.get_mut(&key) {
        return v;
    }
    map.insert(key, String::new());
    map.get_mut(&key).unwrap()
}
