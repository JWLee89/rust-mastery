# 12 — Observer: events, channels and listener lists

Observer lets one component announce "something happened" without knowing who cares. The classic encoding (a list of callbacks the subject calls) assumes any object may hold a pointer to any other, which Rust's ownership rules refuse. Rust programs do the same job with event queues, channels, weak listener lists and typed buses. Read this after [project 14](../projects/14-plugin-bus.md) (the event bus), [project 17](../projects/17-domtree.md) (`Rc`/`Weak` parent pointers), [project 19](../projects/19-chatd.md) (message passing) and [project 22](../projects/22-asynclib.md) (wakers, which are observers).

## The problem

A download manager reports progress. A progress bar, a logger and a rate limiter all want to know. The downloader must not import any of them.

```text
downloader.on_progress(|bytes| ...);   // who owns the thing the closure touches?
```

## The tempting-but-wrong version

Subject with a list of boxed callbacks, observers mutating their own state from inside the closure:

```rust,compile_fail E0373
struct Subject { observers: Vec<Box<dyn FnMut(u64)>> }
impl Subject {
    fn subscribe(&mut self, f: impl FnMut(u64) + 'static) { self.observers.push(Box::new(f)); }
    fn emit(&mut self, v: u64) { for o in &mut self.observers { o(v); } }
}

fn main() {
    let mut subject = Subject { observers: vec![] };
    let mut total = 0;
    subject.subscribe(|v| total += v);   // error[E0373]: closure may outlive the current function
    subject.emit(5);
    println!("{total}");                 // and you want to read `total` here, too
}
```

The compiler is saying something real: the closure borrows `total`, the subject keeps the closure, and you then want to read `total` while the subject still holds the borrow. The usual "fixes" each import a different problem:

- `Rc<RefCell<..>>` for every observer's state: works, but shared mutable state is back and a re-entrant `emit` panics with `already borrowed`.
- Observers that need the subject (to unsubscribe, or to emit again) hold a pointer back to it: a reference cycle that leaks (`Rc` cycle) or a borrow that cannot exist (`&mut Subject` inside a call to `Subject::emit`).
- Unsubscribe is awkward: closures cannot be compared, so you hand out ids, and handles that must be deregistered by hand.

## The idiomatic Rust version

Pick by *who owns the reaction*. Four idioms, from simplest to most flexible.

### A. Event queue drained by the owner (no callbacks at all)

The subject only records what happened. Whoever owns both the subject and the reactions loops over the events. There is no aliasing because nothing holds a pointer to anything.

```rust
#[derive(Debug, Clone, PartialEq)]
enum Event { Progress(u64), Done }

#[derive(Default)]
struct Downloader { pending: Vec<Event>, got: u64 }
impl Downloader {
    fn step(&mut self, n: u64) {
        self.got += n;
        self.pending.push(Event::Progress(self.got));
        if self.got >= 10 { self.pending.push(Event::Done); }
    }
    fn drain_events(&mut self) -> impl Iterator<Item = Event> + '_ { self.pending.drain(..) }
}

fn main() {
    let mut d = Downloader::default();
    let mut shown = Vec::new();   // "observers" are just the code in this loop
    let mut finished = false;
    for _ in 0..3 {
        d.step(4);
        for e in d.drain_events() {
            match e {
                Event::Progress(n) => shown.push(n),
                Event::Done => finished = true,
            }
        }
    }
    println!("{shown:?} finished={finished}");
}
```

The reactions can freely borrow `shown`, `finished`, and even `d` (after the drain iterator ends). Re-entrancy cannot happen: a reaction that wants to cause another event just calls `d.step(..)` and the next loop turn sees it. This is how game loops, GUI toolkits (message queue) and a `--trace` listing of executed instructions in [project 02](../projects/02-minivm.md) are shaped.

### B. Channels: observers on other threads or tasks

Each subscriber gets a `Receiver`. The subject owns the `Sender`s and prunes dead ones when a send fails, which also solves unsubscription: drop the receiver.

```rust
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[derive(Default)]
struct Hub<T: Clone> { subs: Vec<Sender<T>> }
impl<T: Clone> Hub<T> {
    fn subscribe(&mut self) -> Receiver<T> {
        let (tx, rx) = mpsc::channel();
        self.subs.push(tx);
        rx
    }
    fn publish(&mut self, v: T) {
        // `retain` drops senders whose receiver is gone: automatic unsubscribe.
        self.subs.retain(|s| s.send(v.clone()).is_ok());
    }
}

fn main() {
    let mut hub = Hub::<u32>::default();
    let a = hub.subscribe();
    let b = hub.subscribe();
    let ta = thread::spawn(move || a.into_iter().sum::<u32>());
    drop(b); // b unsubscribes by disappearing
    for i in 1..=4 { hub.publish(i); }
    println!("subscribers left: {}", hub.subs.len());
    drop(hub); // closes channels; `a` sees the end of its stream
    println!("sum = {}", ta.join().unwrap());
}
```

