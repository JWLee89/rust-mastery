//! b08 — "missing required bound on `Item`".
//!
//! **Why it fails:** `next(&mut self) -> Option<Self::Item<'_>>` uses `Item<'a>` where `'a` is
//! the lifetime of a borrow of `self`. A borrow `&'a Self` is only valid if `Self: 'a` (whatever
//! `Self` contains outlives `'a`). The compiler requires you to write that bound on the GAT so
//! that implementations may return types like `&'a mut [T]` borrowed from `Self` without the
//! trait having promised something it cannot guarantee. (Today the rule is conservative; the
//! note links to issue #87479.)
//!
//! **Fix:** `type Item<'a> where Self: 'a;`

pub trait LendingIterator {
    type Item<'a>
    where
        Self: 'a;
    fn next(&mut self) -> Option<Self::Item<'_>>;
}

/// A tiny implementation to prove the trait is usable: lends overlapping mutable pairs.
pub struct PairsMut<'s, T> {
    slice: &'s mut [T],
    pos: usize,
}

impl<'s, T> PairsMut<'s, T> {
    pub fn new(slice: &'s mut [T]) -> Self {
        PairsMut { slice, pos: 0 }
    }
}

impl<T> LendingIterator for PairsMut<'_, T> {
    type Item<'a>
        = &'a mut [T]
    where
        Self: 'a;
    fn next(&mut self) -> Option<&mut [T]> {
        let w = self.slice.get_mut(self.pos..self.pos + 2)?;
        self.pos += 1;
        Some(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefix_sum_via_lending() {
        let mut v = [1, 2, 3, 4];
        let mut it = PairsMut::new(&mut v);
        while let Some(w) = it.next() {
            w[1] += w[0];
        }
        assert_eq!(v, [1, 3, 6, 10]);
    }
}
