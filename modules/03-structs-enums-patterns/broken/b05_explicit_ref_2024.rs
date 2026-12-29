//! b05 — edition 2024: binding modifiers inside implicitly-borrowing patterns
//! Both functions compiled in edition 2021. In edition 2024 writing `ref`, `mut`
//! or `&` inside a pattern that is *already* implicitly borrowing (because you
//! matched a reference with a non-reference pattern) is a hard error.
//! Fix both. `bump` must actually increment `pair.0` (the 2021 version silently
//! modified a *copy* — a real bug the new rule catches!).
//! Run: rustc --edition 2024 --crate-type lib broken/b05_explicit_ref_2024.rs
//! Hint: drop the `ref`; for `bump`, what type does `a` get without `mut`?

pub fn name_len(v: &Option<String>) -> usize {
    match v {
        Some(ref s) => s.len(),
        None => 0,
    }
}

pub fn bump(pair: &mut (u32, u32)) {
    let (mut a, _) = pair;
    a += 1;
}
