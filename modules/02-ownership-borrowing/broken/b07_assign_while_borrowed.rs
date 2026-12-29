//! b07 — E0506: cannot assign to value because it is borrowed
//! Make it compile; the function must return (old value, new value).
//! Run: rustc --edition 2024 --crate-type lib broken/b07_assign_while_borrowed.rs
//! Hint: `std::mem::replace` returns the old value.

pub fn bump(counter: &mut String) -> (String, String) {
    let old: &String = &*counter;
    *counter = format!("{old}+1");
    (old.clone(), counter.clone())
}
