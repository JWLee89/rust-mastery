// Make it compile (E0277). Arrays and slices are indexed by `usize` only.
// `offset` may be negative: return None if the resulting index is out of range.
// Your fix should contain no `as` at all (think about what `-1i64 as usize` would be).
// Run: rustc --edition 2024 --crate-type lib broken/b10_usize_index.rs

pub fn get_relative(arr: [i32; 5], base: usize, offset: i64) -> Option<i32> {
    let idx = base as i64 + offset;
    if idx < 0 || idx >= 5 {
        return None;
    }
    Some(arr[idx])
}
