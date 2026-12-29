# Module 09 — Fearless Concurrency: Threads, Sync, Atomics

> **Prerequisites:** Modules 02 (ownership and borrowing), 05 (closures), 06 (traits, especially
> marker traits and trait objects), 07 (lifetimes, `'static`), 08 (`Rc`, `RefCell`, `Cell`,
> interior mutability). This module leans hard on all of them.
>
> **Companion book:** *Rust Atomics and Locks* by Mara Bos (O'Reilly, 2023; free to read at
> marabos.nl/atomics). Chapters 1–5 map almost one-to-one onto this module. Read them alongside.

---

## 1. Why this matters

Every serious system is concurrent: web servers handle thousands of connections, databases run
queries while flushing pages, game engines simulate, render and stream assets at the same time,
and your laptop has 8–16 cores that a single-threaded program leaves idle. In C and C++,
concurrency bugs (data races, use-after-free across threads, forgotten locks) are the hardest
bugs you will ever chase: they are non-deterministic, they vanish under the debugger, and they
corrupt memory far from their cause. Rust's promise is narrower than people think and much
more valuable: **safe Rust code cannot have a data race.** The compiler proves it using the same
ownership rules you already know, plus two marker traits, `Send` and `Sync`. Race *conditions*
(logic bugs about ordering) are still possible, and deadlocks are still possible, so you still
need the engineering: lock design, channel topologies, memory ordering, cache behavior. After
this module you should be able to build a thread pool, a bounded blocking queue, a spinlock and
a semaphore from a blank file, explain exactly why each `unsafe impl Sync` is sound, and choose
between a `Mutex`, a channel and an atomic for any shared-state problem.

---

## 2. Mental model: threads, sharing, and who is allowed to touch what

### 2.1 What a thread is

A thread is an independent instruction pointer plus its own **stack**, sharing **one address
space** (heap, statics, code) with every other thread of the process. The OS scheduler decides
which threads run on which cores and can preempt a thread between *any* two instructions.

```text
 Process (one address space)
 +--------------------------------------------------------------------+
 |  code / statics      heap (shared by everyone)                     |
 |  [ static HITS ]     [ Vec buffer ] [ ArcInner{strong,weak,data} ] |
 |        ^                  ^                 ^      ^               |
 |        |                  |                 |      |               |
 |  +-----------+      +-----------+      +-----------+               |
 |  | main      |      | thread A  |      | thread B  |               |
 |  | stack     |      | stack     |      | stack     |   each stack  |
 |  | (8 MiB    |      | (2 MiB    |      | (2 MiB    |   is private  |
 |  |  typical) |      |  default) |      |  default) |   by default  |
 |  +-----------+      +-----------+      +-----------+               |
 +--------------------------------------------------------------------+
```

Threads spawned by `std::thread::spawn` get a 2 MiB stack by default (override with
`thread::Builder::stack_size` or the `RUST_MIN_STACK` environment variable). The main
thread's stack size is set by the OS (commonly 8 MiB on Linux and macOS).

### 2.2 The danger: a data race

A **data race** is: two threads access the same memory location, at least one access is a
write, at least one is non-atomic, and nothing orders them (no happens-before relation, see
section 3.10). In C, C++ and Rust, a data race is **undefined behavior**: the compiler is
allowed to assume it never happens, so it may cache values in registers, reorder stores, or
tear a 64-bit write into two halves.

```text
  counter += 1   is really three steps:   load  ->  add  ->  store

  thread A:  load 5 ........ add 6 ........ store 6
  thread B:        load 5 ........ add 6 ........ store 6     => one increment LOST
```

### 2.3 Rust's rule, extended to threads

You already know the single-threaded rule: **many shared readers XOR one exclusive writer**
(`&T` XOR `&mut T`). Concurrency changes nothing about that rule; it just adds the question
"may this value (or a reference to it) cross a thread boundary?". Two auto traits answer it:

| Trait | Plain-English meaning | Precise definition |
|---|---|---|
| `T: Send` | It is safe to **move** a `T` to another thread (ownership transfers). | `T` can be transferred across a thread boundary. |
| `T: Sync` | It is safe for several threads to hold `&T` **at the same time**. | `T: Sync` **if and only if** `&T: Send`. |

Analogy: `Send` is "can I mail this object to a colleague?" (after mailing, I no longer have
it). `Sync` is "can I pin it on the shared office wall where everyone can look at it at once?".
A notebook you scribble in (`Cell`) can be mailed, but not pinned on the wall, because two
people writing in it at once would garble it.

Every API that crosses threads states its requirement in its signature. This is the whole
trick; there is no special compiler magic for threads:

```rust,ignore
// library/std/src/thread/functions.rs (abridged)
pub fn spawn<F, T>(f: F) -> JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
```

`F: Send` because the closure (and everything it captured) moves to the new thread. `'static`
because the new thread may outlive the caller's stack frame. `T: Send` because the return
value travels back to whoever calls `join`.

---

## 3. Core concepts

### 3.1 Spawning and joining

```rust
use std::thread;

fn main() {
    let v = vec![1, 2, 3];
    // `move` transfers ownership of `v` into the closure, and so into the thread.
    let handle = thread::spawn(move || v.iter().sum::<i32>());
    // join() blocks until the thread finishes; Err if it panicked.
    let sum = handle.join().expect("worker panicked");
    assert_eq!(sum, 6);
}
```

**What the compiler actually does.** A closure is an anonymous struct holding its captures
(module 05). A `move` closure holds them by value:

```rust,ignore
// `move || v.iter().sum::<i32>()` becomes roughly:
struct Closure { v: Vec<i32> }
impl FnOnce<()> for Closure { type Output = i32; /* body */ }
// Auto traits are computed field by field:
//   Closure: Send   because Vec<i32>: Send
//   Closure: 'static because it borrows nothing
```

So when the compiler says "`Rc<Vec<String>>` cannot be sent between threads safely ...
within this closure", it is literally reporting that one *field* of the closure struct
isn't `Send`.

`JoinHandle<T>::join` returns `Result<T, Box<dyn Any + Send + 'static>>`. A panic unwinds only
the panicking thread; the payload is handed to whoever joins. A `panic!("literal")` payload is
a `&'static str`, a formatted `panic!("{x}")` payload is a `String` (exercise 01 downcasts both).
Dropping a `JoinHandle` *detaches* the thread: it keeps running, and if `main` returns, the
process exits and kills it mid-flight.

Two classic mistakes:

```rust,ignore
// 1. Accidentally sequential: each thread is joined before the next is spawned,
//    because iterators are lazy.
let results: Vec<_> = (0..8).map(|i| thread::spawn(move || i * i))
                            .map(|h| h.join().unwrap())
                            .collect();
// Fix: collect the handles into a Vec FIRST, then join.

// 2. Forgetting `move`: E0373 (closure may outlive the current function).
```

Useful extras: `thread::Builder::new().name("io".into()).spawn(..)` (names show up in panic
messages, debuggers and profilers, and the call returns `io::Result` instead of panicking when
the OS refuses), `thread::current()`, `thread::sleep`, `thread::yield_now`, and
`thread::available_parallelism()` (returns `io::Result<NonZeroUsize>`, typically the number
of logical CPUs available to the process; it returned 10 on the M-series machine this course
was written on).

### 3.2 Scoped threads: borrowing across threads

`thread::scope` (stable since 1.63) lets threads **borrow** from the parent stack, because the
scope guarantees every thread spawned inside it is joined before `scope` returns.

```rust
use std::thread;

fn parallel_sum(data: &[u64], n_threads: usize) -> u64 {
    let chunk = data.len().div_ceil(n_threads.max(1)).max(1);
    thread::scope(|s| {
        let handles: Vec<_> = data
            .chunks(chunk)
            .map(|part| s.spawn(move || part.iter().sum::<u64>()))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).sum()
    }) // <- every spawned thread is joined here, guaranteed
}

fn main() {
    let v: Vec<u64> = (1..=1000).collect();
    assert_eq!(parallel_sum(&v, 4), 500_500);
}
```

Note the `move` on the inner closure: it moves the *reference* `part` (a `&[u64]`, which is
`Copy`) into the closure, not the data. No `Arc`, no cloning, no `'static`.

