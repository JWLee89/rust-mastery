# Module 09 drills: concurrency katas

**How to drill.** Open a blank file (`cargo new --lib drill09 && cd drill09`, or a scratch
`main.rs`). Do not look at notes, earlier code, or these solutions. Start a timer. Write the code
and a tiny test or `main`, run it, then compare with the reference solution. Record your time and
every place you got stuck. If you blew the target time by more than 50%, repeat the drill
tomorrow, whatever the schedule says.

**Repetition schedule.** Each drill on day 1, 3, 7 and 14 after you first do it (the module's
day plan in `README.md` places the first repetitions; carry the day-14 ones into Module 10). From
then on, once a month, pick three at random.

**What to check every time** (applies to all drills):

- It compiles without warnings and `cargo clippy` is quiet.
- Every thread is joined (or scoped) before you read results.
- Every `wait` is in a loop or uses `wait_while`. Every `park` is in a loop.
- Every atomic `Ordering` has a one-sentence justification you can say out loud.
- Every `unsafe impl` has a `// SAFETY:` comment.

| # | Drill | Target time |
|---|---|---|
| D1 | Spawn N threads, collect results in order, extract a panic message | 6 min |
| D2 | Scoped parallel sum + in-place parallel update with `chunks_mut` | 6 min |
| D3 | `Arc<Mutex<_>>` counter, then the same with `AtomicUsize` | 5 min |
| D4 | Multi-producer channel: fan-in and proper shutdown | 6 min |
| D5 | Two-stage pipeline with `sync_channel` | 8 min |
| D6 | CAS loop: `fetch_max` by hand, and a bounded increment | 6 min |
| D7 | Release/Acquire message-passing flag | 4 min |
| D8 | Spinlock with guard (`UnsafeCell`, `Deref`, `DerefMut`, `Drop`) | 12 min |
| D9 | Bounded blocking queue (Mutex + two Condvars) | 12 min |
| D10 | Counting semaphore with RAII permit | 10 min |
| D11 | Thread pool with graceful shutdown | 15 min |
| D12 | Deadlock-free transfer between two accounts (lock ordering) | 6 min |

---

## D1 — spawn, join in order, panic message (6 min)

Write `fn squares(n: u64) -> Vec<u64>` that spawns one thread per `i` (returning `i * i`) and
returns results in order. Then `fn panic_message(f: fn()) -> Option<String>` that runs `f` on a
thread and returns the panic message (handle both `&'static str` and `String` payloads).

Check: handles collected **before** joining; `join()` result handled; downcast order.

<details><summary>Reference solution</summary>

```rust
use std::thread;

pub fn squares(n: u64) -> Vec<u64> {
    let handles: Vec<_> = (0..n).map(|i| thread::spawn(move || i * i)).collect();
    handles.into_iter().map(|h| h.join().unwrap()).collect()
}

pub fn panic_message(f: fn()) -> Option<String> {
    let payload = thread::spawn(f).join().err()?;
    payload
        .downcast_ref::<&'static str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
}

fn main() {
    assert_eq!(squares(4), [0, 1, 4, 9]);
    assert_eq!(panic_message(|| panic!("boom")).as_deref(), Some("boom"));
    assert_eq!(panic_message(|| {}), None);
}
```
</details>

---

## D2 — scoped sum and in-place update (6 min)

`fn par_sum(data: &[u64], threads: usize) -> u64` and `fn par_double(data: &mut [u64], threads:
usize)` using `thread::scope`. Must handle `threads == 0`, empty input, and `threads > len`.

Check: chunk size never 0 (`chunks(0)` panics); no `Arc`; no `move` of the data itself.

<details><summary>Reference solution</summary>

