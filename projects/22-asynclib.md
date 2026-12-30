# Project 22 — `asynclib`: an async toolbox on an executor you wrote yourself

You build the machinery that `async`/`.await` normally hides: a small executor, a timer thread, `yield_now`,
`sleep`, `join`, `select`, `timeout`, an async channel and a semaphore, all on top of `Future::poll`,
`Waker` and `Pin`, with `std` only. Every one of these is a *state machine you write by hand first*, so you
meet the `poll` contract directly, not through a library's abstraction. It is also the cleanest place to
see **cancellation is just `Drop`**, and why that is both elegant and dangerous.

**Difficulty:** ★★★★☆  **Estimated time:** 18–26 hours
**Prerequisites:** [Module 08 (smart pointers, interior mutability)](../modules/08-smart-pointers-interior-mutability/README.md),
[Module 09 (concurrency)](../modules/09-concurrency/README.md), [Module 10 (async)](../modules/10-async/README.md)
(you may reuse your Module 10 executor as milestone M1), and [Module 07 (lifetimes)](../modules/07-lifetimes/README.md).

---

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| The `Future::poll` contract | Every combinator must return `Pending` only after registering a waker, and must never be polled after `Ready` | What exactly may a future assume about *who* polls it and *when*? What happens if it returns `Pending` and never arranges a wake? |
| `Waker`: clone / `wake` / `wake_by_ref` / `will_wake` | Timer heap, channel and semaphore store wakers and must refresh them when the task moves to a different waker | Why is the waker passed on *every* poll rather than once? When is skipping the re-store a bug? |
| `Pin<&mut Self>`, `Pin::new` vs `pin!` vs `Box::pin` | `join2`/`select2` hold children inline; polling them needs pinning | Why can `Pin::new(&mut fut)` fail to compile for an `async` block but work for your hand-written `Sleep`? What does `Unpin` promise? |
| Hand-written state machines | Each milestone first as `enum State { .. }` + `poll`, never `async fn` first | What does the compiler generate for `async fn`, and what is stored across an `.await`? |
| Cancel safety | `select2` and `timeout` drop the loser mid-flight; channel/semaphore must not lose messages or permits | Which of your futures are cancel-safe, and what is the exact invariant `Drop` restores? |
| `Drop` as cancellation hook | Deregister a timer entry / a waiter slot when the future is dropped | Why is there no `cancel()` method on a future? What runs when you drop a half-polled `async` block? |
| `Send` futures | Executor with worker threads needs `Future + Send` | Which value kept alive across an `.await` makes a future `!Send`, and how do you find it? |
| Future size | `size_of_val` on your futures vs `async fn` | Why is an `async fn` future as big as its largest live-across-await set? |
| `Mutex` + lost wakeups | Check-then-register races in channel/semaphore | Why must "check condition" and "store waker" happen under the same lock? |

## Ground rules

* **std only.** No `futures`, `tokio`, `pin-project`, `crossbeam`, `parking_lot`, `futures-task`. If a stretch goal says otherwise it says so.
* **No `unsafe` at all in v1.** `Pin` projection by hand is possible without `unsafe` if you make your
  combinators hold `Pin<Box<dyn Future>>` or require `Unpin` children. The decision and its cost go in DESIGN.md.
  A stretch goal removes the `Box`.
* **No `unwrap()`/`expect()` in library code** except on `Mutex::lock()` where you document the poisoning policy once (a `fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T>` helper) and use it everywhere.
* **Hand-write state machines first.** Until a milestone's hand-written version passes its tests you may not use `async fn`/`async {}` *in the library*. Tests and examples may use them freely.
* **Never call `wake()` while holding a lock** you also take in `poll`. Collect wakers, drop the guard, then wake. Put a comment at each place you do this.
* **No `clone()` on a `Waker` without a comment** saying what stores it and who removes it.
* **No `thread::sleep` in library code** except inside the timer thread's park/wait logic (use `Condvar::wait_timeout` or `thread::park_timeout`).
* `#![forbid(unsafe_code)]` at the crate root.

