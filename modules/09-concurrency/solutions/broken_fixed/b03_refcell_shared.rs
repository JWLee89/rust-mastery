//! b03 fixed. Cause: `Arc<T>` gives every thread a `&T`, so it needs `T: Sync`. `RefCell`'s
//! borrow flag is a plain integer: `RefCell: !Sync`.
//! Fix: `Mutex` is the thread-safe `RefCell`. For a plain counter, an `AtomicU64` is even
//! better (no lock); shown in the second function.
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

pub fn count_to(n: u64) -> u64 {
    let counter = Arc::new(Mutex::new(0u64));
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let c = Arc::clone(&counter);
            thread::spawn(move || {
                for _ in 0..n {
                    *c.lock().unwrap() += 1;
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    *counter.lock().unwrap()
}

pub fn count_to_atomic(n: u64) -> u64 {
    let counter = AtomicU64::new(0);
    thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for _ in 0..n {
                    counter.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    counter.into_inner()
}

#[cfg(test)]
mod tests {
    #[test]
    fn counts() {
        assert_eq!(super::count_to(1000), 4000);
        assert_eq!(super::count_to_atomic(1000), 4000);
    }
}
