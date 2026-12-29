//! b01 — E0369: using `>` on a generic `T` without saying `T` supports it.
//!
//! **Why it fails:** inside a generic function the compiler only knows what the bounds promise.
//! `T` with no bounds supports moving and borrowing, nothing else. `x > best` desugars to
//! `PartialOrd::gt(x, best)`, so `PartialOrd` must be in the bounds. (Generics are checked
//! *before* monomorphization, unlike C++ templates, which is why the error points at the generic
//! body and not at some call site.)
//!
//! **Fix:** `T: PartialOrd`, the weakest bound providing `>`. `Ord` would reject `f64`. Comparing
//! `&T > &T` works because std has `impl<A: PartialOrd<B>, B> PartialOrd<&B> for &A`.

pub fn largest<T: PartialOrd>(items: &[T]) -> Option<&T> {
    let mut best = items.first()?;
    for x in items {
        if x > best {
            best = x;
        }
    }
    Some(best)
}

#[cfg(test)]
mod tests {
    #[test]
    fn works_for_floats_and_non_copy() {
        assert_eq!(super::largest(&[1.5, 3.0, 2.0]), Some(&3.0));
        assert_eq!(super::largest(&[String::from("a"), "b".into()]).map(String::as_str), Some("b"));
        assert_eq!(super::largest::<u8>(&[]), None);
    }
}
