# Project 14 — `plugin-bus`: an event bus and plugin host built on trait objects

You will build an in-process event bus (typed events, prioritised subscribers, a middleware chain) and a plugin host that loads, runs and unloads `Box<dyn Plugin>` objects with a well-defined lifecycle. The project is a guided tour of *dynamic dispatch*: what a trait object physically is, which traits can be used as one (dyn compatibility), how `'static` and `Send` bounds sneak into `dyn` types, how to get generic convenience on top of an object-safe core, and what you pay compared with static dispatch (which you will measure).

* **Difficulty:** ★★★★☆
* **Estimated time:** 12–16 hours over 1–2 weeks
* **Prerequisites:** [Module 05 — collections, iterators, closures](../modules/05-collections-iterators-closures/README.md), [Module 06 — traits and generics](../modules/06-traits-generics/README.md) (primary), [Module 08 — smart pointers, `Drop`, `Rc`/`Arc`](../modules/08-smart-pointers-interior-mutability/README.md). Helpful: [Module 07 — lifetimes](../modules/07-lifetimes/README.md) for the `+ 'static` rules and [Module 09 — concurrency](../modules/09-concurrency/README.md) for `Send`/`Sync` (you only need the *meaning* of the two marker traits).

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| Dyn compatibility (object safety) | `trait Plugin`, `trait Middleware`, `trait EventSink` must be usable as `dyn` | Which three kinds of members make a trait not dyn compatible, and what does `where Self: Sized` do to each? |
| Generic API over an object-safe core | `bus.subscribe::<E>(closure)` is generic; the stored thing cannot be | How do you offer a generic method on a `dyn` trait without a vtable entry? |
| Trait object layout / vtables | You measure `size_of::<&dyn T>()`, `Box<dyn T>`, `Rc<dyn T>`, and `Box<dyn FnMut>` | What are the two words in a `&dyn Trait`, and what lives in the vtable? |
| Default object lifetime bounds | `Box<dyn FnMut(&E)>` in a struct vs. `&'a dyn Plugin` in a function | What does the compiler fill in for `dyn Trait` after `Box<>` and after `&'a`? |
| `Send`/`Sync` as supertraits and bounds | `Plugin: Send`; can the bus move to another thread? | What does `dyn Plugin + Send` mean as a type, and why isn't `Send` implied? |
| Trait upcasting (stable since 1.86) | `&dyn Plugin` -> `&dyn Any` for `host.get::<MyPlugin>()`; `Box<dyn Event>` -> `Box<dyn Any>` | What did you have to write before upcasting, and what are the limits of the feature? |
| Closures as trait objects | `Box<dyn FnMut(&dyn Any) + Send>` handlers; state captured by `move` | Why `FnMut` and not `Fn`/`FnOnce`? What can a handler capture, and why `'static`? |
| `Drop` and ordering | Host drops plugins in reverse load order and calls `on_unload` exactly once | In what order do fields and `Vec` elements drop, and what happens on panic? |
| `PhantomData` and auto traits | `Subscription<E>` carries `E` without storing it | Why `PhantomData<fn(&E)>` instead of `PhantomData<E>`? |
| Static vs. dynamic dispatch cost | Benchmark: generic handler vs `dyn FnMut` vs enum dispatch | What exactly does dynamic dispatch cost on the CPU, and when is it irrelevant? |

## Ground rules

1. **No crates.** std only. (No `anymap`, `erased-serde`, `libloading`, `tokio`.)
2. **No `unsafe`.** No `transmute`, no `Any` hacks via raw pointers. Downcasting goes through `Any`.
3. **No `unwrap()`/`expect()` in `src/`** except proven-impossible cases, each with a `// INVARIANT:` comment explaining the proof. Maximum three in the crate.
4. **No `Rc<RefCell<_>>` in the core API.** The bus is single owner, `&mut self` methods. (Handlers may use `Arc<Mutex<_>>` to share state with *tests*.)
5. **No enum of all event types.** The bus must work with event types defined by *users* of your crate (integration tests in `tests/` define their own).
6. **Document every `dyn`** in your code with a comment: the trait, the pointer type, the default lifetime bound that applies, and whether `Send` is part of the type.

