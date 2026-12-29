//! # ex01 — `hashmap!`: your first `macro_rules!`
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Goal:** write a `hashmap!` macro, exported from the crate, that builds a
//! `std::collections::HashMap` from `key => value` pairs:
//!
//! ```text
//! hashmap!{}                          // empty map
//! hashmap!{ "a" => 1, "b" => 2 }      // two entries
//! hashmap!{ "a" => 1, "b" => 2, }     // trailing comma allowed
//! hashmap!{ k.clone() => f(x) }       // keys and values are arbitrary expressions
//! ```
//!
//! Requirements:
//! * Keys and values are evaluated **once each, left to right**.
//! * Later duplicates overwrite earlier ones (that's just `insert`).
//! * Pre-size the map: `HashMap::with_capacity(n)` where `n` is the number of pairs. Count the
//!   pairs **at compile time** (no `Vec`, no runtime counting).
//! * The macro must work from *any* module or downstream crate: use `#[macro_export]` and refer to
//!   `HashMap` by an absolute path (`::std::collections::HashMap`) so the caller does not need a `use`.
//!
//! **Concepts:** `macro_rules!`, fragment specifiers (`expr`), repetition `$( ... ),*`, optional
//! trailing separator `$(,)?`, `#[macro_export]`, absolute paths in expansions.
//!
//! **Hints (progressive):**
//! 1. Matcher: `($($k:expr => $v:expr),* $(,)?)`. `=>` may follow an `expr` fragment
//!    (the follow-set of `expr` is `=>`, `,` and `;`).
//! 2. Transcriber: a block expression `{{ let mut m = ...; $( m.insert($k, $v); )* m }}`. The
//!    double braces: the outer pair delimits the transcriber, the inner pair is a block expression.
//! 3. Compile-time count: build an array literal with one zero-sized `()` per pair and take its
//!    length with `<[()]>::len(&[...])` (a plain `[].len()` cannot infer the element type when
//!    there are zero pairs). You must mention `$k` inside that repetition (so the engine knows what to repeat),
//!    but without evaluating it a second time: `stringify!($k)` is a harmless string literal.
//! 4. `#[macro_export]` places the macro at the **crate root**: call it as `crate::hashmap!` inside
//!    this crate (`m12_exercises::hashmap!` from outside).
//!
//! **Run:** `cargo test -p m12-exercises ex01`

/// Builds a `HashMap` from `key => value` pairs. See the module docs.
#[macro_export]
macro_rules! hashmap {
    // `$(,)?` accepts an optional trailing comma. Accepting it is what users expect from
    // `vec!`-like macros (std's `vec!` does the same).
    ($($k:expr => $v:expr),* $(,)?) => {{
        // Compile-time count: an array literal of unit values, one per pair. `[(); N].len()` is
        // a constant the optimizer folds away; `()` is zero-sized, so the array is 0 bytes.
        // We must *mention* `$k` inside the repetition so the engine knows what to repeat over,
        // but must not evaluate it twice, so we only `stringify!` it (a string literal, no side
        // effects).
        // `<[()]>::len` (not `[..].len()`) so that zero pairs still type-checks: an empty `[]` alone
        // would leave the element type unknown (E0282).
        let cap = <[()]>::len(&[$({ let _ = stringify!($k); }),*]);
        // Absolute path: the expansion is pasted into the caller's code, where `HashMap` may not
        // be imported (or may even be a different type!). `::std::...` always resolves.
        let mut map = ::std::collections::HashMap::with_capacity(cap);
        $(
            map.insert($k, $v);
        )*
        map
    }};
}

// Alternative approaches:
// * `HashMap::from([(k1, v1), (k2, v2)])` (since 1.56) needs no macro at all for literal maps.
//   The macro still wins when you want the `=>` syntax or to avoid the temporary array of pairs.
// * A recursive `count!` (see ex03) instead of the unit array: same result, slower to compile.

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    #[test]
    fn empty_map() {
        let m: HashMap<&str, i32> = crate::hashmap! {};
        assert!(m.is_empty());
    }

    #[test]
    fn two_entries() {
        let m: HashMap<&str, i32> = crate::hashmap! { "a" => 1, "b" => 2 };
        assert_eq!(m.len(), 2);
        assert_eq!(m["a"], 1);
        assert_eq!(m["b"], 2);
    }

    #[test]
    fn trailing_comma_is_accepted() {
        let m: HashMap<&str, i32> = crate::hashmap! { "x" => 10, };
        assert_eq!(m.get("x"), Some(&10));
    }

    #[test]
    fn later_duplicates_win() {
        let m: HashMap<&str, i32> = crate::hashmap! { "k" => 1, "k" => 2 };
        assert_eq!(m.len(), 1);
        assert_eq!(m["k"], 2);
    }

    #[test]
    fn arbitrary_expressions() {
        let base = String::from("key");
        let m: HashMap<String, usize> = crate::hashmap! {
            format!("{base}-1") => 1 + 1,
            base.clone() + "-2" => base.len(),
        };
        assert_eq!(m["key-1"], 2);
        assert_eq!(m["key-2"], 3);
    }

    #[test]
    fn each_expression_evaluated_once_in_order() {
        let mut log = Vec::new();
        let mut next = |tag: &'static str| {
            log.push(tag);
            log.len()
        };
        let m: HashMap<usize, usize> =
            crate::hashmap! { next("k1") => next("v1"), next("k2") => next("v2") };
        assert_eq!(log, ["k1", "v1", "k2", "v2"]);
        assert_eq!(m[&1], 2);
        assert_eq!(m[&3], 4);
    }

    #[test]
    fn capacity_is_preallocated() {
        let m: HashMap<i32, i32> = crate::hashmap! { 1 => 1, 2 => 2, 3 => 3, 4 => 4, 5 => 5 };
        assert!(m.capacity() >= 5);
    }

    #[test]
    fn usable_without_imports() {
        mod inner {
            pub fn make() -> std::collections::HashMap<char, bool> {
                crate::hashmap! { 'y' => true }
            }
        }
        assert!(inner::make()[&'y']);
    }
}
