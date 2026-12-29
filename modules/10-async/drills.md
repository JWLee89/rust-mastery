# Module 10 Drills — Async from First Principles

Katas to build muscle memory. Rules:

1. **Blank file, no peeking.** Use a single file compiled with
   `rustc --edition 2024 --test kata.rs -o /tmp/kata && /tmp/kata`, or a scratch crate
   (`cargo new --lib /tmp/kata10`). std only.
2. **Start a timer.** Stop when it compiles *and* your quick tests pass. Record the time.
3. **Check yourself** against "What to check", then compare with the reference solution.
4. **Repeat on schedule:** the day it is introduced (day 0), then **day 1, 3, 7, 14 and 30**. Once
   you beat the target twice in a row, keep only the 14- and 30-day reviews.
5. Type every `use` line and every signature yourself. The goal is that `Pin<&mut Self>`,
   `Context<'_>`, `Poll::Pending`, `cx.waker().clone()`, `impl Wake for` and `pin!` come out of your
   fingers without thinking.

| # | Kata | Target | Introduced (day of module) |
|---|---|---|---|
| D1 | `Ready<T>` + `poll_once` with `Waker::noop()` | 5 min | 1 |
| D2 | `YieldNow` and `Countdown` (self-waking futures) | 6 min | 1 |
| D3 | Desugar a two-await `async fn` into an enum by hand | 12 min | 2 |
| D4 | `block_on` with `Wake` + `park`/`unpark` | 7 min | 3 |
| D5 | `TimerFuture` with a thread and a waker | 12 min | 3 |
| D6 | Pin drill: `run_pinned`, `boxed`, a `Vec<Pin<Box<dyn Future>>>` | 8 min | 4 |
| D7 | `join2` with `MaybeDone` | 12 min | 5 |
| D8 | `select2` returning the loser + `race` | 10 min | 5 |
| D9 | Multi-task executor: `Task`, `Spawner`, `Executor::run` | 20 min | 6 |
| D10 | Async oneshot channel (`Arc<Mutex<..>>` + waker) | 12 min | 7 |
| D11 | `Stream` trait + `next()` + a `Ticks` stream | 10 min | 7 |
| D12 | `spawn_blocking` + fix a guard-across-await | 12 min | 8 |