**Forbidden shortcuts:**

* `Vec<Box<dyn Any>>` of events with `downcast_ref` chains in a big `if let` ladder inside the bus. The point is a *typed* subscribe function that hides one downcast in one place.
* `std::any::type_name` as the routing key (not guaranteed unique/stable); route by `TypeId`.
* `dyn_clone`-style or `Clone` supertraits on `Event`. Events are borrowed during dispatch (`&E`); if a handler needs ownership it must copy what it needs, which is a design signal.
* Giving handlers `&mut EventBus` to publish follow-up events directly. Do R2's queue instead; Lab 4's compile error explains why the direct way cannot work.
* `Box<dyn Fn>` for handlers "because it is simpler". Handlers have state (counters, buffers); find out for yourself that `Fn` forces interior mutability.

## Concept labs (do these BEFORE the milestone that needs them)

### Lab 1 — before M1: dyn compatibility (deliberately broken)

```rust
trait Shape { fn area(&self) -> f64; fn dup(&self) -> Self; }
struct Sq(f64);
impl Shape for Sq { fn area(&self) -> f64 { self.0 * self.0 } fn dup(&self) -> Sq { Sq(self.0) } }
fn main() { let b: Box<dyn Shape> = Box::new(Sq(2.0)); println!("{}", b.area()); }
```

**Predict:** error code, and *which line* the note points at ("the trait is not dyn compatible because method `dup` references the `Self` type in its return type").
**Run it.** `E0038`.
**Fix it two different ways:** (a) keep `dup` but exclude it from the vtable; then check you can still call `Sq(3.0).dup().area()` on the concrete type (expected `9`). (b) replace it by a method that *is* callable through `dyn`: `fn boxed_dup(&self) -> Box<dyn Shape>`. Which of the two has a caller who cannot call `dup` through a `Box<dyn Shape>`? Write the sentence.
Second variant. Predict whether this is dyn compatible, and fix it so `&mut dyn Sink` works *and* callers still get a generic `put::<T>`:

```rust
use std::fmt::Debug;
trait Sink { fn put<T: Debug>(&mut self, t: T); }
```

(`E0038`: a generic method needs one vtable slot per instantiation, and the vtable is built before anyone knows the instantiations. Fix shape, which you must write yourself: split the API into a part that is erased (what can a `&dyn Debug` parameter do for you?) and a generic convenience layer that is excluded from the vtable. Verify with both `&mut dyn Sink` and a concrete `S.put(2)` call.)

### Lab 2 — before M1: what is a trait object, physically?

Type a `trait T { fn f(&self) {} }` and print, with `std::mem::size_of`, the sizes of: `&u8`, `&dyn T`, `Box<u8>`, `Box<dyn T>`, `Rc<dyn T>`, `&[u8]`, `Option<Box<dyn T>>`, `Box<dyn Fn(i32) -> i32>`, and `&&dyn T`.
**Predict** all nine numbers on a 64-bit machine and what the *second* word of each fat pointer is (length for the slice; for `dyn`, a pointer to what?).
**Run it.** Expected, in pairs following the order above: `8 16`, `8 16`, `16 16`, `16 16`, `8`.
**Explain:** a `&dyn T` is a (data pointer, vtable pointer) pair. The vtable holds the destructor, the size and alignment of the concrete type, and the method pointers (plus supertrait methods). `Option<Box<dyn T>>` is still 16 because the data pointer is non-null (niche). Find out where `size_of_val(&*boxed)` gets its answer for a `Box<dyn T>`.

### Lab 3 — before M2: the hidden `'static` (deliberately broken)

```rust
struct Bus { subs: Vec<Box<dyn FnMut(i32)>> }
fn main() {
    let mut bus = Bus { subs: Vec::new() };
    let mut total = 0;
    bus.subs.push(Box::new(|x| total += x));
    for s in bus.subs.iter_mut() { s(5); }
    println!("{}", total);
}
```

