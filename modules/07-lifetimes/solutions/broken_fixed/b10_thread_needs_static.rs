//! b10 fixed. `thread::spawn` requires `F: 'static`: the closure may run after this function
//! returns, so it must not hold borrows of our locals. Without `move`, the closure captures `&v`.

/// Fix 1: `move` the Vec into the closure. `Vec<u64>: 'static` (owned, no borrows), so the
/// closure is `'static` even though the Vec will be freed when the thread finishes.
pub fn sum_in_thread(v: Vec<u64>) -> u64 {
    let handle = std::thread::spawn(move || v.iter().sum::<u64>());
    handle.join().unwrap()
}

/// Fix 2: scoped threads may borrow, because `scope` joins every thread before it returns.
/// Note the parameter can now be a borrowed slice: the caller keeps ownership.
pub fn sum_in_scoped_thread(v: &[u64]) -> u64 {
    std::thread::scope(|s| s.spawn(|| v.iter().sum::<u64>()).join().unwrap())
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::sum_in_thread(vec![1, 2, 3]), 6);
        let v = vec![4, 5];
        assert_eq!(super::sum_in_scoped_thread(&v), 9);
    }
}
