# Module 10 Project — `minirt`: a std-only async runtime, and a job pipeline on top of it

You will build a small but real async runtime from scratch, with no crates. It has an executor
with tasks and join handles, a single timer thread that serves thousands of timers, `sleep`,
`timeout`, `join`/`select`, an async channel, and `spawn_blocking`. Then you'll write an
application on it: a rate-limited job pipeline with retries, timeouts and graceful shutdown.
When you're done, you'll have written a working version of every tokio feature you use daily,
and you'll know what each one costs.

Create it outside the curriculum workspace: `cargo new --lib minirt` (plus a `src/bin/pipeline.rs`).
Estimated effort: 8–14 hours across the module (milestones are mapped to days in README §9).

---

## Requirements

### Runtime (`minirt` library)

1. **Executor**
   - `Runtime::new()`, `rt.block_on(fut) -> T`: runs `fut` as the main task and drives every
     spawned task until `fut` completes.
   - `minirt::spawn(fut) -> JoinHandle<T>` callable from *inside* any task, with no runtime handle
     passed around. Use a thread-local "current runtime" set by `block_on`.
   - `JoinHandle<T>: Future<Output = Result<T, JoinError>>`. `JoinError::Panicked` if the task
     panicked (catch it at the poll boundary: `catch_unwind` around `poll`), `JoinError::Aborted`
     if aborted.
   - `JoinHandle::abort()`: the task's future is dropped the next time the executor sees it
     (cancellation by drop). Dropping a `JoinHandle` **detaches** (the task keeps running).
   - No busy polling: when no task is runnable, the executor thread sleeps until a waker fires.
   - A task woken several times before it runs is polled **once** (dedupe with a per-task
     `AtomicBool scheduled` flag or a state machine).
2. **Timers**
   - One background timer thread owning a `BinaryHeap<Reverse<(Instant, u64 /*id*/)>>` plus
     wakers; it waits with `Condvar::wait_timeout` until the earliest deadline (or a new, earlier
     timer is registered).
   - `minirt::time::sleep(Duration)` and `sleep_until(Instant)`. Dropping a pending `Sleep`
     unregisters it (or at least makes its entry a no-op).
   - `minirt::time::timeout(Duration, fut) -> Result<T, Elapsed>`, which drops `fut` on expiry.
3. **Combinators** (functions or macros, your choice): `join2`, `join_all`, `select2` (returns the
   loser), and `yield_now`.
4. **Channels** (`minirt::sync`)
   - `mpsc::channel::<T>(capacity)`: bounded and multi-producer. `send(v).await` waits while full,
     `recv().await -> Option<T>` returns `None` once all senders are dropped and the buffer is
     drained. Both directions use wakers (blocked senders are woken when space frees up).
   - `oneshot::channel::<T>()`.
   - Document which operations are cancel-safe, and test that claim.
5. **Blocking:** `minirt::spawn_blocking(f) -> JoinHandle<T>` backed by a small thread pool
   (fixed size, e.g. 4 threads, with a job queue). Not a thread per call.
6. **Quality bar:** std only; clippy clean with `-D warnings`; `#![deny(unsafe_code)]` (wakers via
   `std::task::Wake`); every public item documented, including cancel safety where relevant.

### Application (`src/bin/pipeline.rs`)

A simulated job pipeline (no real network: "I/O" is `sleep` with a pseudo-random duration from
a seeded xorshift so runs are reproducible):

```text
 generator ──mpsc(16)──► N workers ──mpsc(16)──► aggregator ──► final report
     │                     │ each job: timeout(200ms, fake_io(job))
     │                     │ retry up to 3x with exponential backoff (sleep 10, 20, 40 ms)
     │                     │ at most K concurrent jobs in flight (semaphore you write)
     └── stops after M jobs or on shutdown signal (oneshot from main after T seconds)
```

- CLI args (parse `std::env::args` by hand): `--jobs M --workers N --concurrency K --seed S
  --deadline-ms T`.
- Report: jobs succeeded, failed after retries, timed out, average and p99 latency (compute
  from collected `Duration`s), and total wall time.
