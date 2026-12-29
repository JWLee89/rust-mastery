//! # ex11 — Iterators that borrow: windows over a struct, `IntoIterator` for `&T`, `FromIterator`
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** make your own collection type feel native: `for x in &series`, `series.iter()`,
//! `series.windows(n)`, and `iter.collect::<TimeSeries>()`.
//!
//! **Concepts:** an iterator struct holding a borrowed slice (`&'a [f64]`) and yielding
//! sub-slices with the same lifetime `'a`; implementing `IntoIterator for &'a TimeSeries` (this
//! is what `for x in &ts` calls); reusing `std::slice::Iter` as your `IntoIter` type;
//! `FromIterator` (what `collect` calls); `Extend`.
//!
//! **Hints (progressive):**
//! 1. `Windows<'a> { data: &'a [f64], size: usize, pos: usize }`. Each `next` returns
//!    `self.data.get(self.pos..self.pos + self.size)` and advances `pos`.
//!    `get` with a range returns `None` when out of bounds — that's your termination.
//! 2. The returned slice borrows from the *TimeSeries*, not from the `Windows` struct, so its
//!    type is `&'a [f64]`. (An iterator whose items borrow from the iterator itself — a
//!    "lending iterator" — cannot be expressed with `Iterator`.)
//! 3. `impl<'a> IntoIterator for &'a TimeSeries { type Item = &'a f64; type IntoIter = std::slice::Iter<'a, f64>; ... }`
//! 4. `moving_average` is `windows(n).map(|w| w.iter().sum::<f64>() / n as f64)`.
//!
//! **Run:** `cargo test -p m05-exercises ex11`

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TimeSeries {
    samples: Vec<f64>,
}

impl TimeSeries {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, x: f64) {
        todo!()
    }

    pub fn len(&self) -> usize {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// Iterate samples by reference.
    pub fn iter(&self) -> std::slice::Iter<'_, f64> {
        todo!()
    }

    /// Overlapping windows of `size` samples. `size == 0` yields nothing.
    pub fn windows(&self, size: usize) -> Windows<'_> {
        todo!()
    }

    /// Simple moving average over `n` samples (one value per window).
    pub fn moving_average(&self, n: usize) -> Vec<f64> {
        todo!()
    }
}

/// Borrowing iterator over overlapping windows.
#[derive(Debug, Clone)]
pub struct Windows<'a> {
    data: &'a [f64],
    size: usize,
    pos: usize,
}

impl<'a> Iterator for Windows<'a> {
    type Item = &'a [f64];

    fn next(&mut self) -> Option<&'a [f64]> {
        todo!()
    }

    /// Must be exact (ExactSizeIterator relies on it).
    fn size_hint(&self) -> (usize, Option<usize>) {
        todo!()
    }
}

impl ExactSizeIterator for Windows<'_> {}

// The trait impls below make TimeSeries feel like a std collection. Their signatures are given
// (the tests need them to compile); fill in each body. Ask yourself for each one: which std
// method does `for`, `collect` or `extend` call, and what can I delegate to?

impl<'a> IntoIterator for &'a TimeSeries {
    type Item = &'a f64;
    type IntoIter = std::slice::Iter<'a, f64>;

    fn into_iter(self) -> Self::IntoIter {
        todo!()
    }
}

impl IntoIterator for TimeSeries {
    type Item = f64;
    type IntoIter = std::vec::IntoIter<f64>;

    fn into_iter(self) -> Self::IntoIter {
        todo!()
    }
}

impl FromIterator<f64> for TimeSeries {
    fn from_iter<I: IntoIterator<Item = f64>>(iter: I) -> Self {
        todo!()
    }
}

impl Extend<f64> for TimeSeries {
    fn extend<I: IntoIterator<Item = f64>>(&mut self, iter: I) {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(v: &[f64]) -> TimeSeries {
        v.iter().copied().collect()
    }

    #[test]
    fn collect_and_len() {
        let s = ts(&[1.0, 2.0, 3.0]);
        assert_eq!(s.len(), 3);
        assert!(!s.is_empty());
        assert!(TimeSeries::new().is_empty());
    }

    #[test]
    fn windows_basic() {
        let s = ts(&[1.0, 2.0, 3.0, 4.0]);
        let w: Vec<&[f64]> = s.windows(3).collect();
        assert_eq!(w, vec![&[1.0, 2.0, 3.0][..], &[2.0, 3.0, 4.0][..]]);
    }

    #[test]
    fn windows_matches_slice_windows() {
        let data = [1.0, 5.0, 2.0, 8.0, 3.0];
        let s = ts(&data);
        for n in 1..=6 {
            let mine: Vec<&[f64]> = s.windows(n).collect();
            let std: Vec<&[f64]> = data.windows(n).collect();
            assert_eq!(mine, std, "n = {n}");
        }
    }

    #[test]
    fn windows_zero_and_too_big() {
        let s = ts(&[1.0, 2.0]);
        assert_eq!(s.windows(0).count(), 0);
        assert_eq!(s.windows(3).count(), 0);
        assert_eq!(TimeSeries::new().windows(1).count(), 0);
    }

    #[test]
    fn windows_exact_len() {
        let s = ts(&[1.0, 2.0, 3.0, 4.0, 5.0]);
        let mut w = s.windows(2);
        assert_eq!(w.len(), 4);
        w.next();
        assert_eq!(w.len(), 3);
        assert_eq!(s.windows(9).len(), 0);
        assert_eq!(s.windows(0).len(), 0);
    }

    #[test]
    fn windows_outlive_the_iterator() {
        // The slices borrow the series, not the Windows value, so they survive it.
        let s = ts(&[1.0, 2.0, 3.0]);
        let first = {
            let mut it = s.windows(2);
            it.next().unwrap()
        };
        assert_eq!(first, &[1.0, 2.0]);
    }

    #[test]
    fn moving_average_values() {
        let s = ts(&[2.0, 4.0, 6.0, 8.0]);
        assert_eq!(s.moving_average(2), vec![3.0, 5.0, 7.0]);
        assert_eq!(s.moving_average(4), vec![5.0]);
        assert!(s.moving_average(5).is_empty());
    }

    #[test]
    fn for_loop_by_ref_and_by_value() {
        let s = ts(&[1.0, 2.0, 3.0]);
        let mut total = 0.0;
        for x in &s {
            total += x;
        }
        assert_eq!(total, 6.0);
        assert_eq!(s.iter().next_back(), Some(&3.0));
        let owned: Vec<f64> = s.into_iter().map(|x| x * 10.0).collect();
        assert_eq!(owned, vec![10.0, 20.0, 30.0]);
    }

    #[test]
    fn extend_and_push() {
        let mut s = TimeSeries::new();
        s.push(1.0);
        s.extend([2.0, 3.0]);
        s.extend(vec![4.0]);
        assert_eq!(s, ts(&[1.0, 2.0, 3.0, 4.0]));
    }
}
