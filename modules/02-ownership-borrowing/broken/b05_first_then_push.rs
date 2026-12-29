//! b05 — E0502: shared borrow still alive when the Vec is mutated
//! Make it compile; `report` must return the original first element and the new length.
//! Run: rustc --edition 2024 --crate-type lib broken/b05_first_then_push.rs
//! Hint: NLL ends a borrow at its last use. Can you reorder, or copy the i32 out?

pub fn report(v: &mut Vec<i32>) -> (i32, usize) {
    let first = &v[0];
    v.push(42);
    (*first, v.len())
}
