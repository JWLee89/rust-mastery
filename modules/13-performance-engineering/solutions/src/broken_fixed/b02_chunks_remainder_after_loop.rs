//! # b02 — E0382: calling `.remainder()` after the `for` loop consumed the iterator
//!
//! **Why it fails:** `for (x, y) in ca.zip(cb)` moves `ca` and `cb` into the `Zip` adapter
//! (`zip` takes `self` by value, and `for` calls `into_iter` on the result). After the loop the
//! iterators are gone, so `ca.remainder()` is a "borrow of moved value".
//!
//! **Fixes:** (a) read the remainders *before* the loop (they are `&'a [T]` slices of the
//! original data, independent of the iterator's progress); (b) iterate by reference:
//! `for (x, y) in (&mut ca).zip(&mut cb)` (`&mut I` is itself an Iterator), then call
//! `remainder()` afterwards; (c) use `as_chunks::<4>()`, which returns `(&[[f32; 4]], &[f32])`
//! up front: there is no stateful iterator to lose, and the chunk length is in the type.

pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    let (ca, ra) = a.as_chunks::<4>();
    let (cb, rb) = b.as_chunks::<4>();
    let mut acc = [0.0f32; 4];
    for (x, y) in ca.iter().zip(cb) {
        for i in 0..4 {
            acc[i] += x[i] * y[i];
        }
    }
    let tail: f32 = ra.iter().zip(rb).map(|(x, y)| x * y).sum();
    acc.iter().sum::<f32>() + tail
}

/// Fix (b), keeping `chunks_exact`: iterate through `&mut` so the iterators survive the loop.
#[allow(clippy::chunks_exact_to_as_chunks)] // kept on purpose to show the by-reference fix
pub fn dot_by_ref(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    let mut ca = a.chunks_exact(4);
    let mut cb = b.chunks_exact(4);
    let mut acc = [0.0f32; 4];
    for (x, y) in (&mut ca).zip(&mut cb) {
        for i in 0..4 {
            acc[i] += x[i] * y[i];
        }
    }
    let tail: f32 = ca.remainder().iter().zip(cb.remainder()).map(|(x, y)| x * y).sum();
    acc.iter().sum::<f32>() + tail
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_fixes_agree() {
        let a: Vec<f32> = (0..11).map(|i| i as f32).collect();
        let b = vec![1.0; 11];
        assert_eq!(dot(&a, &b), 55.0);
        assert_eq!(dot_by_ref(&a, &b), 55.0);
    }
}