**Forbidden shortcuts (and why):**

| Shortcut | Why it is off limits |
|---|---|
| `std::future::poll_fn` / `std::future::ready` / `pending` in the library | They hide the `poll` body you must write. Allowed in tests. |
| `std::task::ready!` in M2–M3 | You must write the `match Poll::Ready(v) => .., Pending => return Pending` once, by hand, to see the early return. Allowed afterwards. |
| `std::sync::mpsc` as the executor run-queue *or* as the async channel | The point is to build the wake-up path. Use `Mutex<VecDeque<_>>` + `Condvar` for the executor queue. |
| `std::task::Wake` as the *first* waker you ever build | Build one waker by hand from `RawWakerVTable` first (scratch crate, see note below) so you see the four function pointers and the clone/drop refcount discipline `Arc` normally does for you; only then use `Wake` in the library. |
| Spawning one OS thread per `sleep` | It makes timers trivially correct and teaches nothing. One timer thread, one heap. |

> The `RawWaker` constructor `Waker::from_raw` is `unsafe`, which conflicts with `forbid(unsafe_code)`. Do the
> `RawWakerVTable` version in a separate scratch crate/`examples/raw_waker.rs` (without the forbid) as a one-off
> experiment, read its `# Safety` contract aloud, then use `Arc<impl Wake>` in the library.

## Concept labs (do these BEFORE the milestone that needs them)

All labs live in `labs/` as separate `*.rs` files compiled with `rustc --edition 2024 file.rs`. Write your prediction
in `labs/NOTES.md` **before** compiling.

### Lab A — `Pin::new` on an `async` block (before M1)

```rust
use std::pin::Pin;
use std::future::Future;
use std::task::{Context, Waker};

fn main() {
    let mut fut = async { 1 + 1 };
    let mut cx = Context::from_waker(Waker::noop());
    let mut pinned = Pin::new(&mut fut);
    let _ = pinned.as_mut().poll(&mut cx);
}
```

**Predict:** does it compile? If not, which error code and *which trait bound* is unsatisfied? **Run it.**
**Expected: E0277**, the async block "cannot be unpinned". Fix it **two ways** (a) `std::pin::pin!(fut)` (then `.as_mut().poll(..)` works on the result), (b) `Box::pin(fut)`.
**Explain:** `Pin::new` is only available for `P::Target: Unpin`. An `async` block may hold references into its own
fields across an `.await`, so the compiler makes it `!Unpin`; moving it after the first poll would invalidate them.
Then write `struct Ticker(u8)` (no self-references) and show `Pin::new(&mut ticker)` compiles. Why is it fine here?

### Lab B — what does a waker actually count? (before M2)

Type this from scratch: an `Arc<Counter>` where `Counter(AtomicUsize)` implements `std::task::Wake` (`fn wake(self: Arc<Self>)`
increments), turned into a `Waker` with `Waker::from(arc)`. Write `struct Twice(u8)` implementing `Future<Output = &'static str>`
that, while its counter is non-zero, decrements it, calls `cx.waker().wake_by_ref()` and returns `Pending`;
at zero returns `Ready("done")`. Drive it with `while let Poll::Pending = fut.as_mut().poll(&mut cx) {}` using `std::pin::pin!`.
Then print: pending-poll count, wake count, `waker.will_wake(&waker.clone())`, `waker.will_wake(&other_counter_waker)`,
and `Arc::strong_count(&counter)`.

**Predict** all five numbers/bools (watch the last one: when exactly is the temporary `waker.clone()` dropped?). **Run it.** (Observed: `2 2 true false 3`.) Then delete the `wake_by_ref()` line and answer: the loop above still
terminates. Why? What would a *real* executor (one that only re-polls tasks that were woken) do with this future?
**Explain:** the executor's promise is "I poll you again only after you (or someone) woke me". `will_wake` is a hint that two
wakers would wake the same task, so you can skip a clone. `strong_count` shows that a stored waker keeps the task alive.

### Lab C — the lost wakeup (before M5)