```rust
use std::thread;

fn chunk(len: usize, threads: usize) -> usize {
    len.div_ceil(threads.max(1)).max(1)
}

pub fn par_sum(data: &[u64], threads: usize) -> u64 {
    thread::scope(|s| {
        let hs: Vec<_> = data
            .chunks(chunk(data.len(), threads))
            .map(|c| s.spawn(move || c.iter().sum::<u64>()))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).sum()
    })
}

pub fn par_double(data: &mut [u64], threads: usize) {
    let size = chunk(data.len(), threads);
    thread::scope(|s| {
        for c in data.chunks_mut(size) {
            s.spawn(move || c.iter_mut().for_each(|x| *x *= 2));
        }
    });
}

fn main() {
    let mut v: Vec<u64> = (1..=10).collect();
    assert_eq!(par_sum(&v, 3), 55);
    assert_eq!(par_sum(&[], 0), 0);
    par_double(&mut v, 16);
    assert_eq!(v[9], 20);
}
```
</details>

---

## D3 — shared counter two ways (5 min)

Increment a shared counter 1000 times from each of 8 threads: first with
`Arc<Mutex<u64>>` + `thread::spawn`, then with an `AtomicU64` + `thread::scope`.

Check: `Arc::clone` before `move`; guard is a temporary (lock not held across iterations);
justify `Relaxed`.

<details><summary>Reference solution</summary>

```rust
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

fn with_mutex() -> u64 {
    let c = Arc::new(Mutex::new(0u64));
    let hs: Vec<_> = (0..8)
        .map(|_| {
            let c = Arc::clone(&c);
            thread::spawn(move || {
                for _ in 0..1000 {
                    *c.lock().unwrap() += 1;
                }
            })
        })
        .collect();
    hs.into_iter().for_each(|h| h.join().unwrap());
    *c.lock().unwrap()
}

fn with_atomic() -> u64 {
    let c = AtomicU64::new(0);
    thread::scope(|s| {
        for _ in 0..8 {
            // Relaxed: we only need atomicity; the scope's join orders the final read.
            s.spawn(|| (0..1000).for_each(|_| { c.fetch_add(1, Ordering::Relaxed); }));
        }
    });
    c.into_inner()
}

fn main() {
    assert_eq!(with_mutex(), 8000);
    assert_eq!(with_atomic(), 8000);
}
```
</details>

---

## D4 — fan-in with mpsc (6 min)

Spawn 4 producers; producer `p` sends `p * 100 + i` for `i in 0..10`. The main thread collects
all 40 values with a `for` loop over the receiver and the loop must terminate.

Check: the original `Sender` dropped; producers own clones; the result is sorted before asserting.

<details><summary>Reference solution</summary>

```rust
use std::sync::mpsc;
use std::thread;

fn main() {
    let (tx, rx) = mpsc::channel();
    for p in 0..4u32 {
        let tx = tx.clone();
        thread::spawn(move || {
            for i in 0..10 {
                tx.send(p * 100 + i).unwrap();
            }
        });
    }
    drop(tx); // otherwise `for v in rx` never ends
    let mut got: Vec<u32> = rx.into_iter().collect();
    got.sort_unstable();
    assert_eq!(got.len(), 40);
    assert_eq!(got[0], 0);
    assert_eq!(got[39], 309);
}
```
</details>

---

## D5 — two-stage bounded pipeline (8 min)

Stage 1 (thread) sends `1..=n` into a `sync_channel(4)`. Stage 2 (thread) squares each value and
sends it into another `sync_channel(4)`. Main sums the output. Shutdown must cascade
automatically.

Check: each stage owns exactly the ends it needs; no explicit "stop" message needed.

<details><summary>Reference solution</summary>

```rust
use std::sync::mpsc;
use std::thread;

fn pipeline(n: u64) -> u64 {
    let (tx1, rx1) = mpsc::sync_channel::<u64>(4);
    let (tx2, rx2) = mpsc::sync_channel::<u64>(4);
    let s1 = thread::spawn(move || {
        for i in 1..=n {
            tx1.send(i).unwrap(); // blocks when 4 are queued: backpressure
        }
    }); // tx1 dropped => stage 2's loop ends
    let s2 = thread::spawn(move || {
        for x in rx1 {
            tx2.send(x * x).unwrap();
        }
    }); // tx2 dropped => main's sum ends
    let total = rx2.iter().sum();
    s1.join().unwrap();
    s2.join().unwrap();
    total
}

fn main() {
    assert_eq!(pipeline(10), 385);
    assert_eq!(pipeline(0), 0);
}
```
</details>

---