- Graceful shutdown: on the deadline, the generator stops, in-flight jobs finish or time out, the
  aggregator prints a partial report, and `block_on` returns. No task may be left running (check:
  the runtime reports 0 live tasks at exit).
- One "CPU-heavy" job type (say, hashing 1 MiB) that must go through `spawn_blocking`, with a
  comment explaining why.

---

## Milestones

| # | Goal | Done when |
|---|---|---|
| M1 | `block_on` + thread-local `spawn` + `JoinHandle` (no panics, no abort yet) | `block_on(async { spawn(async { 1 }).await.unwrap() + 1 }) == 2`; tasks that yield interleave FIFO; a task woken from another thread runs; CPU stays ~0% while waiting |
| M2 | Timer thread + `sleep` + `timeout` + `join2`/`select2`/`yield_now` | 1,000 concurrent `sleep(50ms)` tasks finish in < 150 ms using exactly one timer thread; `timeout` drops the inner future (tested with a `Drop` guard) |
| M3 | Bounded `mpsc` + `oneshot` with backpressure | a producer blocked on a full channel resumes when the consumer reads; `recv` returns `None` after the last sender drops; cancelling `recv` inside `select2` loses no message |
| M4 | Panics, `abort`, dedup of wake-ups, `spawn_blocking` pool | a panicking task yields `Err(JoinError::Panicked)` and the runtime keeps going; an aborted task's `Drop` guards run; waking a task 100 times before it runs polls it once |
| M5 | The pipeline binary + report + graceful shutdown | `cargo run --release --bin pipeline -- --jobs 500 --workers 8 --concurrency 32 --seed 7 --deadline-ms 3000` prints a deterministic success/failure count for a given seed and exits cleanly |

---

## Acceptance criteria

- `cargo test` passes, with at least 25 tests covering: wake-up correctness (no lost wake-ups
  under a stress test of 10,000 cross-thread wakes), timer ordering (timers registered out of
  order fire in deadline order), cancellation (`timeout`, `select2`, `abort` all run destructors),
  channel close semantics, backpressure, panic isolation, and `spawn_blocking`.
- `cargo clippy --all-targets -- -D warnings` is clean, and there's no `unsafe` anywhere.
- No busy waiting: an idle runtime (one task sleeping 2 s) uses ~0% CPU (check with `top`/Activity
  Monitor or by counting polls).
- Each public async fn's docs say whether it is cancel-safe.
- `README.md` in your project explains the architecture with an ASCII diagram (executor, run
  queue, timer thread, blocking pool, how a waker gets from a timer back into the run queue) and
  lists three design trade-offs you made.

---

## Stretch goals

1. **Multi-threaded executor:** N worker threads sharing a `Mutex<VecDeque>` injection queue, then
   per-worker queues with work stealing. Make `spawn` require `Send` only on this runtime. Measure
   throughput for 100,000 tiny tasks against the single-threaded version.
2. **Real I/O reactor (std only):** put `std::net::TcpListener`/`TcpStream` in non-blocking mode
   and write a reactor thread that retries pending operations on a short interval (a "poor man's
   epoll"). Build an async echo server on it, and explain in the README why real runtimes use
   epoll/kqueue instead. (Extra-hard: call `kqueue`/`epoll` via `libc` FFI after Module 11.)
3. **`select!`-style macro** with `macro_rules!` for N branches, with random start for fairness and a
   `biased;` mode (Module 12 preview).
4. **Task-local storage and tracing:** a `task_id()` function, and a per-task poll counter and
   cumulative poll time, printed as a "mini tokio-console" table at shutdown. Flag tasks whose
   single poll exceeded 1 ms ("blocking detected").
5. **`Stream` support:** `mpsc::Receiver` implements your `Stream` trait; add `StreamExt::buffer_unordered(n)`
   and use it in the pipeline instead of a fixed worker pool.
6. **Allocation profile:** count allocations per spawned task with a counting global allocator
   (Module 13 preview) and get it down to one allocation per task (task + future in a single `Arc`).
