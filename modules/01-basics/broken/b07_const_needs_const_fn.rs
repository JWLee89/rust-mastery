// Make it compile (E0015). `const` items are evaluated at compile time, so they can only
// call `const fn`s. Fix it by changing ONE word (not by inlining the arithmetic).
// Run: rustc --edition 2024 --crate-type lib broken/b07_const_needs_const_fn.rs

fn kib(n: usize) -> usize {
    n * 1024
}

pub const BUFFER_SIZE: usize = kib(64);
pub static ZEROES: [u8; BUFFER_SIZE] = [0; BUFFER_SIZE];
