# 21 — Async design patterns: cancellation, backpressure and a sync core

`async` in Rust is a state machine you poll, not a thread you start. That one fact explains most async design rules: dropping a future cancels it at its last `.await`, holding a lock across an `.await` can make the future non-`Send`, and nothing runs until something polls it. Read this after [project 22 (asynclib)](../projects/22-asynclib.md) and [module 10 (async)](../modules/10-async/README.md). Every example uses only `std`, with a handful of lines of toy executor, so you can see the machinery rather than a runtime's API.

## The problem

You are building a network service. It must read frames, apply them to state, and talk to other tasks, without one slow peer freezing the rest, without queues growing without limit, and without losing data when a timeout drops a half-finished read. In async code each of these failures is silent: a dropped future simply stops, a full queue simply uses more memory, and a held lock simply makes the program stall under load.

## The tempting-but-wrong version

**Wrong 1: a std lock guard across `.await`.** It compiles in a single-threaded test and breaks the moment the task has to be `Send`, as a multi-threaded runtime requires. The stub `spawn` below has the same bound as `tokio::spawn`.

```rust,compile_fail
// error: future cannot be sent between threads safely (rustc reports this without an E-code)
use std::future::Future;
use std::sync::Mutex;

fn spawn<F: Future<Output = ()> + Send + 'static>(_f: F) {}

async fn tick() {}

fn main() {
    static COUNTER: Mutex<u32> = Mutex::new(0);
    spawn(async {
        let mut g = COUNTER.lock().unwrap(); // guard is alive across the await below
        tick().await;
        *g += 1;
    });
}
```

`MutexGuard` is not `Send`, so the future that holds it across a suspension point is not `Send` (`error: future cannot be sent between threads safely`, which has no error code). Even where it compiles (a single-threaded executor, or an async-aware lock), the guard is held while the task is suspended, so every other task that wants the lock waits for *whatever* the `.await` waits for.

**Wrong 2: spawn everything.** `spawn` needs `'static`, so a task cannot borrow its parent's locals.

```rust,compile_fail,E0373
use std::future::Future;

fn spawn<F: Future<Output = ()> + 'static>(_f: F) {}
async fn work(_n: &u32) {}

fn main() {
    let n = 5;
    spawn(async { work(&n).await }); // the async block borrows `n`
}
```

The reflex fix is `Arc` plus `clone` everywhere. Often the better fix is not to spawn at all: run the two pieces concurrently *inside* the parent with `join`, so borrowing just works.

## The idiomatic Rust version

### 1. A sync core with an async shell

Put the decisions (parsing, state transitions, validation) in plain synchronous code that takes bytes and returns events. The async part only moves bytes. The core is testable without a runtime, the shell is small, and the same core runs under any executor, on threads or in a fuzzer.

```rust
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

// ---- sync core: no async, no I/O, trivially unit-testable ----
#[derive(Default)]
struct LineSplitter { buf: Vec<u8> }

impl LineSplitter {
    /// Feed any chunk; get back every complete line. Partial data stays buffered.
    fn feed(&mut self, chunk: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(chunk);
        let mut lines = Vec::new();
        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=pos).collect();
            lines.push(String::from_utf8_lossy(&line[..line.len() - 1]).into_owned());
        }
        lines
    }
}

// ---- runtime-agnostic seam: our own tiny trait, native async fn in trait ----
trait ChunkSource {
    async fn next_chunk(&mut self) -> Option<Vec<u8>>;
}

// ---- async shell: loops, awaits, delegates every decision to the core ----
async fn read_lines<S: ChunkSource>(src: &mut S) -> Vec<String> {
    let mut core = LineSplitter::default();
    let mut out = Vec::new();
    while let Some(chunk) = src.next_chunk().await {
        out.extend(core.feed(&chunk));
    }
    out
}

// ---- test double + a 10-line executor (any real runtime works the same) ----
struct Canned(Vec<&'static [u8]>);
impl ChunkSource for Canned {
    async fn next_chunk(&mut self) -> Option<Vec<u8>> {
        if self.0.is_empty() { None } else { Some(self.0.remove(0).to_vec()) }
    }
}

struct Unparker(Thread);
impl Wake for Unparker { fn wake(self: Arc<Self>) { self.0.unpark(); } }
fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    let waker = Waker::from(Arc::new(Unparker(thread::current())));
    let mut cx = Context::from_waker(&waker);
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return v; }
        thread::park();
    }
}

fn main() {
    // the core needs no executor at all
    let mut c = LineSplitter::default();
    assert_eq!(c.feed(b"ab"), Vec::<String>::new());
    assert_eq!(c.feed(b"c\nde"), ["abc"]);
    // the shell, with a fake source split at awkward places
    let lines = block_on(read_lines(&mut Canned(vec![b"he", b"llo\nwor", b"ld\n"])));
    println!("{lines:?}");
    assert_eq!(lines, ["hello", "world"]);
}
```

