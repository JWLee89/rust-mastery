//! # ex02 — `strings!`: a `vec!` look-alike with two arms
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Goal:** write `strings!`, which builds a `Vec<String>` from anything that implements
//! `Display` (via `ToString`). It mirrors the two forms of `vec!`:
//!
//! ```text
//! strings![]                 // Vec::new()
//! strings!["a", 'b', 3]      // vec!["a".to_string(), 'b'.to_string(), 3.to_string()]
//! strings!["a", "b",]        // trailing comma allowed
//! strings!["ab"; 3]          // vec!["ab", "ab", "ab"] as Strings (element evaluated ONCE, then cloned)
//! ```
//!
//! Also write `strings_cap!` (tiny bonus): same list form, but returns the `Vec` with
//! **exactly** `n` capacity, where `n` is the number of elements.
//!
//! **Concepts:** multiple macro arms tried top to bottom, `expr` fragments, separators `,` vs `;`,
//! fully qualified trait calls in expansions (`::std::string::ToString::to_string(&$e)`), why
//! `vec![x; n]` requires `Clone` and evaluates `x` once.
//!
//! **Hints (progressive):**
//! 1. Two arms: `($e:expr; $n:expr)` and `($($e:expr),* $(,)?)`. Does the order of arms matter here?
//!    Try both orders and read the error (or lack of one).
//! 2. For the repeat arm, convert once then delegate: `::std::vec![s; n]` where `s` is the `String`.
//! 3. Write `::std::string::ToString::to_string(&$e)` instead of `$e.to_string()`: method syntax
//!    can be hijacked by an inherent `to_string` method on the caller's type; the path cannot.
//!
//! **Run:** `cargo test -p m12-exercises ex02`

/// `Vec<String>` from `Display` values. See the module docs.
macro_rules! strings {
    // Repeat form first or second? Both work: `a; n` cannot match `$($e:expr),*` (a `;` is not a
    // `,`), and `a, b` cannot match `$e:expr; $n:expr`. Arms are tried in order and the first one
    // that matches wins, so for overlapping arms put the most specific first.
    ($e:expr; $n:expr) => {
        // `vec![elem; n]` evaluates `elem` once and clones it n-1 times. We keep that contract.
        ::std::vec![::std::string::ToString::to_string(&$e); $n]
    };
    ($($e:expr),* $(,)?) => {
        // `vec!` already pre-sizes exactly (it builds a boxed slice and converts it into a Vec).
        ::std::vec![$(::std::string::ToString::to_string(&$e)),*]
    };
}

/// Same list form as `strings!`, but builds the `Vec` by hand with an exact capacity.
macro_rules! strings_cap {
    ($($e:expr),* $(,)?) => {{
        let mut v = ::std::vec::Vec::with_capacity(<[()]>::len(&[$({ let _ = stringify!($e); }),*]));
        $( v.push(::std::string::ToString::to_string(&$e)); )*
        v
    }};
}

// Alternative approaches: a generic function `fn strings<T: Display>(items: &[T]) -> Vec<String>`
// works when all items have ONE type. The macro's advantage is heterogeneous arguments
// (`"a", 'b', 3` in one call): each element is its own expression with its own type. That is the
// "macro vs generics" question in miniature: use a function until you need syntax or
// heterogeneity a function cannot express.

#[cfg(test)]
mod tests {
    #[test]
    fn empty() {
        let v: Vec<String> = strings![];
        assert!(v.is_empty());
    }

    #[test]
    fn mixed_display_types() {
        let v: Vec<String> = strings!["a", 'b', 3, 4.5, true];
        assert_eq!(v, ["a", "b", "3", "4.5", "true"]);
    }

    #[test]
    fn trailing_comma() {
        let v: Vec<String> = strings!["x", "y",];
        assert_eq!(v, ["x", "y"]);
    }

    #[test]
    fn repeat_form() {
        let v: Vec<String> = strings!["ab"; 3];
        assert_eq!(v, ["ab", "ab", "ab"]);
        let none: Vec<String> = strings!["z"; 0];
        assert!(none.is_empty());
    }

    #[test]
    fn repeat_form_evaluates_element_once() {
        let mut calls = 0;
        let mut make = || {
            calls += 1;
            "hi"
        };
        let v: Vec<String> = strings![make(); 4];
        assert_eq!(v.len(), 4);
        assert_eq!(calls, 1);
    }

    #[test]
    fn expressions_as_elements() {
        let name = "rust";
        let v: Vec<String> = strings![name.len() * 2, format!("{name}!"), name];
        assert_eq!(v, ["8", "rust!", "rust"]);
    }

    #[test]
    fn inherent_to_string_does_not_hijack() {
        // A type with an inherent `to_string` that would win over the trait method with
        // method-call syntax. The macro must use the `Display` impl.
        struct Tricky;
        impl Tricky {
            #[allow(clippy::inherent_to_string_shadow_display, dead_code)]
            fn to_string(&self) -> String {
                "inherent".into()
            }
        }
        impl std::fmt::Display for Tricky {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("display")
            }
        }
        let v: Vec<String> = strings![Tricky];
        assert_eq!(v, ["display"]);
    }

    #[test]
    fn exact_capacity() {
        let v: Vec<String> = strings_cap!["a", "b", "c"];
        assert_eq!(v, ["a", "b", "c"]);
        assert_eq!(v.capacity(), 3);
        let e: Vec<String> = strings_cap![];
        assert_eq!(e.capacity(), 0);
    }
}