**Predict:** the codes (there are two errors: one is about `total` not living long enough, the other about reading it while a closure still mutably borrows it). Which phrase in the type of `subs` caused the first one? (`dyn FnMut(i32)` inside a `Box` in a struct field means `dyn FnMut(i32) + 'static`.)
**Run it.** `E0597` and `E0502`.
**Fix it in two different ways:** (a) make the closure own its counter and read the result differently (e.g. through a shared `Arc<AtomicI32>` clone); (b) change the field's type to `Vec<Box<dyn FnMut(i32) + 'a>>` with `struct Bus<'a>`, and see what that does to every function that mentions `Bus`. Which would you ship in a plugin system where plugins outlive the call that registered them, and why?
Then predict whether this compiles, and what the difference is: `struct H<'a> { p: &'a dyn std::fmt::Debug, b: Box<dyn std::fmt::Debug> }` constructed from an `&'a i32` for both fields. (It does not: the `Box<dyn Debug>` defaults to `'static`. The error has no code: read it.)

### Lab 4 — before M3: upcasting and `Send`

Part A. Type `trait Base { fn name(&self) -> String; }`, `trait Plugin: Base { fn run(&self); }`, a struct implementing both, and `fn show(b: &dyn Base)`. In `main`, create `Box<dyn Plugin>` and pass `&*boxed` to `show`.
**Predict:** does it compile on your toolchain? (Trait upcasting coercion is stable since Rust 1.86.) Change `Base` to `Any` and then `downcast_ref::<Concrete>()` the upcast reference. **Explain** what the older `fn as_any(&self) -> &dyn Any` pattern did and why you do not need it. Then, with a version of the trait that has *no* `Send` supertrait, try coercing `&dyn P` to `&(dyn P + Send)` and the reverse direction. **Predict** which direction compiles (expect: dropping `+ Send` works; adding it is an error, `E0308`). Why can a coercion forget an auto trait but never invent one? Finally, make `Send` a supertrait and retry both directions: what changed?

Part B (deliberately broken):

```rust
use std::rc::Rc;
use std::thread;
fn main() {
    let r = Rc::new(1);
    let h = thread::spawn(move || println!("{}", r));
    h.join().unwrap();
}
```

**Predict** the code and the line that says *why*. **Run it:** `E0277` (`Rc<i32>` cannot be sent between threads safely). **Fix it** by changing one type. Then write a function `fn assert_send<T: Send>() {}` and check `Box<dyn Plugin>` vs `Box<dyn Plugin + Send>`. Conclude: if `Plugin` has `Send` as a *supertrait* (`trait Plugin: Send`), is `Box<dyn Plugin>` `Send`? Test your answer.

### Lab 5 — before M5: `PhantomData` and auto traits

```rust
use std::marker::PhantomData;
use std::rc::Rc;
struct A<E> { id: u32, _m: PhantomData<E> }
struct B<E> { id: u32, _m: PhantomData<fn(&E)> }
fn is_send<T: Send>() {}
fn main() { is_send::<B<Rc<i32>>>(); is_send::<A<Rc<i32>>>(); }
```

**Predict:** which of the two calls fails? What is `size_of::<A<Rc<i32>>>()`? **Run it** (expect `E0277` on the `A` call, and only that one; because the crate then fails to compile, print the two `size_of` values from a second program that omits the `is_send` calls: both sizes are 4). **Explain:** `PhantomData<E>` makes the compiler pretend the struct *owns* an `E` (drop-check, auto traits, variance all follow). `PhantomData<fn(&E)>` records "this type is *used with* `E`" but is `Send + Sync` regardless of `E` and contravariant in `E`. Which one do you want for `Subscription<E>`, an id that merely *labels* a handler for `E`?

## Requirements

**R1. Events and typed subscription.**

```rust
pub trait Event: std::any::Any + Send {}          // or a blanket impl; justify
pub struct SubId(u64);                              // opaque, Copy
pub struct Subscription<E> { /* id + PhantomData */ }
impl EventBus {
    pub fn new() -> Self;
    pub fn subscribe<E: Event>(&mut self, priority: i32, f: impl FnMut(&E, &mut Outbox) + Send + 'static) -> Subscription<E>;
    pub fn unsubscribe<E: Event>(&mut self, s: Subscription<E>) -> bool;   // consumes: double unsubscribe is a compile error
    pub fn publish<E: Event>(&mut self, e: E) -> DispatchReport;
}
```