`ChunkSource` is the runtime-agnostic API surface: library code is generic over *capabilities* it needs (read bytes, sleep, spawn), not over a named runtime. The application supplies an implementation backed by whichever runtime it uses. The library never mentions `tokio` or any other runtime.

### 2. Cancellation is dropping, so know what a drop loses

A future cancelled by a timeout or a `select` is simply dropped at its current `.await`. Anything it had read into a local variable is gone. A **cancel-safe** operation can be dropped at any await without losing data; make it so by keeping partial progress in a place that outlives the future.

```rust
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

// A source that yields one char at a time and suspends once between chars.
struct Chars { data: Vec<char>, pos: usize, pending_next: bool }

impl Chars {
    async fn next(&mut self) -> Option<char> {
        poll_fn(|cx| {
            if self.pending_next { self.pending_next = false; return Poll::Ready(()) }
            self.pending_next = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }).await;
        let c = self.data.get(self.pos).copied();
        self.pos += 1;
        c
    }
}

// NOT cancel-safe: the partial line lives in a local of the future.
async fn read_line_local(src: &mut Chars) -> String {
    let mut line = String::new();
    while let Some(c) = src.next().await {
        if c == '\n' { break; }
        line.push(c);
    }
    line
}

// Cancel-safe: the partial line lives in `buf`, owned by the caller.
async fn read_line_kept(src: &mut Chars, buf: &mut String) -> String {
    while let Some(c) = src.next().await {
        if c == '\n' { return std::mem::take(buf); }
        buf.push(c);
    }
    std::mem::take(buf)
}

/// A crude "timeout": poll the future at most `n` times, then drop it.
fn poll_at_most<F: Future>(f: F, n: usize) -> Option<F::Output> {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    for _ in 0..n {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return Some(v); }
    }
    None // `f` is dropped here: that is cancellation
}

fn main() {
    let text = "hello\nworld\n".chars().collect::<Vec<_>>();
    let mk = || Chars { data: text.clone(), pos: 0, pending_next: false };

    // local buffer: cancel after 3 polls, retry, and the first chars are gone
    let mut s = mk();
    assert!(poll_at_most(read_line_local(&mut s), 3).is_none());
    let retry = poll_at_most(read_line_local(&mut s), 100).unwrap();
    println!("local buffer: {retry:?}");
    assert_eq!(retry, "llo"); // "he" was read, then dropped with the future

    // caller-owned buffer: same cancellation, nothing lost
    let (mut s, mut buf) = (mk(), String::new());
    assert!(poll_at_most(read_line_kept(&mut s, &mut buf), 3).is_none());
    let retry = poll_at_most(read_line_kept(&mut s, &mut buf), 100).unwrap();
    println!("kept buffer:  {retry:?}");
    assert_eq!(retry, "hello");
}
```

Output: the local-buffer version prints the truncated line `"llo"` (the already-consumed chars `h` and `e` died with the dropped future) while the kept-buffer version prints `"hello"`. Note that `src.next()` itself *is* cancel-safe here because it consumes `pos` only after its last await.

### 3. Bounded queues, backpressure and structured concurrency

A bounded async channel makes a fast producer *wait* instead of buffering: `send` returns `Pending` when the queue is full. Combined with `join`, whose children cannot outlive the parent, this is the structured shape of async code. Below is a deliberately small single-threaded toy (one producer, one consumer) with its own executor, so every moving part is visible.

