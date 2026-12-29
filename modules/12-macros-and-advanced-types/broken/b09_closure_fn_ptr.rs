// Make it compile: a table of operations stored as plain function pointers.
// Run: rustc --edition 2024 --crate-type lib broken/b09_closure_fn_ptr.rs
// Expected error: E0308 (closures can only be coerced to `fn` types if they do not capture any variables)
// Goal: keep `offset` a runtime parameter. Two valid fixes: change the table type to hold
// `Box<dyn Fn(i32) -> i32>`, or keep `fn` pointers and pass the offset as an argument instead.

pub fn table(offset: i32) -> Vec<fn(i32) -> i32> {
    vec![|x| x * 2, |x| x + offset]
}