## D6 — CAS loops (6 min)

Without using `fetch_max`/`try_update`: write `fn atomic_max(a: &AtomicU64, v: u64) -> u64`
(returns the previous value) and `fn inc_below(a: &AtomicU32, limit: u32) -> bool` (increments
only if the current value is `< limit`).

Check: `compare_exchange_weak` in a loop; retry with the `Err(actual)` value instead of reloading;
early exit when no write is needed.

<details><summary>Reference solution</summary>

```rust
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

pub fn atomic_max(a: &AtomicU64, v: u64) -> u64 {
    let mut cur = a.load(Relaxed);
    while cur < v {
        match a.compare_exchange_weak(cur, v, Relaxed, Relaxed) {
            Ok(prev) => return prev,
            Err(actual) => cur = actual,
        }
    }
    cur
}

pub fn inc_below(a: &AtomicU32, limit: u32) -> bool {
    let mut cur = a.load(Relaxed);
    loop {
        if cur >= limit {
            return false;
        }
        match a.compare_exchange_weak(cur, cur + 1, Relaxed, Relaxed) {
            Ok(_) => return true,
            Err(actual) => cur = actual,
        }
    }
}

fn main() {
    let a = AtomicU64::new(5);
    assert_eq!(atomic_max(&a, 9), 5);
    assert_eq!(atomic_max(&a, 3), 9);
    let b = AtomicU32::new(1);
    assert!(inc_below(&b, 2));
    assert!(!inc_below(&b, 2));
}
```
</details>

---

## D7 — message-passing flag (4 min)

A spawned thread writes 1000 values into a `Vec<AtomicU64>` with `Relaxed`, then sets a ready
flag. The main thread waits for the flag (spinning with `std::hint::spin_loop`) and checks all
values. Then draw the happens-before diagram on paper.

Check: `Release` store, `Acquire` load, and you can explain why `Relaxed` on the flag is wrong.

<details><summary>Reference solution</summary>

```rust
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::{Acquire, Relaxed, Release}};
use std::thread;

fn main() {
    let data: Vec<AtomicU64> = (0..1000).map(|_| AtomicU64::new(0)).collect();
    let ready = AtomicBool::new(false);
    thread::scope(|s| {
        s.spawn(|| {
            for (i, d) in data.iter().enumerate() {
                d.store(i as u64 + 1, Relaxed);
            }
            ready.store(true, Release); // publishes every store above
        });
        while !ready.load(Acquire) {
            std::hint::spin_loop();
        }
        // Acquire saw the Release store => all data stores happen-before these loads.
        assert!(data.iter().enumerate().all(|(i, d)| d.load(Relaxed) == i as u64 + 1));
    });
}
```
</details>

---

## D8 — spinlock with guard (12 min)

`SpinLock<T>` with `new`, `lock() -> Guard<'_, T>`; the guard implements `Deref`, `DerefMut`,
`Drop`. Test with 4 threads × 10 000 increments.

Check: `UnsafeCell`; `unsafe impl<T: Send> Sync` with a SAFETY comment; `swap(true, Acquire)`;
`store(false, Release)` in `Drop`; test-and-test-and-set inner loop.

<details><summary>Reference solution</summary>

```rust
use std::cell::UnsafeCell;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, Ordering::{Acquire, Relaxed, Release}};
use std::thread;

pub struct SpinLock<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: the lock hands out access to `value` to one thread at a time (like Mutex).
unsafe impl<T: Send> Sync for SpinLock<T> {}

pub struct Guard<'a, T> {
    lock: &'a SpinLock<T>,
}

impl<T> SpinLock<T> {
    pub const fn new(value: T) -> Self {
        Self { locked: AtomicBool::new(false), value: UnsafeCell::new(value) }
    }

    pub fn lock(&self) -> Guard<'_, T> {
        while self.locked.swap(true, Acquire) {
            while self.locked.load(Relaxed) {
                std::hint::spin_loop();
            }
        }
        Guard { lock: self }
    }
}

impl<T> Deref for Guard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: the guard's existence proves we hold the lock.
        unsafe { &*self.lock.value.get() }
    }
}

impl<T> DerefMut for Guard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: as above, and `&mut self` means no other borrow of this guard.
        unsafe { &mut *self.lock.value.get() }
    }
}

impl<T> Drop for Guard<'_, T> {
    fn drop(&mut self) {
        self.lock.locked.store(false, Release);
    }
}

fn main() {
    let l = SpinLock::new(0u64);
    thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| (0..10_000).for_each(|_| *l.lock() += 1));
        }
    });
    assert_eq!(*l.lock(), 40_000);
}
```
</details>

