//! b06 — E0505: cannot move out of value because it is borrowed
//! Make it compile. `consume` must still take ownership of the Vec.
//! Run: rustc --edition 2024 --crate-type lib broken/b06_move_while_borrowed.rs

pub fn consume(v: Vec<String>) -> usize {
    v.len()
}

pub fn run() -> (usize, usize) {
    let v = vec![String::from("a"), String::from("bb")];
    let longest = v.iter().map(|s| s.len()).max();
    let first = &v[0];
    let n = consume(v);
    (n, first.len() + longest.unwrap_or(0))
}