```rust
use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};

struct Chan<T> { q: VecDeque<T>, cap: usize, closed: bool, high: usize, rx: Option<Waker>, tx: Option<Waker> }
struct Tx<T>(Rc<RefCell<Chan<T>>>);
struct Rx<T>(Rc<RefCell<Chan<T>>>);

fn channel<T>(cap: usize) -> (Tx<T>, Rx<T>) {
    let c = Rc::new(RefCell::new(Chan { q: VecDeque::new(), cap, closed: false, high: 0, rx: None, tx: None }));
    (Tx(c.clone()), Rx(c))
}
impl<T> Tx<T> {
    async fn send(&self, v: T) {
        let mut v = Some(v);
        poll_fn(|cx| {
            let mut c = self.0.borrow_mut();
            if c.q.len() < c.cap {
                c.q.push_back(v.take().unwrap());
                c.high = c.high.max(c.q.len());
                if let Some(w) = c.rx.take() { w.wake(); }
                Poll::Ready(())
            } else { c.tx = Some(cx.waker().clone()); Poll::Pending } // full: wait, don't buffer
        }).await
    }
}
impl<T> Drop for Tx<T> {
    fn drop(&mut self) { // RAII close: the receiver sees None once the queue drains
        let mut c = self.0.borrow_mut();
        c.closed = true;
        if let Some(w) = c.rx.take() { w.wake(); }
    }
}
impl<T> Rx<T> {
    async fn recv(&self) -> Option<T> {
        poll_fn(|cx| {
            let mut c = self.0.borrow_mut();
            if let Some(v) = c.q.pop_front() {
                if let Some(w) = c.tx.take() { w.wake(); }
                Poll::Ready(Some(v))
            } else if c.closed { Poll::Ready(None) }
            else { c.rx = Some(cx.waker().clone()); Poll::Pending }
        }).await
    }
}

async fn yield_now() {
    let mut yielded = false;
    poll_fn(|cx| if yielded { Poll::Ready(()) } else { yielded = true; cx.waker().wake_by_ref(); Poll::Pending }).await
}

// Structured concurrency: both children are polled by the parent and finish before it returns.
async fn join2<A: Future, B: Future>(a: A, b: B) -> (A::Output, B::Output) {
    let (mut a, mut b) = (pin!(a), pin!(b));
    let (mut ra, mut rb) = (None, None);
    poll_fn(|cx| {
        if ra.is_none() && let Poll::Ready(v) = a.as_mut().poll(cx) { ra = Some(v); }
        if rb.is_none() && let Poll::Ready(v) = b.as_mut().poll(cx) { rb = Some(v); }
        if ra.is_some() && rb.is_some() { Poll::Ready((ra.take().unwrap(), rb.take().unwrap())) } else { Poll::Pending }
    }).await
}

struct Flag(AtomicBool, std::thread::Thread);
impl Wake for Flag { fn wake(self: Arc<Self>) { self.0.store(true, Ordering::SeqCst); self.1.unpark(); } }
fn block_on<F: Future>(f: F) -> F::Output {
    let mut f: Pin<&mut F> = pin!(f);
    let flag = Arc::new(Flag(AtomicBool::new(true), std::thread::current()));
    let waker = Waker::from(flag.clone());
    let mut cx = Context::from_waker(&waker);
    loop {
        if flag.0.swap(false, Ordering::SeqCst) {
            if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return v; }
        } else { std::thread::park(); }
    }
}

fn main() {
    let weights = vec![1u32, 2, 3, 4, 5, 6, 7, 8]; // borrowed by both children: no Arc, no 'static
    let (tx, rx) = channel::<u32>(2);
    let producer = async { for w in &weights { tx.send(*w).await; } drop(tx) };
    let consumer = async {
        let mut sum = 0;
        while let Some(v) = rx.recv().await { sum += v; yield_now().await; } // slow consumer
        (sum, rx.0.borrow().high)
    };
    let ((), (sum, high)) = block_on(join2(producer, consumer));
    println!("sum = {sum}, queue never exceeded {high}");
    assert_eq!(sum, 36);
    assert!(high <= 2, "bounded: the producer waited instead of buffering");
}
```

With `cap = usize::MAX` the producer would queue all eight items at once: memory then scales with the producer's speed.

### 4. Locks and `.await`

The rule is: **never hold a lock guard across an `.await`**. Scope the guard so it ends first, or copy what you need out of it.

