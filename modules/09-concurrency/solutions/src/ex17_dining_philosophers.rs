//! # ex17 — dining philosophers without deadlock (solution)
//!
//! **Difficulty:** ★★★
//!
//! **Concepts:** the four Coffman conditions, breaking "circular wait" with a global lock
//! order, `Mutex<()>` as a pure lock, holding two guards at once, the `n == 1` edge case
//! (locking the same std `Mutex` twice on one thread deadlocks or panics — never do it).
//!
//! **Run:** `cargo test -p m09-solutions ex17`

use std::sync::Mutex;
use std::thread;

/// Philosopher `id` (of `n`, seated in a circle) needs fork `id` (left) and fork
/// `(id + 1) % n` (right). Returns them in the order they must be LOCKED: lower index
/// first. Every thread acquiring locks in the same global order makes a cycle in the
/// "waits-for" graph impossible, so deadlock is impossible.
/// Panics with a message containing "out of range" if `id >= n`.
pub fn fork_order(id: usize, n: usize) -> (usize, usize) {
    assert!(id < n, "philosopher {id} out of range for {n}");
    let left = id;
    let right = (id + 1) % n;
    (left.min(right), left.max(right))
}

/// Runs `n` philosophers, each eating `meals` times. Eating = holding BOTH forks and
/// calling `on_eat(id)`. Returns how many meals each philosopher ate (index = id).
///
/// With `n == 1` there is a single fork (`fork_order(0, 1) == (0, 0)`): lock it once.
pub fn dine(n: usize, meals: usize, on_eat: impl Fn(usize) + Sync) -> Vec<usize> {
    let forks: Vec<Mutex<()>> = (0..n).map(|_| Mutex::new(())).collect();
    // Scoped threads: forks and on_eat are borrowed, no Arc needed.
    thread::scope(|s| {
        let handles: Vec<_> = (0..n)
            .map(|id| {
                let forks = &forks;
                let on_eat = &on_eat;
                s.spawn(move || {
                    let (first, second) = fork_order(id, n);
                    let mut eaten = 0;
                    for _ in 0..meals {
                        let _a = forks[first].lock().unwrap();
                        // Same fork twice would self-deadlock: std's Mutex is not
                        // reentrant.
                        let _b = (first != second).then(|| forks[second].lock().unwrap());
                        on_eat(id);
                        eaten += 1;
                        // Guards drop here in reverse order (_b then _a). Release order
                        // doesn't matter for deadlock freedom; acquire order does.
                    }
                    eaten
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

// Alternative approaches:
// - A "waiter" Semaphore (ex15) admitting at most n-1 philosophers to the table breaks
//   "circular wait" differently.
// - `try_lock` the second fork and back off (release the first, yield, retry) breaks
//   "hold and wait" but can livelock without randomized backoff.
// - Chandy–Misra (dirty/clean forks) for fairness in distributed settings.

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn fork_order_is_lower_first() {
        assert_eq!(fork_order(0, 5), (0, 1));
        assert_eq!(fork_order(3, 5), (3, 4));
        // The last philosopher is the "asymmetric" one that breaks the cycle.
        assert_eq!(fork_order(4, 5), (0, 4));
        assert_eq!(fork_order(1, 2), (0, 1));
        assert_eq!(fork_order(0, 2), (0, 1));
    }

    #[test]
    fn fork_order_single_philosopher() {
        assert_eq!(fork_order(0, 1), (0, 0));
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn fork_order_out_of_range() {
        fork_order(5, 5);
    }

    /// Runs `dine` on a helper thread so a deadlock turns into a test failure, not a hang.
    fn dine_with_timeout(n: usize, meals: usize) -> Vec<usize> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let eating: Vec<AtomicBool> = (0..n).map(|_| AtomicBool::new(false)).collect();
            let result = dine(n, meals, |id| {
                // Neighbours share a fork, so they must never eat at the same time.
                assert!(!eating[id].swap(true, Ordering::SeqCst), "{id} eats twice");
                if n > 1 {
                    let l = (id + n - 1) % n;
                    let r = (id + 1) % n;
                    assert!(
                        !eating[l].load(Ordering::SeqCst),
                        "{id} and {l} share a fork"
                    );
                    assert!(
                        !eating[r].load(Ordering::SeqCst),
                        "{id} and {r} share a fork"
                    );
                }
                eating[id].store(false, Ordering::SeqCst);
            });
            let _ = tx.send(result);
        });
        rx.recv_timeout(Duration::from_secs(20))
            .expect("deadlock (or a panic in a philosopher thread)")
    }

    #[test]
    fn five_philosophers_many_meals() {
        assert_eq!(dine_with_timeout(5, 2_000), vec![2_000; 5]);
    }

    #[test]
    fn two_philosophers() {
        assert_eq!(dine_with_timeout(2, 1_000), vec![1_000; 2]);
    }

    #[test]
    fn one_philosopher_one_fork() {
        assert_eq!(dine_with_timeout(1, 10), vec![10]);
    }

    #[test]
    fn zero_philosophers() {
        assert!(dine(0, 10, |_| {}).is_empty());
    }

    #[test]
    fn zero_meals() {
        assert_eq!(dine_with_timeout(4, 0), vec![0; 4]);
    }

    #[test]
    fn on_eat_called_once_per_meal() {
        let calls = AtomicUsize::new(0);
        dine(3, 50, |_| {
            calls.fetch_add(1, Ordering::Relaxed);
        });
        assert_eq!(calls.into_inner(), 150);
    }
}
