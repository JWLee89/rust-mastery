//! b01 — E0382: borrow of moved value
//! Make it compile WITHOUT calling `.clone()` on the String.
//! Run: rustc --edition 2024 --crate-type lib broken/b01_use_after_move.rs
//! Hint: does `shout` need to own the String, or just read it?

pub fn shout(s: &str) -> String {
    s.to_uppercase()
}

pub fn greet() -> (String, String) {
    let name = String::from("ferris");
    let loud = shout(&name);
    (name, loud)
}
