//! # ex09 — std macros dissected: re-implement `vec!`, `matches!`, `assert!` and `write!`
//!
//! **Difficulty:** ★★
//!
//! **Goal:** the best way to understand std's macros is to rebuild them. Write:
//!
//! * `my_vec![]`, `my_vec![a, b, c]`, `my_vec![elem; n]`: like `vec!`. The list form must build
//!   the `Vec` the way std does: a boxed array converted with `<[_]>::into_vec` (one exact
//!   allocation, no pushes). The repeat form must evaluate `elem` **once** and clone it.
//! * `my_matches!(expr, pattern)` and `my_matches!(expr, pattern if guard)`: like `matches!`.
//!   Or-patterns (`A | B`) must work.
//! * `my_assert!(cond)` panics with `assertion failed: <cond as written>`;
//!   `my_assert!(cond, "fmt", args...)` panics with the formatted message only (exactly like std).
//! * `my_write!(dst, "fmt", args...)`: like `write!`, i.e. `dst.write_fmt(format_args!(...))`.
//!   It must work for both `std::fmt::Write` (String) and `std::io::Write` (`Vec<u8>`).
//! * `render_table(rows)` using **your** `my_write!` on a `String`, see the tests for the format.
//!
//! **Concepts:** how `vec!` avoids reallocation, the `pat` fragment (accepts top-level `|` since
//! edition 2021), `stringify!`, `format_args!` (the zero-allocation core of every formatting macro),
//! duck-typed method calls in expansions (`write!` works with any type that has `write_fmt`).
//!
//! **Hints (progressive):**
//! 1. List form: `<[_]>::into_vec(::std::boxed::Box::new([$($x),*]))`. Empty form:
//!    `::std::vec::Vec::new()` (an empty array would need a type annotation anyway).
//! 2. Repeat form: `{ let mut v = Vec::with_capacity(n); v.resize(n, elem); v }` needs only
//!    `Clone`, evaluates `elem` once, allocates once.
//! 3. `my_matches!`: `match $e { $p $(if $g)? => true, _ => false }`.
//! 4. `my_assert!`: `if !$cond { panic!(concat!("assertion failed: ", stringify!($cond))) }`.
//! 5. `render_table`: `use std::fmt::Write as _;` brings `write_fmt` into scope for `String`.
//!    `{:<w$}` pads to a width given as a named argument.
//!
//! **Run:** `cargo test -p m12-exercises ex09`

macro_rules! my_vec {
    () => {
        ::std::vec::Vec::new()
    };
    ($elem:expr; $n:expr) => {{
        // Evaluate both exactly once, in source order (std evaluates `elem` before `n` too).
        let elem = $elem;
        let n = $n;
        let mut v = ::std::vec::Vec::with_capacity(n);
        // `resize` clones n-1 times and moves the original in last: no wasted clone.
        v.resize(n, elem);
        v
    }};
    ($($x:expr),+ $(,)?) => {
        // This is (modulo an internal `box_new` intrinsic) exactly what std's `vec!` expands to:
        // build `[T; N]` directly on the heap, then reinterpret the `Box<[T]>` as a `Vec<T>` with
        // len == capacity == N. One allocation, no growth, no per-element push.
        <[_]>::into_vec(::std::boxed::Box::new([$($x),+]))
    };
}

macro_rules! my_matches {
    // `pat` matches top-level or-patterns (`Some(1) | None`) in edition 2021+.
    // `$(if $guard:expr)?` makes the guard optional. A `pat` fragment may be followed by `if`.
    ($e:expr, $p:pat $(if $guard:expr)? $(,)?) => {
        match $e {
            $p $(if $guard)? => true,
            _ => false,
        }
    };
}

macro_rules! my_assert {
    ($cond:expr $(,)?) => {
        if !$cond {
            // `concat!` + `stringify!` build the message at compile time: one `&'static str`,
            // no runtime formatting on the panic path.
            panic!(concat!("assertion failed: ", stringify!($cond)))
        }
    };
    ($cond:expr, $($arg:tt)+) => {
        if !$cond {
            panic!($($arg)+)
        }
    };
}

