# 19 — Concurrency patterns: ownership, messages and locks

Threads are easy to start and hard to get right. Rust removes data races at compile time, but it does not remove deadlocks, contention, unbounded queues or tangled designs. Read this after [project 19 (chatd)](../projects/19-chatd.md) when you want to choose between shared state and message passing. Revisit it with [project 20 (lockfree)](../projects/20-lockfree.md) and [project 21 (mapreduce)](../projects/21-mapreduce.md), and after module 09 (concurrency).

## The problem

Four threads need to update one piece of state: a bank of accounts, a room list, a counter. In most languages you add a lock "somewhere" and hope. The pain shows up later as a lock held too long, two locks taken in opposite orders, a queue that grows until memory runs out, or a shutdown that hangs forever.

```text
thread A: lock(accounts); lock(audit);     // A holds accounts, wants audit
thread B: lock(audit);    lock(accounts);  // B holds audit, wants accounts  -> deadlock
```

Rust gives you three structural tools: **ownership transfer** (move data through a channel), **exclusive sharing** (`Arc<Mutex<T>>`) and **borrowed fork/join** (`thread::scope`). Each pattern below picks one and states its rule out loud.

## The tempting-but-wrong version

A learner from Java or Go reaches for "one global mutable thing plus locks everywhere", and for `static mut` when the compiler objects to sharing. In Rust the first attempt at sharing a plain `Vec` across threads does not compile:

```rust,compile_fail,E0373
use std::thread;

fn main() {
    let mut log = Vec::new();
    let h = thread::spawn(|| {
        log.push("from thread"); // borrows `log`, but the thread may outlive main's frame
    });
    h.join().unwrap();
}
```

`thread::spawn` requires `'static`, and a closure that borrows a local is not. The fix people reach for is wrapping everything in `Arc<Mutex<_>>`, which compiles but invites the second mistake: a lock held across slow work and a lock order nobody wrote down. Concretely, doing the expensive computation while holding the guard (`let mut g = total.lock().unwrap(); let v = expensive(); *g += v;`) is correct but serial: compute first, lock only to publish.

## The idiomatic Rust version

### 1. Actor-style owner thread: one thread owns the state, others send commands

The state is a plain struct with no locks at all. Callers send a **command enum** that carries a reply channel when they need an answer. Invalid interleavings cannot exist because only one thread ever touches the data.

```rust
use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

enum Cmd {
    Deposit { who: String, amount: u64 },
    Balance { who: String, reply: Sender<u64> }, // reply channel travels inside the command
    Shutdown,
}

struct Bank { handle: Sender<Cmd>, join: Option<JoinHandle<()>> }

impl Bank {
    fn start() -> Bank {
        let (tx, rx) = mpsc::channel::<Cmd>();
        let join = thread::spawn(move || {
            let mut accounts: HashMap<String, u64> = HashMap::new(); // owned: no Mutex
            for cmd in rx {
                match cmd {
                    Cmd::Deposit { who, amount } => *accounts.entry(who).or_default() += amount,
                    Cmd::Balance { who, reply } => {
                        let _ = reply.send(accounts.get(&who).copied().unwrap_or(0));
                    }
                    Cmd::Shutdown => break,
                }
            }
        });
        Bank { handle: tx, join: Some(join) }
    }
    fn deposit(&self, who: &str, amount: u64) {
        self.handle.send(Cmd::Deposit { who: who.into(), amount }).unwrap();
    }
    fn balance(&self, who: &str) -> u64 {
        let (rtx, rrx) = mpsc::channel();
        self.handle.send(Cmd::Balance { who: who.into(), reply: rtx }).unwrap();
        rrx.recv().unwrap() // blocks until the owner answers
    }
}

impl Drop for Bank {
    fn drop(&mut self) {
        let _ = self.handle.send(Cmd::Shutdown);
        if let Some(j) = self.join.take() { j.join().unwrap(); } // RAII shutdown
    }
}

fn main() {
    let bank = Bank::start();
    bank.deposit("ann", 5);
    bank.deposit("ann", 7);
    println!("ann = {}", bank.balance("ann"));
    assert_eq!(bank.balance("bob"), 0);
}
```

