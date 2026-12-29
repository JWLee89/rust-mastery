// Make it compile: box a validator closure that borrows a list of banned words.
// Run: rustc --edition 2024 --crate-type lib broken/b09_box_dyn_static.rs
// Expected error: "lifetime may not live long enough" (returning this value requires that `'a`
// must outlive `'static`)
// Goal: keep borrowing `banned` (no cloning). Hint: what lifetime does `Box<dyn Fn(&str) -> bool>`
// default to in a function signature, and how do you spell a shorter one?

pub fn make_validator<'a>(banned: &'a [String]) -> Box<dyn Fn(&str) -> bool> {
    Box::new(move |s: &str| !banned.iter().any(|b| b == s))
}
