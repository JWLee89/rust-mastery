//! b14 — E0382: use of partially moved value
//! Make it compile. `describe` must use BOTH the moved-out `title` and the whole `doc`.
//! Run: rustc --edition 2024 --crate-type lib broken/b14_partial_move.rs
//! Hint: borrow the field (`&doc.title`), or move the field out last.

pub struct Doc {
    pub title: String,
    pub body: String,
}

pub fn word_count(d: &Doc) -> usize {
    d.body.split_whitespace().count()
}

pub fn describe(doc: Doc) -> (String, usize) {
    let title = doc.title;
    let words = word_count(&doc);
    (title, words)
}