---

## D9 — bounded blocking queue (12 min)

`BoundedQueue<T>` with `new(cap)`, `push(&self, T)` (blocks while full) and `pop(&self) -> T`
(blocks while empty). Test: one producer pushes 0..1000 through capacity 2, one consumer pops
and checks order.

Check: one `Mutex<VecDeque<T>>`, two `Condvar`s; `wait_while`; notify the *other* condvar after
each operation.

<details><summary>Reference solution</summary>

```rust
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::thread;

pub struct BoundedQueue<T> {
    items: Mutex<VecDeque<T>>,
    cap: usize,
    not_empty: Condvar,
    not_full: Condvar,
}

impl<T> BoundedQueue<T> {
    pub fn new(cap: usize) -> Self {
        assert!(cap > 0);
        Self {
            items: Mutex::new(VecDeque::with_capacity(cap)),
            cap,
            not_empty: Condvar::new(),
            not_full: Condvar::new(),
        }
    }

    pub fn push(&self, x: T) {
        let g = self.items.lock().unwrap();
        let mut q = self.not_full.wait_while(g, |q| q.len() == self.cap).unwrap();
        q.push_back(x);
        drop(q);
        self.not_empty.notify_one();
    }

    pub fn pop(&self) -> T {
        let g = self.items.lock().unwrap();
        let mut q = self.not_empty.wait_while(g, |q| q.is_empty()).unwrap();
        let x = q.pop_front().unwrap();
        drop(q);
        self.not_full.notify_one();
        x
    }
}

fn main() {
    let q = BoundedQueue::new(2);
    thread::scope(|s| {
        s.spawn(|| (0..1000).for_each(|i| q.push(i)));
        for i in 0..1000 {
            assert_eq!(q.pop(), i);
        }
    });
}
```
</details>

---

## D10 — semaphore with RAII permit (10 min)

`Semaphore::new(n)`, `acquire(&self) -> Permit<'_>`; dropping the permit releases. Test: 16
threads each hold a permit briefly; track the max concurrent holders with atomics and assert it
never exceeds `n`.

Check: `wait_while(|n| *n == 0)`; `notify_one` in `Drop`; `#[must_use]` on the permit.

<details><summary>Reference solution</summary>

```rust
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};
use std::thread;
use std::time::Duration;

pub struct Semaphore {
    permits: Mutex<usize>,
    cv: Condvar,
}

#[must_use = "dropping the permit releases it immediately"]
pub struct Permit<'a>(&'a Semaphore);

impl Semaphore {
    pub const fn new(n: usize) -> Self {
        Self { permits: Mutex::new(n), cv: Condvar::new() }
    }

    pub fn acquire(&self) -> Permit<'_> {
        let g = self.permits.lock().unwrap();
        let mut n = self.cv.wait_while(g, |n| *n == 0).unwrap();
        *n -= 1;
        Permit(self)
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        *self.0.permits.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        self.0.cv.notify_one();
    }
}

fn main() {
    let sem = Semaphore::new(3);
    let (now, max) = (AtomicUsize::new(0), AtomicUsize::new(0));
    thread::scope(|s| {
        for _ in 0..16 {
            s.spawn(|| {
                let _p = sem.acquire();
                // Relaxed is enough: the permit hand-off goes through the semaphore's Mutex,
                // so a releaser's `fetch_sub` happens-before the next acquirer's `fetch_add`,
                // and RMWs on one atomic always act on the latest value in its order.
                let cur = now.fetch_add(1, Relaxed) + 1;
                max.fetch_max(cur, Relaxed);
                thread::sleep(Duration::from_millis(2));
                now.fetch_sub(1, Relaxed);
            });
        }
    });
    assert!(max.load(Relaxed) <= 3); // scope's joins order this read
}
```
</details>