Handlers run in **descending priority**, ties broken by subscription order (stable). A handler for `E` is invoked only for events of exactly type `E` (no subtyping, no inheritance).

**R2. Follow-up events via an outbox.** Handlers receive `&mut Outbox`; `outbox.send(ev)` queues `Box<dyn Event>`. Pitfall: `Box<dyn Event>` itself satisfies a blanket `Event` impl, so a generic `send<E: Event>` handed an already-boxed event wraps it in a second box and routes by the type id of `Box<dyn Event>`; decide how you avoid that. After the current event's handlers finish, queued events are dispatched FIFO. A cascade limit (default 1000 events per `publish`, counting the original event, so a self-re-sending handler dispatches exactly 1000 events) stops infinite loops and is reported in the `DispatchReport` (field names yours).

**R3. Middleware.** `pub trait Middleware: Send { fn name(&self) -> &str; fn handle(&mut self, ev: &dyn Event, next: &mut Next<'_>) -> Flow; }` (adjust the signature if you find a better one; defend it). A middleware may (a) call `next.run(ev)` to continue, (b) not call it (drop the event), (c) do work after `next.run` returns. Order: registration order, outermost first. Provide three built-ins: `Logger` (records `name` of each event and "after" marker into a shared log), `Filter` (drops events whose `TypeId` is on a deny-list), and `RateLimit { max: usize }` (lets through the first `max` events then drops).

**R4. Plugins.**

```rust
pub trait Plugin: std::any::Any + Send {
    fn name(&self) -> &str;
    fn on_load(&mut self, ctx: &mut Ctx<'_>) -> Result<(), PluginError>;
    fn on_unload(&mut self) {}
}
pub struct Host { /* bus, plugins in load order */ }
impl Host {
    pub fn load(&mut self, p: Box<dyn Plugin>) -> Result<(), PluginError>;
    pub fn unload(&mut self, name: &str) -> Result<(), PluginError>;
    pub fn get<P: Plugin>(&self) -> Option<&P>;
    pub fn get_mut<P: Plugin>(&mut self) -> Option<&mut P>;
    pub fn bus(&mut self) -> &mut EventBus;
}
```

`Ctx` lets a plugin subscribe (the host records the `SubId`s per plugin so that `unload` can remove them), add middleware, and read the plugin's own name. If `on_load` returns `Err`, everything the plugin registered during that call is rolled back, and `on_unload` is **not** called. Duplicate plugin names are rejected. `unload` calls `on_unload` exactly once and removes the plugin's subscriptions. `impl Drop for Host` unloads remaining plugins in **reverse** load order.

**R5. Introspection.** `bus.handler_count::<E>()`, `bus.stats()` returning for each event type name the number of publishes and deliveries (store `std::any::type_name::<E>()` *for display only*).

**R6. Benchmark binary.** `src/bin/dispatch_bench.rs` compares per-event cost of: (a) your bus with 1, 4, 16 handlers; (b) a hand-written generic path `fn dispatch<H: FnMut(&Ping)>(h: &mut H, n)`; (c) `&mut dyn FnMut(&Ping)`; (d) an `enum Handler { A(..), B(..) }` match. Use `std::hint::black_box` on inputs and outputs, `Instant`, at least 10M iterations, and print ns/event.

**Example (integration test).** `Counter` and `Audit` push only `"counter:ping"`/`"audit:ping"` on a `Ping` and `"counter:unload"`/`"audit:unload"` from `on_unload`; they log nothing in `on_load`, otherwise the first assertion's exact contents differ. The `?` needs a test returning `Result<(), PluginError>`, so give `PluginError` at least `Debug`.