```text
 parent stack frame                      scoped threads
 +----------------------+
 | data: &[u64] --------+-----> heap [ 1 2 3 ... 1000 ]
 +----------------------+              ^      ^      ^
                                       |      |      |
                              t0: &[0..250] t1: &[250..500] ...
 thread::scope returns only after t0..t3 are joined, so these borrows
 can never dangle: this is the lifetime proof, done with ordinary 'scope lifetimes.
```

Mutable work is just as easy, as long as every thread gets a **disjoint** `&mut`:
`chunks_mut`, `split_at_mut`, `iter_mut` (exercise 02, exercise 18, broken/b05).

If a scoped thread panics and you didn't join it yourself, `scope` itself panics after joining
everyone. Prefer scoped threads whenever the work is a fixed batch that finishes before you
continue (parallel map, parallel sort, phased simulations). Use `spawn` + `Arc` when threads
are long-lived and outlive the function that started them (servers, pools, background tasks).

### 3.3 `Send` and `Sync`, precisely

Both are **auto traits**: the compiler implements them automatically for a struct or enum if
all its fields implement them. They are also `unsafe` traits: implementing one by hand
(`unsafe impl Send for X {}`) is a promise the compiler cannot check.

The interesting part is which std types opt *out*, and why:

| Type | Send | Sync | Why |
|---|---|---|---|
| `i32`, `String`, `Vec<T: Send>` | yes | yes | plain owned data |
| `Rc<T>` | **no** | **no** | non-atomic refcount; clones on two threads would race on it |
| `Arc<T>` | iff `T: Send + Sync` | iff `T: Send + Sync` | atomic refcount; every holder gets `&T`, so `T` must be `Sync`; the last holder drops `T`, so `T` must be `Send` |
| `Cell<T>`, `RefCell<T>` | iff `T: Send` | **no** | mutation through `&` without synchronization |
| `Mutex<T>` | iff `T: Send` | iff `T: Send` | only one thread at a time touches `T`: that is the "moved between threads" situation |
| `RwLock<T>` | iff `T: Send` | iff `T: Send + Sync` | many readers hold `&T` **simultaneously** |
| `MutexGuard<'_, T>` | **no** | iff `T: Sync` | some OS mutexes must be unlocked by the thread that locked them |
| `&T` | iff `T: Sync` | iff `T: Sync` | the definition of `Sync` |
| `&mut T` | iff `T: Send` | iff `T: Sync` | exclusive access moves with the reference |
| `*const T`, `*mut T` | no | no | opt-out as a safety net for types built on raw pointers |
| `mpsc::Sender<T>` | iff `T: Send` | iff `T: Send` (since 1.72) | |
| `mpsc::Receiver<T>` | iff `T: Send` | no | single consumer |
| `Box<dyn Fn()>` | no | no | a trait object is only as `Send`/`Sync` as its bounds say: `dyn Fn() + Send + Sync` |

Three of these deserve a closer look, because interviewers and real bugs both love them.

**Why `Rc` is `!Send` (not just `!Sync`).** Moving *one* `Rc` to another thread seems harmless:
the receiving thread owns it. But other clones of the *same* `Rc` stay behind and share the
same heap counter:

```text
  thread 1                 heap                     thread 2
  rc_a --------> RcInner { strong: Cell<usize> = 2, value } <-------- rc_b (moved here)
  rc_a.clone()       strong: load 2, store 3                rc_b drop: load 2, store 1
                     => final value 1 or 3: lost update => premature free or leak
```

**Why `RefCell` is `Send` but `!Sync`.** Moving a whole `RefCell` to another thread is fine: the
old thread can no longer reach it. Sharing `&RefCell` lets two threads call `borrow_mut()`
concurrently; the borrow flag is a plain `Cell<isize>`, so both could observe "not borrowed"
and both get a `&mut T`. That's two aliasing `&mut`: instant UB.

**Why `MutexGuard` is `!Send`.** The guard's `Drop` unlocks the mutex. POSIX says unlocking a
`pthread_mutex_t` from a thread that doesn't own it is undefined, and std's API must be sound
on every platform it supports, so the guard can't leave its thread. (It *is* `Sync` when
`T: Sync`: sharing `&MutexGuard<T>` only hands out `&T`.) This is also why you can't hold a
std `MutexGuard` across an `.await` in a multithreaded async runtime (module 10): the task
might resume on a different thread.

**Implementing them yourself.** When you build a synchronization primitive on `UnsafeCell` or
raw pointers, the auto traits turn off and you opt back in with a `// SAFETY:` comment:

```rust,ignore
pub struct SpinLock<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>, // UnsafeCell<T>: !Sync, so SpinLock<T> is !Sync by default
}
// SAFETY: the lock grants access to `value` to one thread at a time, which is the same as
// moving the T between threads, so `T: Send` is the correct (and sufficient) bound.
unsafe impl<T: Send> Sync for SpinLock<T> {}
```

Clippy's `arc_with_non_send_sync` (warn by default) catches `Arc::new(RefCell::new(..))`: an
`Arc` that can never actually be shared, where an `Rc` would do.

### 3.4 Shared mutable state: `Arc<Mutex<T>>`

```text
 Arc<Mutex<Vec<i32>>> on the stack (8 bytes: one pointer)
        |
        v
 heap: ArcInner {
         strong: AtomicUsize,     // number of Arc handles
         weak:   AtomicUsize,     // number of Weak handles (+1 while strong > 0)
         data:   Mutex {
                   inner:  sys::Mutex,      // the OS-level lock (futex word on Linux)
                   poison: poison::Flag,    // an AtomicBool
                   data:   UnsafeCell<Vec<i32>>  // ptr / cap / len
                 }
       }
```

`Arc` provides **shared ownership** across threads (who frees it?), `Mutex` provides **exclusive
access** (who may touch it right now?). They solve different problems, which is why they
compose. With scoped threads you often need only the `Mutex`: `&Mutex<T>` is `Send` when
`Mutex<T>: Sync`, i.e. when `T: Send`.

```rust
use std::sync::{Arc, Mutex};
use std::thread;

fn main() {
    let counter = Arc::new(Mutex::new(0u64));
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let c = Arc::clone(&counter); // clone the HANDLE, not the data
            thread::spawn(move || {
                for _ in 0..1000 {
                    *c.lock().unwrap() += 1; // guard is a temporary: unlocked at the `;`
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(*counter.lock().unwrap(), 4000);
}
```

`lock()` returns `LockResult<MutexGuard<'_, T>>`. The guard derefs to `T` and unlocks in its
`Drop`. **Where the guard dies is where the critical section ends**, so learn the temporary
lifetime rules (measured on edition 2024):

| Code | Lock held until |
|---|---|
| `let n = m.lock().unwrap().len();` | the `;` (temporary dropped at end of statement) |
| `let g = m.lock().unwrap();` | end of the enclosing block, or `drop(g)` |
| `if let Some(x) = m.lock().unwrap().pop() { A } else { B }` | end of `A`; **released before `B`** (edition 2024 change; in 2021 it was held through `else` too) |
| `while let Some(x) = m.lock().unwrap().pop() { body }` | end of each iteration's `body` |
| `match m.lock().unwrap().len() { arms }` | end of the whole `match` |

That last row is clippy's `significant_drop_in_scrutinee` (nursery). The `while let` row is the
famous thread-pool bug (exercise 16): the worker holds the queue lock while running the job,
so the "pool" runs one job at a time.

**Keep critical sections short.** Lock, copy or swap out what you need, unlock, *then* do slow
work (I/O, allocation-heavy formatting, calling user callbacks). Calling unknown code while
holding a lock is how you get deadlocks.

**Getting the value back out:** `Arc::into_inner(arc)` (1.70) returns `Some(T)` if this was the
last strong handle, then `Mutex::into_inner()` returns the `T` with no locking at all. And
`Mutex::get_mut(&mut self)` needs no lock either: `&mut` already proves exclusivity.

### 3.5 Poisoning

If a thread panics **while holding a guard**, the mutex is marked *poisoned*: the data may be
half-updated (an invariant broken mid-operation). Later `lock()` calls return
`Err(PoisonError<MutexGuard<T>>)`.

