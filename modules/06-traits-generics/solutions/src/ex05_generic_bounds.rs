//! # ex05 — Generic functions with the *right* bounds
//!
//! **Difficulty:** ★★
//!
//! **Goal:** Write a family of generic min/max helpers. The skill being trained is choosing the
//! **weakest bound that works** (`PartialOrd` vs `Ord`, `&T` vs `T: Copy`/`Clone`) and using
//! `where` clauses when bounds get long.
//!
//! **Concepts:** trait bounds, `where` clauses, `PartialOrd` vs `Ord`, returning references
//! instead of cloning, closures as generic parameters (`F: Fn(&T) -> K`), `impl Trait` in
//! argument position.
//!
//! **Hints (progressive):**
//! 1. `largest` works on floats, so it can only require `PartialOrd`. Return `Option<&T>`:
//!    no `Copy`/`Clone` needed at all.
//! 2. `min_max` needs a single pass and `Ord`. Track `(min, max)` as references.
//! 3. `largest_by_key`: on ties, return the **first** maximal element. Note that
//!    `Iterator::max_by_key` returns the *last* on ties, so you can't just call it.
//! 4. `clamp_all` takes `&mut [T]` and modifies in place; `T: PartialOrd + Copy` is enough.
//!
//! **Run:** `cargo test -p m06-exercises ex05`

use std::fmt::Display;

/// Largest element by `PartialOrd`. Elements that compare as unordered (e.g. `NaN`) never replace
/// the current best. Returns `None` for an empty slice.
pub fn largest<T: PartialOrd>(items: &[T]) -> Option<&T> {
    let mut iter = items.iter();
    let mut best = iter.next()?;
    for x in iter {
        // `x > best` is `false` when either is NaN, so NaN can't take over (unless it's first).
        if x > best {
            best = x;
        }
    }
    Some(best)
}

/// `(min, max)` in a single pass. `None` for empty input. On ties, return the first occurrence
/// for both min and max.
pub fn min_max<T: Ord>(items: &[T]) -> Option<(&T, &T)> {
    let (first, rest) = items.split_first()?;
    Some(rest.iter().fold((first, first), |(lo, hi), x| {
        // Strict comparisons keep the first occurrence on ties.
        (if x < lo { x } else { lo }, if x > hi { x } else { hi })
    }))
}

/// First element whose key is maximal. `K: Ord` because keys must be totally ordered to pick
/// a winner deterministically.
pub fn largest_by_key<T, K, F>(items: &[T], mut key: F) -> Option<&T>
where
    K: Ord,
    F: FnMut(&T) -> K,
{
    let (first, rest) = items.split_first()?;
    let mut best = first;
    let mut best_key = key(first);
    for x in rest {
        let k = key(x);
        if k > best_key {
            best = x;
            best_key = k;
        }
    }
    Some(best)
}

/// Clamp every element into `[lo, hi]` in place. Panics if `lo > hi` (like `Ord::clamp`).
pub fn clamp_all<T>(items: &mut [T], lo: T, hi: T)
where
    T: PartialOrd + Copy,
{
    assert!(lo <= hi, "clamp_all: lo must be <= hi");
    for x in items.iter_mut() {
        if *x < lo {
            *x = lo;
        } else if *x > hi {
            *x = hi;
        }
    }
}

/// Render `"<label>: <largest>"` or `"<label>: <empty>"`. Uses `impl Trait` in argument position
/// for `label` (any `Display`), and a named generic for the slice elements.
pub fn report<T>(label: impl Display, items: &[T]) -> String
where
    T: PartialOrd + Display,
{
    match largest(items) {
        Some(x) => format!("{label}: {x}"),
        None => format!("{label}: <empty>"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn largest_ints_floats_strings() {
        assert_eq!(largest(&[3, 9, 2]), Some(&9));
        assert_eq!(largest(&[1.5, -0.5, 2.25]), Some(&2.25));
        assert_eq!(largest(&["pear", "apple", "zoo"]), Some(&"zoo"));
        assert_eq!(largest::<i32>(&[]), None);
    }

    #[test]
    fn largest_skips_nan_after_first() {
        let v = [1.0, f64::NAN, 3.0, f64::NAN];
        assert_eq!(largest(&v), Some(&3.0));
    }

    #[test]
    fn largest_works_for_non_clone_types() {
        #[derive(PartialEq, PartialOrd, Debug)]
        struct Big(Vec<u8>);
        let v = [Big(vec![1]), Big(vec![2, 0]), Big(vec![1, 9])];
        assert_eq!(largest(&v), Some(&Big(vec![2, 0])));
    }

    #[test]
    fn min_max_single_pass() {
        assert_eq!(min_max(&[5, 1, 9, 3]), Some((&1, &9)));
        assert_eq!(min_max(&[7]), Some((&7, &7)));
        assert_eq!(min_max::<u8>(&[]), None);
    }

    #[test]
    fn min_max_returns_first_occurrence_on_ties() {
        // Compare by address to prove *which* element was returned.
        let v = [2, 1, 1, 3, 3];
        let (lo, hi) = min_max(&v).unwrap();
        assert!(std::ptr::eq(lo, &v[1]));
        assert!(std::ptr::eq(hi, &v[3]));
    }

    #[test]
    fn largest_by_key_first_on_ties() {
        let words = ["aa", "bbb", "ccc", "d"];
        let w = largest_by_key(&words, |s| s.len()).unwrap();
        assert_eq!(*w, "bbb");
        assert_eq!(largest_by_key(&[] as &[&str], |s| s.len()), None);
    }

    #[test]
    fn largest_by_key_accepts_fnmut() {
        let mut calls = 0;
        let r = largest_by_key(&[3, 1, 2], |x| {
            calls += 1;
            *x
        });
        assert_eq!(r, Some(&3));
        assert_eq!(calls, 3, "key should be called exactly once per element");
    }

    #[test]
    fn clamp_all_in_place() {
        let mut v = [-5, 0, 5, 10, 15];
        clamp_all(&mut v, 0, 10);
        assert_eq!(v, [0, 0, 5, 10, 10]);
        let mut f = [0.1, 2.5, -3.0];
        clamp_all(&mut f, 0.0, 1.0);
        assert_eq!(f, [0.1, 1.0, 0.0]);
    }

    #[test]
    #[should_panic(expected = "lo must be <= hi")]
    fn clamp_all_panics_on_bad_range() {
        clamp_all(&mut [1], 5, 0);
    }

    #[test]
    fn report_formats() {
        assert_eq!(report("max", &[1, 7, 3]), "max: 7");
        assert_eq!(report(String::from("none"), &[] as &[i32]), "none: <empty>");
        assert_eq!(report(42, &[0.5]), "42: 0.5");
    }
}
