// Make it compile (E0004). `match` must cover every possible value of the scrutinee.
// Values above 100 are "invalid". Don't use a bare `_` — use a range pattern.
// Run: rustc --edition 2024 --crate-type lib broken/b08_non_exhaustive.rs

pub fn grade(score: u8) -> char {
    match score {
        90..=100 => 'A',
        80..=89 => 'B',
        70..=79 => 'C',
        0..=69 => 'F',
    }
}
