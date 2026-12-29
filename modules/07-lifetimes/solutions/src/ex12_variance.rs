//! # ex12 — variance: when can a longer lifetime stand in for a shorter one?
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** (A) predict the variance of common types; (B) write functions that compile only
//! thanks to covariance; (C) see why `&mut T` must be invariant (`broken/b11_mut_invariance.rs`).
//!
//! Vocabulary: `'long: 'short` means `'long` outlives `'short`, so `&'long T` is a *subtype* of
//! `&'short T` (it can be used wherever the shorter one is expected).
//! - **Covariant** in X: `F<Sub>` is usable as `F<Super>` (lifetimes may shrink).
//! - **Contravariant**: the reverse (only function *arguments*).
//! - **Invariant**: must match exactly.
//!
//! **Part A** (`variance_answers`, in this order):
//! ```text
//!  1. &'a T        in 'a          7. fn() -> T      in T
//!  2. &'a T        in T           8. Box<T>         in T
//!  3. &'a mut T    in 'a          9. *mut T         in T
//!  4. &'a mut T    in T          10. Vec<T>         in T
//!  5. Cell<T>      in T          11. *const T       in T
//!  6. fn(T)        in T          12. PhantomData<fn(T) -> T> in T
//! ```
//!
//! **Hints:**
//! 1. Anything you can WRITE through (`&mut`, `Cell`, `UnsafeCell`, `*mut`) is invariant in the
//!    written type. Read-only/owning containers are covariant.
//! 2. A function that *accepts* a `&'short` can safely be used where one accepting `&'long` is
//!    expected — that's contravariance.
//! 3. Part B bodies are one-liners: just return the input. The *signature* does the work.
//!
//! **Run:** `cargo test -p m07-exercises ex12`

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variance {
    Covariant,
    Contravariant,
    Invariant,
}

pub fn variance_answers() -> [Variance; 12] {
    use Variance::*;
    [
        Covariant,     // 1. &'a T in 'a: a longer borrow can be used as a shorter one
        Covariant,     // 2. &'a T in T: read-only
        Covariant,     // 3. &'a mut T in 'a: the *borrow duration* may still shrink
        Invariant,     // 4. &'a mut T in T: you can write a T through it (see b11)
        Invariant,     // 5. Cell<T>: interior mutability = writing through &
        Contravariant, // 6. fn(T): argument position
        Covariant,     // 7. fn() -> T: return position
        Covariant,     // 8. Box<T>: owning, unique; mutation requires owning/&mut the Box
        Invariant,     // 9. *mut T: like &mut
        Covariant,     // 10. Vec<T>: owning
        Covariant,     // 11. *const T: like &
        Invariant,     // 12. both argument and return position -> invariant
    ]
}

/// Part B1: shrink a `'static` str to the caller's shorter region (covariance of `&'a T` in `'a`).
pub fn shorten<'a>(s: &'static str, _anchor: &'a str) -> &'a str {
    s
}

/// Part B2: covariance through an owning container: `Vec<&'static str>` -> `Vec<&'a str>`.
/// Zero cost: no element is touched; it's the same Vec, the type just "forgets" some lifetime.
pub fn shorten_vec<'a>(v: Vec<&'static str>, _anchor: &'a str) -> Vec<&'a str> {
    v
}

/// Part B3: pick from a mixed bag of lifetimes; `'static` items unify with the output lifetime
/// by covariance. Elided form of `fn choose<'a>(flag: bool, local: &'a str) -> &'a str`
/// (`clippy::needless_lifetimes` asks us to elide when rule 2 already says the same thing).
pub fn choose(flag: bool, local: &str) -> &str {
    let fallback: &'static str = "default";
    if flag { local } else { fallback }
}

/// Part B4: contravariance in action. A function accepting ANY `&str` (higher-ranked) can be
/// stored where a function accepting only `&'static str` is expected.
pub fn as_static_consumer(f: fn(&str) -> usize) -> fn(&'static str) -> usize {
    f
}

/// Part B5: the sound way to "overwrite a reference" — both lifetimes are the same `'a`, chosen
/// by the caller to be no longer than the shortest-lived source.
pub fn overwrite<'a>(target: &mut &'a str, src: &'a str) {
    *target = src;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predict_variance() {
        use Variance::*;
        assert_eq!(
            variance_answers(),
            [
                Covariant,
                Covariant,
                Covariant,
                Invariant,
                Invariant,
                Contravariant,
                Covariant,
                Covariant,
                Invariant,
                Covariant,
                Covariant,
                Invariant
            ]
        );
    }

    #[test]
    fn shorten_and_shorten_vec() {
        let local = String::from("local");
        let s = shorten("static", &local);
        let v = shorten_vec(vec!["a", "b"], &local);
        assert_eq!(s, "static");
        assert_eq!(v, ["a", "b"]);
    }

    #[test]
    fn mixed_vec_after_shortening() {
        let local = String::from("mine");
        let mut v = shorten_vec(vec!["x"], &local);
        v.push(&local); // now legal: the Vec's element type is &'a str
        assert_eq!(v, ["x", "mine"]);
    }

    #[test]
    fn choose_both_paths() {
        let local = String::from("chosen");
        assert_eq!(choose(true, &local), "chosen");
        assert_eq!(choose(false, &local), "default");
    }

    #[test]
    fn contravariant_fn_pointer() {
        let g = as_static_consumer(str::len);
        assert_eq!(g("four"), 4);
    }

    #[test]
    fn overwrite_with_matching_lifetimes() {
        let a = String::from("first");
        let b = String::from("second");
        let mut target: &str = &a;
        overwrite(&mut target, &b);
        assert_eq!(target, "second");
    }
}
