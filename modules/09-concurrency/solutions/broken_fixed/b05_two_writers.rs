//! b05 fixed. Cause: both closures capture `v` by unique (mutable) borrow at the same time.
//! The borrow checker can't see that the index ranges are disjoint.
//! Fix: `split_at_mut` produces two non-overlapping `&mut [u32]`, one per thread.
//! (Also: take `&mut [u32]`, not `&mut Vec<u32>`: clippy::ptr_arg.)
use std::thread;

pub fn double_all(v: &mut [u32]) {
    let mid = v.len() / 2;
    let (left, right) = v.split_at_mut(mid);
    thread::scope(|s| {
        s.spawn(|| left.iter_mut().for_each(|x| *x *= 2));
        s.spawn(|| right.iter_mut().for_each(|x| *x *= 2));
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn doubles() {
        let mut v = vec![1, 2, 3, 4, 5];
        super::double_all(&mut v);
        assert_eq!(v, [2, 4, 6, 8, 10]);
    }
}
