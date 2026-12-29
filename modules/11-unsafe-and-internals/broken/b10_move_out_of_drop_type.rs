//! b10 — moving a field out of a type that implements `Drop` (E0509)
//!
//! Task: implement `into_parts` so it returns the buffer and length *without* running
//! `Tracked::drop` and without cloning.
//! Run:  rustc --edition 2024 --crate-type lib broken/b10_move_out_of_drop_type.rs
//!
//! Hint 1: If you could move `buf` out, `Tracked::drop` would later run on a half-moved
//!         value. So Rust forbids destructuring types with a `Drop` impl.
//! Hint 2: `let this = ManuallyDrop::new(self);` then `ptr::read(&this.buf)`. This is how
//!         `MyVec::into_iter` (ex11) takes the `RawVec` out of a `MyVec`.

pub struct Tracked {
    buf: Vec<u8>,
    len: usize,
}

impl Drop for Tracked {
    fn drop(&mut self) {
        println!("dropping Tracked with {} bytes", self.len);
    }
}

impl Tracked {
    pub fn into_parts(self) -> (Vec<u8>, usize) {
        let Tracked { buf, len } = self;
        (buf, len)
    }
}