```rust
use std::sync::Mutex;

struct Cache { hits: Mutex<u32> }

async fn network_call() -> u32 { 7 }

impl Cache {
    async fn bump_after_fetch(&self) -> u32 {
        let fetched = network_call().await;          // await first, no lock held
        let mut g = self.hits.lock().unwrap();        // lock only for the update
        *g += fetched;
        *g                                            // guard dropped at end, no await after it
    }
}

fn assert_send<T: Send>(_: T) {}

fn main() {
    let c = Cache { hits: Mutex::new(0) };
    assert_send(c.bump_after_fetch()); // compile-time proof: the future is Send
    let _ = c;
}
```

`assert_send` is a cheap regression test for any public async function that must be `Send`.

## Why this works in Rust

- **Futures are lazy state machines.** An `async fn` compiles to an enum holding exactly the locals that live across each `.await`. This is why a guard that is alive across an await makes the future `!Send`, and why you can see the problem statically.
- **Drop is cancellation.** There is no cancellation token; dropping the future runs destructors of everything live at the suspension point. RAII guards, channel ends and buffers all release correctly, but data in locals is lost (see the cancel-safe example).
- **Borrowing across awaits works** because the state machine is self-referential and pinned (`Pin`). That is what lets `join2` borrow `weights` in both children. `spawn` detaches the future from its parent, so it demands `'static` (and `Send` on multi-threaded runtimes).
- **Wakers are the contract.** Returning `Pending` without arranging a wake-up means the task sleeps forever. Every `Pending` in the examples above stores or calls a waker first.

## Variants and trade-offs

| Question | Options | Guidance |
|---|---|---|
| Run things concurrently | `join` inside a task / `spawn` a task | Prefer `join`: borrows work, errors propagate, children cannot leak. `spawn` for independent lifetimes. |
| First of several | `select` (race) | Losers are dropped. Every branch must be cancel-safe, or keep state outside. |
| Queue between tasks | unbounded / bounded | Bounded by default; unbounded only when the producer rate is provably limited. |
| Shared state | `Arc<Mutex<_>>` with short sync sections / async mutex / actor task | Sync mutex is fine if no await is inside. Use an async lock only when you must hold across an await, or a channel to an owner task. |
| Blocking work (CPU, file, DNS) | do it inline / hand to a thread | Anything over about 100 microseconds without an await stalls the executor thread; hand it to `thread::spawn` or the runtime's blocking pool. |
| Library API | generic over capability traits / generic over runtime | Take `impl Future`, `AsyncRead`-like traits and closures; do not call `spawn` or `sleep` from a library without a seam. |
| Dyn boundary | `Pin<Box<dyn Future + Send>>` | Needed for heterogeneous task lists and object-safe traits; costs one allocation per future. |

**When NOT to use async:** a program with a handful of connections or files is simpler and often as fast with threads ([design 19](19-concurrency-patterns.md)). CPU-bound work gains nothing from `async`. If every function in your core is `async` only because "it might do I/O later", you have no sync core; start from the sync core instead.

## Seen in the standard library

- `std::future::{Future, ready, pending, poll_fn}`, `IntoFuture`, and `async` closures (`async || {}`) are stable.
- `std::task::{Context, Poll, Waker, Wake, RawWaker}` and `std::pin::{Pin, pin!}`; `Waker::noop()` is stable since 1.85.
- std has **no** executor, timer, async I/O or `join`/`select` macros: that is what runtimes provide.

## Apply it

1. **Executor behavior** ([project 22](../projects/22-asynclib.md)). Add a `timeout(fut, duration)` combinator and write one test with a cancel-safe future and one without. Self-check: which values does the dropped future take with it?
2. **Bounded channel** ([project 22](../projects/22-asynclib.md)). Extend the toy channel to several senders (a `Vec<Waker>` or a queue of wakers). Self-check: what bug appears if two senders share a single `tx` waker slot?
3. **Sync core** ([project 22](../projects/22-asynclib.md) with module 10's project). Take any async parsing loop you wrote and split it into a `feed(&mut self, &[u8]) -> Vec<Event>` core and a shell. Self-check: can you now test every edge case without an executor?

## Checklist

- Is any lock guard, `RefCell` borrow or other non-`Send` local alive across an `.await`?
- Which `.await` points can be cancelled, and what state would be lost at each one?
- Does every queue have a bound, and what happens to the producer when it fills?
- Does a library function name a runtime, or only capabilities (traits, closures) the caller supplies?
- Does every `Poll::Pending` arrange a wake-up first?
