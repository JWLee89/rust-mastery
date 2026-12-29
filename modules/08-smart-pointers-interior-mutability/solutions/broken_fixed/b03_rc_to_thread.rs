//! b03 fixed. `Rc`'s refcount uses plain (non-atomic) `+= 1`. Two threads cloning or dropping at
//! once could lose an update and free the value too early. So `Rc` is `!Send` and `!Sync`.
//! `Arc` does the same job with atomic increments and is `Send + Sync` when `T: Send + Sync`.
//!
//! Alternative: `std::thread::scope` lets threads borrow `&data` directly. No refcount at all.

use std::sync::Arc;
use std::thread;

pub fn total() -> usize {
    let data = Arc::new(vec![1, 2, 3]);
    let d = Arc::clone(&data);
    let handle = thread::spawn(move || d.iter().sum::<usize>());
    handle.join().unwrap() + data.len()
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::total(), 9);
    }
}
