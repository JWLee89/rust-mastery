//! b09 — "lifetime may not live long enough": `Box<dyn Trait>` defaults to `+ 'static`.
//!
//! **Why it fails:** in a function signature, `Box<dyn Fn(&str) -> bool>` means
//! `Box<dyn Fn(&str) -> bool + 'static>` (default trait-object lifetime: `'static` for `Box<dyn _>`,
//! `'a` for `&'a dyn _`). The closure captures `banned: &'a [String]`, so it is only valid for
//! `'a`, not forever.
//!
//! **Fix:** spell the shorter bound: `Box<dyn Fn(&str) -> bool + 'a>`. The returned box may now
//! live as long as the borrowed slice does. (Cloning `banned` into the closure would also
//! work, but costs allocations: the exercise said no.)

pub fn make_validator<'a>(banned: &'a [String]) -> Box<dyn Fn(&str) -> bool + 'a> {
    Box::new(move |s: &str| !banned.iter().any(|b| b == s))
}

#[cfg(test)]
mod tests {
    #[test]
    fn validator_borrows() {
        let banned = vec!["spam".to_string()];
        let ok = super::make_validator(&banned);
        assert!(ok("ham"));
        assert!(!ok("spam"));
    }
}
