//! b04 — E0599: `#[derive(Clone, Copy)]` on a generic struct bounds *every* type parameter.
//!
//! **Why it fails:** the derive expands to `impl<T: Clone> Clone for Id<T>` and
//! `impl<T: Copy> Copy for Id<T>`, even though `Id<T>` only stores a `u64` and a zero-sized
//! `PhantomData<T>`. `User` is not `Clone`, so `Id<User>` is neither `Clone` nor `Copy`:
//! `.clone()` doesn't exist (E0599) and `let c = a;` moves `a` (E0382 once the first error is gone).
//!
//! **Fix:** write the impls by hand without the bound. `Clone` is just `*self` (legal because we
//! also implement `Copy`, and clippy's `expl_impl_clone_on_copy` / `non_canonical_clone_impl`
//! want exactly this canonical form). `PhantomData<fn() -> T>` also avoids inheriting `T`'s
//! auto traits and drop-check behaviour: an ID doesn't *own* a `T`.

use std::marker::PhantomData;

pub struct User {
    pub name: String,
}

pub struct Id<T> {
    raw: u64,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Id<T> {}

impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}

impl<T> std::fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Id({})", self.raw)
    }
}

impl<T> Id<T> {
    pub fn new(raw: u64) -> Self {
        Id { raw, _marker: PhantomData }
    }
}

pub fn demo() -> (u64, u64) {
    let a: Id<User> = Id::new(7);
    let b = a; // a copy; `.clone()` would also work (clippy: clone_on_copy prefers plain copy)
    let c = a;
    (a.raw + b.raw, c.raw)
}

#[cfg(test)]
mod tests {
    #[test]
    fn ids_copy_without_user_clone() {
        assert_eq!(super::demo(), (14, 7));
        let a = super::Id::<super::User>::new(1);
        assert_eq!(a, a.clone());
        assert_eq!(format!("{a:?}"), "Id(1)");
    }
}
