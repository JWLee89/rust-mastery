// Make it compile: "for every even number, append its double to the end".
// Run: rustc --edition 2024 --crate-type lib broken/b01_push_while_iterating.rs
// Expected error: E0502 (cannot borrow `v` as mutable because it is also borrowed as immutable)
// Goal: keep the behaviour (append doubles of the ORIGINAL evens) without cloning the whole Vec
// if you can avoid it. Then explain why Rust forbids this when C++/Java allow it.

pub fn append_doubles(v: &mut Vec<i32>) {
    for x in v.iter() {
        if x % 2 == 0 {
            v.push(x * 2);
        }
    }
}
