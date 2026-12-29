//! b11 — E0716: temporary value dropped while borrowed
//! Make it compile. Explain to yourself WHEN the temporary String is dropped.
//! Run: rustc --edition 2024 --crate-type lib broken/b11_temporary_dropped.rs

pub fn trimmed_len(raw: &str) -> usize {
    let t: &str = raw.to_lowercase().trim();
    t.len()
}
