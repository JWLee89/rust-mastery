//! # b04 — E0521: `thread::spawn` needs `'static`, but the chunks borrow the caller's data
//!
//! **Why it fails:** `std::thread::spawn` requires `F: Send + 'static` because the new thread
//! may outlive the function that spawned it; nothing guarantees `data` is still alive when the
//! thread runs. The compiler reports that the borrowed `data` "escapes" the function.
//!
//! **Fix:** `std::thread::scope` (stable since 1.63). Every thread spawned on the scope is
//! joined before `scope` returns, so the threads may borrow anything that outlives the scope:
//! no `Arc`, no copying. This is also how rayon's `par_iter` can work on borrowed slices.

use std::thread;

pub fn parallel_sum(data: &[u64]) -> u64 {
    let chunk = data.len().div_ceil(4).max(1);
    thread::scope(|s| {
        let handles: Vec<_> = data
            .chunks(chunk)
            .map(|c| s.spawn(move || c.iter().sum::<u64>()))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).sum()
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn sums() {
        let v: Vec<u64> = (1..=100).collect();
        assert_eq!(super::parallel_sum(&v), 5050);
        assert_eq!(super::parallel_sum(&[]), 0);
    }
}
