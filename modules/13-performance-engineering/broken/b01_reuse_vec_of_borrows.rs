// Make it compile: count the fields on every line of a reader, reusing BOTH the line buffer
// and the Vec of fields across iterations (no allocation per line).
// Run: rustc --edition 2024 --crate-type lib broken/b01_reuse_vec_of_borrows.rs
// Expected error: E0502 (cannot borrow `line` as mutable because it is also borrowed as immutable)
// Goal: keep "no allocation per line". Explain why the borrow checker is right: what would
// `fields` point to after `line.clear()` and the next `read_line`?

use std::io::BufRead;

pub fn field_counts(mut reader: impl BufRead) -> Vec<usize> {
    let mut line = String::new();
    let mut fields: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    while reader.read_line(&mut line).unwrap() > 0 {
        fields.clear();
        fields.extend(line.split_whitespace());
        out.push(fields.len());
        line.clear();
    }
    out
}
