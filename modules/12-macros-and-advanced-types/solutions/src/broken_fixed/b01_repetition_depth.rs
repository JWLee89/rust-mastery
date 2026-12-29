//! b01 — "variable `v` is still repeating at this depth".
//!
//! **Why it fails:** `$v` was captured inside `$( ... ),*`, so it is not *one* expression but a
//! *list* of them. In the transcriber it may only appear inside a `$( ... )` repetition of the same
//! depth, because the macro engine needs to know how many copies to emit. The `.map(|(k, _)| (k, $v))`
//! line uses `$v` outside any repetition, which is meaningless ("which `v`?").
//!
//! **Fix:** emit each pair once, inside the repetition, and drop the bogus `.map`. A rule of thumb:
//! every `$x` captured at depth N must be used at depth N (all repetitions nested the same way).

macro_rules! pairs {
    ($($k:ident = $v:expr),* $(,)?) => {
        vec![$((stringify!($k), $v)),*]
    };
}

pub fn demo() -> Vec<(&'static str, i32)> {
    pairs!(a = 1, b = 2 + 3)
}

#[cfg(test)]
mod tests {
    #[test]
    fn builds_pairs() {
        assert_eq!(super::demo(), vec![("a", 1), ("b", 5)]);
    }
}