---

## D11 — thread pool (15 min)

`ThreadPool::new(n)`, `execute(f)`, and a `Drop` that finishes all queued jobs and joins all
workers. Test: 100 jobs increment an `Arc<AtomicUsize>`; after the pool is dropped the count is
100.

Check: `type Job = Box<dyn FnOnce() + Send + 'static>`; `Arc<Mutex<Receiver<Job>>>`; the guard is
released before running the job (`let` statement, not `while let`); `Option<Sender>` taken in
`Drop` before joining.

<details><summary>Reference solution</summary>

```rust
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};

type Job = Box<dyn FnOnce() + Send + 'static>;

pub struct ThreadPool {
    workers: Vec<JoinHandle<()>>,
    tx: Option<mpsc::Sender<Job>>,
}

impl ThreadPool {
    pub fn new(n: usize) -> Self {
        assert!(n > 0);
        let (tx, rx) = mpsc::channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        let workers = (0..n)
            .map(|_| {
                let rx = Arc::clone(&rx);
                thread::spawn(move || loop {
                    let msg = rx.lock().unwrap().recv(); // guard dropped at `;`
                    match msg {
                        Ok(job) => job(),
                        Err(_) => break, // sender gone and queue drained
                    }
                })
            })
            .collect();
        Self { workers, tx: Some(tx) }
    }

    pub fn execute(&self, f: impl FnOnce() + Send + 'static) {
        self.tx.as_ref().unwrap().send(Box::new(f)).unwrap();
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        drop(self.tx.take());
        for w in self.workers.drain(..) {
            w.join().unwrap();
        }
    }
}

fn main() {
    let n = Arc::new(AtomicUsize::new(0));
    {
        let pool = ThreadPool::new(4);
        for _ in 0..100 {
            let n = Arc::clone(&n);
            pool.execute(move || {
                n.fetch_add(1, Ordering::Relaxed);
            });
        }
    }
    assert_eq!(n.load(Ordering::Relaxed), 100);
}
```
</details>

---

## D12 — deadlock-free transfer (6 min)

`struct Account { id: u32, balance: Mutex<i64> }` and `fn transfer(from: &Account, to: &Account,
amt: i64) -> bool` (fails if insufficient funds; `from` and `to` may be the same account).
Test: two threads transfer back and forth 10 000 times in opposite directions; must not
deadlock, and the total is conserved.

Check: locks acquired in `id` order, not argument order; same-account case doesn't lock twice;
check-and-debit happen under one lock acquisition (no race condition).

<details><summary>Reference solution</summary>

```rust
use std::sync::Mutex;
use std::thread;

pub struct Account {
    id: u32,
    balance: Mutex<i64>,
}

pub fn transfer(from: &Account, to: &Account, amt: i64) -> bool {
    if from.id == to.id {
        return *from.balance.lock().unwrap() >= amt; // no-op, never lock twice
    }
    let (first, second) = if from.id < to.id { (from, to) } else { (to, from) };
    let mut a = first.balance.lock().unwrap();
    let mut b = second.balance.lock().unwrap();
    let (src, dst) = if from.id < to.id { (&mut *a, &mut *b) } else { (&mut *b, &mut *a) };
    if *src < amt {
        return false;
    }
    *src -= amt;
    *dst += amt;
    true
}

fn main() {
    let x = Account { id: 1, balance: Mutex::new(100) };
    let y = Account { id: 2, balance: Mutex::new(100) };
    thread::scope(|s| {
        s.spawn(|| (0..10_000).for_each(|_| { transfer(&x, &y, 3); }));
        s.spawn(|| (0..10_000).for_each(|_| { transfer(&y, &x, 3); }));
    });
    let total = *x.balance.lock().unwrap() + *y.balance.lock().unwrap();
    assert_eq!(total, 200);
    let before = *x.balance.lock().unwrap();
    transfer(&x, &x, 1); // must not self-deadlock or change the balance
    assert_eq!(*x.balance.lock().unwrap(), before);
}
```
</details>