macro_rules! my_write {
    // No trait is named: method resolution picks `fmt::Write::write_fmt` or `io::Write::write_fmt`
    // depending on the destination type, which is how std's `write!` supports both.
    ($dst:expr, $($arg:tt)*) => {
        $dst.write_fmt(format_args!($($arg)*))
    };
}

/// Renders rows as a left-aligned two-column table. The name column is as wide as the longest
/// name; each line ends with `\n`. Empty input gives an empty string.
///
/// ```text
/// apple  | 3
/// kiwi   | 12
/// banana | 7
/// ```
pub fn render_table(rows: &[(&str, u32)]) -> String {
    use std::fmt::Write as _;
    let width = rows.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    let mut out = String::new();
    for (name, qty) in rows {
        // Writing into a String cannot fail; `fmt::Write for String` always returns Ok.
        // `let _ =` documents that we deliberately ignore the Result (clippy is fine with it).
        let _ = my_write!(out, "{name:<width$} | {qty}\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn my_vec_forms() {
        let empty: Vec<i32> = my_vec![];
        let list = my_vec![1, 2, 3];
        let trailing = my_vec!["a", "b",];
        let rep = my_vec![String::from("x"); 3];
        assert!(empty.is_empty());
        assert_eq!(list, [1, 2, 3]);
        assert_eq!(trailing, ["a", "b"]);
        assert_eq!(rep, ["x", "x", "x"]);
    }

    #[test]
    fn my_vec_list_is_exactly_sized() {
        let v = my_vec![1u8, 2, 3, 4, 5];
        assert_eq!(v.capacity(), 5);
    }

    #[test]
    fn my_vec_repeat_evaluates_once_and_handles_zero() {
        let mut calls = 0;
        let mut make = || {
            calls += 1;
            vec![0u8; 2]
        };
        let v = my_vec![make(); 4];
        assert_eq!(v.len(), 4);
        assert_eq!(v.capacity(), 4);
        let none: Vec<Vec<u8>> = my_vec![make(); 0];
        assert!(none.is_empty());
        assert_eq!(calls, 2);
    }

    #[test]
    fn my_matches_basic_and_or_patterns() {
        let x = Some(3);
        assert!(my_matches!(x, Some(_)));
        assert!(!my_matches!(x, None));
        assert!(my_matches!(x, Some(1) | Some(3)));
        assert!(my_matches!('k', 'a'..='z'));
        assert!(!my_matches!('K', 'a'..='z'));
    }

    #[test]
    fn my_matches_with_guard() {
        let x = Some(10);
        assert!(my_matches!(x, Some(n) if n > 5));
        assert!(!my_matches!(x, Some(n) if n > 50));
        assert!(!my_matches!(None::<i32>, Some(n) if n > 5));
    }

    #[test]
    fn my_assert_passes() {
        let x = 11;
        my_assert!(x > 10);
        my_assert!(x > 10, "x was {}", x);
    }

    #[test]
    #[should_panic(expected = "assertion failed: x > 10")]
    fn my_assert_default_message_is_the_source_text() {
        let x = 3;
        my_assert!(x > 10);
    }

    #[test]
    #[should_panic(expected = "x was 3")]
    fn my_assert_custom_message() {
        let x = 3;
        my_assert!(x > 10, "x was {}", x);
    }

    #[test]
    fn my_write_fmt_and_io() {
        use std::fmt::Write as _;
        let mut s = String::new();
        my_write!(s, "{}-{}", 1, "two").unwrap();
        assert_eq!(s, "1-two");

        // io::Write for Vec<u8>. Import it in a separate scope to avoid ambiguity with fmt::Write.
        {
            use std::io::Write as _;
            let mut bytes: Vec<u8> = Vec::new();
            my_write!(bytes, "{:03}", 7).unwrap();
            assert_eq!(bytes, b"007");
        }
    }

    #[test]
    fn table_rendering() {
        let t = render_table(&[("apple", 3), ("kiwi", 12), ("banana", 7)]);
        assert_eq!(t, "apple  | 3\nkiwi   | 12\nbanana | 7\n");
        assert_eq!(render_table(&[]), "");
        assert_eq!(render_table(&[("x", 0)]), "x | 0\n");
    }
}