```text
let mut host = Host::new();
host.load(Box::new(Counter::new(log.clone())))?;      // subscribes to Ping at priority 0
host.load(Box::new(Audit::new(log.clone())))?;        // subscribes to Ping at priority 10
host.bus().publish(Ping(1));
assert_eq!(*log.lock().unwrap(), ["audit:ping", "counter:ping"]);   // priority 10 runs first
drop(host);
assert_eq!(*log.lock().unwrap().last().unwrap(), "counter:unload");  // reverse load order: audit unloads first, counter last
```

## Milestones

| # | What | Done when | Think first (DESIGN.md) | Checkpoint question |
|---|---|---|---|---|
| M1 | Erased handler core: `HashMap<TypeId, Vec<Entry>>`, `Entry { id, priority, handler: Box<dyn FnMut(&dyn Any, &mut Outbox) + Send> }`, plus typed `subscribe::<E>` wrapper that downcasts | R1 tests: ordering, exact-type match, unsubscribe | What is the type of the *stored* closure vs the *user's* closure? Where does the downcast live and what does it do on failure? Is the user's closure `'static`? Why must it be? | Why must `subscribe` take `impl FnMut(&E)` (generic) while `Entry` stores `Box<dyn FnMut(&dyn Any)>`? |
| M2 | Outbox and cascade handling | Cascade tests including the limit | While iterating the handler list for `E`, a handler wants to send an event. Why can it not call `bus.publish`? Write the borrow conflict as two lines. | Where is the queue stored and who drains it? |
| M3 | Middleware chain with `Next` | R3 built-ins pass tests incl. the onion order (before-a, before-b, handler, after-b, after-a) | How can `Next` represent "the rest of the chain, then the dispatcher"? Is it a slice of `Box<dyn Middleware>` plus a closure, an index, or a recursion? What are the lifetimes? | Why does a `Middleware` take `&dyn Event` and not `&E`? |
| M4 | `Plugin` trait, `Host`, `Ctx`, load/unload/rollback | R4 tests including failing `on_load` rollback | `Plugin` is held as `Box<dyn Plugin>`: list which members of your trait are dyn compatible. What does `Ctx` borrow, and for how long? Why can `Ctx<'_>` not outlive `on_load`? | What does `host.get::<P>()` do under the hood and what could go wrong? |
| M5 | `Subscription<E>` with `PhantomData`; `Drop for Host`; panic safety | Reverse-order drop test; test that a panicking `on_unload` still lets other plugins unload (`catch_unwind`) | In what order does Rust drop `Vec<Box<dyn Plugin>>` elements by default? Do you want that order? What if `on_unload` panics during `Drop`? | Why can `Drop` not return a `Result`, and what does that say about cleanup design? |
| M6 | Introspection, `Send` support, benchmark, DESIGN.md | `Host: Send` asserted by a compile-time test; bench table recorded | Which fields stop `Host` from being `Send`? Which trait bounds in your public API enforce it? | Which measurement surprised you, and what would you need to change to make dynamic dispatch lose by 10x? |

## Implementation guidance

### Suggested layout (signatures only)

```rust
// event.rs
pub trait Event: std::any::Any + Send {}
impl<T: std::any::Any + Send> Event for T {}                 // decision 1

// bus.rs
type ErasedHandler = Box<dyn FnMut(&dyn std::any::Any, &mut Outbox) + Send>;
struct Entry { id: SubId, owner: Option<PluginId>, priority: i32, handler: ErasedHandler }
pub struct EventBus { /* by_type: HashMap<TypeId, Vec<Entry>>, middleware: Vec<Box<dyn Middleware>>, next_id: u64 */ }
pub struct Outbox { /* Vec<Box<dyn Event>>: why not Box<dyn Any + Send>? what could the middleware chain no longer receive? */ }
impl Outbox { pub fn send<E: Event>(&mut self, e: E); }

// middleware.rs
pub enum Flow { Continue, Dropped }
pub struct Next<'a> { /* rest: &'a mut [Box<dyn Middleware>], sink: &'a mut dyn FnMut(&dyn Event) */ }
impl Next<'_> { pub fn run(&mut self, ev: &dyn Event) -> Flow; }

// plugin.rs
pub struct Ctx<'a> { /* bus: &'a mut EventBus, owner: PluginId */ }
impl Ctx<'_> { pub fn subscribe<E: Event>(&mut self, priority: i32, f: impl FnMut(&E, &mut Outbox) + Send + 'static) -> SubId; }
```

