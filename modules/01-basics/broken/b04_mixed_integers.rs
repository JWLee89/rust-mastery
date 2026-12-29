// Make it compile (E0308 / E0277). Rust never converts between integer types implicitly.
// Fix it *without* `as`: choose the conversion that cannot lose information.
// Run: rustc --edition 2024 --crate-type lib broken/b04_mixed_integers.rs

pub fn total_bytes(header_len: u32, body_len: u64) -> u64 {
    header_len + body_len
}