```rust
use std::sync::{Arc, Mutex};
use std::thread;

fn main() {
    let m = Arc::new(Mutex::new(vec![1, 2, 3]));
    let m2 = Arc::clone(&m);
    let _ = thread::spawn(move || {
        let mut g = m2.lock().unwrap();
        g.push(4);
        panic!("oops, mid-update"); // guard dropped during unwinding => poisoned
    })
    .join();

    assert!(m.is_poisoned());
    // You decide: propagate (unwrap), or recover the guard anyway:
    let g = m.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    assert_eq!(*g, [1, 2, 3, 4]);
    drop(g);
    m.clear_poison(); // 1.77+: declare the invariant restored
    assert!(!m.is_poisoned());
}
```

Idiom: most applications call `.lock().unwrap()`, treating a poisoned lock as a bug that should
propagate the panic. Libraries and `Drop` impls (which can run during unwinding) often use
`unwrap_or_else(PoisonError::into_inner)` so they never double-panic. `RwLock` poisons only on a
panic while holding a *write* guard. Poisoning is advisory: it is not a safety mechanism, the
data is still memory-safe either way.

### 3.6 `RwLock`: many readers or one writer

`RwLock<T>` is the runtime version of the `&T`/`&mut T` rule: `read()` returns a guard that
derefs to `&T` (many at once), `write()` a guard that derefs to `&mut T` (exclusive).

```rust,ignore
let cache: RwLock<HashMap<String, Arc<Page>>> = RwLock::new(HashMap::new());
if let Some(p) = cache.read().unwrap().get(key) { return p.clone(); }   // fast path
let mut w = cache.write().unwrap();
// Double-checked: someone may have inserted while we held no lock.
w.entry(key.to_owned()).or_insert_with(|| Arc::new(load(key))).clone()
```

Facts worth knowing:

- std's read guards cannot be **upgraded** to write guards. Calling `write()` while this thread
  holds a `read()` guard on the same lock deadlocks (or panics; the docs leave it unspecified).
  Drop the read guard, take the write guard, and **re-check** (exercise 14).
- Fairness and writer preference are platform-dependent. A constant stream of readers may starve
  writers on some implementations. Don't rely on either behavior.
- `RwLock` is not automatically faster than `Mutex`. Its bookkeeping is heavier, and under write
  contention it loses. It wins for read-mostly data where readers hold the lock for a while. For
  tiny critical sections a `Mutex` is often faster. **Measure.**
- `RwLock<T>: Sync` requires `T: Send + Sync`, because readers share `&T` concurrently.

### 3.7 `Condvar`: sleeping until a condition holds

A mutex protects state. A **condition variable** lets a thread *sleep until that state changes*
without burning CPU in a polling loop. Classic use: a bounded producer/consumer queue.

```rust
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

pub struct Queue<T> {
    items: Mutex<VecDeque<T>>,
    not_empty: Condvar,
}

impl<T> Queue<T> {
    pub fn push(&self, x: T) {
        self.items.lock().unwrap().push_back(x);
        self.not_empty.notify_one(); // wake one waiting consumer
    }

    pub fn pop(&self) -> T {
        let mut q = self.items.lock().unwrap();
        // ALWAYS in a loop: re-check the condition after every wakeup.
        while q.is_empty() {
            // Atomically: release the lock and sleep; re-acquire before returning.
            q = self.not_empty.wait(q).unwrap();
        }
        q.pop_front().unwrap()
    }
}

fn main() {
    let q = Queue { items: Mutex::new(VecDeque::new()), not_empty: Condvar::new() };
    std::thread::scope(|s| {
        s.spawn(|| q.push(42));
        assert_eq!(q.pop(), 42);
    });
}
```

Why the loop is mandatory:

1. **Spurious wakeups.** `wait` may return even though nobody notified. The docs explicitly
   allow it (it falls out of how futexes and pthread condvars are implemented).
2. **Stolen wakeups.** Between `notify_one` and the woken thread re-acquiring the mutex, another
   consumer may grab the lock and take the item.

`Condvar::wait_while(guard, |state| condition_to_keep_waiting)` writes the loop for you, and
`wait_timeout_while` adds a timeout. The key property of `wait`: unlocking and going to sleep
happen **atomically**, so a `notify` sent after we checked the condition but before we slept
cannot be lost. Rules of thumb: always pair one condvar with one mutex; notify **after**
changing the state (holding the lock or not, both are correct; notifying after unlocking avoids
waking a thread that immediately blocks on the mutex); use `notify_all` when the change might
satisfy several waiters, or when waiters wait for *different* conditions on the same condvar
(e.g. on `close()`, exercise 12). Two condvars (`not_empty`, `not_full`) are cleaner than one.

### 3.8 Channels: `mpsc`

"Do not communicate by sharing memory; share memory by communicating." A channel moves
**ownership** of values from producers to a consumer; no locks in your code at all.

```rust
use std::sync::mpsc;
use std::thread;

fn main() {
    let (tx, rx) = mpsc::channel::<String>(); // unbounded
    for id in 0..3 {
        let tx = tx.clone(); // multi-producer: clone the Sender
        thread::spawn(move || tx.send(format!("hello from {id}")).unwrap());
    }
    drop(tx); // IMPORTANT: otherwise the loop below never ends
    let mut msgs: Vec<String> = rx.iter().collect(); // ends when ALL senders are gone
    msgs.sort();
    assert_eq!(msgs.len(), 3);
}
```

- `send` fails only if the receiver is gone; `recv` fails only when the buffer is empty **and**
  every `Sender` has been dropped. That's the shutdown protocol: dropping senders cascades.
- `mpsc::channel()` is **unbounded**: a fast producer and slow consumer grow memory forever.
- `mpsc::sync_channel(n)` is **bounded**: `send` blocks while `n` messages are buffered. This is
  **backpressure**, the producer slows down to the consumer's pace. `sync_channel(0)` is a
  *rendezvous* channel: `send` blocks until a `recv` takes the value. `try_send` returns
  `TrySendError::Full(v)` or `Disconnected(v)` and gives you the value back (exercise 06).
- Since Rust 1.67 std's mpsc is a port of the `crossbeam-channel` algorithms, and `Sender` is
  `Sync` since 1.72. `Receiver` is still single-consumer (`!Sync`); for multiple consumers wrap
  it in `Arc<Mutex<Receiver<T>>>` (exercise 16) or use `crossbeam-channel`, which is MPMC.

Channels vs locks, the rule of thumb: pipelines, work distribution and "results come back" are
channel-shaped. A shared map or counter that many threads read and update in place is
lock-shaped (or atomic-shaped).

### 3.9 `Barrier`

`Barrier::new(n)`: each `wait()` blocks until `n` threads have called it, then all proceed.
Exactly one gets `BarrierWaitResult::is_leader() == true`. It is reusable, so phased algorithms
(simulation steps, parallel stencils/blur, exercise 07) call `wait()` once per phase:

```text
 t0: compute phase 1 | wait |  compute phase 2 | wait | ...
 t1: compute phase 1 ...... | wait | compute phase 2 ... | wait |
 t2: compute .. | wait ...  |      (nobody starts phase 2 until everyone finished phase 1)
```

### 3.10 Atomics and the memory model

Atomics (`std::sync::atomic::{AtomicBool, AtomicUsize, AtomicU64, AtomicPtr, ...}`) are the
primitive underneath every lock and channel. Each operation on an atomic is indivisible: no
thread can observe a half-done `fetch_add`. They mutate through `&self`, so you share them
with `&` (scoped threads), `Arc`, or a `static`.

```rust
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::thread;

static REQUESTS: AtomicU64 = AtomicU64::new(0); // const fn new: no lazy init needed

fn main() {
    thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for _ in 0..1000 {
                    REQUESTS.fetch_add(1, Relaxed); // one indivisible read-modify-write
                }
            });
        }
    });
    assert_eq!(REQUESTS.load(Relaxed), 4000);
}
```

The operations:

| Operation | Returns | Notes |
|---|---|---|
| `load(ord)` / `store(v, ord)` | value / `()` | |
| `swap(v, ord)` | old value | |
| `fetch_add`, `fetch_sub`, `fetch_and`, `fetch_or`, `fetch_xor`, `fetch_max`, `fetch_min` | old value | integer adds **wrap** on overflow, no panic |
| `compare_exchange(current, new, success, failure)` | `Ok(old)` if it was `current` (and is now `new`), else `Err(actual)` | the CAS primitive |
| `compare_exchange_weak(..)` | same | may fail spuriously; use inside loops |
| `try_update(set_ord, fetch_ord, f)` | `Ok(old)` / `Err(old)` | a CAS loop that applies `f: FnMut(T) -> Option<T>`; was named `fetch_update`, which is now deprecated |