Messages are cloned per subscriber (`T: Clone`; use `Arc<T>` payloads for big ones). A slow subscriber queues without bound with `channel`; use `sync_channel(n)` to bound memory, at the price that `send` now blocks.

### C. Weak listeners: callbacks that do not keep observers alive

When observers are objects with their own lifetime and you want a method call (not a message), store `Weak` pointers. A listener that is dropped simply disappears from the list.

```rust
use std::cell::RefCell;
use std::rc::{Rc, Weak};

trait Listener { fn notify(&mut self, msg: &str); }

#[derive(Default)]
struct Subject { listeners: Vec<Weak<RefCell<dyn Listener>>> }
impl Subject {
    fn subscribe(&mut self, l: &Rc<RefCell<dyn Listener>>) { self.listeners.push(Rc::downgrade(l)); }
    fn emit(&mut self, msg: &str) {
        self.listeners.retain(|w| w.strong_count() > 0);  // prune the dead
        // Upgrade first, call second: the list is not borrowed while listeners run.
        let live: Vec<_> = self.listeners.iter().filter_map(Weak::upgrade).collect();
        for l in live {
            if let Ok(mut l) = l.try_borrow_mut() { l.notify(msg); } // skip a listener already running (re-entrancy)
        }
    }
}

struct Log(Vec<String>);
impl Listener for Log { fn notify(&mut self, m: &str) { self.0.push(m.to_string()); } }

fn main() {
    let log = Rc::new(RefCell::new(Log(vec![])));
    let as_dyn: Rc<RefCell<dyn Listener>> = log.clone();  // unsizing coercion
    let mut s = Subject::default();
    s.subscribe(&as_dyn);
    s.emit("one");
    drop(as_dyn);
    s.emit("two");
    println!("{:?}, listeners={}", log.borrow().0, s.listeners.len());
    drop(log);
    s.emit("three");
    println!("listeners after drop = {}", s.listeners.len());
}
```

Why `Weak`: with `Rc` in the list, a listener that also holds the subject forms a cycle and both leak ([project 17](../projects/17-domtree.md) shows the same trap with parent pointers). `Weak` means the *observer's owner* controls its lifetime. This is single-threaded; for threads use `Arc<Mutex<dyn Listener + Send>>` and `sync::Weak`.

### D. A typed event bus

One bus, many event *types*, handlers registered per type. The bus stores handlers type-erased and recovers the type with `TypeId` plus `downcast_ref`.

```rust
use std::any::{Any, TypeId};
use std::collections::HashMap;

type Handler = Box<dyn FnMut(&dyn Any)>;

#[derive(Default)]
struct Bus { handlers: HashMap<TypeId, Vec<Handler>> }

impl Bus {
    fn on<E: 'static>(&mut self, mut f: impl FnMut(&E) + 'static) {
        self.handlers.entry(TypeId::of::<E>()).or_default().push(Box::new(move |any| {
            if let Some(e) = any.downcast_ref::<E>() { f(e); } // always Some: keyed by TypeId
        }));
    }
    fn emit<E: 'static>(&mut self, e: E) {
        if let Some(hs) = self.handlers.get_mut(&TypeId::of::<E>()) {
            for h in hs { h(&e); }
        }
    }
}

struct Login(String);
struct Tick(u32);

fn main() {
    use std::{cell::Cell, rc::Rc};
    let ticks = Rc::new(Cell::new(0));
    let mut bus = Bus::default();
    let t = ticks.clone();
    bus.on::<Tick>(move |Tick(n)| t.set(t.get() + n));
    bus.on::<Login>(|Login(u)| println!("login: {u}"));
    bus.emit(Tick(2));
    bus.emit(Login("ann".into()));
    bus.emit(Tick(3));
    bus.emit(42u8); // nobody listens: no-op
    println!("ticks = {}", ticks.get());
}
```

Shared state between handler and caller goes through `Rc<Cell<..>>` here because the handler must be `'static`. If you would rather not use shared state at all, return to idiom A and make the bus produce a queue.

## Why this works in Rust

- **`Vec<Box<dyn FnMut>>` plus `&mut self` on `emit`** gives the subject exclusive access to its handlers during the call. A handler that tries to reach the subject again cannot, because the subject is already mutably borrowed. The compiler (or, with `RefCell`, a panic you can avoid with `try_borrow_mut`) prevents re-entrancy by construction.
- **Ownership of the channel ends decides lifetime**: a `Receiver` dropped means `send` returns `Err`, so "unsubscribe" needs no extra API.
- **`Weak` is a non-owning pointer**; `upgrade` returns `Option<Rc<_>>`, so "is the listener still alive?" is an ordinary `Option` check, not a dangling pointer.
- **`Any` + `TypeId`** gives you a safe downcast: `downcast_ref::<E>` returns `None` on a mismatch rather than reinterpreting memory.
- **Drain-then-handle** is the borrow-checker-friendly shape of every event system: *collect first, then act*, so the collection is never borrowed while the actions run.