A tiny busy-poll driver used by many katas (memorise it too; it is D1's second half):

```rust
fn drive<F: std::future::Future>(fut: F) -> F::Output {
    let mut fut = std::pin::pin!(fut);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
    }
}
```

---

## D1 — `Ready<T>` and polling by hand (5 min)

Write `Ready<T>` (a future ready on the first poll, panicking if polled again), `ready(v)`, a
`poll_once<F: Future + Unpin>(&mut F) -> Poll<F::Output>` with a no-op waker, and `drive` (above).
Test: `poll_once(&mut ready(3)) == Poll::Ready(3)`; `drive(async { ready(1).await + 1 }) == 2`.

**What to check:** `impl<T> Unpin for Ready<T> {}` and why it is sound; `Option::take` to move the
value out; `Pin::new` only because of `Unpin`; `pin!` + `as_mut()` in `drive`.

<details><summary>Reference solution</summary>

```rust
use std::future::Future;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

pub struct Ready<T>(Option<T>);

pub fn ready<T>(v: T) -> Ready<T> {
    Ready(Some(v))
}

// Sound: we never create a Pin<&mut T>, so T is never pinned.
impl<T> Unpin for Ready<T> {}

impl<T> Future for Ready<T> {
    type Output = T;
    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
        Poll::Ready(self.0.take().expect("Ready polled after completion"))
    }
}

pub fn poll_once<F: Future + Unpin>(fut: &mut F) -> Poll<F::Output> {
    let mut cx = Context::from_waker(Waker::noop());
    Pin::new(fut).poll(&mut cx)
}

pub fn drive<F: Future>(fut: F) -> F::Output {
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!(poll_once(&mut ready(3)), Poll::Ready(3));
        assert_eq!(drive(async { ready(1).await + 1 }), 2);
    }
}
```

</details>

---

## D2 — `YieldNow` and `Countdown` (6 min)

`yield_now()` returns `Pending` once (after waking itself), then `Ready(())`. `Countdown::new(n)`
returns `Pending` `n` times, then `Ready(n)`. Test with a counting waker (`impl Wake` that
increments an `AtomicUsize`): `Countdown::new(3)` must wake exactly 3 times.

**What to check:** `wake_by_ref()` *before* `return Poll::Pending`; no clone of the waker; both
types are `Unpin` automatically (plain fields), so `self.field` works through `Pin<&mut Self>`.

<details><summary>Reference solution</summary>

```rust
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

pub struct YieldNow(bool);

pub fn yield_now() -> YieldNow {
    YieldNow(false)
}

impl Future for YieldNow {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            return Poll::Ready(());
        }
        self.0 = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

pub struct Countdown {
    start: u32,
    left: u32,
}

impl Countdown {
    pub fn new(n: u32) -> Self {
        Countdown { start: n, left: n }
    }
}

impl Future for Countdown {
    type Output = u32;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
        if self.left == 0 {
            return Poll::Ready(self.start);
        }
        self.left -= 1;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Wake, Waker};

    struct Count(AtomicUsize);
    impl Wake for Count {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn wakes_once_per_pending() {
        let count = Arc::new(Count(AtomicUsize::new(0)));
        let waker = Waker::from(count.clone());
        let mut cx = Context::from_waker(&waker);
        let mut c = Countdown::new(3);
        while Pin::new(&mut c).poll(&mut cx).is_pending() {}
        assert_eq!(count.0.load(Ordering::SeqCst), 3);
        let mut y = yield_now();
        assert!(Pin::new(&mut y).poll(&mut cx).is_pending());
        assert!(Pin::new(&mut y).poll(&mut cx).is_ready());
    }
}
```

</details>

---

## D3 — Desugar an `async fn` by hand (12 min)

Given a provided leaf `Step(u32)` (Pending once, then `Ready(value)`), write the enum + `Future` impl
equivalent to:

```rust
async fn plan(a: u32) -> u32 {
    let x = step(a).await;
    let label = x + 100;
    let y = step(x * 3).await;
    label + y
}
```

Test that your machine and the real `async fn` give the same output *and the same number of polls*
for a few inputs.

**What to check:** one variant per suspension point plus `Start` and `Done`; only `label` (not `x`)
is stored across the second await; `loop { match }` so a `Ready` child falls through to the next
state in the same `poll`; `Done` panics.

<details><summary>Reference solution</summary>

```rust
use std::future::Future;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

pub struct Step {
    value: u32,
    waited: bool,
}

pub fn step(value: u32) -> Step {
    Step { value, waited: false }
}

impl Future for Step {
    type Output = u32;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
        if self.waited {
            return Poll::Ready(self.value);
        }
        self.waited = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

pub async fn plan(a: u32) -> u32 {
    let x = step(a).await;
    let label = x + 100;
    let y = step(x * 3).await;
    label + y
}

pub enum Plan {
    Start { a: u32 },
    AwaitX { fut: Step },
    AwaitY { label: u32, fut: Step },
    Done,
}

impl Future for Plan {
    type Output = u32;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
        let this = self.get_mut(); // every field is Unpin
        loop {
            match this {
                Plan::Start { a } => *this = Plan::AwaitX { fut: step(*a) },
                Plan::AwaitX { fut } => {
                    let Poll::Ready(x) = Pin::new(fut).poll(cx) else {
                        return Poll::Pending;
                    };
                    *this = Plan::AwaitY { label: x + 100, fut: step(x * 3) };
                }
                Plan::AwaitY { label, fut } => {
                    let Poll::Ready(y) = Pin::new(fut).poll(cx) else {
                        return Poll::Pending;
                    };
                    let out = *label + y;
                    *this = Plan::Done;
                    return Poll::Ready(out);
                }
                Plan::Done => panic!("`async fn` resumed after completion"),
            }
        }
    }
}

fn drive<F: Future>(fut: F) -> (F::Output, u32) {
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    let mut polls = 0;
    loop {
        polls += 1;
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return (v, polls);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_as_compiler() {
        for a in [0, 1, 7, 1000] {
            assert_eq!(drive(Plan::Start { a }), drive(plan(a)));
        }
    }
}
```

</details>

---

## D4 — `block_on` (7 min)

`block_on<F: Future>(fut: F) -> F::Output` that parks the thread while `Pending`. Test with a
future woken by another thread after 20 ms.

**What to check:** `struct ThreadWaker(Thread)`; both `wake` and `wake_by_ref` call `unpark`; one
waker for the whole loop; why `unpark`-before-`park` can't lose a wake-up (the token); spurious
returns from `park` just cause an extra poll.

<details><summary>Reference solution</summary>

```rust
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

struct ThreadWaker(Thread);

impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}

pub fn block_on<F: Future>(fut: F) -> F::Output {
    let mut fut = pin!(fut);
    let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
    let mut cx = Context::from_waker(&waker);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => thread::park(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::Pin;
    use std::sync::Mutex;
    use std::time::Duration;

    struct Later(Arc<Mutex<(bool, Option<Waker>)>>, bool);
    impl Future for Later {
        type Output = u8;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u8> {
            let mut st = self.0.lock().unwrap();
            if st.0 {
                return Poll::Ready(9);
            }
            st.1 = Some(cx.waker().clone());
            drop(st);
            if !self.1 {
                self.1 = true;
                let shared = self.0.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(20));
                    let w = {
                        let mut st = shared.lock().unwrap();
                        st.0 = true;
                        st.1.take()
                    };
                    if let Some(w) = w {
                        w.wake();
                    }
                });
            }
            Poll::Pending
        }
    }

    #[test]
    fn waits_for_other_thread() {
        assert_eq!(block_on(Later(Arc::new(Mutex::new((false, None))), false)), 9);
    }
}
```

</details>

---

## D5 — `TimerFuture` (12 min)

`TimerFuture::new(d)` completes `d` after its first poll. First poll spawns a thread; the thread
sleeps, sets `completed`, takes the waker, unlocks, then wakes. Test: `block_on(sleep(30ms))` takes
at least 30 ms; five timers polled together finish in about 30 ms, not 150 ms.

**What to check:** lazy (no thread until polled); check-and-register under one lock; replace the
waker unless `will_wake`; wake outside the lock; spawn only once.

<details><summary>Reference solution</summary>

```rust
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::Duration;

#[derive(Default)]
struct Shared {
    completed: bool,
    waker: Option<Waker>,
}

pub struct TimerFuture {
    duration: Duration,
    started: bool,
    shared: Arc<Mutex<Shared>>,
}

pub fn sleep(duration: Duration) -> TimerFuture {
    TimerFuture { duration, started: false, shared: Arc::default() }
}

impl Future for TimerFuture {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        {
            let mut st = self.shared.lock().unwrap();
            if st.completed {
                return Poll::Ready(());
            }
            match &st.waker {
                Some(w) if w.will_wake(cx.waker()) => {}
                _ => st.waker = Some(cx.waker().clone()),
            }
        }
        if !self.started {
            self.started = true;
            let shared = Arc::clone(&self.shared);
            let d = self.duration;
            thread::spawn(move || {
                thread::sleep(d);
                let w = {
                    let mut st = shared.lock().unwrap();
                    st.completed = true;
                    st.waker.take()
                };
                if let Some(w) = w {
                    w.wake();
                }
            });
        }
        Poll::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::task::Wake;
    use std::time::Instant;

    struct T(thread::Thread);
    impl Wake for T {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    fn block_on<F: Future>(f: F) -> F::Output {
        let mut f = std::pin::pin!(f);
        let w = Waker::from(Arc::new(T(thread::current())));
        let mut cx = Context::from_waker(&w);
        loop {
            match f.as_mut().poll(&mut cx) {
                Poll::Ready(v) => return v,
                Poll::Pending => thread::park(),
            }
        }
    }

    #[test]
    fn sleeps() {
        let t = Instant::now();
        block_on(sleep(Duration::from_millis(30)));
        assert!(t.elapsed() >= Duration::from_millis(30));
    }
}
```

</details>

---

## D6 — Pin drill (8 min)

Write: `run_pinned<F: Future>(F) -> F::Output` (stack pin), `boxed<F: Future + 'static>(F) ->
Pin<Box<dyn Future<Output = F::Output>>>`, and `first_ready(v: &mut Vec<Pin<Box<dyn Future<Output =
u32>>>>) -> Option<u32>` that polls each once, removes and returns the first that is ready. Then,
without a compiler, answer: is it `Unpin`? `Vec<u8>`, `async {}`, `Box<PhantomPinned>`,
`Pin<Box<async block>>`, a struct with a `PhantomPinned` field. (Answers: yes, no, yes, yes, no.)

**What to check:** `pin!` shadows the binding; `as_mut()` to reborrow; `Box::pin` coerces to
`dyn` at the return; `position` + `remove` (or `retain_mut`).

<details><summary>Reference solution</summary>

```rust
use std::future::Future;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

pub fn run_pinned<F: Future>(fut: F) -> F::Output {
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

pub fn boxed<F: Future + 'static>(fut: F) -> Pin<Box<dyn Future<Output = F::Output>>> {
    Box::pin(fut)
}

pub fn first_ready(v: &mut Vec<Pin<Box<dyn Future<Output = u32>>>>) -> Option<u32> {
    let mut cx = Context::from_waker(Waker::noop());
    for i in 0..v.len() {
        if let Poll::Ready(x) = v[i].as_mut().poll(&mut cx) {
            drop(v.remove(i)); // finished future: drop it explicitly (must_use)
            return Some(x);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn works() {
        assert_eq!(run_pinned(async { 2 + 2 }), 4);
        let mut v = vec![boxed(std::future::pending()), boxed(async { 7 })];
        assert_eq!(first_ready(&mut v), Some(7));
        assert_eq!(v.len(), 1);
        assert_eq!(first_ready(&mut v), None);
    }
}
```

</details>

---

## D7 — `join2` (12 min)

`join2(a, b)` with `A, B: Future + Unpin`, output `(A::Output, B::Output)`. Use a `MaybeDone` enum.
Test: two self-waking futures needing 3 and 5 Pendings complete together after 6 polls; a finished
child is never polled again.

**What to check:** poll both children every time (no `&&` short-circuit); outputs moved out with
`mem::replace(.., Taken)`; manual `Unpin` impl so the outputs don't need to be `Unpin`.

<details><summary>Reference solution</summary>

```rust
use std::future::Future;
use std::mem;
use std::pin::Pin;
use std::task::{Context, Poll};

enum MaybeDone<F: Future> {
    Pending(F),
    Done(F::Output),
    Taken,
}

impl<F: Future + Unpin> MaybeDone<F> {
    fn poll_done(&mut self, cx: &mut Context<'_>) -> bool {
        if let MaybeDone::Pending(f) = self {
            match Pin::new(f).poll(cx) {
                Poll::Ready(v) => *self = MaybeDone::Done(v),
                Poll::Pending => return false,
            }
        }
        matches!(self, MaybeDone::Done(_))
    }
    fn take(&mut self) -> F::Output {
        match mem::replace(self, MaybeDone::Taken) {
            MaybeDone::Done(v) => v,
            _ => unreachable!(),
        }
    }
}

pub struct Join2<A: Future, B: Future>(MaybeDone<A>, MaybeDone<B>);

impl<A: Future + Unpin, B: Future + Unpin> Unpin for Join2<A, B> {}

pub fn join2<A: Future + Unpin, B: Future + Unpin>(a: A, b: B) -> Join2<A, B> {
    Join2(MaybeDone::Pending(a), MaybeDone::Pending(b))
}

impl<A: Future + Unpin, B: Future + Unpin> Future for Join2<A, B> {
    type Output = (A::Output, B::Output);
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        let a = this.0.poll_done(cx);
        let b = this.1.poll_done(cx);
        if a && b {
            Poll::Ready((this.0.take(), this.1.take()))
        } else {
            Poll::Pending
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::task::Waker;

    struct N(u32);
    impl Future for N {
        type Output = u32;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
            if self.0 == 0 {
                return Poll::Ready(1);
            }
            self.0 -= 1;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }

    #[test]
    fn concurrent() {
        let mut j = join2(N(3), N(5));
        let mut cx = Context::from_waker(Waker::noop());
        let mut polls = 1;
        while Pin::new(&mut j).poll(&mut cx).is_pending() {
            polls += 1;
        }
        assert_eq!(polls, 6);
    }
}
```

</details>

---

## D8 — `select2` + `race` (10 min)

`select2(a, b)` resolves to `Either::Left((a_out, b))` or `Either::Right((a, b_out))`; left wins
ties. `race(a, b)` drops the loser and returns `Either<A::Output, B::Output>`. Test that the loser
of `race` has been dropped (a `Drop` impl that sets a `Cell<bool>` behind an `Rc`).

**What to check:** `Option<(A, B)>` + `take()` to move the futures out; poll order = bias; `race`
as an `async fn` whose `match` arm drops the loser.

<details><summary>Reference solution</summary>

```rust
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

#[derive(Debug, PartialEq)]
pub enum Either<L, R> {
    Left(L),
    Right(R),
}

pub struct Select2<A, B>(Option<(A, B)>);

pub fn select2<A: Future + Unpin, B: Future + Unpin>(a: A, b: B) -> Select2<A, B> {
    Select2(Some((a, b)))
}

impl<A: Future + Unpin, B: Future + Unpin> Future for Select2<A, B> {
    type Output = Either<(A::Output, B), (A, B::Output)>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let (a, b) = self.0.as_mut().expect("polled after completion");
        if let Poll::Ready(v) = Pin::new(a).poll(cx) {
            let (_, b) = self.0.take().unwrap();
            return Poll::Ready(Either::Left((v, b)));
        }
        if let Poll::Ready(v) = Pin::new(b).poll(cx) {
            let (a, _) = self.0.take().unwrap();
            return Poll::Ready(Either::Right((a, v)));
        }
        Poll::Pending
    }
}

pub async fn race<A, B>(a: A, b: B) -> Either<A::Output, B::Output>
where
    A: Future + Unpin,
    B: Future + Unpin,
{
    match select2(a, b).await {
        Either::Left((v, _loser)) => Either::Left(v),
        Either::Right((_loser, v)) => Either::Right(v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::task::Waker;

    struct Never(Rc<Cell<bool>>);
    impl Future for Never {
        type Output = ();
        fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
            Poll::Pending
        }
    }
    impl Drop for Never {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    #[test]
    fn loser_dropped() {
        let dropped = Rc::new(Cell::new(false));
        let mut fut = std::pin::pin!(race(Never(dropped.clone()), std::future::ready(5)));
        let mut cx = Context::from_waker(Waker::noop());
        assert_eq!(fut.as_mut().poll(&mut cx), Poll::Ready(Either::Right(5)));
        assert!(dropped.get());
    }
}
```

</details>

---

## D9 — Multi-task executor (20 min)

`new_executor_and_spawner() -> (Executor, Spawner)`; `Spawner::spawn(F) where F: Future<Output =
()> + Send + 'static`; `Executor::run(self)` polls tasks from an `mpsc` run queue until all senders
are gone. A task's waker re-sends the task. Test: three tasks that each push to a shared log and
`yield_now().await` twice interleave as `a0 b0 c0 a1 b1 c1`.

**What to check:** `Task { future: Mutex<Option<BoxFuture>>, queue: Sender<Arc<Task>> }`; `impl
Wake for Task`; `Waker::from(task.clone())`; set the slot to `None` on `Ready`; `drop(spawner)`
before `run` (or `run` never returns: why?).

<details><summary>Reference solution</summary>

```rust
use std::future::Future;
use std::pin::Pin;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};

type BoxFuture = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

struct Task {
    future: Mutex<Option<BoxFuture>>,
    queue: Sender<Arc<Task>>,
}

impl Wake for Task {
    fn wake(self: Arc<Self>) {
        let q = self.queue.clone();
        let _ = q.send(self);
    }
}

pub struct Executor(Receiver<Arc<Task>>);

#[derive(Clone)]
pub struct Spawner(Sender<Arc<Task>>);

pub fn new_executor_and_spawner() -> (Executor, Spawner) {
    let (tx, rx) = channel();
    (Executor(rx), Spawner(tx))
}

impl Spawner {
    pub fn spawn(&self, fut: impl Future<Output = ()> + Send + 'static) {
        let task = Arc::new(Task {
            future: Mutex::new(Some(Box::pin(fut))),
            queue: self.0.clone(),
        });
        self.0.send(task).expect("executor gone");
    }
}

impl Executor {
    pub fn run(self) {
        while let Ok(task) = self.0.recv() {
            let mut slot = task.future.lock().unwrap();
            if let Some(fut) = slot.as_mut() {
                let waker = Waker::from(task.clone());
                if fut.as_mut().poll(&mut Context::from_waker(&waker)).is_ready() {
                    *slot = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct YieldNow(bool);
    impl Future for YieldNow {
        type Output = ();
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            if self.0 {
                return Poll::Ready(());
            }
            self.0 = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }

    #[test]
    fn interleaves() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (exec, spawner) = new_executor_and_spawner();
        for name in ["a", "b", "c"] {
            let log = log.clone();
            spawner.spawn(async move {
                for i in 0..2 {
                    log.lock().unwrap().push(format!("{name}{i}"));
                    YieldNow(false).await;
                }
            });
        }
        drop(spawner);
        exec.run();
        assert_eq!(*log.lock().unwrap(), ["a0", "b0", "c0", "a1", "b1", "c1"]);
    }
}
```

</details>

---

## D10 — Async oneshot channel (12 min)

`oneshot::<T>() -> (OneshotSender<T>, OneshotReceiver<T>)`. `send(self, v)` stores the value and
wakes; the receiver is a future resolving to `Option<T>` (`None` if the sender was dropped
without sending). Thread-safe (`Arc<Mutex<..>>`), so the sender can live on another thread.

**What to check:** `send` consumes `self` (only once, enforced by types); `Drop for
OneshotSender` marks "closed" and wakes; in `send`, mark the sender as done so `Drop` doesn't
treat it as a close; wake outside the lock.

<details><summary>Reference solution</summary>

```rust
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

struct Inner<T> {
    value: Option<T>,
    closed: bool,
    waker: Option<Waker>,
}

pub struct OneshotSender<T>(Option<Arc<Mutex<Inner<T>>>>);
pub struct OneshotReceiver<T>(Arc<Mutex<Inner<T>>>);

pub fn oneshot<T>() -> (OneshotSender<T>, OneshotReceiver<T>) {
    let inner = Arc::new(Mutex::new(Inner { value: None, closed: false, waker: None }));
    (OneshotSender(Some(inner.clone())), OneshotReceiver(inner))
}

fn finish<T>(inner: &Mutex<Inner<T>>, value: Option<T>) {
    let waker = {
        let mut g = inner.lock().unwrap();
        g.value = value;
        g.closed = true;
        g.waker.take()
    };
    if let Some(w) = waker {
        w.wake();
    }
}

impl<T> OneshotSender<T> {
    pub fn send(mut self, v: T) {
        let inner = self.0.take().unwrap(); // Drop will now see None
        finish(&inner, Some(v));
    }
}

impl<T> Drop for OneshotSender<T> {
    fn drop(&mut self) {
        if let Some(inner) = self.0.take() {
            finish(&inner, None);
        }
    }
}

impl<T> Future for OneshotReceiver<T> {
    type Output = Option<T>;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<T>> {
        let mut g = self.0.lock().unwrap();
        if g.closed {
            return Poll::Ready(g.value.take());
        }
        g.waker = Some(cx.waker().clone());
        Poll::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::task::Wake;
    use std::thread;

    struct T(thread::Thread);
    impl Wake for T {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    fn block_on<F: Future>(f: F) -> F::Output {
        let mut f = std::pin::pin!(f);
        let w = Waker::from(Arc::new(T(thread::current())));
        let mut cx = Context::from_waker(&w);
        loop {
            match f.as_mut().poll(&mut cx) {
                Poll::Ready(v) => return v,
                Poll::Pending => thread::park(),
            }
        }
    }

    #[test]
    fn send_from_thread_and_close() {
        let (tx, rx) = oneshot();
        thread::spawn(move || tx.send(5));
        assert_eq!(block_on(rx), Some(5));
        let (tx, rx) = oneshot::<u8>();
        drop(tx);
        assert_eq!(block_on(rx), None);
    }
}
```

</details>

---

## D11 — `Stream` + `next()` + `Ticks` (10 min)

Define `trait Stream { type Item; fn poll_next(..) -> Poll<Option<Self::Item>>; }`, a `next(&mut s)`
future (for `S: Stream + Unpin`), and `Ticks { next, end }` that pends once (self-wake) before each
item. Then `async fn sum<S>(s: S) -> u32` with `while let Some(x) = next(&mut s).await`.

**What to check:** `Next<'a, S>` holds `&'a mut S`; `Pin::new(&mut *self.0)`; `Ready(None)` for
"finished"; Pending always paired with a wake.

<details><summary>Reference solution</summary>

```rust
use std::future::Future;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

pub trait Stream {
    type Item;
    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>>;
}

pub struct Next<'a, S>(&'a mut S);

pub fn next<S: Stream + Unpin>(s: &mut S) -> Next<'_, S> {
    Next(s)
}

impl<S: Stream + Unpin> Future for Next<'_, S> {
    type Output = Option<S::Item>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut *self.0).poll_next(cx)
    }
}

pub struct Ticks {
    next: u32,
    end: u32,
    ready: bool,
}

impl Stream for Ticks {
    type Item = u32;
    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<u32>> {
        if self.next >= self.end {
            return Poll::Ready(None);
        }
        if !self.ready {
            self.ready = true;
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        self.ready = false;
        self.next += 1;
        Poll::Ready(Some(self.next - 1))
    }
}

pub async fn sum<S: Stream<Item = u32> + Unpin>(mut s: S) -> u32 {
    let mut total = 0;
    while let Some(x) = next(&mut s).await {
        total += x;
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sums() {
        let mut f = pin!(sum(Ticks { next: 1, end: 5, ready: false }));
        let mut cx = Context::from_waker(Waker::noop());
        let out = loop {
            if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                break v;
            }
        };
        assert_eq!(out, 10);
    }
}
```

</details>

---

## D12 — `spawn_blocking` + guard-across-await fix (12 min)

Part A: `spawn_blocking(f) -> Handle<T>`: run `f` on a new thread, the handle is a future yielding
`Result<T, String>` (`Err` with the panic message if `f` panicked). Part B: from memory, write the
broken version of `async fn bump(m: Arc<Mutex<u64>>)` (guard held across `yield_now().await`),
check that a `fn require_send<F: Future + Send>(f: F)` rejects it, then fix it by scoping the guard.

**What to check:** `catch_unwind(AssertUnwindSafe(f))`; downcast payload to `&str` then `String`;
same shared-slot waker protocol as D5; for part B, name the lint (`clippy::await_holding_lock`).

<details><summary>Reference solution</summary>

```rust
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::thread;

type Slot<T> = Arc<Mutex<(Option<Result<T, String>>, Option<Waker>)>>;

pub struct Handle<T>(Slot<T>);

pub fn spawn_blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Handle<T> {
    let slot: Slot<T> = Arc::new(Mutex::new((None, None)));
    let shared = slot.clone();
    thread::spawn(move || {
        let r = catch_unwind(AssertUnwindSafe(f)).map_err(|p| {
            p.downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panic".into())
        });
        let w = {
            let mut g = shared.lock().unwrap();
            g.0 = Some(r);
            g.1.take()
        };
        if let Some(w) = w {
            w.wake();
        }
    });
    Handle(slot)
}

impl<T> Future for Handle<T> {
    type Output = Result<T, String>;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut g = self.0.lock().unwrap();
        match g.0.take() {
            Some(r) => Poll::Ready(r),
            None => {
                g.1 = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }
}

// Part B, fixed: the guard dies before the await, so the future is Send.
async fn yield_now() {}

pub async fn bump(m: Arc<Mutex<u64>>) -> u64 {
    let v = {
        let mut g = m.lock().unwrap();
        *g += 1;
        *g
    };
    yield_now().await;
    v
}

pub fn require_send<F: Future + Send>(f: F) -> F {
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::task::Wake;

    struct T(thread::Thread);
    impl Wake for T {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    fn block_on<F: Future>(f: F) -> F::Output {
        let mut f = std::pin::pin!(f);
        let w = Waker::from(Arc::new(T(thread::current())));
        let mut cx = Context::from_waker(&w);
        loop {
            match f.as_mut().poll(&mut cx) {
                Poll::Ready(v) => return v,
                Poll::Pending => thread::park(),
            }
        }
    }

    #[test]
    fn blocking_and_panics() {
        assert_eq!(block_on(spawn_blocking(|| 6 * 7)), Ok(42));
        assert_eq!(block_on(spawn_blocking(|| -> u8 { panic!("boom") })), Err("boom".into()));
        let m = Arc::new(Mutex::new(0));
        assert_eq!(block_on(require_send(bump(m))), 1);
    }
}
```

</details>