Think about `Event`'s `dyn` form: to route an `&dyn Event` you need its `TypeId`, but you are holding a *trait object*. How do you get the `TypeId` of the concrete type behind `&dyn Event`? (Lab: `Any::type_id` called through the vtable, and the `Box<dyn Any>` pitfall from Project 11's Lab 1 if you did it.)

### Key design decisions (choose, then justify in DESIGN.md)

1. **Blanket `impl<T: Any + Send> Event for T` vs opt-in `impl Event for Ping {}`.** Blanket means `i32` and `String` are events and a user cannot attach extra data to the trait later; opt-in gives you a place to add `const NAME` (which then breaks dyn-compatibility for `dyn Event`; why?). Pick one.
2. **How does `Next` hold the rest of the chain?** (i) `&mut [Box<dyn Middleware>]` split with `split_first_mut` at each step: recursion, borrows nest naturally. (ii) an index plus `&mut Vec<..>`: you cannot borrow one element mutably and the vector at once. (iii) take the middleware out of the bus for the duration (`mem::take`) and put it back: what if a middleware panics? Compare error codes you expect from each.
3. **`Send` placement.** `Event: Send`, `Plugin: Send`, handler closures `+ Send`, middleware `: Send`. For each, state what *usability* you buy (the bus can move to a worker thread) and what *restriction* you impose (no `Rc` in handlers). Could `Send` be a bound on `EventBus::new_send()` instead? Why not?
4. **`&dyn Event` vs `&dyn Any` as the erased event type.** After upcasting, either works. What does `dyn Event` give a middleware that `dyn Any` does not?
5. **Plugin state vs. closure state.** The closure registered in `on_load` must be `'static`, but `&mut self` is not. How does a plugin's handler update the plugin's own fields? List at least three options (`Arc<Mutex<State>>` shared with the plugin; a state struct *moved into* the closure with the plugin later retrieving it via an event; storing results in the outbox) and the trade-offs. Try the first compile attempt `move |_e| self.count += 1` (with `self: &mut Self`) and read the resulting lifetime error ("lifetime may not live long enough", which has no error code): which lifetime does the closure capture, and what does `Box<dyn FnMut(..)>` demand?
6. **Priority storage.** Sorted `Vec<Entry>` insertion (O(n) per subscribe, O(1) per iteration) vs sort-on-publish vs `BTreeMap<(Reverse<i32>, SubId), Entry>`. Say which operation you optimise and why.

Panic-safety note for M5: `catch_unwind` requires its closure to be `UnwindSafe`, and a closure holding `&mut` plugin state is not. Find out what `std::panic::AssertUnwindSafe` promises, and write in DESIGN.md why it is (or is not) justified for your host.

### Compiler errors you WILL hit

* **`E0038`** the moment you add `fn clone_box(&self) -> Self` or a generic method to `Plugin`. See Lab 1.
* **`E0310` "the parameter type `E` may not live long enough"** in `subscribe<E>` when you box the closure that mentions `E`. The compiler wants `E: 'static`; `Event: Any` supplies it (as `Any: 'static`), which is why putting `Any` as a *supertrait* is the usual choice.
* **`E0277` "`dyn Plugin` cannot be sent between threads safely"** when you put a `Box<dyn Plugin>` in a struct you `thread::spawn`. Fix shape: `Plugin: Send`, or spell `Box<dyn Plugin + Send>` everywhere (and discuss which is more robust).
* **`E0499` / `E0502` in the dispatch loop** when you iterate `self.by_type.get_mut(&tid)` and call `self.something()` inside. You hold a `&mut` to a field while borrowing the whole `self`. Fix shape: split the struct into disjoint fields and destructure `let EventBus { by_type, outbox, .. } = self;` or move the queue into a separate local.
* **`E0382` "use of moved value"** when `Subscription<E>` is consumed by `unsubscribe` and then reused: the compiler is enforcing "unsubscribe at most once". If your type were `Copy`, that guarantee would vanish: write down why you must not derive `Copy`/`Clone`.
* **`E0502` building `Next`:** you hold `&mut self.middleware` and also want `&mut self.by_type` for the sink closure. Same disjoint-fields fix.
* **`E0599` "method `downcast_ref` not found for `Box<dyn Plugin>`"**, or "found but trait bound not satisfied": `downcast_ref` is an inherent method on `dyn Any`, not on `dyn Plugin`. Fix shape: upcast first (Lab 4A).
* **"`dyn Plugin` is not `Sized`"** (`E0277`) when you write `fn load(&mut self, p: dyn Plugin)` or `Vec<dyn Plugin>`. A trait object can only live behind a pointer.

