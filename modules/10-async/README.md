# Module 10 — Async Rust from First Principles

> **Prerequisites:** Module 06 (traits, generics, `dyn`), Module 07 (lifetimes), Module 08 (`Rc`,
> `Arc`, `RefCell`, `Mutex`), Module 09 (threads, `Send`/`Sync`, channels, `park`/`unpark`).
> **Time:** 9 days at 1.5–3 h/day (plan in §9).
> **Crates:** `m10-exercises` (your work), `m10-solutions` (reference). All exercises are
> std-only. tokio appears in the prose only, and every tokio snippet is marked `// requires tokio`.

Async Rust has a reputation for being hard. Most of that difficulty comes from treating it as
magic. This module removes the magic: you will write the `Future`s, the wakers, the executor,
the timer, the channel, `join`, `select` and `spawn_blocking` yourself, using only `std`. After
that, tokio stops being a black box. It is the same handful of ideas with industrial-strength
engineering on top.

---

## 1. Why this matters

Most real systems spend their time *waiting*: for the network, the disk, a database, a timer, or
another service. Threads are a fine way to wait for a few hundred things. Async is how you wait
for hundreds of thousands of things at once on a handful of threads (web servers, proxies,
brokers, crawlers, chat backends, database drivers). It is also how most of the Rust networking
ecosystem is written (tokio, hyper, axum, tonic, reqwest, sqlx). To "code any system by hand"
you need to be able to build an async service, debug a task that hangs because nobody woke it,
see why a future is `!Send`, and decide when *not* to use async. All of that rests on the
mechanics in this module.

---

## 2. Mental model: futures are paused computations, executors are the waiters

### 2.1 The C10k problem in one picture

```text
 Thread-per-connection                       Event loop + async tasks
 ─────────────────────                       ────────────────────────
 conn 1      ─► thread 1      [stack] blocked  conn 1      ─► task (a few hundred bytes)
 conn 2      ─► thread 2      [stack] blocked  conn 2      ─► task
 ...                                           ...
 conn 10_000 ─► thread 10_000 [stack] blocked  conn 10_000 ─► task
                                                      ▲ polled by 1..N OS threads,
                                                      │ only when epoll/kqueue says "ready"
 cost: 10k kernel threads, 10k stacks,         cost: 10k small structs,
 an OS context switch per wake-up              a function call per wake-up
 [stack]: spawned std threads reserve 2 MiB of virtual memory by default (main thread: often 8 MiB)
```

A blocked thread holds an entire OS thread (stack, kernel scheduling entry) just to remember
*where it was* in its function. An async task remembers the same thing in a struct that is
exactly as big as the local variables it needs to keep. That struct is the **future**.

### 2.2 The restaurant analogy

