// FIXED. `&String` and `&Vec<String>` only accept exactly those types. Borrow the *contents*:
// `&str` for the haystack and a slice of anything string-like for the needles. Deref coercion
// still lets callers pass `&String` / `&Vec<String>`.

pub fn count_matches<S: AsRef<str>>(haystack: &str, needles: &[S]) -> usize {
    needles
        .iter()
        .filter(|n| haystack.contains(n.as_ref()))
        .count()
}

pub fn demo() -> usize {
    let owned = String::from("the quick brown fox");
    let a = count_matches(&owned, &["quick".to_string()]); // no `vec!` needed (clippy::useless_vec)
    let b = count_matches("a literal haystack", &["literal".to_string()]);
    let c = count_matches(&owned, &["fox", "dog"]);
    a + b + c
}

#[cfg(test)]
mod tests {
    #[test]
    fn demo_counts() {
        assert_eq!(super::demo(), 3);
    }
}
