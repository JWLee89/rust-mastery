//! b08 — a type holding a raw pointer is `!Send` (E0277)
//!
//! Task: make `spawn_and_sum` compile by declaring (soundly!) that `Buffer` is `Send`.
//! Run:  rustc --edition 2024 --crate-type lib broken/b08_raw_pointer_not_send.rs
//!
//! Hint 1: Auto traits are computed from fields. `NonNull<T>` is deliberately `!Send` and
//!         `!Sync`, so the author of `Buffer` must decide.
//! Hint 2: `Buffer` uniquely owns its allocation, like `Box<[u64]>`. Write
//!         `unsafe impl Send for Buffer {}` with a `// SAFETY:` comment that says why.
//!         Would `Sync` also be sound? (Look at which methods take `&self`.)

use std::ptr::NonNull;

pub struct Buffer {
    ptr: NonNull<u64>,
    len: usize,
}

impl Buffer {
    pub fn from_vec(v: Vec<u64>) -> Buffer {
        let b = Box::leak(v.into_boxed_slice());
        Buffer { len: b.len(), ptr: NonNull::from(b).cast() }
    }

    pub fn as_slice(&self) -> &[u64] {
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        let slice = std::ptr::slice_from_raw_parts_mut(self.ptr.as_ptr(), self.len);
        drop(unsafe { Box::from_raw(slice) });
    }
}

pub fn spawn_and_sum(b: Buffer) -> u64 {
    std::thread::spawn(move || b.as_slice().iter().sum()).join().unwrap()
}