**The CAS loop** is the universal pattern for "atomically do anything":

```rust
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Increment, but never past `max`.
fn bounded_increment(a: &AtomicU32, max: u32) -> Result<u32, u32> {
    let mut current = a.load(Relaxed);
    loop {
        if current == max {
            return Err(current);
        }
        match a.compare_exchange_weak(current, current + 1, Relaxed, Relaxed) {
            Ok(prev) => return Ok(prev),
            Err(actual) => current = actual, // someone beat us: retry with fresh value
        }
    }
}

fn main() {
    let a = AtomicU32::new(9);
    assert_eq!(bounded_increment(&a, 10), Ok(9));
    assert_eq!(bounded_increment(&a, 10), Err(10));
}
```

Why not `fetch_add` and then check? Because the increment already happened when you check:
with enough callers the counter itself overflows and wraps (exercise 10's `IdAllocator`).

#### Memory ordering: the part everyone gets wrong

Here is the uncomfortable truth: **without synchronization, threads don't agree on the order in
which memory changes happened.** The compiler reorders independent instructions, CPUs execute
out of order, and each core has a store buffer that delays when its writes become visible to
other cores. On x86-64 the hardware is fairly strict (TSO: total store order); on ARM (every
Apple-silicon Mac, every phone, AWS Graviton) it is weak and reorders aggressively. Rust uses
the C++20 memory model to abstract over all of this. The `Ordering` argument says what
*ordering* guarantees an atomic operation provides **in addition to** its own atomicity.

The core concept is **happens-before**:

- Within one thread, every operation happens-before the ones after it in program order.
- Spawning a thread happens-before the thread's first operation; a thread's last operation
  happens-before `join` returns. (That's why the `Relaxed` counter above is fine: the final
  `load` happens after every `join`.)
- A **Release** store (or stronger) to an atomic, read by an **Acquire** load (or stronger) of
  the *same* atomic that sees that stored value, creates a happens-before edge from everything
  before the store to everything after the load.
- Happens-before is transitive.

If a write happens-before a read, the read sees that write (or a later one). That's the only
thing you get to rely on.

| Ordering | Use for | Guarantee |
|---|---|---|
| `Relaxed` | counters, statistics, ids, flags that don't protect other data | atomicity, plus a single **total modification order per variable** (all threads agree on the order of writes *to that one atomic*). No ordering with other memory. |
| `Release` (stores) | publishing: "everything I wrote before this is ready" | writes before it can't be moved after it |
| `Acquire` (loads) | consuming: "show me everything published before that store" | reads/writes after it can't be moved before it |
| `AcqRel` (read-modify-writes) | an RMW that both consumes and publishes (e.g. refcount decrement, lock handoff) | Acquire for the load part, Release for the store part |
| `SeqCst` | when you need all threads to agree on a **single global order** of several atomics | Acquire/Release, plus one total order of all `SeqCst` operations |

**Example 1: message passing with a flag (Release/Acquire).**

```rust
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::{Acquire, Relaxed, Release}};
use std::thread;

static DATA: AtomicU64 = AtomicU64::new(0);
static READY: AtomicBool = AtomicBool::new(false);

fn main() {
    thread::spawn(|| {
        DATA.store(123, Relaxed);     // (1)
        READY.store(true, Release);   // (2) publishes (1)
    });
    while !READY.load(Acquire) {      // (3) if this sees `true` from (2) ...
        std::hint::spin_loop();
    }
    assert_eq!(DATA.load(Relaxed), 123); // (4) ... then (1) happens-before (4): always 123
}
```

```text
   producer                           consumer
   DATA.store(123, Relaxed)
          |  (program order)
          v
   READY.store(true, Release) ------> READY.load(Acquire) == true
                       synchronizes-with      |  (program order)
                                              v
                                       DATA.load(Relaxed) == 123   guaranteed
```

Make (2) `Relaxed` and the consumer may see `READY == true` but `DATA == 0`. On x86 this
particular program will happen to work (TSO doesn't reorder stores with stores), which is
exactly why such bugs ship and then break on ARM servers. Exercise 19 builds this pattern into
an `Event` type using `thread::park`.

**Example 2: a spinlock (Acquire on lock, Release on unlock).**

```rust,ignore
fn lock(&self) -> Guard<'_, T> {
    // swap returns the old value: `false` means we took a free lock.
    while self.locked.swap(true, Acquire) {
        // Test-and-test-and-set: spin on a plain load (no cache-line ping-pong from writes)
        while self.locked.load(Relaxed) {
            std::hint::spin_loop(); // `yield`/`pause` hint to the CPU
        }
    }
    Guard { lock: self }
}
// in Guard's Drop:
self.lock.locked.store(false, Release);
```

The `Release` unlock + `Acquire` lock means everything the previous holder did to the protected
data happens-before everything the next holder does. *That* is what a lock fundamentally is: a
mutual-exclusion flag plus a happens-before edge. Without the orderings you'd have mutual
exclusion of the flag but stale reads of the data (exercise 11).

**Example 3: why SeqCst exists (store buffering).**

```rust,ignore
static A: AtomicBool = AtomicBool::new(false);
static B: AtomicBool = AtomicBool::new(false);
// thread 1                          // thread 2
A.store(true, SeqCst);               B.store(true, SeqCst);
if !B.load(SeqCst) { enter(); }      if !A.load(SeqCst) { enter(); }
```

With `SeqCst`, all four operations sit in one global order; whichever store comes first is seen
by the other thread's load, so at most one thread enters. With `Release`/`Acquire`, **both may
enter**: each store can sit in its core's store buffer while the subsequent load runs. Acquire
and Release order things *relative to one synchronizing pair*; they say nothing about a store
followed by a load of a *different* variable. This is the Dekker/Peterson pattern, and it is
rare in practice. Mara Bos's advice is a good default: reach for Release/Acquire with a clear
happens-before story; treat a bare `SeqCst` as a sign that someone hasn't worked out the
story yet, not as the "safe" default.

**Fences.** `std::sync::atomic::fence(Acquire | Release | AcqRel | SeqCst)` provides ordering
without being attached to a specific atomic operation, e.g. many `Relaxed` loads followed by one
`fence(Acquire)`. `Arc`'s drop uses exactly this: `fetch_sub(1, Release)` and, only for the
thread that hits zero, `fence(Acquire)` before freeing.

**What it compiles to** (good to know, not to rely on): on x86-64, `load(Acquire)` and
`store(Release)` are plain `mov`s (TSO gives them for free), RMWs are `lock`-prefixed
instructions, and a `SeqCst` store becomes `xchg`. On aarch64, Release stores are `stlr`,
SeqCst loads are `ldar`, and Acquire loads are `ldar` on baseline ARMv8 but the weaker (and
cheaper) `ldapr` on cores with the RCpc extension. Apple silicon has it, and rustc's
`aarch64-apple-darwin` target enables it, so `load(Acquire)` compiled on a Mac really is a
different instruction from `load(SeqCst)`. RMWs are LSE instructions like `ldadd`/`cas` (all
Apple silicon has them too). Even when the instruction is identical, the ordering still constrains the
**compiler's** reordering, so `Relaxed` vs `Acquire` matters on every platform.

**Testing orderings.** Normal tests can't prove ordering code correct. Tools: `cargo miri test`
(detects data races and some weak-memory behaviors; module 11), `loom` (exhaustively explores
thread interleavings and memory orderings under the C++ model), ThreadSanitizer
(`-Zsanitizer=thread`, nightly).

### 3.11 Thread parking

`thread::park()` blocks the current thread until someone calls `unpark()` on its `Thread`
handle (obtained with `thread::current()`, or `JoinHandle::thread()`). Two properties:

- **Token semantics.** Each thread has one "unpark token". `unpark()` before `park()` sets the
  token, and the next `park()` consumes it and returns immediately. Unparks are never lost
  (but they don't stack: two unparks = one token).
- **Spurious returns.** `park()` may return without any unpark. So, as with condvars, always
  park **in a loop around a real condition**:

```rust,ignore
while !ready.load(Acquire) {
    thread::park();
}
// The waker: ready.store(true, Release); waiter.unpark();
```

Parking is a building block for higher-level primitives: scoped threads use it to wait for
their children, std's mpsc uses it to block senders and receivers, and the `parking_lot` crate is
named after the idea (a global table of parked threads keyed by lock address). `park_timeout(d)` adds a
timeout; it can also return early, so loop with a deadline (exercise 19).

### 3.12 Deadlocks, livelocks, and lock ordering

A deadlock needs all four **Coffman conditions**: mutual exclusion, hold-and-wait, no preemption,
and **circular wait**. Breaking any one prevents it; in practice you break circular wait by
imposing a **global lock order**:

```text
 thread 1: lock(A) ... lock(B)        thread 2: lock(B) ... lock(A)
           holds A, waits for B  <-->           holds B, waits for A     DEADLOCK

 Rule: every thread locks in the same global order (e.g. by account id, by address,
 by index). Then the "waits-for" graph can never have a cycle.
```

```rust,ignore
fn transfer(from: &Account, to: &Account, amount: u64) {
    // Order by a stable key, never by argument position.
    let (first, second) = if from.id < to.id { (from, to) } else { (to, from) };
    let mut a = first.balance.lock().unwrap();
    let mut b = second.balance.lock().unwrap();
    // ... move money between *a and *b (figure out which is which) ...
}
```

Dining philosophers (exercise 17) is the classic: five philosophers, five forks, each needs two.
If everyone grabs the left fork first, all five can hold one fork and wait forever. If everyone
grabs the **lower-numbered** fork first, philosopher 4 grabs fork 0 before fork 4, which breaks
the cycle.

Other deadlock sources:

- **Self-deadlock.** std's `Mutex` is not reentrant: locking it twice on one thread "might panic
  or deadlock" (the docs). Common accidental form: `let x = m.lock().unwrap(); helper(&m);`
  where `helper` also locks.
- **Lock held while blocking on a channel or join** whose other side needs that same lock.
- **Calling callbacks under a lock.** The callback may take locks in the wrong order.

**Livelock:** threads keep reacting to each other without progress (e.g. both `try_lock`, both
fail, both back off for the same time, repeat). Fix with randomized backoff, or avoid the
pattern.

### 3.13 Data race vs race condition

| | Data race | Race condition |
|---|---|---|
| Definition | unsynchronized concurrent access, at least one write, at least one non-atomic | the result depends on timing/interleaving |
| Consequence | **undefined behavior** | a logic bug |
| Prevented by safe Rust? | **yes, always** | **no** |
| Example | two threads `+= 1` on a `static mut` | check-then-act: `if !map.read().contains(k) { map.write().insert(k, compute()) }`, two threads both compute and insert |

```rust,ignore
// Race condition, no data race: every access is locked, but the lock is released between
// the check and the act. Two threads can both see `balance >= amt` and both withdraw.
if account.lock().unwrap().balance >= amt {
    account.lock().unwrap().balance -= amt; // may go "negative" (or underflow-panic for u64)
}
// Fix: one critical section for the whole check-and-act.
let mut acc = account.lock().unwrap();
if acc.balance >= amt { acc.balance -= amt; }
```

Atomics have the same trap: `if x.load() == 0 { x.store(1) }` is a race condition; use
`compare_exchange(0, 1, ..)`.

### 3.14 False sharing and cache-line padding

CPUs move memory between cores in **cache lines** (64 bytes on most x86-64; Apple M-series
reports 128-byte lines, and Intel's adjacent-line prefetcher effectively pairs 64-byte lines).
Cores keep lines coherent (MESI-style protocols): a write by one core invalidates the line in
every other core's cache.

```text
   one 64-byte cache line
  +--------------+--------------+--------------+-----
  | counter[0]   | counter[1]   | counter[2]   | ...     (AtomicU64 = 8 bytes each)
  +--------------+--------------+--------------+-----
     core 0 writes   core 1 writes   core 2 writes
  => every write invalidates the line for the others: the line ping-pongs between cores.
     Logically independent counters, physically contended. That's FALSE sharing.
```

Fix: pad each hot, independently written value to its own line(s):

```rust
use std::sync::atomic::AtomicU64;

#[repr(align(128))] // size is always a multiple of alignment => 128 bytes
pub struct CachePadded<T>(pub T);

fn main() {
    assert_eq!(std::mem::size_of::<CachePadded<AtomicU64>>(), 128);
    let _per_thread: Vec<CachePadded<AtomicU64>> =
        (0..8).map(|_| CachePadded(AtomicU64::new(0))).collect();
}
```

`crossbeam_utils::CachePadded` does this (128 on x86-64 and aarch64). Exercise 09 builds it plus
a **sharded counter**: each thread increments its own padded shard, readers sum the shards. The
same idea scales out: per-thread accumulation, then combine (map-reduce, exercise 05) beats a
single shared counter every time. True sharing (everyone really writes the same atomic) is
also slow under contention: one contended `fetch_add` can cost tens to hundreds of
nanoseconds when many cores fight over the line.

### 3.15 Lock-free programming, briefly, and ABA

*Lock-free* means some thread always makes progress, even if others are suspended mid-operation
(no thread can block everyone by holding a lock). The canonical example is a Treiber stack: a
linked list whose `head` is an `AtomicPtr`, with push/pop implemented as CAS loops on `head`.

```text
 pop(): read head = A, read A.next = B, then CAS(head: A -> B)

 thread 1: reads head = A, next = B ... (preempted)
 thread 2: pop A, pop B, free B, push A again (memory reused)  => head = A, A.next = C
 thread 1: CAS(head: A -> B) SUCCEEDS (head is A again!)  => head = B, a freed node
```

That's the **ABA problem**: CAS compares *values*, and the value went A -> B -> A, so CAS can't
tell anything changed. Fixes: tagged pointers / version counters (CAS on `(ptr, counter)`),
hazard pointers, or **epoch-based reclamation** (`crossbeam-epoch`). In garbage-collected
languages ABA mostly disappears because A can't be freed and reused while thread 1 holds it; in
Rust, safe memory reclamation is the real difficulty of lock-free code. Practical advice: use
`crossbeam` (channels, deques, `SegQueue`, epoch), `dashmap`, or a `Mutex` before writing your
own lock-free structure; an uncontended std `Mutex` lock+unlock is two atomic RMWs, which is
very fast. Module 11 builds unsafe primitives on raw pointers.

### 3.16 Thread pools and rayon

Spawning an OS thread costs on the order of tens of microseconds (a syscall, a stack mapping, a
scheduler entry). For many small tasks, reuse threads: a **thread pool** keeps N workers alive
and feeds them jobs through a queue. Exercise 16 builds the Book's ch. 21 pool and hardens it:

```text
  execute(f) --> Sender<Job> ==channel==> Arc<Mutex<Receiver<Job>>>
                                              |        |        |
                                           worker0  worker1  worker2   (loop: lock, recv,
                                                                       UNLOCK, run job)
  Drop: drop(sender) => recv() returns Err once drained => workers exit => join them
  Job = Box<dyn FnOnce() + Send + 'static>     (type erasure: one queue for any closure)
```

For data parallelism, the ecosystem answer is **rayon**. Change `iter()` to `par_iter()` and
rayon splits the work across a global pool (one worker per logical CPU by default):

```rust,ignore
use rayon::prelude::*;
let total: u64 = data.par_iter().map(|x| expensive(*x)).sum();
v.par_sort_unstable();
let (a, b) = rayon::join(|| left_half(), || right_half()); // fork-join
```

Rayon uses **work stealing**: each worker has its own double-ended queue. `join(a, b)` pushes `b`
onto the local deque and runs `a`; if no one stole `b` by the time `a` finishes, the same thread
runs it (cheap: no synchronization beyond the deque). Idle workers **steal** from the other end
of busy workers' deques, so big chunks of work migrate to idle cores and load balances
automatically. Rayon's iterators recursively split the input in halves, so work-stealing finds
parallelism at every scale. Rayon guarantees data-race freedom with the same `Send`/`Sync`
bounds you've learned (`par_iter` requires `T: Sync`, `par_iter_mut` requires `T: Send`).
Caveat: rayon is for CPU-bound work. Blocking I/O inside rayon tasks starves its pool (and
async runtimes are for I/O-bound work, module 10).

### 3.17 Odds and ends you should recognize

- `thread_local! { static BUF: RefCell<Vec<u8>> = RefCell::new(Vec::new()); }`: one instance per
  thread, accessed with `BUF.with_borrow_mut(|b| ..)`. No synchronization needed, so `RefCell`
  is fine.
- `std::sync::OnceLock<T>` (1.70) / `LazyLock<T>` (1.80): thread-safe one-time initialization,
  e.g. `static CONFIG: LazyLock<Config> = LazyLock::new(load_config);`. Replaces `lazy_static!`
  and `once_cell` for most uses.
- `Mutex::new`, `RwLock::new`, `Condvar::new` and atomics' `new` are `const fn`, so they work
  directly in `static`s.
- `core::sync::SyncView` (formerly `Exclusive`), `std::sync::mpmc`, `std::sync::oneshot`, and the
  non-poisoning locks in `std::sync::nonpoison`: unstable/nightly APIs at the time of writing;
  don't depend on them.

---

## 4. Under the hood

**Sizes** (measured on aarch64-apple-darwin with the course toolchain; they are
platform-dependent, which is exactly the point):

```text
size_of::<Mutex<()>>()        = 16     size_of::<Arc<u64>>()          = 8
size_of::<Mutex<u64>>()       = 24     size_of::<Option<Arc<u64>>>()  = 8  (null-pointer niche)
size_of::<RwLock<()>>()       = 16     size_of::<AtomicBool>()        = 1
size_of::<Condvar>()          = 16     size_of::<AtomicUsize>()       = 8
size_of::<Barrier>()          = 48     align_of::<AtomicU64>()        = 8 (even on 32-bit targets
size_of::<MutexGuard<u64>>()  = 16                                      that support it)
size_of::<JoinHandle<()>>()   = 24     size_of::<thread::Thread>()    = 8
size_of::<mpsc::Sender<i32>>()= 16     size_of::<OnceLock<u64>>()     = 16
```

Run `println!("{}", std::mem::size_of::<Mutex<()>>())` on your own machine; on Linux the
OS-level part of a std `Mutex` is a single 32-bit futex word.

**Where std's locks live.** `library/std/src/sync/` holds the public types (`poison/mutex.rs`,
`poison/rwlock.rs`, `poison/condvar.rs`, `barrier.rs`, `once_lock.rs`, `mpsc.rs`, and the
channel internals in `mpmc/`), and
`library/std/src/sys/sync/` holds platform implementations (`mutex/futex.rs`,
`mutex/pthread.rs`, `condvar/futex.rs`, ...). The futex mutex (Linux and others) is worth
reading in full; it's short:

```text
 state: AtomicU32   0 = unlocked, 1 = locked (no waiters), 2 = locked (maybe waiters)

 lock():   CAS 0 -> 1 with Acquire. Success: done (uncontended path: ONE atomic op, no syscall).
           Failure: spin briefly, then swap(2) and futex_wait(state, 2) until we get it.
 unlock(): swap(0, Release). If the old value was 2, futex_wake(1 thread).
```

Rust 1.62 replaced the pthread-based Linux implementation with this one. Before that, `Mutex`
contained a `Box<pthread_mutex_t>` because a pthread mutex must not move in memory after first
use; the futex word has no such restriction, which is also why `Mutex::new` can be `const`.

**`Arc`'s refcount orderings** (`library/alloc/src/rcs/arc.rs`; `alloc/src/sync.rs` only
re-exports it): `clone` does
`fetch_add(1, Relaxed)` (making a new handle needs no ordering: you already have one); it also
aborts the process if the count exceeds `isize::MAX` (a leak guard). `drop` does
`fetch_sub(1, Release)`; the thread that sees the count reach zero does `fence(Acquire)` before
dropping the data, so every other thread's last use of the data happens-before the destructor.

**Scoped threads** (`library/std/src/thread/scoped.rs`): `scope` creates a `Scope` holding an
atomic count of running threads and an "a thread panicked" flag. `Scope::spawn` increments the
count; each thread decrements it on exit and unparks the main thread. Before `scope` returns it
parks until the count is zero. The `'scope` / `'env` lifetimes on `Scope<'scope, 'env>` are what
make borrowing safe.

**Condvar wait** on futex platforms: read the condvar's sequence counter, unlock the mutex,
`futex_wait(counter, seen_value)`, re-lock. If a `notify` bumped the counter between the unlock
and the wait, `futex_wait` returns immediately: that's how "unlock and sleep atomically" is
achieved without a race.

**Thread spawn** (`library/std/src/thread/lifecycle.rs`): `spawn_unchecked` allocates the
shared result slot (an `Arc<Packet>`)
and calls `pthread_create` (or `CreateThread` on Windows); the new thread runs your closure inside
`catch_unwind`, writes the `Result` into the packet, and `join` reads it out after
`pthread_join`.

---

## 5. Idiomatic Rust

| Do | Don't | Why / lint |
|---|---|---|
| `thread::scope` for fork-join batch work | `Arc::new(data.clone())` just to read data in threads you join immediately | no refcount, no clone, borrow checker proves it |
| `Arc::clone(&a)` | `a.clone()` on an `Arc` in code where the type isn't obvious | makes "cheap handle copy" explicit (`clippy::clone_on_ref_ptr`, restriction) |
| `AtomicBool` / `AtomicUsize` for a lone flag or counter | `Mutex<bool>`, `Mutex<usize>` | `clippy::mutex_atomic`, `clippy::mutex_integer` (restriction, opt-in) |
| `Mutex<T>` wrapping the data it protects | `Mutex<()>` next to separately-stored data | the type system then forces you to lock before touching data (`Mutex<()>` is fine for pure locks like forks) |
| Short critical sections; compute outside, swap in | holding a guard across I/O, `sleep`, callbacks, or `join` | contention, deadlock (`clippy::significant_drop_tightening`, nursery) |
| `let x = m.lock().unwrap().pop();` then `match x` | `match m.lock().unwrap().pop() { ... long arms ... }` | lock held through the whole match (`clippy::significant_drop_in_scrutinee`, nursery) |
| `wait_while` / loop around `wait` | `if !cond { cv.wait(g) }` | spurious and stolen wakeups |
| Bounded `sync_channel` between pipeline stages | unbounded `channel` with a fast producer | backpressure; memory stays bounded |
| `drop(tx)` after cloning senders into workers | forgetting the original `Sender` | the receiver loop never ends |
| Name threads with `Builder` | anonymous threads in long-running services | debuggers, panics, profilers show names |
| `// SAFETY:` comment on every `unsafe impl Send/Sync` | bare `unsafe impl` | `clippy::undocumented_unsafe_blocks` (restriction) also covers unsafe impls |
| Release/Acquire with a written happens-before argument | sprinkling `SeqCst` "to be safe" | correctness comes from the argument, not the strongest ordering |
| `OnceLock` / `LazyLock` for global init | `static mut` + `unsafe` | `static mut` references are denied by default in edition 2024 (`static_mut_refs`) |

Library API guidelines: make your types `Send` and `Sync` whenever possible (C-SEND-SYNC in the
Rust API Guidelines), and add a compile-time test so you notice if a refactor removes them:

```rust,ignore
#[test]
fn is_send_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<MyCache>();
}
```

---

## 6. Performance notes

- **Threads are not free.** Spawn cost (~10–50 µs on typical hardware) and a 2 MiB virtual stack
  each. Parallelize only work that takes well over the spawn cost, use a pool for many small
  jobs, and cap thread count near `available_parallelism()` for CPU-bound work.
- **Sequential cutoff.** Recursive parallel algorithms must stop splitting below a threshold
  (exercise 18's `SEQ_CUTOFF` and depth budget); otherwise coordination dominates.
- **Amdahl's law.** If 10% of the work is sequential, 10 cores give at most ~5.3x and infinite
  cores at most 10x. Find and shrink the sequential part (e.g. the final merge).
- **Uncontended locks are cheap; contended locks are expensive.** An uncontended std `Mutex`
  lock/unlock is a couple of atomic RMWs (nanoseconds). Under contention, threads sleep in the
  kernel and wake through syscalls (microseconds). Reduce contention by **sharding** (N locks
  for N key ranges), by thread-local accumulation then merge, or by shrinking critical sections.
- **Atomics are not free either.** A contended `fetch_add` bounces a cache line between cores.
  `Relaxed` is cheapest in the compiler's eyes, but the cache-coherence cost is the same for
  every ordering. Sharded + padded counters (exercise 09) fix true contention, padding fixes
  false sharing.
- **Spinlocks are rarely right in user space.** If the holder gets preempted, spinners burn their
  whole time slice. OS-backed mutexes (futex: spin briefly, then sleep) win in general. Spinlocks
  shine only for tiny critical sections with threads pinned to cores, or in kernels/embedded.
- **Channels** allocate per message for unbounded channels (in blocks) and have per-message
  synchronization; batch messages (`Vec<Item>` per send) for high-throughput pipelines.
- **Measure** with wall-clock time over many runs (`std::time::Instant`, or criterion/divan,
  module 13), and watch CPU utilization (`top`, Activity Monitor). Profile contention with
  `samply` or Instruments: time spent in `__psynch_mutexwait` / `futex_wait` means lock
  contention. Benchmark in `--release`; debug builds distort everything.

---

## 7. Common compiler errors

All messages below are real output from rustc (edition 2024).

**E0373: closure may outlive the current function, but it borrows `data`** (broken/b02)

```text
error[E0373]: closure may outlive the current function, but it borrows `data`, which is owned
              by the current function
 --> b02_borrow_in_spawn.rs:9:32
  |
9 |     let handle = thread::spawn(|| data.iter().sum::<i32>());
  |                                ^^ ---- `data` is borrowed here
  |                                |
  |                                may outlive borrowed value `data`
  |
note: function requires argument type to outlive `'static`
help: to force the closure to take ownership of `data` (and any other referenced variables),
      use the `move` keyword
```

Cause: `spawn` needs `'static`. Fix: `move`, or `thread::scope` if you want to keep using `data`.

**E0277: `Rc<Vec<String>>` cannot be sent between threads safely** (broken/b01)

```text
error[E0277]: `Rc<Vec<String>>` cannot be sent between threads safely
   --> b01_rc_across_threads.rs:13:27
    |
 13 |             thread::spawn(move || c.iter().map(String::len).sum::<usize>())
    |             ------------- -------^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |             |             |
    |             |             `Rc<Vec<String>>` cannot be sent between threads safely
    |             |             within this `{closure@b01_rc_across_threads.rs:13:27: 13:34}`
    |             required by a bound introduced by this call
    |
    = help: within `{closure@...}`, the trait `Send` is not implemented for `Rc<Vec<String>>`
note: required because `c` is used within this closure
note: required by a bound in `spawn`
```

Read it bottom-up: the bound `F: Send` on `spawn` fails because the closure contains `c`, whose
type is not `Send`. Fix: `Arc` (or scoped threads with a plain reference).

**E0277: `RefCell<u64>` cannot be shared between threads safely** (broken/b03): `Arc<RefCell<_>>`
across threads; `Arc<T>: Send` needs `T: Sync`. Fix: `Mutex` or an atomic.
Variant: `static X: Cell<u64>` gives the same error (statics must be `Sync`, broken/b06).

**E0277: `MutexGuard<'_, Vec<i32>>` cannot be sent between threads safely** (broken/b04): moving
a guard into a thread. Fix: share the `&Mutex` and lock inside the thread.

**E0277: `dyn FnOnce()` cannot be sent between threads safely** (broken/b07): fix the trait
object type to `Box<dyn FnOnce() + Send + 'static>`.

**E0499: cannot borrow `*v` as mutable more than once at a time** (broken/b05): two scoped
threads both capture `&mut v`. Fix: `split_at_mut` / `chunks_mut` for disjoint halves.

**E0502: cannot borrow `*v` as immutable because it is also borrowed as mutable**: a scoped
thread borrows `v` mutably while the parent reads it inside the scope. The borrow lasts until the
spawned thread is joined; read after `scope` returns (or join the handle first).

**E0382: borrow of moved value: `v`**: using `v` after moving it into a `move` closure.
Fix: clone before the move (`let v2 = v.clone();`), share via `Arc`, or use scoped threads.

**E0521: borrowed data escapes outside of function**: `fn f(v: &Vec<i32>) { thread::spawn(move
|| println!("{v:?}")); }`. The reference parameter isn't `'static`. Fix: take ownership
(`Vec<i32>` / `Arc<..>`) or use `thread::scope`.

---

## 8. Exercises

Run one with `cargo test -p m09-exercises ex07`. Each file's header has the goal, concepts and
progressive hints. Solutions are in `solutions/src/` with the *why* in comments.

| # | File | ★ | Topic |
|---|---|---|---|
| 01 | `ex01_spawn_join` | ★ | spawn, move, join, thread names, panic payloads |
| 02 | `ex02_scoped_parallel_sum` | ★ | scoped threads: parallel sum, max, in-place update |
| 03 | `ex03_send_sync_predict` | ★★ | predict Send/Sync for 16 types (tests compute the truth) |
| 04 | `ex04_arc_mutex_poison` | ★★ | `Arc<Mutex<T>>`, guard scope, poisoning and recovery |
| 05 | `ex05_word_count_channels` | ★★ | map-reduce word count over threads + mpsc |
| 06 | `ex06_sync_channel_pipeline` | ★★ | bounded channels, backpressure, rendezvous, `try_send` |
| 07 | `ex07_barrier_phases` | ★★ | `Barrier`, leaders, phased double-buffered blur |
| 08 | `ex08_atomic_stats` | ★★ | `fetch_add`/`min`/`max`, Relaxed stats, global id counter |
| 09 | `ex09_cache_padded` | ★★ | false sharing, `repr(align)`, sharded counter |
| 10 | `ex10_cas_loops` | ★★★ | CAS loops, `try_update`, claim-once, racy lazy init |
| 11 | `ex11_spinlock` | ★★★ | `UnsafeCell`, Acquire/Release, guard with Deref/Drop |
| 12 | `ex12_bounded_queue` | ★★★ | Mutex + two Condvars, close, timeouts |
| 13 | `ex13_oneshot` | ★★★ | one-shot channel, state machine, Drop-based disconnect |
| 14 | `ex14_rwlock_cache` | ★★★ | RwLock cache, double-checked locking, hit/miss stats |
| 15 | `ex15_semaphore` | ★★★ | counting semaphore with RAII permits |
| 16 | `ex16_thread_pool` | ★★★★ | thread pool: graceful shutdown, panic-proof workers, `submit` |
| 17 | `ex17_dining_philosophers` | ★★★ | deadlock-free lock ordering |
| 18 | `ex18_parallel_merge_sort` | ★★★ | fork-join merge sort with `scope` and `split_at_mut` |
| 19 | `ex19_park_event` | ★★★ | `park`/`unpark`, message passing with Release/Acquire |

**broken/** (make them compile; `rustc --edition 2024 --crate-type lib broken/b01_rc_across_threads.rs`):
b01 `Rc` into threads, b02 borrowing in `spawn`, b03 `Arc<RefCell>`, b04 guard into a thread,
b05 two mutable borrows in scoped threads, b06 `static Cell`, b07 non-`Send` boxed closure.
Fixed versions with explanations: `solutions/broken_fixed/`.

---

## 9. Day-by-day plan (9 days, 1.5–3 h/day)

Drills are in `drills.md` (D1–D12). "Review" means re-doing drills from earlier modules from a
blank file, per their own schedules.

| Day | Read (30–45 m) | Exercises (45–60 m) | Drills (15–30 m) | Extra |
|---|---|---|---|---|
| 1 | §1–3.3 (threads, scope, Send/Sync) | ex01, ex02, ex03 | D1, D2 | broken b01, b02, b07; Review: M08 drills (Rc/RefCell) |
| 2 | §3.4–3.6 (Mutex, poisoning, RwLock) | ex04, ex14 | D3, D1 | broken b03, b04, b05, b06; Review: M07 drills |
| 3 | §3.7–3.9 (Condvar, channels, Barrier) | ex05, ex06, ex07 | D4, D5, D2 | Review: M06 drills |
| 4 | §3.10 first half (atomics, CAS) + *Atomics and Locks* ch. 2 | ex08, ex10 | D6, D3 | Project milestone 1 |
| 5 | §3.10 memory ordering + *Atomics and Locks* ch. 3 | ex11, ex19 | D7, D8, D4 | Re-read the three ordering examples until you can draw the diagrams from memory |
| 6 | §3.12–3.14 (deadlock, races, false sharing) | ex09, ex17, ex12 | D9, D6, D1 | Project milestone 2; Review: M05 drills |
| 7 | §3.11, §3.16 + Book ch. 21 | ex13, ex15 | D10, D7, D2 | Project milestone 3 |
| 8 | §4 Under the hood; skim `library/std/src/sys/sync/mutex/futex.rs` | ex16, ex18 | D11, D9, D3 | Project milestone 4 |
| 9 | §3.15, §5–7; self-check questions | redo any ★★★ exercise from a blank file | D12, D8, D10 | Project milestone 5 + stretch; Review: M02 drills |

Spaced repetition for this module's drills: each drill on day 1, 3, 7 and 14 after you first do
it (the table above schedules the in-module repetitions; continue the day 14 ones during
Module 10).

---

## 10. Self-check questions

1. State the precise definition of `Sync` in terms of `Send`.
   <details><summary>Answer</summary>

   `T: Sync` if and only if `&T: Send`: a shared reference to `T` can be sent to (and used
   from) another thread. Equivalently, it's safe for several threads to hold `&T` at once.
   </details>

2. Why is `Rc<T>` `!Send` even though moving a single value to another thread transfers
   ownership?
   <details><summary>Answer</summary>

   Other clones of the same `Rc` stay on the original thread and share the same non-atomic
   strong count. Two threads cloning/dropping their clones would race on that counter (a data
   race), leading to a lost update: double free or leak. `Arc` uses atomic increments instead.
   </details>

3. Why is `Mutex<T>: Sync` only requiring `T: Send`, while `RwLock<T>: Sync` requires
   `T: Send + Sync`?
   <details><summary>Answer</summary>

   A mutex lets exactly one thread access the `T` at a time, which is like moving it between
   threads, so `Send` suffices (that's why `Mutex<Cell<i32>>` is `Sync`). An `RwLock` lets
   multiple readers hold `&T` concurrently, which is exactly what `Sync` is about.
   </details>

4. What does `thread::scope` guarantee that makes borrowing local variables from spawned
   threads safe?
   <details><summary>Answer</summary>

   All threads spawned in the scope are joined before `scope` returns, so no thread can outlive
   the borrowed data. The `'scope` lifetime ties the spawned closures to that guarantee.
   </details>

5. Why must you call `Condvar::wait` in a loop?
   <details><summary>Answer</summary>

   Spurious wakeups (wait can return without a notify) and stolen wakeups (another thread may
   change the state between the notify and our re-acquiring the lock). The condition must be
   re-checked under the lock every time. `wait_while` does it for you.
   </details>

6. A producer writes `DATA` with `Relaxed` and then sets `READY` with `Relaxed`. The consumer
   spins on `READY.load(Acquire)` and then reads `DATA`. Is it correct?
   <details><summary>Answer</summary>

   No. Acquire synchronizes only with a Release (or stronger) store. With a Relaxed store on
   `READY` there is no happens-before edge, so the consumer may see `READY == true` and stale
   `DATA`. The store must be `Release`. (It may still appear to work on x86 because of TSO.)
   </details>

7. Why is the spinlock's unlock a `Release` store and the lock an `Acquire` swap?
   <details><summary>Answer</summary>

   So that everything the previous holder did inside the critical section happens-before
   everything the next holder does. Without it the flag provides mutual exclusion but the
   protected data may be read stale or have its writes reordered out of the critical section.
   </details>

8. Give an example where Release/Acquire is not enough and SeqCst is needed.
   <details><summary>Answer</summary>

   Store buffering (Dekker): T1 `A.store(true); if !B.load() {enter}`, T2 `B.store(true); if
   !A.load() {enter}`. With Acquire/Release both threads may enter, because each load may be
   satisfied before the other thread's store is visible. SeqCst puts all four operations into
   a single total order, so at most one enters.
   </details>

9. What's the difference between a data race and a race condition? Which does safe Rust
   prevent?
   <details><summary>Answer</summary>

   A data race is unsynchronized concurrent access to the same memory with at least one
   non-atomic write: undefined behavior. A race condition is any timing-dependent logic bug
   (e.g. check-then-act across two lock acquisitions). Safe Rust prevents data races entirely;
   race conditions and deadlocks remain your responsibility.
   </details>

10. How does a global lock order prevent deadlock? Apply it to dining philosophers.
    <details><summary>Answer</summary>

    Deadlock requires a cycle in the waits-for graph. If every thread acquires locks in
    increasing order of some global key, a thread holding lock k only waits for locks greater
    than k, so a cycle is impossible. Philosophers each pick up the lower-numbered fork first;
    the last philosopher therefore picks fork 0 before fork n-1, breaking the cycle.
    </details>

11. What is false sharing and how do you fix it?
    <details><summary>Answer</summary>

    Independent variables written by different cores sit in the same cache line, so each write
    invalidates the line in the other cores' caches and the line ping-pongs. Fix by aligning
    and padding each hot variable to its own line (`#[repr(align(128))]`, `CachePadded`), or by
    restructuring into per-thread accumulators.
    </details>

12. Explain the ABA problem in one paragraph.
    <details><summary>Answer</summary>

    A CAS checks only that a location still holds the value read earlier. If the value changed
    from A to B and back to A in between (e.g. a node popped, freed, reallocated at the same
    address and pushed again), the CAS succeeds even though the structure changed, so the
    operation uses stale assumptions (like a stale `next` pointer). Fixes: version-tagged
    pointers, hazard pointers, epoch-based reclamation.
    </details>

13. In the thread pool, why is `let job = rx.lock().unwrap().recv();` correct while
    `while let Ok(job) = rx.lock().unwrap().recv() { job() }` is a performance bug?
    <details><summary>Answer</summary>

    In a `let` statement the temporary guard is dropped at the end of the statement, so the lock
    is released before the job runs. In `while let`, temporaries in the scrutinee live until the
    end of the loop body, so the job runs while holding the lock and the pool serializes.
    </details>

14. Why is `MutexGuard` `!Send`, and what does that imply for async code?
    <details><summary>Answer</summary>

    Some platforms require a mutex to be unlocked by the thread that locked it, and the guard's
    `Drop` unlocks. So the guard can't move threads. In async code on a multithreaded runtime,
    holding a std guard across `.await` makes the future `!Send` (the task may resume on another
    thread); release it before awaiting, or use an async-aware lock (module 10).
    </details>

15. What does `thread::park` do if `unpark` was called before it?
    <details><summary>Answer</summary>

    It returns immediately, consuming the unpark token. Tokens don't accumulate (at most one).
    And `park` may also return spuriously, so it's always used in a loop around a condition.
    </details>

---

## 11. Further reading

- *The Rust Programming Language*, ch. 16 "Fearless Concurrency" and ch. 21 "Final Project:
  Building a Multithreaded Web Server" (the thread pool).
- Mara Bos, *Rust Atomics and Locks* (O'Reilly, 2023), especially ch. 1 (basics, scoped threads,
  parking), 2 (atomics), 3 (memory ordering), 4 (spinlock), 5 (channels), 9 (building locks).
- std docs: `std::thread`, `std::sync` (Mutex, RwLock, Condvar, Barrier, mpsc, OnceLock,
  LazyLock), and the module-level docs of `std::sync::atomic` (memory model overview).
- *The Rustonomicon*: "Send and Sync" and "Atomics" chapters.
- Jon Gjengset, *Rust for Rustaceans*, ch. 10 "Concurrency (and Parallelism)".
- Jon Gjengset, *Crust of Rust* videos: "Atomics and Memory Ordering", "Channels".
- cppreference: `std::memory_order` (the C++20 model Rust follows; the most precise reference).
- The `rayon` and `crossbeam` crate documentation; the `loom` crate docs for model-checking
  concurrent code.
- Next: Module 10 builds async Rust on top of everything here (`Send` futures, wakers,
  `Arc<Mutex>` in tasks); Module 11 builds `Arc`, `Mutex` and channels with `unsafe`.