### Hints

<details><summary>Hint 1: nudge — storing "a closure for each event type"</summary>

You need *one* type to store, but the user's closure has a different type for every `E`. Write a closure *of your own* that takes `&dyn Any`, downcasts to `&E`, and calls the user's closure. That wrapper is what you box.
</details>

<details><summary>Hint 2: concept pointer — what is the `TypeId` of `&dyn Event`?</summary>

`Event: Any` gives every event a `type_id` method callable through the vtable. Call it on the *trait object* (`(*ev).type_id()`), not on a reference to a reference or a `Box`. Test with a `Ping` and a `Box<Ping>` and print both.
</details>

<details><summary>Hint 3: concept pointer — recursion over a slice</summary>

`let Some((first, rest)) = self.rest.split_first_mut() else { /* end of chain: call the sink, then return (a let-else block must diverge) */ };` gives you a `&mut Box<dyn Middleware>` and a `&mut [..]` that do not overlap. Build a new `Next` from `rest` and call `first.handle(ev, &mut next)`. The borrow checker accepts this because the two halves are disjoint *by construction*.
</details>

<details><summary>Hint 4: concept pointer — rollback on failed load</summary>

Record how many subscriptions/middleware existed before `on_load`; or give `Ctx` its own `Vec<SubId>` log, and on `Err` iterate over the log calling `bus.remove(id)`. Which of the two works if `on_load` *panics*? (Neither; discuss, and decide whether you care.)
</details>

<details><summary>Hint 5: shape of the solution — `get::<P>()`</summary>

Iterate over `self.plugins`; for each `&Box<dyn Plugin>` get a `&dyn Any` by upcasting (`&**b`), then `downcast_ref::<P>()`. `P: Plugin` (so `P: 'static` via `Any`) is why this compiles. Return the first hit. Think about what happens with two plugins of the same Rust type but different names.
</details>

## Acceptance criteria

* `cargo test` passes with at least: `priority_order_then_insertion_order`, `exact_type_only`, `unsubscribe_removes_handler`, `cascade_is_fifo`, `cascade_limit_reported`, `middleware_onion_order`, `middleware_can_drop`, `rate_limit_counts`, `plugin_load_unload_lifecycle`, `failed_on_load_rolls_back_and_skips_on_unload`, `duplicate_plugin_name_rejected`, `host_drop_reverse_order`, `panicking_on_unload_does_not_skip_others`, `get_plugin_by_type`, and a compile-time assertion `fn _assert_send() { fn s<T: Send>() {} s::<Host>(); s::<Subscription<std::rc::Rc<i32>>>(); }`.
* `tests/` contains an integration test that defines *its own* event types and plugins using only the public API.
* `cargo clippy --all-targets -- -D warnings` is clean. No `#[allow(clippy::type_complexity)]` without first introducing a `type` alias.
* `grep -rn unsafe src/` is empty; `grep -rnE "unwrap\(|expect\(" src/` shows at most three hits, each with an `INVARIANT:` comment.
* DESIGN.md contains the output of Lab 2 (all nine sizes) and the benchmark table (ns/event for (a)-(d), release mode, with machine description). Explain every number's *direction* (which is faster) in terms of vtable indirection, inlining, and the `HashMap<TypeId, _>` lookup; do not claim a ratio you did not measure.
* A test with a handler that panics: document and test what state the bus is in afterwards (is the `Vec<Entry>` still intact? Did you `mem::take` it?).

