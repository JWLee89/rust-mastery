// Make it compile: build a cheap "length reporter" closure, then keep mutating the Vec.
// Run: rustc --edition 2024 --crate-type lib broken/b08_rpit_captures.rs
// Expected error: E0502 (cannot borrow `v` as mutable because it is also borrowed as immutable)
// Goal: change ONLY the signature of `len_reporter`. In edition 2021 this compiled; in edition
// 2024 a return-position `impl Trait` captures ALL in-scope generic params *including lifetimes*.
// Tell the compiler the returned closure captures nothing borrowed.

pub fn len_reporter(v: &[i32]) -> impl Fn() -> usize {
    let n = v.len();
    move || n
}

pub fn demo() -> usize {
    let mut v = vec![1, 2, 3];
    let report = len_reporter(&v);
    v.push(4);
    report() + v.len()
}
