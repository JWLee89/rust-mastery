//! b08 — E0502 caused by edition-2024 `impl Trait` lifetime capture.
//!
//! **Why it fails:** in edition 2024, a return-position `impl Trait` implicitly captures every
//! generic parameter in scope, *including the elided lifetime of `v`*. So the returned type is
//! treated as if it might borrow from `*v`, and `report` keeps `v` immutably borrowed until its
//! last use, which conflicts with `v.push(4)`. (Edition 2021 captured only type parameters for
//! free functions, so this compiled there; but it then needed the `Captures`/`+ 'a` tricks when
//! you *did* want to borrow. 2024 made the common case the default.)
//!
//! **Fix:** precise capturing, `+ use<>`: "the hidden type captures no generic parameters".
//! The closure only holds a `usize`, so this is true and the compiler checks it.

pub fn len_reporter(v: &[i32]) -> impl Fn() -> usize + use<> {
    let n = v.len();
    move || n
}

pub fn demo() -> usize {
    let mut v = vec![1, 2, 3];
    let report = len_reporter(&v);
    v.push(4);
    report() + v.len()
}

#[cfg(test)]
mod tests {
    #[test]
    fn report_outlives_the_borrow() {
        assert_eq!(super::demo(), 3 + 4);
    }
}