- A **future** is an order ticket. It records where in the recipe the dish is ("waiting for the
  oven") and what has been prepared so far.
- **Polling** is the cook picking up a ticket and doing as much work as possible *without
  waiting*. If the oven isn't done, the cook writes "waiting for the oven" on the ticket and puts
  it aside (`Poll::Pending`).
- The **waker** is the oven's buzzer, set up to call back this ticket. When it fires, the ticket
  goes back to the "ready to work on" pile.
- The **executor** is the cook: take a ticket from the ready pile, poll it, repeat. With no
  ready tickets, the cook sleeps.
- The **reactor** is the set of buzzers: the OS mechanism (epoll, kqueue, IOCP, timers) that
  notices "socket readable" or "deadline passed" and fires the right waker.

The cook never stands in front of the oven. That is the whole trick: **never block; record
where you are, register interest, return.**

### 2.3 The control flow

```text
             ┌──────────────────── executor ────────────────────┐
             │  run queue: [task A] [task C]                     │
             │     │                                             │
             │     ▼ poll(cx)                                    │
             │  task A ──► future.poll ──► leaf: socket not ready │
             │                              │ store cx.waker()   │
             │  ◄──────── Poll::Pending ────┘ (registered with   │
             │                                 the reactor)      │
             └───────────────────────────────────────────────────┘
                     ▲
   reactor/OS: "socket readable" ──► waker.wake() ──► push task A to run queue
```

Three roles, three rules:

1. **`poll` must not block.** It does work until it would have to wait, then returns `Pending`.
2. **Returning `Pending` means you arranged a wake-up.** Something holds a clone of the waker and
   will call `wake()` when progress is possible. Otherwise the task hangs forever.
3. **The executor polls only when woken.** Spurious polls are allowed and must be harmless, but
   a good executor doesn't poll in a busy loop.

---

## 3. Core concepts

### 3.1 The `Future` trait

```rust
// library/core/src/future/future.rs (simplified)
pub trait Future {
    type Output;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output>;
}

pub enum Poll<T> {
    Ready(T),
    Pending,
}
```

- `Poll::Ready(v)`: finished, here is the output. Polling again afterwards is a contract violation.
  The trait doesn't say what happens: most futures panic, some return `Pending` forever. It is
  never UB.
- `Poll::Pending`: not finished, and *a wake-up has been arranged* (rule 2).
- `cx: &mut Context` currently carries just one important thing: `cx.waker()`, a `&Waker`.
- `self: Pin<&mut Self>`: "you may mutate me, but you may not move me" (§3.6).

A `Waker` is a type-erased handle (a data pointer plus a vtable pointer, 16 bytes on 64-bit)
with three operations: `clone()`, `wake(self)` and `wake_by_ref(&self)`. You can build one from
any `Arc<T>` where `T: std::task::Wake`. In tests, `Waker::noop()` (stable since 1.85) gives a
waker that does nothing.

The simplest future by hand (this is ex01):

```rust
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

struct Ready<T>(Option<T>);

impl<T> Unpin for Ready<T> {} // sound: we never pin the T inside

impl<T> Future for Ready<T> {
    type Output = T;
    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
        Poll::Ready(self.0.take().expect("polled after completion"))
    }
}
```

And one that waits for *nothing*, and so must wake itself before returning `Pending` (ex02, ex04):

```rust
fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    if self.yielded {
        return Poll::Ready(());
    }
    self.yielded = true;
    cx.waker().wake_by_ref(); // "poll me again soon"
    Poll::Pending
}
```

That is `yield_now()`: the async equivalent of `std::thread::yield_now`. Async scheduling is
**cooperative**. A task that never returns `Pending` keeps its thread to itself.

### 3.2 `async fn` and `.await`: what the compiler generates

```rust
async fn add_twice(a: u32) -> u32 {
    let _ = tick().await;   // suspension point 1
    let x = a + 1;
    let _ = tick().await;   // suspension point 2
    x * 2
}
```

`add_twice(4)` does **not** run the body. It returns an anonymous type that implements
`Future<Output = u32>`, roughly `fn add_twice(a: u32) -> impl Future<Output = u32>`. That type
is a **state machine**: an enum with one variant per place the function can be paused. Each
variant holds the locals that are still needed later. Written by hand (this compiles and runs;
ex05 asks you to do the same for a different function):

```rust
enum AddTwice {
    Start  { a: u32 },               // created, never polled: just the arguments
    First  { fut: Tick, a: u32 },    // paused at await #1: `a` is still needed
    Second { fut: Tick, x: u32 },    // paused at await #2: only `x` is needed (`a` is dead)
    Done,
}

impl Future for AddTwice {
    type Output = u32;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
        let this = self.get_mut(); // OK because every field is Unpin
        loop {
            match this {
                AddTwice::Start { a } => *this = AddTwice::First { fut: tick(), a: *a },
                AddTwice::First { fut, a } => match Pin::new(fut).poll(cx) {
                    Poll::Pending => return Poll::Pending,       // child arranged the wake
                    Poll::Ready(_) => {
                        let x = *a + 1;
                        *this = AddTwice::Second { fut: tick(), x };
                    }
                },
                AddTwice::Second { fut, x } => match Pin::new(fut).poll(cx) {
                    Poll::Pending => return Poll::Pending,
                    Poll::Ready(_) => {
                        let out = *x * 2;
                        *this = AddTwice::Done;
                        return Poll::Ready(out);
                    }
                },
                AddTwice::Done => panic!("`async fn` resumed after completion"),
            }
        }
    }
}
```

Take away four facts:

1. **`.await` is "poll the child; if `Pending`, return `Pending`; if `Ready(v)`, continue with
   `v`".** Conceptually, `fut.await` expands to:

   ```text
   let mut fut = IntoFuture::into_future(fut);   // pinned inside the state machine
   loop {
       match Pin::new_unchecked(&mut fut).poll(cx) {
           Poll::Ready(v) => break v,
           Poll::Pending  => yield Poll::Pending,  // save state, return to the caller
       }
   }
   ```

   The `yield` is the compiler's coroutine machinery (unstable to write directly). When the
   future is polled again, execution resumes inside that loop.
2. **Child futures are stored inline.** No boxing: the whole `async` call tree compiles down to
   one nested enum whose size the compiler knows statically. That is why async Rust can be
   zero-allocation.
3. **Only locals alive across an `.await` are stored.** Their types determine whether the
   future is `Send` (§3.9) and how big it is (§4).
4. **Polling a finished `async fn` future panics** with `` `async fn` resumed after completion ``.
   The compiler generates exactly that check, which is why the hand-written `Done` arm uses the
   same message.

`async { ... }` blocks are the same thing without a function: an expression whose value is an
anonymous future. `async move { ... }` moves captured variables into the state machine instead
of borrowing them.

### 3.3 Futures are lazy

Because creating a future only stores the arguments (the `Start` variant), **nothing happens
until something polls it**:

```rust
async fn work() -> u32 { println!("working"); 1 }

fn main() {
    let f = work();        // prints nothing
    drop(f);               // never ran, never will
}
```

rustc warns if you create a future and ignore it (`unused_must_use`):

```text
warning: unused implementer of `Future` that must be used
  = note: futures do nothing unless you `.await` or poll them
```

Contrast with JavaScript promises and C# tasks, which start running when created. In Rust,
*awaiting* drives the work, so `let a = fa(); let b = fb(); b.await; a.await;` runs `b` entirely
before `a` starts. To run two things concurrently you need a combinator (`join`, §3.10) or a
spawn (§3.8). ex06 drills this with predict-the-output scenarios.

A useful consequence: a plain `fn` returning `impl Future` can do *eager* work before returning
the lazy part:

```rust
fn fetch(id: u32) -> impl Future<Output = String> {
    assert!(id != 0, "id 0 is reserved");   // runs at call time
    async move { format!("row {id}") }      // runs when polled
}
```

### 3.4 Cancellation is `drop`

There is no `cancel()` method in Rust async. **To cancel a future, stop polling it and drop it.**
Dropping a suspended state machine drops whatever locals were alive in its current variant: a
`MutexGuard` unlocks, a socket closes, a `Vec` is freed. Code after the pending `.await` never
runs.

```text
async {                         poll #1 runs up to here ──┐
    let _g = Guard;                                       │
    log("start");                                         │
    io().await;        ◄──── suspended here ──────────────┘
    log("end");        ◄──── never runs if the future is dropped now
}                      drop(fut) ⇒ `_g` is dropped ⇒ Guard::drop runs
```

This is elegant (no special cancellation path, RAII does the cleanup) and also the source of a
classic bug class: **cancellation safety**. If a future has *pulled data out of somewhere* and
holds it in a local when it gets dropped, that data is lost. Timeouts and `select!` drop futures
all the time. ex13 makes this concrete: a `read_n` that keeps partial bytes in a local `Vec`
loses them on timeout. The fix is to keep partial progress in a longer-lived place (`self`), so
a retry resumes where the cancelled attempt left off. tokio documents cancel safety per method:
`mpsc::Receiver::recv` is cancel-safe, `AsyncReadExt::read_exact` is not.

Rule of thumb: **at every `.await`, ask "if the future is dropped right here, is anything
lost or left inconsistent?"**

### 3.5 Wakers in depth: the hand-off protocol

The waker protocol is the part people get wrong. The pattern below appears in every leaf future
(timers, channels, sockets) and you will write it four times in the exercises:

```text
  poll side (task)                          completion side (thread / reactor / sender)
  ────────────────                          ──────────────────────────────────────────
  lock(shared)                              lock(shared)
  if shared.done { return Ready }           shared.done = true
  shared.waker = Some(cx.waker().clone())   let w = shared.waker.take()
  unlock                                    unlock
  return Pending                            if let Some(w) = w { w.wake() }   // outside the lock
```

Why each detail matters:

- **Check and register under the same lock.** Otherwise the completer could finish between your
  check and your registration, find no waker, and the wake-up is lost forever.
- **Always store the latest waker.** A task can be moved between executors or threads, so a waker
  from an earlier poll may be stale. Skip the clone when `old.will_wake(cx.waker())`.
- **Wake outside the lock.** `wake()` may run arbitrary executor code. With a `RefCell`, waking
  while borrowed can panic on re-entrant borrow. With a `Mutex`, the woken task may immediately
  block on the lock you still hold.
- **`wake_by_ref` vs `wake`.** `wake(self)` consumes the waker. `wake_by_ref(&self)` doesn't, and
  avoids an `Arc` clone (an atomic increment) for `Arc`-based wakers. Override both when you
  implement `Wake`.

### 3.6 `Pin` and `Unpin`, intuitively

Why does `poll` take `Pin<&mut Self>` instead of `&mut self`? Because async state machines can
point into themselves:

```rust
async fn fill() {
    let mut buf = [0u8; 64];
    let slot = &mut buf[..];      // a reference to another local...
    tick().await;                 // ...alive across an await
    slot[0] = 1;
}
```

While suspended, both `buf` and `slot` are fields of the *same* state machine, and `slot` points
at `buf`:

```text
  future at address 0x1000              after a move to 0x2000 (if it were allowed)
  ┌──────────────────────────┐          ┌──────────────────────────┐
  │ buf:  [0; 64]   @0x1008  │◄─┐       │ buf:  [0; 64]   @0x2008  │
  │ slot: ptr = 0x1008 ──────┼──┘       │ slot: ptr = 0x1008 ──────┼──► dangling!
  └──────────────────────────┘          └──────────────────────────┘
```

Moving the future (`memcpy` to a new address) would leave `slot` dangling. Rust's borrow checker
can't express "points into myself" in a normal struct (Module 07, §3.11). `Pin` solves it with a
promise instead:

- `Pin<P>` wraps a pointer (`&mut T`, `Box<T>`, ...). **Once a value is pinned, it will not be
  moved again until it is dropped.** Safe code can't get a `&mut T` out of a `Pin<&mut T>` (which
  is what would let you `mem::swap` or `mem::replace` it) unless `T: Unpin`.
