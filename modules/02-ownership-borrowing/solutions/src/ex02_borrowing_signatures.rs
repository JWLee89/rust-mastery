//! # ex02 — Choosing the right parameter type ★
//!
//! **Goal:** practice the single most common ownership decision you make:
//! "does this function need to *read*, *modify*, or *own* its input?"
//! The signatures are given (they are already the idiomatic ones). Implement the
//! bodies, then read the tests: notice that `&str` / `&[T]` parameters accept
//! literals, `String`s, arrays, and `Vec`s alike via deref coercion.
//!
//! **Concepts:** `&str` over `&String` (clippy `ptr_arg`), `&[T]` over `&Vec<T>`,
//! `&mut` out-parameters that reuse a buffer, taking `String` by value to *reuse its
//! allocation* (moves are cheap: 24 bytes, no heap copy).
//!
//! **Hints:**
//! 1. `str::chars`, `char::is_ascii_alphabetic`, `matches!`.
//! 2. `push_str` / `write!` append to an existing `String` without a new allocation
//!    (if capacity suffices).
//! 3. `String::make_ascii_uppercase` mutates in place. `into_shouted` must not allocate:
//!    the test checks that the returned String has the same heap pointer.
//!
//! Run: `cargo test -p m02-exercises ex02`

/// Count ASCII vowels (a, e, i, o, u, either case). Reads only => `&str`.
pub fn count_vowels(s: &str) -> usize {
    // `matches!` compiles to a tight comparison; no allocation, single pass.
    s.chars()
        .filter(|c| matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u'))
        .count()
}

/// Largest element, or `None` for an empty slice. Reads only => `&[i32]`.
pub fn max_of(xs: &[i32]) -> Option<i32> {
    // `.copied()` turns `Option<&i32>` into `Option<i32>`; i32 is Copy so this is free.
    xs.iter().copied().max()
}

/// Append `"Hello, {name}!\n"` to `buf`. Modifies the caller's buffer => `&mut String`.
/// Out-parameters like this let the caller reuse one allocation across many calls.
pub fn push_greeting(buf: &mut String, name: &str) {
    buf.push_str("Hello, ");
    buf.push_str(name);
    buf.push_str("!\n");
}

/// Return `s` upper-cased (ASCII only) *reusing its heap buffer*.
/// Takes ownership because it hands the same String back, transformed.
pub fn into_shouted(mut s: String) -> String {
    // `to_uppercase()` would allocate a fresh String; mutating in place does not.
    s.make_ascii_uppercase();
    s
}

/// Double every element in place.
pub fn double_all(xs: &mut [i32]) {
    // `iter_mut` yields `&mut i32`; we write through it.
    for x in xs.iter_mut() {
        *x *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vowels_accept_literals_and_strings() {
        assert_eq!(count_vowels("Hello World"), 3);
        let owned = String::from("AEIOU xyz");
        assert_eq!(count_vowels(&owned), 5); // &String -> &str by deref coercion
        assert_eq!(count_vowels(""), 0);
        assert_eq!(count_vowels("rhythm"), 0);
    }

    #[test]
    fn max_accepts_arrays_vecs_and_subslices() {
        assert_eq!(max_of(&[3, 9, -2]), Some(9));
        let v = vec![-5, -1, -9];
        assert_eq!(max_of(&v), Some(-1));
        assert_eq!(max_of(&v[2..]), Some(-9));
        assert_eq!(max_of(&[]), None);
    }

    #[test]
    fn greeting_appends_to_existing_buffer() {
        let mut buf = String::with_capacity(64);
        let ptr = buf.as_ptr();
        push_greeting(&mut buf, "Ferris");
        push_greeting(&mut buf, "Corro");
        assert_eq!(buf, "Hello, Ferris!\nHello, Corro!\n");
        assert_eq!(buf.as_ptr(), ptr, "should not reallocate within capacity");
    }

    #[test]
    fn shouted_reuses_allocation() {
        let s = String::from("quiet please");
        let ptr = s.as_ptr();
        let loud = into_shouted(s);
        assert_eq!(loud, "QUIET PLEASE");
        assert_eq!(loud.as_ptr(), ptr, "must reuse the same heap buffer");
    }

    #[test]
    fn double_all_mutates_in_place() {
        let mut v = vec![1, -2, 3];
        double_all(&mut v);
        assert_eq!(v, [2, -4, 6]);
        let mut arr = [5; 3];
        double_all(&mut arr[1..]);
        assert_eq!(arr, [5, 10, 10]);
        double_all(&mut []);
    }
}