### Avoiding re-entrancy and cycles

- Never call out while holding a borrow of your own list: snapshot (`upgrade` / `clone`) first, call second, as `emit` above does.
- Let handlers *return or enqueue* follow-up events instead of emitting directly. The dispatcher drains a `VecDeque` until empty, with a depth or count limit to detect infinite loops.
- Hold observers by `Weak`, or by `Sender`, never by a strong pointer to something that holds the subject.

## Variants and trade-offs

| Idiom | Threads | Reaction runs | Unsubscribe | Re-entrancy | Best for |
|---|---|---|---|---|---|
| Event queue drained by owner | single or any | in owner's loop | not needed | impossible | games, UIs, VMs, tests |
| `mpsc` channels | cross-thread | in the subscriber's thread | drop receiver | impossible (message) | servers, workers ([project 19](../projects/19-chatd.md)) |
| `Weak<RefCell<dyn Trait>>` | single | synchronously, in `emit` | drop the `Rc` | guard with `try_borrow_mut` | object graphs with method callbacks ([17](../projects/17-domtree.md)) |
| `Vec<Box<dyn FnMut>>` | single (or `Send`) | synchronously | by id/token | `&mut self` prevents it | small, fixed wiring ([14](../projects/14-plugin-bus.md)) |
| Typed bus (`TypeId`) | single | synchronously | by token | as above | plug-in hosts, many event kinds |

When NOT to use Observer: when there is exactly one consumer (just return the value or call a function), when order matters strictly (a callback list gives surprising ordering; use a pipeline), or when failure must propagate to the emitter (a channel or callback hides the error; return a `Result`).

## Seen in the standard library

```rust
use std::rc::{Rc, Weak};
use std::sync::mpsc;
use std::task::{Wake, Waker};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

struct Flag(AtomicBool);
impl Wake for Flag { fn wake(self: Arc<Self>) { self.0.store(true, Ordering::SeqCst); } }

fn main() {
    // Waker: the observer of async I/O. A future registers it; the event source calls `wake`.
    let flag = Arc::new(Flag(AtomicBool::new(false)));
    let waker = Waker::from(flag.clone());
    waker.wake_by_ref();
    println!("woken = {}", flag.0.load(Ordering::SeqCst));

    // Channels as a one-to-one observer link.
    let (tx, rx) = mpsc::channel();
    tx.send("event").unwrap();
    println!("{:?}", rx.try_recv());

    // Weak: a listener that can disappear.
    let strong = Rc::new(5);
    let weak: Weak<i32> = Rc::downgrade(&strong);
    println!("{:?}", weak.upgrade());
    drop(strong);
    println!("{:?}", weak.upgrade());
}
```

`std::task::Waker` (built from the `Wake` trait) is the observer interface of async Rust; the executor you build in [project 22](../projects/22-asynclib.md) is an observer loop. `mpsc` and `Weak` are the other two building blocks used above.

## Apply it

1. In [project 14](../projects/14-plugin-bus.md), `subscribe` returns a `Subscription` that `unsubscribe` consumes. Re-implement the same API on top of `mpsc` channels, where the token is the `Receiver`. *Self-check*: which version needs no `unsubscribe` method at all, and what does a publisher see when a receiver is gone?
2. In [project 14](../projects/14-plugin-bus.md), make a handler publish a follow-up event. First try calling the bus from inside the handler (observe the compile error or panic), then use the `Outbox` argument that handlers receive, or a pending-events queue. *Self-check*: what bound on the queue prevents an infinite loop?
3. In [project 17](../projects/17-domtree.md), add mutation observers on a node using `Vec<Weak<RefCell<dyn Observer>>>`. *Self-check*: write a test that drops the observer and asserts the list is pruned; what would a leak look like if you used `Rc`?
4. In [project 19](../projects/19-chatd.md) and [project 22](../projects/22-asynclib.md), identify the observer in each design (room broadcast list; `Waker`). *Self-check*: how does each handle a subscriber that has gone away?

## Checklist

- Do I need callbacks at all, or can the owner drain a queue of events?
- Who owns each observer, and does the subject keep it alive by accident?
- Is the list ever borrowed while an observer runs? Can I snapshot first?
- What happens when an observer emits an event, or unsubscribes, during dispatch?
- How does a dead observer get removed (failed send, `Weak::upgrade` returning `None`)?
- Is the payload cloned per subscriber, and should it be an `Arc<T>`?
- Is a slow subscriber able to grow memory without bound?
