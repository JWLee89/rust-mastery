//! b12 — E0502 / E0499 via a closure capture (preview of module 05)
//! A closure that mutates `count` holds a unique borrow of it for as long as
//! the closure is alive. Make it compile, keeping the closure.
//! Run: rustc --edition 2024 --crate-type lib broken/b12_closure_and_mutation.rs

pub fn count_calls() -> u32 {
    let mut count = 0;
    let mut inc = || count += 1;
    inc();
    println!("so far: {count}");
    inc();
    count
}