Type this deliberately buggy future (it compiles and is a miniature of a channel's `recv`):

```rust
struct Shared { done: bool, waker: Option<Waker> }
struct Flag(Arc<Mutex<Shared>>);

impl Future for Flag {
    type Output = ();
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0.lock().unwrap().done { return Poll::Ready(()); } // guard dropped at `;`
        thread::sleep(Duration::from_millis(20)); // widen the race window on purpose
        self.0.lock().unwrap().waker = Some(cx.waker().clone());
        Poll::Pending
    }
}
```

Driver: spawn a thread that sleeps 5 ms, then locks, sets `done = true`, and `take()`s and wakes the waker if present.
Main thread: poll the `Flag` once (`Pin::new(&mut fut)` is fine, `Flag` is `Unpin`) with a counting waker from Lab B,
join the setter, sleep 30 ms, and print `(first poll result, wake count, done)`.
**Predict** the triple. **Run.** (Observed on a normal machine: `(Pending, 0, true)`.) **Explain:** draw the interleaving
on paper. Then fix it by holding **one** guard across check + store, and re-run; the wake count becomes 1. State the invariant:
*the condition check and the waker registration are one atomic step with respect to the thing that sets the condition*.

### Lab D — why `Send` matters (before M6)

```rust
use std::rc::Rc;
use std::future::Future;
async fn tick() {}
fn require_send<F: Future + Send>(_f: F) {}
fn main() {
    require_send(async {
        let local = Rc::new(5);
        tick().await;
        println!("{local}");
    });
}
```

**Predict:** error code and the *one line* the compiler points at. **Run.** The headline is "future cannot be sent between
threads safely" (it carries no `E` code), and the note says the `Rc` "is used across an await". Fix it two ways:
(a) end `local`'s scope before the `.await` with a block, (b) switch to `Arc`. **Explain:** only values *live across* an
`.await` are stored in the future, so only they decide `Send`.

### Lab E — how big is a future? (before M4)

Write `async fn nothing() {}`, `async fn big() -> usize { let buf = [0u8; 1024]; nothing().await; buf.len() }`, a variant
`big_dead` where `buf` is computed in an inner block that ends *before* the await, and `async fn nested() { big().await; big().await; }`.
Print `std::mem::size_of_val(&f())` for each. **Predict** each size to within a factor of two, and whether `nested` is about
`1×` or `2×` `big`. **Run** (observed here: 1, 1026, 16, 1027; exact numbers are unspecified and may change between compiler versions, the *ratios* are the lesson).
**Explain:** the future is an enum of suspension points; its size is the largest set of locals alive across one `.await`
plus the child future in flight, not the sum.

## Requirements

**R1 `block_on`.** `fn block_on<F: Future>(f: F) -> F::Output` on the calling thread. Parks the thread when the future is `Pending`; the waker unparks it. Spurious
wakeups are fine; **missed** wakeups are not (test it by waking from another thread *before* the park).

**R2 `Executor`.** `Executor::new(workers: usize)`, `spawn<F: Future<Output = ()> + Send + 'static>(&self, f: F) -> JoinHandle<()>`
(generalize to `Output = T` in M7), `shutdown(self)`. Decide and document what `shutdown` does with tasks that are still pending: waiting for all of them (a task parked on a never-firing future then hangs `shutdown`) or dropping them. `JoinHandle<T>` should be awaitable, with output `Result<T, JoinError>` where `JoinError` means aborted or panicked; a task that panics must not kill its worker thread. Run queue is `Mutex<VecDeque<Arc<Task>>>` + `Condvar`. A task woken while queued is not queued twice (`AtomicBool`).

**R3 `yield_now()`.** Returns `Pending` exactly once, after waking itself, then `Ready(())`. Test: two tasks each looping `{ push(id); yield_now().await }` on a 1-worker executor produce exactly `a b a b a b`. The test must make both tasks runnable *before* the single worker polls either (otherwise `a` can run ahead while you are still spawning `b`): e.g. first spawn a "gate" task that blocks the worker on a `std::sync::mpsc` receive, spawn `a` and `b`, then release the gate.

**R4 `sleep(Duration)` / `sleep_until(Instant)`.** One global timer thread owning a `BinaryHeap<Reverse<(Instant, u64)>>`
(+ a side map `u64 -> Waker`). Resolution ≤ 5 ms. Re-polling with a *different* waker updates the stored one. Dropping the `Sleep` removes its entry
(expose `timer::pending() -> usize` under `#[doc(hidden)]` for tests). `pending()` counts live registrations in a process-global timer, so a before/after comparison is racy if other tests sleep in parallel: put `sleep_drop_removes_timer` in its own integration-test file (its own process) or serialize it with a static `Mutex`, otherwise the acceptance rule "identical under `--test-threads=1` and the default" breaks.

**R5 `join2(a, b)` and `join_all(Vec<F>)`.** Output is `(A::Output, B::Output)` / `Vec<F::Output>` in input order. Polling a finished child again is a *bug* — never do it. If one child panics the other is dropped without being polled again.

**R6 `select2(a, b) -> Either<A::Output, B::Output>` (both children `Unpin`, as in the layout below; a raw `async` block needs `Box::pin` or `pin!` first, and the same holds for `timeout`).** Polls `a` first on each wake (document the bias and add a `select2_fair` that alternates). The loser is **dropped** when `select2` returns (it was moved in). To keep the loser alive, the caller passes `&mut a` / `&mut b` instead: in DESIGN.md explain why that works with *no new library code* for `Unpin` futures (which impl of `Future` does it use?) and what the caller must do for an `async` block (`pin!`). `select2_ref` is then just a documented one-line wrapper.

**R7 `timeout(d, fut) -> Result<F::Output, Elapsed>`** (`F: Future + Unpin`; the return type may be your own `Timeout<F>` struct whose `Output` is the `Result`) built from `select2` + `sleep` (no new low-level code). Dropping a timed-out `fut` must run its destructors.

**R8 `mpsc::channel::<T>(cap)`** bounded. `Sender: Clone`, `Receiver`. `send(&self, T).await -> Result<(), SendError<T>>`
(returns the value back if the receiver is gone), `recv(&mut self).await -> Option<T>` (`None` after all senders drop *and* the queue is drained), `try_send`, `try_recv`.
Backpressure: `send` is `Pending` while full. **`recv` and `send` are cancel-safe**: dropping them mid-wait loses no message and leaks no slot. (For `send`, "no message lost" means: either the value was enqueued, or it never entered the channel and is dropped with the future.) A blocked `send` that was woken because a slot freed up and is then dropped before it polls must pass that wake to the next blocked sender; otherwise a slot is free while another sender sleeps forever. `cap >= 1` (decide and document what `cap == 0` does). The spec leaves the error enums to you: define `TrySendError { Full(T), Closed(T) }` and `TryRecvError { Empty, Disconnected }`.

**R9 `Semaphore::new(n)`**: `acquire(&self).await -> Permit<'_>`, permits return on drop, FIFO fairness, `close()` wakes all waiters with an error (`Acquire` resolves to `Result<Permit<'_>, Closed>`; decide and document whether a waiter that was already granted a permit before `close()` still gets it). Cancel-safe `acquire`: a waiter that was already *granted* the permit and then dropped passes it to the next waiter.

**R10 Task cancellation.** `JoinHandle::abort(&self)` flips a flag *and wakes the task* so the executor drops its future the next time it is scheduled (an idle task parked on a never-ready future would otherwise never be dropped). A test with a drop-counting guard inside the future proves its destructor runs exactly once.

**R11 Example session** (`examples/demo.rs`), output order must be deterministic. Shape: a producer task sends `0, 1, 2` at t = 10, 20, 30 ms, each send done while holding one permit of a `Semaphore::new(2)`, and would send `3` much later (e.g. t = 60 ms). The consumer uses a *generous* timeout (e.g. 100 ms) for items 0 to 2 and `timeout=5ms` only for the wait for item 3 (a 5 ms timeout on every receive would fire before `recv 0`). Schedule the producer with `sleep_until(t0 + k*10ms)`, not `k` chained `sleep(10ms)`: chained sleeps overshoot by about 1 ms each on macOS and the last lines drift past the +-5 ms budget.

```text
$ cargo run --example demo
t=  0ms producer started
t= 10ms recv 0
t= 20ms recv 1
t= 30ms recv 2
t= 35ms consumer timed out waiting for 3 (timeout=5ms)
t= 35ms permits available: 2/2
```

**R12 Instrumentation.** `Executor::stats()` returns `{ polls, wakes, spurious_polls }` where *spurious* = a poll (other than a task's first) that began without any wake recorded since the previous poll started. With the `queued` dedup flag from R2 this is expected to be **0** in a correct executor (every poll follows a wake), so also explain *why* it is 0 and what bug would make it non-zero. Report the numbers for `demo` and justify them in DESIGN.md (the initial schedule of a spawned task is a poll but not a wake).

## Milestones

| # | Milestone | Done when | Think first (in DESIGN.md) | Checkpoint question |
|---|---|---|---|---|
| M1 | `block_on` + `Executor` (R1, R2, R10 skeleton) | `yield_now`-free smoke test spawning 100 tasks passes; wake-before-park test passes | Who owns a task? What is the type of the stored future and why `Pin<Box<..>>`? What does `Wake::wake(self: Arc<Self>)` need to push into the queue? | Why can the waker be `Send + Sync` even though the future need not be `Sync`? |
| M2 | `yield_now` (R3) + Lab B | interleaving test `a b a b a b` | What state does `YieldNow` need? Can it be `Unpin`? | What would happen if `yield_now` forgot to wake itself? |
| M3 | Timer thread + `sleep` (R4) | 50 ms sleep takes 50–60 ms; 1000 concurrent sleeps use 1 extra thread; drop removes the entry | Which data structure gives O(log n) next-deadline? How does the timer thread sleep *and* get interrupted by a new earlier deadline? | When a new, earlier deadline is inserted while the timer thread waits, what must happen and why? |
| M4 | `join2`, `join_all` (R5), Lab E | order test, drop-after-panic test, sizes printed in DESIGN.md | How do you represent "child finished, output stored, don't poll again" without `unsafe`? | Why does `join_all` over `Vec<F>` need `F: Unpin` *or* boxing? |
| M5 | Lab C, then `mpsc` (R8) | 10k messages through cap-4 channel from 8 senders in order per sender; cancel test | What is behind the lock? Where is the waker stored — one slot or a list? Who wakes whom on `send`, on `recv`, on `Sender::drop`, on `Receiver::drop`? | Draw the lost-wakeup interleaving for `recv` and show where your lock closes it. |
| M6 | `Semaphore` (R9), `select2`, `timeout` (R6, R7), Lab D | cancel-safety tests; `select2(rx.recv(), sleep(1ms))` in a loop loses nothing | What is the invariant between `permits`, the waiter queue and granted-but-unclaimed permits? | A waiter is woken, then dropped before polling. Whose job is it to wake the next waiter? |
| M7 | Generic `JoinHandle<T>`, `abort`, `stats`, demo (R10–R12) | acceptance criteria below | Where does the task's output live, and who may read it after abort? | What is the difference between `abort` and just dropping the `JoinHandle`? Choose and defend. |

## Implementation guidance

### Suggested layout (signatures only)

```rust
// src/lib.rs
pub mod executor; pub mod timer; pub mod combinators; pub mod sync;
// src/executor.rs
pub fn block_on<F: Future>(f: F) -> F::Output;
pub struct Executor { /* queue, workers, stats */ }
pub struct JoinHandle<T> { /* Arc<Mutex<Slot<T>>> + abort flag */ }
impl Executor {
    pub fn new(workers: usize) -> Executor;
    pub fn spawn<F>(&self, f: F) -> JoinHandle<F::Output>
        where F: Future + Send + 'static, F::Output: Send + 'static;
}
// src/timer.rs
pub struct Sleep { /* deadline, registration id, state */ }
pub fn sleep(d: Duration) -> Sleep;
impl Future for Sleep { type Output = (); /* fn poll(self: Pin<&mut Self>, cx) */ }
impl Drop for Sleep { fn drop(&mut self); }
// src/combinators.rs
pub struct Join2<A: Future, B: Future> { /* MaybeDone<A>, MaybeDone<B> */ }
pub enum Either<L, R> { Left(L), Right(R) }
pub fn select2<A: Future + Unpin, B: Future + Unpin>(a: A, b: B) -> Select2<A, B>;
// src/sync/{mpsc.rs, semaphore.rs}
pub fn channel<T>(cap: usize) -> (Sender<T>, Receiver<T>);
```

### Design decisions you must make and justify (write the trade-off table)

1. **One waker slot or a waiter queue?** One slot is simplest for a single receiver, but a second `recv` future would overwrite the first's waker. Options: `Option<Waker>` (document single consumer; make `recv(&mut self)` enforce it), `VecDeque<(id, Waker)>`, or `Slab`-like keyed storage with removal on drop. Pick per primitive; the semaphore *needs* a queue.
2. **Combinators over `Unpin` children vs `Pin<Box<dyn Future>>` children vs manual projection.** `Unpin`-bound is the least code and rules out raw `async` blocks unless `Box::pin`ed; boxing costs an allocation and an indirect call; projection needs `unsafe` (stretch goal). Measure with Lab E style sizes.
3. **Where does the executor store output?** `Arc<Mutex<Option<T>>>` + waker for the joiner, or a one-shot channel you build from your own `Waker` plumbing (nice reuse of M5 ideas).
4. **Wake dedup.** A task woken twice before running should be polled once. An `AtomicBool queued` per task, or a `HashSet` in the queue? Argue about the lock hold times.
5. **Timer re-arm.** On insert, compare with current earliest deadline; if earlier, `notify` the `Condvar`. What if you always notified? What if you never did?
6. **Memory ordering.** `SeqCst` everywhere is acceptable for v1 and you must *not* weaken anything you cannot explain in a comment; a stretch goal revisits this.

### Common compiler errors you WILL hit

| Error | Why the compiler is right | Shape of the fix |
|---|---|---|
| **E0277** `... cannot be unpinned` on `Pin::new(&mut child)` in `Join2::poll` | Child future may be `!Unpin`; `Pin::new` would let safe code move it after polling | Bound `A: Future + Unpin`, or store `Pin<Box<A>>`, or (stretch) projection |
| **E0596** `cannot borrow data in dereference of Pin<&mut Self> as mutable` (E0594 `cannot assign to data in dereference` when you assign a field instead of calling `&mut self` methods) | `Pin<&mut Self>` only gives `&mut` through `DerefMut` when `Self: Unpin` | Make your struct `Unpin` (no `PhantomPinned`, all fields `Unpin`) and use `self.get_mut()`, or restructure so the mutable state is behind a `Mutex`/`Arc` |
| **E0277** `<A as Future>::Output cannot be unpinned` on `self.get_mut()` for a `Join2<A, B>` holding a `MaybeDone<A>` | The auto-`Unpin` impl does not apply because a field mentions the associated type `F::Output`, which might be `!Unpin` | Write `impl<A: Future, B: Future> Unpin for Join2<A, B> {}`: `Unpin` is a safe trait, so this needs no `unsafe`; it is sound because you never pin-project |
| **E0507** `cannot move out of ... which is behind a mutable reference` when taking a stored `Waker` or a finished child output | You are moving out of `&mut`, leaving a hole | `Option::take()` / `mem::replace` / a `MaybeDone` enum whose `poll` transitions by `replace` |
| **E0373** closure may outlive the current function when spawning the timer thread | `thread::spawn` needs `'static`; you borrowed a local | `move` closure over an `Arc` clone you made before |
| **E0382** use of moved value in a `poll` loop over a `Vec<F>` | You moved a `Waker` or output in one iteration | Clone only what you must (comment!), or restructure with indices |
| *no code*: "future cannot be sent between threads safely" | A `!Send` value (`Rc`, `MutexGuard`, `RefCell` borrow) is live across an `.await` | Shorten the scope; never hold a `std::sync::MutexGuard` across an `.await` |
| *runtime*: deadlock / hang in a test | Waking while holding the lock the woken task needs, or lost wakeup (Lab C) | Wake after dropping the guard; one lock for check+register |

### Hints

<details><summary>Hint 1 (nudge): `block_on`</summary>

Make a struct that implements `Wake` and stores a `Thread` (`std::thread::current()`); `wake` calls `thread.unpark()`.
Create the `Waker` and `Context` *once*, outside the loop. Why does `park()` returning early not matter?
</details>

<details><summary>Hint 2 (concept pointer): the executor's task and the double-queue problem</summary>

A task is `Arc<Task>` where `Task { future: Mutex<Option<Pin<Box<dyn Future<Output = ()> + Send>>>>, queued: AtomicBool, exec: Weak<Queue> }`.
`wake` does `if !queued.swap(true) { queue.push(self) }`; the worker does `queued.store(false)` **before** polling. Work out on paper why the order
"clear flag, then poll" is correct and "poll, then clear flag" loses a wakeup that arrives *during* the poll. Taking the future out of the `Option` means the task can be finished by storing `None`.
</details>

<details><summary>Hint 3 (concept pointer): `Sleep` re-registration</summary>

`poll` has three outcomes: deadline passed → `Ready`; not registered → insert into the timer and remember the id; registered → replace the stored waker only if
`!stored.will_wake(cx.waker())`. `Drop` removes the id. What if the timer thread fires (removes the entry and wakes) between your check and the registration? Which lock covers both?
</details>

<details><summary>Hint 4 (concept pointer): `MaybeDone`</summary>

```rust
enum MaybeDone<F: Future> { Pending(F), Done(F::Output), Taken }
```

`join2::poll` polls each child only if it is `Pending(_)`; when both are `Done`, move the outputs out with `mem::replace(.., Taken)`. Which arm of `poll` may *not* be reached twice, and what do you do if the user polls `Join2` after `Ready`? (Panic with a message is acceptable. Document it.)
</details>

<details><summary>Hint 5 (shape of solution): semaphore cancel-safety</summary>

Store waiters as `VecDeque<Waiter { id, waker, granted: bool }>` behind the semaphore's mutex. `release` finds the first waiter, sets `granted`, wakes it. The acquire future's `Drop`:
if still queued, remove it; **if `granted` was set but never consumed, call `release` again** so the permit moves on. Write the test for exactly this before the code.
</details>

<details><summary>Hint 6 (shape of solution): channel wake graph</summary>

Four events, four sets of wakeups: `send` success wakes the receiver; `recv` success wakes one blocked sender; last `Sender` drop wakes the receiver (so it can return `None`);
`Receiver` drop wakes all blocked senders (so they return `SendError`). Write this table in DESIGN.md first and implement each row as one function.
</details>

## Acceptance criteria

* `cargo test` passes, **including** these named tests: `block_on_wake_before_park`, `yield_interleaves`, `sleep_accuracy`, `sleep_drop_removes_timer`, `join_all_preserves_order`,
  `join2_no_poll_after_done`, `select_drops_loser`, `select_ref_keeps_loser`, `timeout_drops_inner`, `mpsc_ordering_per_sender`, `mpsc_recv_cancel_safe`, `mpsc_closed_semantics`,
  `semaphore_fifo`, `semaphore_cancel_passes_permit`, `abort_runs_destructors_once`.
* A **counting-drop** guard is used in at least five of those tests to prove each future/value is dropped exactly once.
* Stress: run `mpsc_*` and `semaphore_*` 200 times in a loop (`for i in $(seq 200); do cargo test -q mpsc; done`) with 4 workers: zero hangs, zero flakes. Use a watchdog (`timeout 30 cargo test`; on macOS `timeout` is `gtimeout` from coreutils, or write the watchdog as a test-side thread that aborts the process).
* `cargo clippy --all-targets -- -D warnings` clean. `#![forbid(unsafe_code)]` still at the root.
* `demo` prints the R11 timeline (± 5 ms per line) and `stats()` is printed and explained.
* DESIGN.md contains the filled trade-off tables from "Design decisions", the printed future sizes (Lab E) and the `Send` lab answers.
* `size_of_val` of `Sleep`, `Join2<Sleep, Sleep>`, and `Semaphore::acquire` futures are printed; none exceeds 256 bytes (if one does, find out why).
* Under `cargo test -- --test-threads=1` and the default thread count, results are identical.

## Reflection (write in DESIGN.md)

1. State the `poll` contract in your own words, including the three things a future must do before returning `Pending`. Which test in your suite fails if each is broken?
2. Why does `Context` hand over a waker on **every** poll instead of once at spawn? Construct a scenario in your code where the stored waker becomes stale.
3. What would break if `Sleep::drop` did nothing? Distinguish a *leak* from a *wrong wakeup* from a *use-after-free* (and say which Rust makes impossible).
4. **What would break if you changed** `queued.store(false)` (before poll) into the same store *after* poll? Give the exact interleaving.
5. Why is a `std::sync::MutexGuard` held across `.await` a problem both for `Send` and for deadlock, even in a single-threaded executor?
6. Pick one cancel-safe and one non-cancel-safe future from your toolbox (hint: a hypothetical `recv_exact(n)` that reads `n` messages into a buffer). Explain precisely what state is lost on drop.
7. **How would this look in your first language and why is the Rust version different?** (Think: promises/`async` in JS/Python/C#: who owns the continuation, can you cancel without exceptions, is there a built-in scheduler, and where does the compiler-generated state machine live?)
8. Why is `async fn` recursion an error without boxing (E0733), and what does that tell you about future size being a compile-time fact?

## Stretch goals

1. **Remove the boxing in `Join2`** with hand-written pin projection (`unsafe`, `# Safety` comments). State the three obligations of structural pinning (no `Drop` that moves, no `&mut` exposure, `Unpin` only if fields are) and write a Miri-clean test (needs nightly Miri locally; or reason instead). Note: Miri aborts a run with "main thread terminated without waiting for all remaining threads" because the global timer thread never exits; use `MIRIFLAGS="-Zmiri-disable-isolation -Zmiri-ignore-leaks"` for tests that touch `sleep`. Preview of [Module 11](../modules/11-unsafe-and-internals/README.md).
2. **Per-child wakers in `join_all`** so only children whose waker fired are re-polled (O(woken) instead of O(n)); measure with `stats().polls`.
3. **Weaken the orderings**: replace `SeqCst` on `queued` with the minimal justified ordering; document the happens-before edge from `wake` to the worker's poll. Read *Rust Atomics and Locks* ch. 3 first.
4. **Work stealing or per-worker queues**; compare `stats()` for the demo and a 10k-task fan-out.
5. **A `Stream`-like `Receiver::next()` + `select_all`**, cancel-safety table for each method.
6. **`std::thread::scope`-style `scope` for async** that allows non-`'static` spawns; discuss why it is unsound if the scope future can be leaked (`mem::forget`), the "leakpocalypse" problem.

## Further reading

* The Rust Book, ch. 17 "Fundamentals of Asynchronous Programming" (futures, tasks, streams, `Pin`).
* `std::future::Future`, `std::task` (`Context`, `Waker`, `Wake`, `RawWaker`), and the `std::pin` module docs (especially "Projections and Structural Pinning").
* *Asynchronous Programming in Rust* (the "async book"), chapters on executors, wakers and `Pin`.
* Tokio tutorial, "Async in depth" (builds a mini-executor and explains wakers).
* Mara Bos, *Rust Atomics and Locks* (ch. 1, 3, 5, 9) for orderings, channels and condvar-style parking.
