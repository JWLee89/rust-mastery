//! # b01 — E0502: reusing a `Vec<&str>` that borrows a buffer you are about to overwrite
//!
//! **Why it fails:** `fields` lives across loop iterations and holds `&str`s pointing *into*
//! `line`. `line.clear()` and the next `read_line(&mut line)` need `&mut line` while those
//! borrows are still alive (the next `fields.clear()` uses them). If Rust allowed it, `fields`
//! would hold pointers into text that was just overwritten, or into a freed buffer if
//! `read_line` had to grow the String: a use-after-free, exactly what C++ lets you write.
//!
//! **Fixes, best first:**
//! 1. Do not store the borrows at all: count with an iterator (below). Zero allocations.
//! 2. If you really need the pieces, store *offsets* (`Vec<std::ops::Range<usize>>`) instead of
//!    references: offsets don't borrow `line`, so the Vec can be reused freely.
//! 3. Declare `fields` inside the loop (allocates per line; simplest when performance is not
//!    critical).
//! 4. Advanced trick: keep an empty `Vec<&'static str>` as allocation storage and, per line,
//!    convert it with `storage.into_iter().map(|_| unreachable!()).collect::<Vec<&str>>()`;
//!    std's in-place collect reuses the buffer. Clever, rarely worth it.

use std::io::BufRead;
use std::ops::Range;

pub fn field_counts(mut reader: impl BufRead) -> Vec<usize> {
    let mut line = String::new();
    let mut out = Vec::new();
    while reader.read_line(&mut line).unwrap() > 0 {
        // The borrow of `line` ends at the end of this statement.
        out.push(line.split_whitespace().count());
        line.clear();
    }
    out
}

/// Fix 2: reuse a Vec of byte ranges. The ranges are plain integers, so they don't borrow.
pub fn field_ranges_per_line(mut reader: impl BufRead) -> Vec<Vec<Range<usize>>> {
    let mut line = String::new();
    let mut ranges: Vec<Range<usize>> = Vec::new(); // reused scratch
    let mut out = Vec::new();
    while reader.read_line(&mut line).unwrap() > 0 {
        ranges.clear();
        let base = line.as_ptr() as usize;
        ranges.extend(line.split_whitespace().map(|f| {
            let start = f.as_ptr() as usize - base;
            start..start + f.len()
        }));
        out.push(ranges.clone()); // (only for the demo's return value)
        line.clear();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts() {
        assert_eq!(field_counts("a b c\n\n  x  \ny z".as_bytes()), vec![3, 0, 1, 2]);
    }

    #[test]
    fn ranges() {
        assert_eq!(field_ranges_per_line("ab  c\nd".as_bytes()), vec![vec![0..2, 4..5], vec![0..1]]);
    }
}