## Reflection (write in DESIGN.md)

1. List the three kinds of trait members that make a trait not dyn compatible, in your own words, and for each name the vtable problem it causes.
2. Explain the default lifetime bound in `Box<dyn Plugin>`, `&'a dyn Plugin`, and `Rc<dyn Plugin>`, and give a situation where you need to write `+ 'a` explicitly.
3. **What would break if you changed `Plugin: Send` to no `Send` bound at all?** Show which line of your `Host: Send` assertion stops compiling and which user plugin becomes legal.
4. **How would this look in your first language and why is the Rust version different?** (Interfaces + reflection/`instanceof`, a dictionary of callbacks keyed by class?) What checks does Rust do at compile time that are runtime casts there, and what cost does the Rust trait-object approach avoid (or add)?
5. Why must `subscribe` be generic over `E` but the stored handler not? Where does monomorphization end and the vtable begin in your design?
6. Why is it sound for `host.get::<P>()` to return `Option<&P>` when the plugin is stored as `Box<dyn Plugin>`? What property of `TypeId` and `Any` makes the downcast safe, and what would happen if `Plugin` were not `'static`?
7. A middleware panics halfway through the chain. Trace which `Drop` impls run, in what order, and whether the bus is still usable.
8. Dynamic dispatch "costs an indirect call": summarise your benchmark in two sentences, including one case where the cost does not matter and one where it does.

## Stretch goals

1. **RAII subscription guards** that unsubscribe on `Drop` (needs shared ownership of the bus's table: `Rc<RefCell<..>>` or `Arc<Mutex<..>>` plus `Weak`). Compare ergonomics with the consuming `unsubscribe(Subscription<E>)` design (preview of [Module 08](../modules/08-smart-pointers-interior-mutability/README.md) in depth).
2. **Threaded bus:** `Arc<Mutex<EventBus>>`, a worker thread with `mpsc::Receiver<Box<dyn Event>>`, and a test that publishes from 4 threads. What does `Event: Send` buy; what would you need for handlers to also be `Sync` (preview of [Module 09](../modules/09-concurrency/README.md))?
3. **Async handlers:** `Box<dyn FnMut(&E) -> Pin<Box<dyn Future<Output = ()> + Send>>>`; what lifetime issue appears when the future borrows `&E`? (HRTB, preview of [Module 10](../modules/10-async/README.md).)
4. **Static plugin registry macro:** `plugins![Counter, Audit]` that expands to the `load` calls (preview of [Module 12](../modules/12-macros-and-advanced-types/README.md)).
5. **Make the vtable visible:** implement a hand-written `struct DynPlugin { data: *mut (), vtable: &'static PluginVTable }` in a *scratch crate* for one method, to see what the compiler generates for you (preview of [Module 11](../modules/11-unsafe-and-internals/README.md); this is the only place `unsafe` is allowed in this project, and it must not be in the main crate).
6. **Typed topics:** `Topic<E>` handles with `publish_to(&Topic<E>, E)` so wrong-type publishes are compile errors even for erased paths; discuss what the type parameter buys when the underlying channel is untyped.

## Further reading

* The Rust Book: the trait-objects section of "Object-Oriented Programming Features of Rust", "Closures" (the `Fn` traits), and "Advanced Traits" (supertraits, newtype pattern). Chapter numbers shift between editions.
* The Rust Reference: "Trait objects" (including "Trait object lifetime bounds"), "Dyn compatibility", "Type cast expressions / Trait upcasting".
* The Rustonomicon: "Exotically Sized Types", "PhantomData", "Drop Check", "Send and Sync".
* std docs: `std::any::Any`, `std::marker::PhantomData`, `std::mem::size_of_val`, `std::panic::catch_unwind`, `std::hint::black_box`.
* Jon Gjengset, *Rust for Rustaceans*, ch. 2 (types, trait objects, dyn compatibility) and ch. 3 (designing interfaces), if you have a copy.
