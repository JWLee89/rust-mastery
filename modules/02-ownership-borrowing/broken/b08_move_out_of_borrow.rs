//! b08 — E0507: cannot move out of a mutable reference / index
//! Make it compile WITHOUT `.clone()`. Each function should hand back the
//! owned String and leave something valid behind.
//! Run: rustc --edition 2024 --crate-type lib broken/b08_move_out_of_borrow.rs
//! Hint: `std::mem::take`, `Option::take`, `Vec::swap_remove`.

pub struct Slot {
    pub name: String,
    pub pending: Option<String>,
}

pub fn take_name(slot: &mut Slot) -> String {
    slot.name
}

pub fn take_pending(slot: &mut Slot) -> Option<String> {
    slot.pending
}

pub fn take_third(v: &mut Vec<String>) -> String {
    v[2]
}
