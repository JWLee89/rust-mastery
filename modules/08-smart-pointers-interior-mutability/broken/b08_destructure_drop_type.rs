//! b08 — moving a field out of a type that implements `Drop` (E0509)
//!
//! Task: `into_parts` must hand back the `String` without cloning it.
//! Run:  rustc --edition 2024 --crate-type lib broken/b08_destructure_drop_type.rs
//!
//! Hint 1: If you could move `name` out, what would `Drop::drop` see when it runs later?
//! Hint 2: Make the field an `Option<String>` and `take()` it, or use `std::mem::take`.

pub struct Connection {
    name: String,
}

impl Drop for Connection {
    fn drop(&mut self) {
        println!("closing {}", self.name);
    }
}

impl Connection {
    pub fn into_name(self) -> String {
        self.name
    }
}
