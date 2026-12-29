// Make it compile: the function signature is more specific than it needs to be.
//
// Run: rustc --edition 2024 --crate-type lib broken/b03_string_ref_param.rs
// Expected error: E0308 "mismatched types: expected `&String`, found `&str`"
//                 (twice: once for each over-specific parameter)
//
// Fix the *signatures* (not the call sites) so that `&str`, `&String`, arrays, and Vecs all work.
// clippy::ptr_arg would have warned you about both parameters.

pub fn count_matches(haystack: &String, needles: &Vec<String>) -> usize {
    needles.iter().filter(|n| haystack.contains(n.as_str())).count()
}

pub fn demo() -> usize {
    let owned = String::from("the quick brown fox");
    let a = count_matches(&owned, &vec!["quick".to_string()]);
    let b = count_matches("a literal haystack", &vec!["literal".to_string()]);
    let c = count_matches(&owned, &["fox", "dog"]);
    a + b + c
}
