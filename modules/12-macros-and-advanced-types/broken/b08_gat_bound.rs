// Make it compile: a lending iterator trait with a generic associated type (GAT).
// Run: rustc --edition 2024 --crate-type lib broken/b08_gat_bound.rs
// Expected error: "missing required bound on `Item`" (the compiler suggests `where Self: 'a`)
// Goal: add the bound the compiler asks for and explain WHY it is required.

pub trait LendingIterator {
    type Item<'a>;
    fn next(&mut self) -> Option<Self::Item<'_>>;
}