Messages on one channel arrive in order, so `deposit` then `balance` from the same caller is sequentially consistent. Two callers get a total order for free (the channel's order).

### 2. Worker pool: N threads, one shared queue

`mpsc::Receiver` is not `Clone`, so share it behind a `Mutex`. The lock is held only for `recv`, never while running the job. Dropping the sender is the shutdown signal.

```rust
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

type Job = Box<dyn FnOnce() -> u64 + Send>;

fn main() {
    let (jobs_tx, jobs_rx) = mpsc::channel::<Job>();
    let (res_tx, res_rx) = mpsc::channel::<u64>();
    let jobs_rx = Arc::new(Mutex::new(jobs_rx));

    let workers: Vec<_> = (0..3).map(|_| {
        let rx = Arc::clone(&jobs_rx);
        let out = res_tx.clone();
        thread::spawn(move || loop {
            let job = rx.lock().unwrap().recv(); // guard dropped at the end of this statement
            match job {
                Ok(job) => out.send(job()).unwrap(),
                Err(_) => break, // all senders dropped: drain finished
            }
        })
    }).collect();
    drop(res_tx); // keep only the workers' clones

    for n in 1..=5u64 {
        jobs_tx.send(Box::new(move || n * n)).unwrap();
    }
    drop(jobs_tx); // closing the queue = "no more work"

    let mut results: Vec<u64> = res_rx.iter().collect();
    results.sort();
    for w in workers { w.join().unwrap(); }
    println!("{results:?}");
    assert_eq!(results, [1, 4, 9, 16, 25]);
}
```

Note `let job = rx.lock().unwrap().recv();` ends the temporary guard at the semicolon. Writing `while let Ok(job) = rx.lock().unwrap().recv() { job() }` keeps the guard alive for the whole loop body and serializes the pool (see the lock-scope pitfall below).

### 3. Pipeline with bounded channels: backpressure for free

`sync_channel(n)` blocks the producer when the consumer is `n` items behind. Memory use is bounded by construction.

```rust
use std::sync::mpsc::sync_channel;
use std::thread;

fn main() {
    let (a_tx, a_rx) = sync_channel::<u32>(2); // stage 1 -> stage 2
    let (b_tx, b_rx) = sync_channel::<String>(2); // stage 2 -> stage 3

    let produce = thread::spawn(move || {
        for i in 0..6 { a_tx.send(i).unwrap(); } // blocks if stage 2 is slow
    });
    let transform = thread::spawn(move || {
        for n in a_rx { b_tx.send(format!("<{}>", n * 10)).unwrap(); }
        // a_rx exhausted -> loop ends -> b_tx dropped -> stage 3 ends
    });
    let collected: Vec<String> = b_rx.iter().collect();
    produce.join().unwrap();
    transform.join().unwrap();
    println!("{collected:?}");
    assert_eq!(collected.len(), 6);
}
```

Shutdown cascades by dropping: each stage ends when its input closes, which closes its output. No sentinel values, no flags.

### 4. Scoped fork/join: borrow instead of `Arc`

`thread::scope` guarantees that every spawned thread is joined before the scope returns, so threads may borrow locals. Splitting a slice with `chunks_mut` hands each thread a disjoint `&mut`, so no lock is needed.

```rust
use std::thread;

fn main() {
    let mut data: Vec<u64> = (1..=1_000).collect();
    let words = ["a", "bb", "ccc"]; // plain borrow, no Arc, no clone
    let sums: Vec<u64> = thread::scope(|s| {
        let hs: Vec<_> = data
            .chunks_mut(250)
            .map(|chunk| {
                s.spawn(|| {
                    for x in chunk.iter_mut() { *x *= 2; }
                    chunk.iter().sum::<u64>() + words.len() as u64
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("{sums:?}");
    assert_eq!(sums.iter().sum::<u64>(), 2 * 500_500 + 12);
}
```

### 5. Lock granularity, measured

The same job (4 threads, 2,000,000 increments each into a counter table) done four ways. Run it with `rustc --edition 2024 -O`.

```rust
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

const THREADS: usize = 4;
const N: u64 = 2_000_000;

fn timed(label: &str, f: impl FnOnce() -> u64) {
    let t = Instant::now();
    let r = f();
    println!("{label:<28} total={r} in {:?}", t.elapsed());
    assert_eq!(r, THREADS as u64 * N);
}

fn main() {
    // A: one coarse lock, taken per increment
    timed("global Mutex per increment", || {
        let m = Arc::new(Mutex::new(0u64));
        let hs: Vec<_> = (0..THREADS).map(|_| { let m = m.clone();
            thread::spawn(move || for _ in 0..N { *m.lock().unwrap() += 1; }) }).collect();
        for h in hs { h.join().unwrap(); }
        *m.lock().unwrap()
    });
    // B: lock-free atomic (still one contended cache line)
    timed("shared AtomicU64", || {
        let a = Arc::new(AtomicU64::new(0));
        let hs: Vec<_> = (0..THREADS).map(|_| { let a = a.clone();
            thread::spawn(move || for _ in 0..N { a.fetch_add(1, Ordering::Relaxed); }) }).collect();
        for h in hs { h.join().unwrap(); }
        a.load(Ordering::Relaxed)
    });
    // C: lock once per batch of 1000
    timed("Mutex per batch of 1000", || {
        let m = Arc::new(Mutex::new(0u64));
        let hs: Vec<_> = (0..THREADS).map(|_| { let m = m.clone();
            thread::spawn(move || for _ in 0..N / 1000 { *m.lock().unwrap() += 1000; }) }).collect();
        for h in hs { h.join().unwrap(); }
        *m.lock().unwrap()
    });
    // D: no sharing; each thread owns its count, results merged at join
    timed("thread-local + merge (scope)", || {
        thread::scope(|s| {
            let hs: Vec<_> = (0..THREADS).map(|_| s.spawn(|| {
                let mut local = 0u64;
                for _ in 0..N { local = std::hint::black_box(local + 1); }
                local
            })).collect();
            hs.into_iter().map(|h| h.join().unwrap()).sum()
        })
    });
}
```

Typical results from one run on an Apple-silicon laptop, built with `rustc -O` (debug builds look different; yours will differ; the ordering is what matters):

```text
global Mutex per increment   total=8000000 in ~115-135ms
shared AtomicU64             total=8000000 in ~110-115ms
Mutex per batch of 1000      total=8000000 in ~0.15ms
thread-local + merge (scope) total=8000000 in ~0.7ms (includes the black_box in its loop)
```

Atomics were no faster than the mutex here because all four threads fight over one cache line either way. The lesson is not "atomics beat mutexes". It is that **contention on shared memory dominates**, so reduce how often threads touch shared state. Batch, shard or merge at the end.

### 6. Lock-ordering discipline

If two locks can ever be held together, define a global order and always take them in that order. For a transfer between two accounts the natural order is the account id.

```rust
use std::sync::Mutex;

struct Account { id: u32, balance: Mutex<i64> }

fn transfer(a: &Account, b: &Account, amount: i64) {
    // Always lock the lower id first, regardless of the transfer direction.
    let (first, second) = if a.id < b.id { (a, b) } else { (b, a) };
    let mut g1 = first.balance.lock().unwrap();
    let mut g2 = second.balance.lock().unwrap();
    let (from, to) = if a.id < b.id { (&mut *g1, &mut *g2) } else { (&mut *g2, &mut *g1) };
    *from -= amount;
    *to += amount;
}

fn main() {
    let x = Account { id: 1, balance: Mutex::new(100) };
    let y = Account { id: 2, balance: Mutex::new(100) };
    std::thread::scope(|s| {
        s.spawn(|| for _ in 0..1000 { transfer(&x, &y, 1); });
        s.spawn(|| for _ in 0..1000 { transfer(&y, &x, 1); }); // opposite direction, same lock order
    });
    println!("{} {}", x.balance.lock().unwrap(), y.balance.lock().unwrap());
    assert_eq!(*x.balance.lock().unwrap() + *y.balance.lock().unwrap(), 200);
}
```

Without the ordering line, those two threads can deadlock. Write the order in a comment next to the lock fields; tests rarely catch a deadlock that needs unlucky timing.

## Why this works in Rust

- **`Send` and `Sync` are checked automatically.** A `Receiver<T>` is `Send` but not `Sync`, which is exactly why the pool wraps it in a `Mutex`. `Rc` is neither, so you cannot accidentally send it.
- **Moving into a channel transfers ownership.** After `send(value)` the sender cannot touch `value`, so message passing cannot race by construction.
- **`MutexGuard` is RAII.** The lock is released when the guard drops. You cannot forget to unlock, but you can hold it too long. The data lives inside the `Mutex`, so you cannot read it without locking.
- **Scoped threads encode "joined before return" in the lifetime of `scope`,** which is what allows non-`'static` borrows and `chunks_mut` splitting.
- **Dropping is the signal.** Channel closure (all senders dropped) is observable and cannot be forgotten the way a "done" flag can.
- **Poisoning.** If a thread panics while holding a `Mutex`, later `lock()` returns `Err(PoisonError)`. `unwrap()` propagates the panic; `into_inner()` on the error recovers the data when that is safe.

## Variants and trade-offs

| Need | Pattern | Cost | Pitfall |
|---|---|---|---|
| One logical owner, many callers | Actor thread + command enum | channel hop per call; one thread is the bottleneck | request/reply cycles between two actors deadlock |
| Many independent jobs | Worker pool over a shared queue | queue lock per job | holding the receiver lock while running the job |
| Stages with different speeds | Pipeline of `sync_channel` | bounded memory, one thread per stage | stage that never drops its sender hangs shutdown |
| Data-parallel loop over borrowed data | `thread::scope` + `chunks_mut` | thread spawn per call | chunk sizes unbalanced; spawn cost > work |
| Read-mostly shared config | `Arc<RwLock<T>>` or swap an `Arc<T>` | reader/writer lock | writer starvation, reader holding guard too long |
| One counter or flag | Atomic | no lock | ordering reasoning (see project 20) |
| Many tasks sharing complex state | `Arc<Mutex<State>>`, short critical sections | contention | lock held across blocking I/O |

Unbounded `mpsc::channel` is fine for low-rate control messages. For data streams, prefer `sync_channel` so a slow consumer slows the producer instead of exhausting memory. `sync_channel(0)` is a rendezvous channel.

**When NOT to use these patterns:**
- Do not spawn threads for work that takes microseconds; run it inline or batch it.
- Do not use an actor when a single `Mutex<u64>` is enough; the actor adds a thread, a channel and a shutdown protocol.
- Do not mix both models on the same data. Pick one owner of the truth.
- Do not reach for lock-free code ([project 20](../projects/20-lockfree.md)) in application code; use it to understand what `std::sync` does.

## Seen in the standard library

- `std::sync::mpsc::{channel, sync_channel}`: message passing; `recv` returning `Err` once every sender is dropped is documented behavior.
- `std::thread::scope`: fork/join with borrowed data (stable since 1.63).
- `std::sync::{Mutex, RwLock, Condvar, Barrier, Once, OnceLock}`: shared state and one-time init.
- `std::sync::atomic::*`: atomics, with `Ordering` made explicit.
- `Mutex::lock` returns `LockResult<MutexGuard<T>>`; `PoisonError::into_inner` gets the guard back.
- `std::thread::JoinHandle::join` returns `Err` with the panic payload when the thread panicked.

```rust
use std::sync::{Arc, Mutex};
use std::thread;

fn main() {
    let m = Arc::new(Mutex::new(1));
    let m2 = Arc::clone(&m);
    let _ = thread::spawn(move || { let _g = m2.lock().unwrap(); panic!("boom"); }).join();
    assert!(m.is_poisoned());
    let v = *m.lock().unwrap_or_else(|e| e.into_inner()); // recover deliberately
    println!("recovered {v}");
}
```

## Apply it

1. **Chat server state** ([project 19](../projects/19-chatd.md)). v1 shares `Arc<Mutex<Rooms>>`. Move the room table into an owner thread with a `Cmd` enum (`Join`, `Say`, `Leave`) and no locks. Self-check: where did the lock-order question go, and what new failure appears if a client thread blocks on a reply while the owner is blocked sending to that client?
2. **Counters and queues** ([project 20](../projects/20-lockfree.md)). Benchmark your spinlock counter against `Mutex<u64>` and a per-thread-merge version at 1, 2, 4 and 8 threads. Self-check: at what thread count does the merge version stop being the winner, and why is it never slower than sharing?
3. **Job engine** ([project 21](../projects/21-mapreduce.md)). Build the map phase with `thread::scope` and `chunks`, then rebuild it as a worker pool with a queue. Self-check: which version needs `'static` data, and what does that cost in clones?
4. **Pipeline** ([project 21](../projects/21-mapreduce.md), pipeline milestone). Replace every unbounded channel with `sync_channel(k)` and test with a deliberately slow last stage. Self-check: what is the maximum number of items in flight, as a function of `k` and the number of stages?

## Checklist

- Is there exactly one owner of each piece of mutable state, and is it obvious who?
- Is every lock held only for the shortest critical section, with no I/O, no `join` and no `recv` inside?
- If two locks can be held together, is the order written down and enforced in one function?
- Does every channel have a bound, or a comment explaining why it need not?
- Does shutdown happen by dropping senders or `Drop`, and does every thread get joined?
- Would `thread::scope` remove an `Arc` and a clone?
- Does a panicking thread leave poisoned state that the rest of the program handles on purpose?
- Did I measure before choosing atomics or sharding?