- **`Unpin`** is an auto trait meaning "this type doesn't care about being moved, pinning is a
  no-op for it". Almost everything is `Unpin`: integers, `String`, `Vec<T>`, `Box<T>` (moving the
  box doesn't move the heap value), `&mut T`, and your plain structs. **Compiler-generated futures
  are `!Unpin`** because they *might* be self-referential. You can opt out by hand with a
  `PhantomPinned` field.
- `Pin<Box<T>>` is `Unpin` for any `T`. The pointer moves, the pointee stays put.

The three ways to get a `Pin<&mut F>` to poll something:

| How | Where it lives | Needs `F: Unpin`? | Cost | Can escape the scope? |
|---|---|---|---|---|
| `Pin::new(&mut f)` | wherever `f` is | **yes** | free | n/a |
| `let mut f = pin!(f);` | current stack frame (or the enclosing future's state) | no | free | no (b09) |
| `let mut f = Box::pin(f);` | heap | no | one allocation | yes |

`std::pin::pin!` (stable since 1.68) moves the value into a slot the macro owns and shadows the
original name, so it can never be moved again. That's how a safe API gets a `Pin<&mut F>`
without the heap. To poll the same pinned future repeatedly, reborrow with `fut.as_mut().poll(cx)`.

When you write your own futures:

- If all your fields are `Unpin`, your type is `Unpin` automatically and `self.field` works through
  `Pin<&mut Self>` (it derefs mutably). Most hand-written futures in this module are like that.
- If you wrap a generic child `F`, the easy path is to require `F: Unpin` and tell users to
  `Box::pin` or `pin!` their `!Unpin` futures first (what ex07 and ex08 do). The zero-cost path is
  **pin projection** (unsafe, or the `pin-project-lite` crate, Module 11).
- A manual `impl<T> Unpin for MyFuture<T> {}` is sound when you never create a `Pin<&mut T>` to a
  field (no "structural pinning"). `std::future::Ready<T>` does exactly that.

Pinning restricts *moving*. Reading through `Pin<&T>` is always fine.

### 3.7 Executors and reactors

An **executor** owns tasks and polls them. A **reactor** turns OS events into `wake()` calls. In
tokio they are bundled into one "runtime", but they are separate ideas.

The smallest executor is `block_on`: poll a single future on the current thread, sleep until woken.
ex03 builds it with `thread::park`/`unpark`. Here is the same thing built on a `Condvar` instead:

```rust
use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, Condvar, Mutex};
use std::task::{Context, Poll, Wake, Waker};

struct Signal {
    woken: Mutex<bool>,
    cond: Condvar,
}

impl Wake for Signal {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        *self.woken.lock().unwrap() = true;
        self.cond.notify_one();
    }
}

pub fn block_on<F: Future>(fut: F) -> F::Output {
    let mut fut = pin!(fut);
    let signal = Arc::new(Signal { woken: Mutex::new(false), cond: Condvar::new() });
    let waker = Waker::from(Arc::clone(&signal));
    let mut cx = Context::from_waker(&waker);
    loop {
        if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
            return out;
        }
        // Sleep until a wake-up arrives. The flag makes an early wake (before we get here)
        // impossible to lose, and the `while` absorbs spurious condvar wake-ups.
        let mut woken = signal.woken.lock().unwrap();
        while !*woken {
            woken = signal.cond.wait(woken).unwrap();
        }
        *woken = false;
    }
}
```

A **multi-task executor** (ex11) adds a run queue and makes each *task* its own waker:

```text
  struct Task { future: Mutex<Option<Pin<Box<dyn Future<Output = ()> + Send>>>>,
                queue:  Sender<Arc<Task>> }

  impl Wake for Task { fn wake(self: Arc<Self>) { queue.send(self) } }   // "re-schedule me"

  spawn(fut) ──► Arc<Task> ──► queue ──► executor loop:
                                           task = rx.recv()
                                           waker = Waker::from(task.clone())
                                           task.future.poll(&mut Context::from_waker(&waker))
                                           Ready ⇒ drop the future (slot = None)
```

Why the pieces look like that:

- `Pin<Box<dyn Future ...>>` type-erases different futures so they fit in one queue.
- `Arc<Task>`: the queue, the executor, and every outstanding waker share ownership of the task.
- `Mutex` around the future: `Wake` requires `Task: Send + Sync`, because wakers can be sent to
  other threads.
- `Option`: a finished task's slot becomes `None`, so late wake-ups are harmless.
- `spawn` requires `F: Send + 'static`: the executor owns the task (so no borrowed data), and a
  multi-threaded executor may poll it on any thread.

The **reactor** side is the leaf futures. ex09's `TimerFuture` spawns a thread per timer that
sleeps, then completes the shared state and wakes. A real reactor runs one thread around
`epoll_wait`/`kevent` (or a timer wheel) and wakes thousands of tasks. The waker protocol is
identical.

### 3.8 Tasks vs futures, `spawn` vs `.await`

A **future** is a value. A **task** is a future that an executor owns and drives independently,
a top-level future, like a green thread. `.await` runs a child future *inside* the current task
(sequentially). `spawn` hands a future to the executor as a *new* task that runs concurrently
(and in parallel on a multi-threaded runtime), and gives back a `JoinHandle` to await its output.
Rule: use `join`/`select` for concurrency *within* a task, use `spawn` when work should proceed
independently or in parallel, or must outlive the caller.

### 3.9 `Send`, `!Send` futures, and holding things across `.await`

A future is `Send` iff every value stored in its state machine is `Send`, which means every local
alive across an `.await`. So:

```rust
async fn bad(m: &std::sync::Mutex<u64>) {
    let mut g = m.lock().unwrap();   // MutexGuard: !Send
    *g += 1;
    tick().await;                    // g is alive here ⇒ the future is !Send
}
```

With a `Send` requirement (`tokio::spawn`, here a stand-in `require_send`), rustc says
(captured from broken/b02):

```text
error: future cannot be sent between threads safely
   |                     ^^^^^ await occurs here, with `mut guard` maybe used later
   = help: within `{async block@...}`, the trait `Send` is not implemented for `std::sync::MutexGuard<'_, u64>`
note: future is not `Send` as this value is used across an await
```

Holding a std `MutexGuard` across an await is a bug even without `Send`: the lock stays held while
the task is parked, and any other task on the same thread that calls `lock()` blocks the *thread*,
which can deadlock the whole executor. Fixes, in order of preference:

1. Scope the guard so it drops before the `.await` (`let v = { let mut g = m.lock().unwrap(); ... };`).
2. Restructure so the critical section is a synchronous method on a struct.
3. Only if the lock *must* be held across I/O, use an async mutex (`tokio::sync::Mutex`).

`clippy::await_holding_lock` and `clippy::await_holding_refcell_ref` (both warn by default) catch
the pattern. The same applies to `Rc` (b03). Thread-local executors (`tokio::task::LocalSet`,
ex12's test harness) accept `!Send` futures.

### 3.10 `join` and `select`

**`join(a, b)`** polls both children every time it is polled and completes when both have
(ex07). Each child gets the *same* `Context`, so whichever child makes progress wakes the whole
task. Important details: poll *both* each time (don't short-circuit on the first `Pending`, or the
second child never registers its waker), and never poll a finished child again (store its output
in a `MaybeDone` slot). `join_all` over N futures re-polls all N on every wake-up: O(N) per wake.
`futures::stream::FuturesUnordered` gives each child its own waker to avoid that.

**`select(a, b)`** completes as soon as *either* completes (ex08). The loser is either handed
back (so you can keep driving it) or dropped, which cancels it. A fixed polling order biases
towards the first branch, and inside a loop that can starve the second. tokio's `select!` picks a
random starting branch unless you write `biased;`.

```text
 join:   ──a──────────────┐                    select: ──a──────────────X (dropped)
         ──b────────┐     ├─► (oa, ob)                 ──b────────┐
                    └─────┘                                       └──► Right(ob)
```

std has `std::future::join!` only as an unstable feature. On stable you write your own (as here)
or use `futures::join!` / `tokio::join!`.

### 3.11 Timeouts are `select` + cancellation

`timeout(d, fut)` is `select(fut, sleep(d))`: if the sleep wins, `fut` is dropped. ex13's
`with_budget(fut, n)` is a deterministic version that counts polls instead of time, so you can test
cancellation safety without flaky timing.

### 3.12 Async closures (stable since 1.85)

Before 1.85 you wrote `F: FnMut() -> Fut, Fut: Future`, and the returned future could not borrow
from the closure's captures. Async closures fix that:

```rust
pub async fn retry<T, E>(
    attempts: usize,
    mut op: impl AsyncFnMut(usize) -> Result<T, E>,
) -> Result<T, Option<E>> {
    let mut last = None;
    for i in 0..attempts {
        match op(i).await {
            Ok(v) => return Ok(v),
            Err(e) => last = Some(e),
        }
    }
    Err(last)
}

// caller: the closure mutates `log` and borrows it across its own await
// let r = retry(3, async |i| { log.push(i); fetch(i).await }).await;
```

`AsyncFn`, `AsyncFnMut` and `AsyncFnOnce` are in the prelude and mirror `Fn`/`FnMut`/`FnOnce`.
Write `async |x| ...` (or `async move |x| ...`). ex14 uses them.

### 3.13 `async fn` in traits (stable since 1.75) and its `Send` problem

```rust
trait Store {
    async fn get(&self, key: &str) -> Option<String>;
}
```

This desugars to `fn get(&self, key: &str) -> impl Future<Output = Option<String>>` (a
"return-position `impl Trait` in trait", RPITIT). Two limitations:

1. **No `Send` guarantee.** A generic `fn spawn_get<S: Store>` can't prove `S::get`'s future is
   `Send`, so it can't spawn it (broken/b08: `E0277 ... cannot be sent between threads safely`).
   rustc's `async_fn_in_trait` lint warns about this on public traits and suggests the fix:
   declare the method as `fn get(&self, key: &str) -> impl Future<Output = Option<String>> + Send;`.
   Implementations may still write `async fn`. (Return-type notation, `S: Store<get(..): Send>`,
   lets callers add the bound instead, but it is still unstable.)
2. **Not dyn compatible.** Each impl returns a different anonymous future type, so there's no
   single vtable signature (E0038, b07). For `dyn Store`, return a boxed future,
   `Pin<Box<dyn Future<Output = T> + Send + '_>>`. That's what the `async-trait` crate generates,
   at the cost of one allocation per call.

### 3.14 Streams: async iterators

```rust
pub trait Stream {
    type Item;
    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>>;
}
```

`Iterator::next` + `Future::poll` = `Stream::poll_next`. `Ready(Some(x))` is an item, `Ready(None)`
means finished, `Pending` means "not yet". The ecosystem trait is `futures::Stream` (with
`StreamExt::next`, `map`, `filter`, `buffer_unordered`...). std has an unstable `AsyncIterator`,
and `for await` loops aren't stable, so you write `while let Some(x) = stream.next().await`.
ex15 builds the trait, `next()`, `map`, `iter` and `collect`.

### 3.15 Blocking inside async

**Never block an executor thread.** `std::thread::sleep`, `std::fs::read`, a mutex held for a long
time, or a 200 ms CPU loop inside `poll` stalls *every* task scheduled on that thread. On a
current-thread runtime, that's all of them. Options:

- I/O: use the runtime's async version (`tokio::fs`, `tokio::net`, `tokio::time::sleep`).
- Short blocking calls or blocking libraries: `tokio::task::spawn_blocking(f)` runs `f` on a
  dedicated pool and returns an awaitable handle. ex16 builds it from `thread::spawn`, a shared
  slot, and a waker, including turning a panic into `Err(JoinError)`.
- Long CPU work: a CPU pool (rayon) plus a oneshot channel back, or split the work and
  `yield_now().await` between chunks (ex16 `run_cpu_chunked`).

Rough guide: if code runs more than ~10–100 µs between `.await`s, it's blocking.

---

### 3.16 tokio in practice (prose and examples; every snippet requires tokio)

Everything above is what tokio does, plus a work-stealing multi-threaded scheduler, an
epoll/kqueue/IOCP reactor, a hierarchical timer wheel, cooperative budgeting (tasks are forced
to yield after a budget of operations), and a lot of tuning. The everyday API surface:

```rust
// requires tokio = { version = "1", features = ["full"] }
use std::time::Duration;
use tokio::sync::mpsc;

#[tokio::main] // builds a multi-threaded runtime and block_on's this future
async fn main() {
    // spawn: a new task. JoinHandle<T>.await -> Result<T, JoinError> (Err if it panicked/aborted)
    let handle = tokio::spawn(async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        42
    });

    // bounded channel: backpressure. send().await waits when the buffer is full.
    let (tx, mut rx) = mpsc::channel::<String>(32);
    for id in 0..3 {
        let tx = tx.clone();
        tokio::spawn(async move {
            let _ = tx.send(format!("worker {id} done")).await;
        });
    }
    drop(tx); // so that rx.recv() returns None once all workers finish

    while let Some(msg) = rx.recv().await {
        println!("{msg}");
    }

    println!("answer = {}", handle.await.expect("task panicked"));
}
```

`select!` with a timeout and a shutdown signal:

```rust
// requires tokio
use tokio::sync::{mpsc, oneshot};
use tokio::time::{sleep, Duration};

async fn worker(mut jobs: mpsc::Receiver<u32>, mut shutdown: oneshot::Receiver<()>) {
    loop {
        tokio::select! {
            // `recv` is cancel-safe: if another branch wins, no message is lost.
            maybe_job = jobs.recv() => match maybe_job {
                Some(job) => println!("job {job}"),
                None => break, // all senders gone
            },
            _ = &mut shutdown => break,              // poll by reference: keep it across loops
            _ = sleep(Duration::from_secs(5)) => println!("idle"),
        }
    }
}
```

Timeouts and blocking work. Count the layers of `Result`: `timeout` adds `Result<_, Elapsed>`,
the `spawn_blocking` handle adds `Result<_, JoinError>`, and `read_to_string` itself returns
`io::Result<String>`. Hence three `?`s, peeled outermost first:

```rust
// requires tokio
use std::time::Duration;

async fn load(path: String) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    let read = tokio::task::spawn_blocking(move || std::fs::read_to_string(path));
    let joined = tokio::time::timeout(Duration::from_secs(2), read).await?; // Elapsed
    let io_result = joined?;                                                // JoinError (panic)
    let text = io_result?;                                                  // io::Error
    Ok(text)
}
```

(`tokio::fs::read_to_string` does the `spawn_blocking` for you; it is spelled out here to show
the layers.) Note that if the timeout fires, the blocking thread keeps running to completion:
dropping a `spawn_blocking` handle detaches it, because a running OS thread can't be cancelled.

The `tokio::sync` toolbox: `mpsc` (many-to-one queue, bounded or unbounded), `oneshot` (one value,
one time: request/response), `broadcast` (every receiver sees every message), `watch` (latest
value only: config and state), `Mutex`/`RwLock` (async-aware: lock across `.await` when you must),
`Semaphore` (limit concurrency, e.g. 100 in-flight requests), `Notify` (a bare wake-up).
`tokio::task::JoinSet` owns a group of tasks and aborts the remaining ones when dropped.
`JoinHandle::abort()` cancels a task: it is dropped at its next `.await`.

### 3.17 Structured concurrency

"Structured" means a task's children can't outlive it, like `std::thread::scope` (Module 09).
`join`/`select` inside one task are structured by construction: the children are fields of the
parent future and die with it. `tokio::spawn` is **unstructured**. A detached task keeps running
after its `JoinHandle` is dropped (dropping a handle detaches, it does not cancel). Habits that
recover structure:

- Prefer `join!`/`try_join!`/`select!` over spawning when you don't need parallelism.
- Own spawned tasks in a `JoinSet` (aborted on drop) and await them before returning.
- Pass a cancellation signal (`tokio_util::sync::CancellationToken`, a `watch` channel, or a
  `oneshot`) and `select!` on it in long-lived loops, so shutdown is graceful.
- Don't hand borrowed data to tasks (`'static` is required, b06). Share with `Arc` and clone it into
  each task.

Scoped async spawning (borrowing from the parent like `thread::scope`) can't be offered safely,
because a future can be leaked with `mem::forget` without running its destructor, and the
destructor is what would have to wait for the children.

---

## 4. Under the hood

**Sizes.** A future is as big as its largest state, plus a discriminant. Measured with
`size_of_val` on rustc 1.101, 64-bit:

```rust
async fn leaf() -> u8 { 1 }
// 1026 bytes: `buf` is alive across the await, so it is stored in the state machine
async fn big() -> usize { let buf = [0u8; 1024]; leaf().await; buf.len() }
// 16 bytes: `buf` is dropped before the await; only `n` is stored
async fn small() -> usize { let n = { let buf = [0u8; 1024]; buf.len() }; leaf().await; n }
// size_of_val(&leaf()) == 1, size_of_val(&async {}) == 1
// size_of::<Waker>() == 16, size_of::<Option<Waker>>() == 16 (niche), size_of::<Poll<u8>>() == 2
// size_of::<Pin<Box<dyn Future<Output = ()>>>>() == 16 (fat pointer)
```

`big` keeps the 1 KiB array alive across the await, so it is stored. `small` drops it first. Deeply
nested `async` call trees can produce futures of many KiB, and moving those around (or putting them
on the stack in `block_on`) costs `memcpy`s and stack space. `clippy::large_futures` (pedantic)
flags them, and `Box::pin` on a big child future is the standard fix.

**The `Waker` vtable.** `Waker` is a `RawWaker { data: *const (), vtable: &'static RawWakerVTable }`,
where the vtable holds `clone`, `wake`, `wake_by_ref` and `drop` function pointers
(`library/core/src/task/wake.rs`). `impl Wake for T` + `Waker::from(Arc<T>)`
(`library/alloc/src/task.rs`) builds that vtable for you, with `data` being the `Arc` pointer.
Runtimes write raw vtables by hand so a waker is a pointer to the task header, and waking needs no
allocation.

**Generators.** The compiler lowers `async` bodies to *coroutines* (`library/core/src/ops/coroutine.rs`,
unstable to use directly). They're the same state-machine transformation as §3.2, with layout
optimisations: locals that are never alive at the same time can share bytes (overlapping
variants).

**`Context`.** Today it wraps `&Waker` (plus fields reserved for future extensions; 32 bytes on
this toolchain). The lifetime `'_` ties it to the current `poll` call: clone the waker if you need
to keep it.

**`IntoFuture`.** `.await` calls `IntoFuture::into_future` first (stable since 1.64), which lets
builder types be awaited directly (`client.get(url).await` in some HTTP clients).

**Runtime internals (tokio, in brief).** Per-worker local run queues plus a global injection queue,
with work stealing between workers. A per-task state word (atomic) prevents double scheduling.
A "LIFO slot" lets a freshly woken task run next for cache locality. Cooperative budgeting makes
a task yield after about 128 resource operations, so one hot task can't starve others. The I/O
driver is built on `mio` (epoll/kqueue/IOCP).

---

## 5. Idiomatic Rust

| Do | Don't | Enforced by |
|---|---|---|
| Drop guards before `.await` (scoped block) | Hold `std::sync::MutexGuard`/`RefMut` across `.await` | `clippy::await_holding_lock`, `clippy::await_holding_refcell_ref` |
| Use `async fn` | `fn f() -> impl Future { async { .. } }` with nothing eager | `clippy::manual_async_fn` |
| `.await` or spawn every future you create | Create and forget a future | `unused_must_use` ("futures do nothing unless you `.await` or poll them") |
| Remove `async` from fns that never await | `async fn` for sync code (callers pay for a state machine) | `clippy::unused_async` (pedantic) |
| Use `pin!` for local pinning | `Box::pin` when the future doesn't leave the frame | `clippy::unnecessary_box_pin` |
| Box large child futures | Nest huge futures by value | `clippy::large_futures` (pedantic) |
| Make public async APIs `Send` (check it in a test: `fn assert_send<T: Send>(_: &T)`) | Accidentally `!Send` futures in libraries | `clippy::future_not_send` (nursery) |
| `-> impl Future<Output = T> + Send` in public traits | Bare `async fn` in public traits | `async_fn_in_trait` (rustc lint) |
| Keep partial progress in `self` (cancel-safe) | Keep pulled data in locals across `.await` | review + tests |
| `spawn_blocking` / a CPU pool for blocking work | `std::thread::sleep`, `std::fs` in async code | review, tokio-console |
| `Arc` clones into `'static` tasks | Fight `'static` with leaks | type system |
| Bounded channels for backpressure | Unbounded queues between fast producers and slow consumers | design review |

Rules worth memorising:

- **Leaf futures register wakers. Combinators pass `cx` through. Executors create wakers.**
- **Library code should be runtime-agnostic** where possible (take generic streams/futures,
  don't call `tokio::spawn` from deep inside a library).
- **Be explicit about cancel safety** in docs of async methods that may sit in a `select!`.

---

## 6. Performance notes

- **Futures are zero-cost in the "no hidden allocation" sense.** An `async fn` call tree is one
  struct. Allocation happens only where you ask for it: `Box::pin`, `spawn` (one allocation per
  task), `dyn` async traits (one per call), channels.
- **Task size matters.** `spawn` moves the future into a heap allocation. A 16 KiB future means a
  16 KiB `memcpy` and allocation per spawn. Measure with `size_of_val(&fut)`.
- **Polling is cheap, waking is not free.** Each wake is at least an atomic op and a queue push. A
  future that self-wakes in a loop (busy polling) burns a core. `join_all` over N children is
  O(N) per wake.
- **Async is for I/O concurrency, not CPU parallelism.** Ten CPU-bound tasks on four workers aren't
  faster than four threads, and they hurt the latency of every I/O task. Use rayon/threads for CPU.
- **Context switches:** switching between tasks is a function return plus a function call (tens of
  nanoseconds). An OS thread context switch costs microseconds. That's the C10k win.
- **Latency tails:** one blocking call in a task adds its full duration to every task on that
  worker. tokio-console and `tokio::runtime::RuntimeMetrics` help find them.
- **Measure:** criterion benchmarks with `to_async`, `tokio-console` for task states, `samply` /
  flamegraphs (Module 13). Async stacks show up as nested `poll` calls of generated
  `{async_fn_body}` / `{async_block}` symbols.

---

## 7. Common compiler errors

All captured from the files in `broken/` with rustc 1.101 (`rustc --edition 2024 --crate-type lib broken/bNN_*.rs`).
Fixed versions with explanations live in `solutions/src/broken_fixed/`.

| Error | Message (abridged) | Cause | Fix | File |
|---|---|---|---|---|
| E0728 | `await` is only allowed inside `async` functions and blocks | `.await` in a plain `fn` | make it `async`, or return an `async` block | b01 |
| (none) | future cannot be sent between threads safely ... `MutexGuard<'_, u64>` | `!Send` guard alive across `.await` | scope the guard before the await | b02 |
| (none) | future cannot be sent between threads safely ... `Rc<String>` | `Rc` alive across `.await` | `Arc`, or end the `Rc`'s scope first | b03 |
| E0277 | `{async block@...}` cannot be unpinned | `Pin::new` on a `!Unpin` future | `pin!` or `Box::pin` | b04 |
| E0733 | recursion in an async fn requires boxing | infinitely sized state machine | `Box::pin(recursive_call(..)).await` | b05 |
| E0373 | async block may outlive the current function, but it borrows `config` | non-`move` block passed to a `'static` spawn | `async move`, `Arc` for sharing | b06 |
| E0038 | the trait `Handler` is not dyn compatible ... because method `handle` is `async` | `dyn` + `async fn` in trait | return `Pin<Box<dyn Future + Send + '_>>` | b07 |
| E0277 | `impl Future<Output = String>` cannot be sent between threads safely | AFIT gives no `Send` guarantee | `-> impl Future<Output = _> + Send` in the trait | b08 |
| E0515 | cannot return value referencing temporary value | returning a `pin!`-ed reference | return `Pin<Box<..>>` or `impl Future` | b09 |

Other common ones: **E0277 "`T` is not a future"** (forgot to call the async fn or awaiting a
non-future, e.g. `JoinHandle` from `std::thread`), **E0308 mismatched types** between two
`async` blocks (each `async` block has a unique type; box them as `Pin<Box<dyn Future<Output = T>>>`
to store them together), and **E0599 no method named `poll`** on an unpinned future (pin it first).

---

## 8. Exercises

| # | File | ★ | Kind | Topic |
|---|---|---|---|---|
| 01 | `ex01_ready_and_poll` | ★ | implement | `Ready`, `Never`, polling by hand, `pin!` |
| 02 | `ex02_countdown` | ★★ | implement | `CountdownFuture`: Pending + self-wake |
| 03 | `ex03_block_on` | ★★ | implement | `block_on` with `Wake` + `park`/`unpark` |
| 04 | `ex04_yield_now` | ★ | implement | cooperative yielding |
| 05 | `ex05_state_machine` | ★★★ | desugar | hand-written equivalent of an `async fn` |
| 06 | `ex06_lazy_futures` | ★ | predict | laziness, await order, cancel-by-drop |
| 07 | `ex07_join` | ★★★ | implement | `join2`, `join_all` |
| 08 | `ex08_select` | ★★★ | implement | `select2`, `race`, bias |
| 09 | `ex09_timer` | ★★★ | implement | `TimerFuture` with a thread + waker |
| 10 | `ex10_pin` | ★★ | predict + implement | `Unpin` quiz, `pin!`, `Box::pin`, `dyn Future` |
| 11 | `ex11_spawner` | ★★★★ | implement | multi-task executor, `JoinHandle` |
| 12 | `ex12_async_channel` | ★★★★ | implement | single-threaded async channel |
| 13 | `ex13_cancellation` | ★★★ | implement | timeouts, cancellation safety |
| 14 | `ex14_async_traits` | ★★★ | implement | AFIT + `Send`, dyn async traits, async closures |
| 15 | `ex15_stream` | ★★★ | implement | `Stream`, `next`, `map`, `collect` |
| 16 | `ex16_spawn_blocking` | ★★★ | implement | offloading blocking work, panics → `JoinError` |

Run one with `cargo test -p m10-exercises ex07`. Broken files: `rustc --edition 2024 --crate-type lib modules/10-async/broken/b02_mutexguard_across_await.rs`.

---

## 9. Day-by-day plan (9 days, 1.5–3 h/day)

Drill IDs refer to [drills.md](drills.md). "Review" means re-doing katas from earlier modules'
`drills.md` from a blank file. Milestones (M1–M5) refer to [project.md](project.md).

| Day | Read (30–45 min) | Exercises / broken (45–60 min) | Drills (15–30 min) | Project |
|---|---|---|---|---|
| 1 | §1–3.1 | ex01, ex02, ex04 | D1, D2 | read project.md |
| 2 | §3.2–3.4 | ex05, ex06; b01 | D3; repeat D1; review two Module 09 katas | — |
| 3 | §3.5, §3.7 | ex03, ex09 | D4, D5; repeat D2 | M1 |
| 4 | §3.6 (Pin) | ex10; b04, b05, b09 | D6; repeat D1, D3 | M1 |
| 5 | §3.8–3.11 | ex07, ex08, ex13 | D7, D8; repeat D4; review two Module 08 katas | M2 |
| 6 | §3.7 again (executor) | ex11; b02, b03, b06 | D9; repeat D5, D6 | M2 |
| 7 | §3.12–3.15 | ex12, ex15, ex16 | D10, D11; repeat D7, D2 | M3 |
| 8 | §3.16–3.17, §4 | ex14; b07, b08 | D12; repeat D8, D9; review two Module 07 katas | M4 |
| 9 | §5–7, self-check | redo the two hardest exercises from a blank file | timed D9, D10, D12; repeat D3 | M5 + stretch |

After this module, keep the drill schedule (day 14 and day 30 repetitions) running while you
work on Module 11. Re-implementing the executor (D9) from a blank file every two weeks is the
single best way to keep async from turning back into magic.

---

## 10. Self-check questions

1. What exactly does `Poll::Pending` promise, and what happens if a future breaks the promise?
   <details><summary>Answer</summary>It promises that the future has arranged for
   `cx.waker()` (or a clone) to be woken when progress is possible. If it returns `Pending` without
   that, a well-behaved executor never polls it again and the task hangs silently. Busy-polling
   executors hide the bug.</details>

2. Why does `let a = fa(); let b = fb(); b.await; a.await;` not run `fa` and `fb` concurrently?
   <details><summary>Answer</summary>Futures are lazy: creating them only stores arguments.
   `b.await` drives `b` to completion before `a` is polled at all. For concurrency use
   `join(a, b)` or spawn.</details>

3. Which locals of an `async fn` become fields of its state machine?
   <details><summary>Answer</summary>Those alive across at least one `.await` (plus the
   arguments and the currently awaited child future). Locals that die before every await live on
   the regular stack during `poll`. This decides both the future's size and whether it is
   `Send`.</details>

4. Why are compiler-generated futures `!Unpin`, and why is `Pin<Box<F>>` always `Unpin`?
   <details><summary>Answer</summary>A suspended state machine may hold a reference to another of
   its own fields (a borrow alive across an await). Moving it would invalidate that pointer, so
   the compiler conservatively makes every async future `!Unpin`. `Pin<Box<F>>` can be moved
   freely because moving the box moves only the pointer; the `F` stays at its heap
   address.</details>

5. Your `join2` returns `Pending` as soon as `a` is pending, without polling `b`. What breaks?
   <details><summary>Answer</summary>`b` never registers its waker (and never makes progress), so
   when `a` is waiting on something `b` would trigger, or `a` finishes and `b` is waiting on I/O,
   nobody wakes the task for `b`. Always poll every unfinished child.</details>

6. In a timer future, why must you check `completed` and store the waker under the same lock,
   and why wake *after* unlocking?
   <details><summary>Answer</summary>Same lock: otherwise the timer thread can complete between
   the check and the store, find no waker, and the wake-up is lost. Wake after unlocking: `wake()`
   can run executor code that immediately polls the task, which would then block on (or
   re-borrow) the same lock.</details>

7. What does "cancellation safe" mean, and is `FrameReader::read_n` from ex13 cancel-safe?
   <details><summary>Answer</summary>A future is cancel-safe if dropping it at any `.await` loses
   no data and leaves no inconsistent state, so the operation can simply be retried. `read_n` is,
   because every byte received is stored in `self.buf` before the next await. The local-buffer
   version is not.</details>

8. Why does `tokio::spawn` require `Send + 'static` while `join!` doesn't?
   <details><summary>Answer</summary>A spawned task is owned by the runtime, may outlive the
   caller (`'static`, so no borrows of the caller's locals), and may be polled on any worker
   thread (`Send`). `join!`'s children are fields of the current future, live no longer than it,
   and are polled wherever it is.</details>

9. How do you make a generic caller able to spawn the future of a trait's async method?
   <details><summary>Answer</summary>Declare the method as
   `fn m(&self) -> impl Future<Output = T> + Send;` in the trait (impls may still use `async fn`).
   Return-type notation would let callers add the bound but is unstable.</details>

10. You need to call a blocking C library from async code. Options?
    <details><summary>Answer</summary>`spawn_blocking` (a dedicated blocking pool) for occasional
    calls, a dedicated thread with a channel in front for a stateful library, or a CPU pool for
    heavy compute. Never call it directly inside `poll`/an async fn on an executor
    thread.</details>

11. What does dropping a `tokio::task::JoinHandle` do? What does dropping a `JoinSet` do?
    <details><summary>Answer</summary>Dropping a `JoinHandle` detaches the task: it keeps running.
    Dropping a `JoinSet` aborts all tasks still in it. Use `handle.abort()` to cancel a single
    task.</details>

12. Why can't safe Rust offer a scoped `spawn` that borrows from the parent future?
    <details><summary>Answer</summary>A scope's soundness depends on its destructor (or end of
    scope) waiting for children. A future can be `mem::forget`-ed or leaked after being polled,
    so its destructor might never run while the borrowed data goes away. `thread::scope` works
    because it is a function call that blocks until children finish, which async code can't do
    without blocking the executor.</details>

---

## 11. Further reading

- *Asynchronous Programming in Rust* (the Async Book): https://rust-lang.github.io/async-book/
  (the executor and timer chapters are the origin of ex09 and ex11's design).
- std docs: `std::future::Future`, `std::task::{Context, Poll, Waker, Wake}`, `std::pin` (the
  module-level docs are the best explanation of pinning guarantees), `std::future::poll_fn`.
- The Rust Reference: "Await expressions" and "Async blocks".
- *Rust for Rustaceans* (Jon Gjengset), chapter 8 "Asynchronous Programming".
- Jon Gjengset, *Crust of Rust: async/await* (video) and *The Why, What, and How of Pinning in
  Rust* (video).
- tokio tutorial: https://tokio.rs/tokio/tutorial (especially "Async in depth", "Select" and
  "Shared state"), and the tokio docs' notes on cancel safety for each method.
- withoutboats' blog posts on pinning and async design (https://without.boats/blog/).
- Rust blog announcements: "Announcing `async fn` and return-position `impl Trait` in traits"
  (Rust 1.75) and the Rust 1.85 release post (async closures).
