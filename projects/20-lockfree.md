# Project 20 — `lockfree`: concurrency primitives built from atomics, one memory-ordering argument at a time

You will build the primitives that `std::sync` hides: a **spinlock**, a **ticket lock**, a **Treiber stack**
(with the ABA problem *demonstrated deterministically* and then fixed with tagged indices over an arena),
a bounded **SPSC ring buffer**, and a **`Once`/`OnceCell`**. Every one of them is small, and every
one is wrong in an interesting way until you can write down *why* each atomic operation has the ordering it has. The
project's deliverable is not the code, it is the **safety argument** attached to every `unsafe`
and every non-`SeqCst` ordering.

**Difficulty:** ★★★★★ · **Estimated time:** 18–26 hours ·
**Prerequisites:** [Module 08 — smart pointers & interior mutability](../modules/08-smart-pointers-interior-mutability/README.md) (`UnsafeCell`, `Cell`),
[Module 09 — concurrency](../modules/09-concurrency/README.md) (threads, `Arc`, `Mutex`, atomics intro),
[Module 11 — unsafe & internals](../modules/11-unsafe-and-internals/README.md) (read first the sections on `unsafe` contracts and `MaybeUninit`).
Strongly recommended: do [project 19, `chatd`](19-chatd.md) first.

## What you will learn

| Rust concept | Where it bites in THIS project | The question you must be able to answer afterward |
|---|---|---|
| `std::sync::atomic::Ordering` (`Relaxed`, `Acquire`, `Release`, `AcqRel`, `SeqCst`) | Every load/store/CAS in all five primitives | For each atomic op in your code: which other op does it synchronise with, and what data does that make visible? |
| Happens-before | Spinlock unlock -> next lock; ring `tail` publish -> consumer read | Write the happens-before edge as a sentence: "this store-Release is read by that load-Acquire, so writes before the first are visible after the second." |
| `compare_exchange` vs `compare_exchange_weak`, `fetch_update` | Treiber push/pop, `Once` state machine, ticket claim | Why may `_weak` fail spuriously, and why is that free to ignore inside a loop but not outside? What are legal *failure* orderings? |
| `UnsafeCell<T>` | The only way to get `&mut T` from `&Self` without UB | Why does `UnsafeCell` opt out of the optimiser's "behind `&` it is immutable" assumption, and what exactly is still UB? |
| `unsafe impl Send/Sync` with a written safety argument | `SpinLock<T>: Sync where T: Send` | Why `T: Send` and not `T: Sync` for a lock? What would `Sync` on the *wrong* bound permit? |
| `MaybeUninit<T>` and `Drop` correctness | SPSC ring slots, `Once` value | Which slots are initialised at any moment, and how does `Drop` know? |
| The ABA problem | Treiber stack | Why does a successful CAS not mean "nothing changed"? How do tagged indices make "same value" mean "same history"? |
| False sharing and `#[repr(align(N))]` | Ring `head`/`tail`, ticket counters | How do you measure it, and why is it invisible in a single-threaded benchmark? |
| Auto-trait reasoning (`Send`, `Sync`, `!Send` for raw pointers) | Handle types for ring `Producer`/`Consumer` | Why is `Producer<T>: Send` correct, and what actually prevents two threads pushing at once: the absence of `Sync`, or the `&mut self` receiver? |
| Testing concurrent code without a model checker | Stress tests, litmus tests, `Miri` | What does a passing stress test prove, and what does it never prove? |

## Ground rules

1. **Std only.** No `crossbeam`, `parking_lot`, `loom`, `atomic`-wrapper crates. (You may *read* `std`'s `Mutex` and `crossbeam`'s sources after your own version works.)
2. **Every atomic operation carries a comment** of the form `// ORDERING: <why this ordering, which op it pairs with>`. `SeqCst` is allowed, but the comment must say what weaker ordering you considered and why it is insufficient (or that you chose simplicity, explicitly).
3. **Every `unsafe` block carries a `// SAFETY:` comment** naming the invariant it relies on and where that invariant is established.
4. **Start with `SeqCst` everywhere**, make all tests pass, and only then weaken ordering *one operation at a time*, with a written justification and the stress tests re-run. Keep the commit history: it is part of the deliverable.
5. **No raw-pointer hazard tricks** (hazard pointers, epoch reclamation, `Box::into_raw` nodes) in the main track. The Treiber stack lives on an arena with `u32` indices. (An unsafe raw-pointer variant is stretch goal 1.)
6. **No `Mutex`/`RwLock`/`Condvar`** inside any primitive (they are the thing you are replacing), except in test harness code.
7. **Public APIs are safe.** All `unsafe` is private to the module that can justify it.

**Forbidden shortcuts (and why):**

| Do not use | Why |
|---|---|
| `std::sync::Once`/`OnceLock` inside `lockfree::Once` | It is what you are rebuilding. Use it only as the *oracle* in tests. |
| `thread::sleep` in spin loops | A spinlock sleeping is not a spinlock; measure the real cost. Use `std::hint::spin_loop()` and, in the *test harness only*, `thread::yield_now()`. |
| `static mut` | A data race factory; the compiler's `static_mut_refs` lint exists for a reason. |
| `Box::leak`/`mem::forget` to avoid designing `Drop` | Miri will report the leak; you must define who frees what. |
| Copying orderings from `std`/`crossbeam` sources before you wrote your own argument | The learning is in deriving them. Check afterward. |
| Trusting "the test never failed" on x86-64 | x86-64's hardware ordering is stronger than Rust's. Weak orderings often "work" there. Test on ARM (Apple Silicon, a Raspberry Pi, or CI `aarch64`) and under Miri. |

## Concept labs

Do each lab BEFORE the milestone that needs it. Type snippets by hand in a scratch directory under `/tmp` (not your project) and write your **Predict** answer down before running.

### Lab A — Message passing: the Release/Acquire pair (before M1)

```rust
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::thread;
static DATA: AtomicU32 = AtomicU32::new(0);
static FLAG: AtomicBool = AtomicBool::new(false);
fn main() {
    let w = thread::spawn(|| {
        DATA.store(42, Relaxed);
        FLAG.store(true, Release);
    });
    let r = thread::spawn(|| {
        while !FLAG.load(Acquire) { std::hint::spin_loop(); }
        assert_eq!(DATA.load(Relaxed), 42);
        println!("reader saw 42");
    });
    w.join().unwrap();
    r.join().unwrap();
}
```

**Predict:** can the assert ever fail? **Run it.** Always passes. **Explain** in two sentences using "synchronises-with" and "happens-before". Now change the flag operations to `Relaxed`/`Relaxed` and predict again: *the program is now allowed to fail even if you never see it do so*. Write down why "I ran it a million times" is not an argument (x86-64 hardware makes this variant look correct). Try `MIRIFLAGS="-Zmiri-many-seeds=0..32" cargo +nightly miri run`: Miri's weak-memory emulation can expose such bugs, but a single seed usually will not, so use many seeds (the assert fired on a minority of 32 seeds when this was checked).

### Lab B — Store buffering: where only `SeqCst` helps (before M2)

```rust
use std::sync::atomic::{AtomicU32, Ordering::{self, *}};
use std::sync::Barrier;
use std::thread;

fn trial(o: Ordering, rounds: usize) -> usize {
    let xs: Vec<AtomicU32> = (0..rounds).map(|_| AtomicU32::new(0)).collect();
    let ys: Vec<AtomicU32> = (0..rounds).map(|_| AtomicU32::new(0)).collect();
    let bar = Barrier::new(2);
    let (r1, r2) = thread::scope(|s| {
        let a = s.spawn(|| (0..rounds).map(|i| { bar.wait(); xs[i].store(1, o); ys[i].load(o) }).collect::<Vec<_>>());
        let b = s.spawn(|| (0..rounds).map(|i| { bar.wait(); ys[i].store(1, o); xs[i].load(o) }).collect::<Vec<_>>());
        (a.join().unwrap(), b.join().unwrap())
    });
    r1.iter().zip(&r2).filter(|(a, b)| **a == 0 && **b == 0).count()
}
fn main() {
    println!("Relaxed: both-zero in {} of 200000", trial(Relaxed, 200_000));
    println!("SeqCst:  both-zero in {} of 200000", trial(SeqCst, 200_000));
}
```

(The function applies one `Ordering` to both the store and the load, so only `Relaxed` and `SeqCst` are legal: `Acquire` on a store or `Release` on a load would panic at run time. Extend the function to take separate store/load orderings and try `Release` + `Acquire`.) **Predict:** which line can print a non-zero count, and what does "both read 0" mean about the order in which the two threads' operations happened? **Run it** (on the author's Apple-silicon machine both lines print 0: the race window is tiny, a *useful* result: absence of a failing run is not evidence). **Explain:** `SeqCst` imposes one global order on all `SeqCst` operations, so "both stores happened after the other thread's load" is impossible. Release/Acquire does not forbid the outcome. Try raising the round count, shrinking the work between barriers, or pinning nothing; then record what you saw and on which CPU. Miri is the reliable way to *see* the forbidden outcome: with a small round count (say 60) and `MIRIFLAGS="-Zmiri-many-seeds=0..16" cargo +nightly miri run`, `Relaxed` reports both-zero in a large fraction of rounds while `SeqCst` reports 0 on every seed.

### Lab C — Lost updates and `compare_exchange` (before M1)

```rust
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::thread;
fn main() {
    let lost = AtomicUsize::new(0);
    let good = AtomicUsize::new(0);
    thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| for _ in 0..100_000 {
                let v = lost.load(Relaxed);
                lost.store(v + 1, Relaxed);
                good.fetch_add(1, Relaxed);
            });
        }
    });
    println!("load+store: {}  fetch_add: {}", lost.load(Relaxed), good.load(Relaxed));
}
```

**Predict** both numbers (first: less than 400000 and different each run; second: exactly 400000). **Run it.** **Explain:** each atomic operation is atomic, but *two* are not one. Reimplement the increment with a `compare_exchange_weak` loop (type it from scratch) and count the number of failed attempts per thread with a local `u64`. Then read the docs on legal failure orderings: a failed CAS does not write, so `Release`/`AcqRel` are not allowed as the failure ordering. With a constant ordering the `invalid_atomic_ordering` lint **rejects it at compile time**; with a runtime-computed ordering you get a panic (`there is no such thing as a release failure ordering`). Provoke both.

### Lab D — False sharing, measured (before M5)

```rust
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::{mem, thread, time::Instant};
#[repr(align(64))]
struct Padded(AtomicU64);
struct Packed { a: AtomicU64, b: AtomicU64 }
const N: u64 = 20_000_000;
fn main() {
    println!("size/align Padded = {}/{}", mem::size_of::<Padded>(), mem::align_of::<Padded>());
    println!("size Packed = {}", mem::size_of::<Packed>());
    let p = Packed { a: AtomicU64::new(0), b: AtomicU64::new(0) };
    let t = Instant::now();
    thread::scope(|s| {
        s.spawn(|| for _ in 0..N { p.a.fetch_add(1, Relaxed); });
        s.spawn(|| for _ in 0..N { p.b.fetch_add(1, Relaxed); });
    });
    println!("packed: {:?}", t.elapsed());
    let q = [Padded(AtomicU64::new(0)), Padded(AtomicU64::new(0))];
    let t = Instant::now();
    thread::scope(|s| {
        s.spawn(|| for _ in 0..N { q[0].0.fetch_add(1, Relaxed); });
        s.spawn(|| for _ in 0..N { q[1].0.fetch_add(1, Relaxed); });
    });
    println!("padded: {:?}", t.elapsed());
}
```

**Predict** the sizes (`64/64`, `16`) and the direction and rough ratio of the two timings. **Run with `rustc -O`.** (On the author's machine: packed ≈ 220 ms, padded ≈ 40 ms, i.e. about 5x. Your ratio will differ.) **Explain:** the two threads never touch the same *variable*, but they share a cache *line*, so ownership of the line ping-pongs. Then change `align(64)` to `align(128)` (some CPUs, e.g. Apple's M-series, use 128-byte cache lines, and some Intel parts prefetch lines in pairs) and report whether the number changes on yours. Never trust a constant you did not measure.

### Lab E — Deliberately broken: `Sync` and `Send` by hand (before M1)

```rust
use std::cell::UnsafeCell;
struct Counter { v: UnsafeCell<i32> }
static C: Counter = Counter { v: UnsafeCell::new(0) };
fn main() {
    std::thread::spawn(|| { let _ = C.v.get(); }).join().unwrap();
}
```

```rust
fn assert_send<T: Send>() {}
fn main() {
    assert_send::<*mut i32>();
}
```

**Predict** both errors (**E0277**: `UnsafeCell<i32>` cannot be shared between threads safely; **E0277**: `*mut i32` cannot be sent between threads safely). For the first, **fix it three ways**: (1) change the field to `AtomicI32`, (2) wrap in a `Mutex`, (3) keep `UnsafeCell` and add `unsafe impl Sync for Counter {}`. Only (3) needs a *proof obligation*: write, in a comment, the sentence that makes it true, and then notice that for a counter with no synchronisation at all, **no such sentence exists**, so (3) is *wrong here* even though it compiles. When is (3) legitimate? That question is your `SpinLock`.

## Requirements

### Common

* **R1.** One library crate `lockfree` with modules `spinlock`, `ticket`, `stack`, `spsc`, `once`, `pad` (`CachePadded<T>` with `#[repr(align(64))]`, `Deref`/`DerefMut`).
* **R2.** Every public type has `Send`/`Sync` behaviour that is **tested as a compile-time property** with a helper `fn assert_send<T: Send>() {}` / `assert_sync`, and negative cases documented in `tests/compile_fail.md` (a markdown file of snippets and expected error codes you verified by hand; or `compile_fail` doctests).

### `SpinLock<T>`

* **R3.** `new(T)`, `lock() -> SpinLockGuard<'_, T>` (`Deref`, `DerefMut`, `Drop` unlocks), `try_lock() -> Option<SpinLockGuard<'_, T>>`, `into_inner(self) -> T`, `get_mut(&mut self) -> &mut T` (no atomics needed: say why).
* **R4.** `SpinLock<T>: Send` iff `T: Send`; `SpinLock<T>: Sync` iff `T: Send`. The guard is `!Send` (like `MutexGuard`). Prove the `!Send` with a compile-fail test.
* **R5.** Test: 8 threads x 100k increments of a plain `u64` inside the lock, final value exact. The test uses a non-atomic `u64` so that a missing `Acquire`/`Release` shows up under Miri/ARM.

### `TicketLock<T>`

* **R6.** Same API as `SpinLock`. Two counters `next_ticket` and `now_serving`; strict FIFO among waiters. Test: record acquisition order of 4 threads that each queue behind a held lock released after all four have taken a ticket: order must equal ticket order. Note that `lock()` does not tell the caller which ticket it got, and a `Barrier` placed *before* `lock()` cannot tell you when a ticket has actually been taken (the threads would race for tickets and you would not know the expected order). So add a `ticket_count()` accessor (the current `next_ticket`) and make the threads take their tickets *one at a time*: thread `i` waits (`yield_now` is fine in test code) until `ticket_count() == i + 1` before calling `lock()` (the main thread holds ticket 0), and main releases only once `ticket_count() == 5`. The expected order is then `0, 1, 2, 3`.
* **R7.** Measure `SpinLock` vs `TicketLock` vs `std::sync::Mutex` for 1, 2, 4, 8 threads, 1M lock/unlock each, and with `CachePadded` on the counters on/off. Report; explain differences with the cache-line story.

### Treiber stack (arena-backed, tagged indices)

* **R8.** Build it in two layers, in safe code only. **`IndexStack`**: a Treiber stack of `u32` slot indices over a shared `next: Box<[AtomicU32]>` array, with `head: AtomicU64` packing `(tag: u32, index: u32)` and `NIL = u32::MAX`. `push(&self, idx)` and `pop(&self) -> Option<u32>` move *ownership of an index* between the stack and the caller (precondition: an index is in at most one place at a time; document it). **`Stack`** (capacity fixed at creation, values `u64`): `values: Box<[AtomicU64]>` plus two `IndexStack`s, `free` (initially holding every index) and `used`. `push(&self, v) -> Result<(), Full>` pops an index from `free`, stores the value, pushes the index onto `used`; `pop` does the reverse. Work out on paper which of these steps need which ordering before you write them.
* **R9 (ABA, deterministic).** On `IndexStack` provide `#[cfg(test)]`/`pub(crate)` **stepwise** pop: `begin_pop() -> PopTicket { head_snapshot, next }` and `finish_pop(ticket) -> Result<Option<u32>, Retry>`. A *single-threaded* test then replays the interleaving by hand. Set up the stack as `A -> B` (head is `A`), then:
  1. Thread 1: `t = begin_pop()` (snapshot `(A, next = B)`), then it is "descheduled".
  2. Thread 2: `pop()` returns `A`, `pop()` returns `B`, then `push(A)` (the caller owns `A` again and re-inserts it; `B` stays *owned by thread 2*).
  3. Thread 1 resumes: `finish_pop(t)`.
  With tags disabled (a `const TAGGED: bool` parameter, or a second type `UntaggedIndexStack`), predict what `finish_pop` returns, where `head` points afterwards, and which slot is now reachable from the stack *while thread 2 still owns it*. Assert that corruption (for example a later `pop` hands out `B` a second time). With tags enabled the same replay must make `finish_pop` return `Err(Retry)`; write down why the tag differs even though the *index* is `A` again.
* **R10.** Concurrent stress test on `Stack`: P pushers and Q poppers; every pushed value is popped exactly once (check by a multiset), nothing lost or duplicated after quiescence, with capacity smaller than the total pushes (forcing constant slot reuse, so the ABA window is real).
* **R11.** Tag overflow: with a `u32` tag, how many successful CASes on the same head until a tag value repeats? Write the number and the argument for why that is acceptable or not; add a test using a **1-bit** or **2-bit** tag (make the width a const) that *does* fail under your replay, to show the mitigation is probabilistic, not absolute. **Parity trap:** if the tag is bumped on *every* successful CAS, this is impossible with R9's replay at any power-of-two tag width, however many extra push/pop pairs you add. The replay takes the stack from two elements to one, so it contains an odd number of successful CASes, and each extra pair adds two; an odd count is never a multiple of 2 or 4, so the tag never returns to its snapshot value. Work out why, then pick a way out and document it: bump the tag only in `pop` (is that still sound? argue it; the replay then has 2 tag bumps, so with a 2-bit tag you need 2 extra pairs for the tag to repeat, and with a 1-bit tag none), or use a different scenario.

### SPSC ring buffer

* **R12.** `fn channel<T>(cap: usize) -> (Producer<T>, Consumer<T>)`, capacity rounded up to a power of two (document `cap = 0`). `Producer::push(&mut self, T) -> Result<(), T>` (returns the value when full, ownership!), `Consumer::pop(&mut self) -> Option<T>`.
* **R13.** `head` and `tail` are free-running `usize` counters (wrapping), slots are `UnsafeCell<MaybeUninit<T>>`, `head`/`tail` on separate cache lines. `Producer` and `Consumer` are `Send` (if `T: Send`) and are **not `Clone`**; both methods take `&mut self`. Decide, and justify, whether to also make them `!Sync` (e.g. with a `PhantomData<Cell<()>>` field) and what that adds given the `&mut self` receivers (with the suggested `Arc<Ring<T>>` layout both handles are *auto*-`Sync` once `Ring<T>: Send + Sync`; check with `assert_sync`, so only `&mut self` stops two threads from sharing a handle). Add compile-fail tests for `.clone()` and for pushing from two threads at once.
* **R14.** `Drop` for the shared ring drops exactly the items still in flight (test with a drop-counting type; also test panic-free drop when full, empty, and wrapped).
* **R15.** Throughput benchmark: 10M `u64`s across threads, compare with `std::sync::mpsc::sync_channel(1024)`; report ns/op.

### `Once` / `OnceCell<T>`

* **R16.** `OnceCell<T>` with `get() -> Option<&T>`, `get_or_init(impl FnOnce() -> T) -> &T`, `set(T) -> Result<(), T>`. A 3-state `AtomicU8` (`UNINIT`, `RUNNING`, `INIT`); the value lives in `UnsafeCell<MaybeUninit<T>>`.
* **R17.** Exactly one initialiser runs under contention (test with 16 threads and a counter). Losers wait (spin, with `spin_loop`) and then observe the value. What happens if the initialiser **panics**? Choose (reset to `UNINIT` / poison) and test it; document the choice.
* **R18.** `OnceCell<T>: Sync` iff `T: Send + Sync`. Explain *why both*, with an example type that breaks each half.

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `SpinLock` with `SeqCst` everywhere, guard, tests, `Send`/`Sync` impls with safety comments | R3-R5 pass; Labs A, C, E done |
| M2 | Weaken `SpinLock` orderings one at a time; Miri + stress on ARM or under Miri | Each weakening has a before/after note; Lab B done |
| M3 | `TicketLock`, `CachePadded`, benchmark table | R6-R7 pass; Lab D numbers recorded |
| M4 | `IndexStack` (untagged first), deterministic ABA replay, tagged fix, then `Stack` on top | R8-R11 pass |
| M5 | SPSC ring (`unsafe` slots, `Drop`) | R12-R15 pass, Miri clean |
| M6 | `OnceCell` | R16-R18 pass |
| M7 | `ORDERINGS.md`: a table of *every* atomic op with its pairing and one-sentence argument; read "Rust Atomics and Locks" ch. 3 & 5 and compare | Table complete, every row verified by weakening/strengthening experiments |

| # | Think first | Checkpoint question |
|---|---|---|
| M1 | What data does the lock protect, and which operation makes the previous holder's writes visible to you? What does `lock()` return if two threads call it simultaneously? | Why is `SpinLock<T>: Sync` sound when `T: Send` but not `T: Sync`? Give the concrete type that would be unsound with the wrong bound (hint: `Cell`). |
| M2 | For `lock`: which ordering on the successful CAS? On the failure? For `unlock`: which store ordering? Which one of those could be `Relaxed`, and what breaks? | Draw the happens-before arrow between thread A's `unlock` and thread B's `lock`. What would a `Relaxed` unlock allow B to observe? |
| M3 | Why does a ticket lock need *two* counters? Who writes each? Which one has contention? | Why is `fetch_add` on `next_ticket` enough for fairness and what ordering does it need, given that it does not itself publish data? |
| M4 | What is stored where: values, `next` links, the free list and the used list? What exactly is the pop CAS comparing and replacing? | Narrate the ABA failure step by step with slot numbers from your test, and say precisely what the tag changes about the CAS. |
| M5 | Which thread writes `head`? `tail`? Which slots may each side touch at any moment? How does the consumer know a slot is initialised? | Why can the producer read its own `tail` with `Relaxed` but must read `head` with `Acquire`? What does the consumer's `Release` store on `head` publish? |
| M6 | What are the legal transitions of the state machine? Who may write the value cell, and when? | What would an `Acquire`/`Relaxed` mixup on `INIT` allow a reader to see? How does `Drop` know whether to drop the value? |
| M7 | Predict, for each op, what happens if you weaken it. | Which weakening did your tests fail to catch, and what does that tell you about stress testing? |

## Implementation guidance

### Suggested layout (signatures only)

```text
src/pad.rs        #[repr(align(64))] pub struct CachePadded<T>(pub T);
src/spinlock.rs   pub struct SpinLock<T> { locked: AtomicBool, data: UnsafeCell<T> }
                  pub struct SpinLockGuard<'a, T> { lock: &'a SpinLock<T> }     // !Send needs an explicit marker such as PhantomData<*mut ()>: the field &SpinLock<T> is itself Send when T: Send, so auto-traits alone make the guard Send
                  unsafe impl<T: Send> Sync for SpinLock<T> {}                    // + SAFETY comment you write
src/ticket.rs     pub struct TicketLock<T> { next: CachePadded<AtomicUsize>, serving: CachePadded<AtomicUsize>, data: UnsafeCell<T> }
src/stack.rs      const NIL: u32 = u32::MAX;   fn pack(tag: u32, idx: u32) -> u64;   fn unpack(w: u64) -> (u32, u32);
                  pub struct IndexStack { next: Box<[AtomicU32]>, head: AtomicU64 }
                  pub struct Stack { values: Box<[AtomicU64]>, free: IndexStack, used: IndexStack }
src/spsc.rs       struct Ring<T> { buf: Box<[UnsafeCell<MaybeUninit<T>>]>, mask: usize, head: CachePadded<AtomicUsize>, tail: CachePadded<AtomicUsize> }
                  pub struct Producer<T> { ring: Arc<Ring<T>> }   pub struct Consumer<T> { ring: Arc<Ring<T>> }
src/once.rs       pub struct OnceCell<T> { state: AtomicU8, value: UnsafeCell<MaybeUninit<T>> }
tests/ stress.rs  litmus.rs  compile_fail.md      benches/ as src/bin/*.rs using Instant
```

### Design decisions you must make and justify

1. **`compare_exchange` or `swap` for the spinlock acquire?** Both work. Which gives the cheaper failure path? Which makes the `try_lock` natural? Does the *failure* ordering matter here?
2. **Spin policy:** pure spin, `spin_loop()` hint, or "spin N times then `yield_now`"? Where does *test* code differ from *library* code? What happens on a single-core machine with a pure spin and a preempted lock holder?
3. **Test-and-test-and-set (spin on a `load` before attempting the CAS):** measure whether it helps on your machine, and explain via cache coherence.
4. **Treiber payload:** values in `AtomicU64` slots so everything is safe, versus generic `T` in `UnsafeCell<MaybeUninit<T>>` (needs a proof that exactly one popper reads a value). Do the safe one first; for the generic one, what is the invariant that makes the read race-free after a successful pop CAS? Also: why can the value store in `push` be `Relaxed` given what the `used.push` does?
5. **Tag width:** pack `(u32, u32)` into `AtomicU64`, or `(u16, u16)` into `AtomicU32`? Capacity vs ABA-window trade-off.
6. **SPSC counters:** free-running (never wrap by modulo; use `& mask` for the slot, wrapping arithmetic for fullness) vs always `% cap`. How do you distinguish *full* from *empty* in each? Why do free-running counters need `cap` to be a power of two?
7. **Cached opposite index:** the producer may cache the last seen `head` to avoid an `Acquire` load per push. Implement after correctness; is it observable in the benchmark?
8. **`OnceCell` waiting:** spin vs `thread::park`/`unpark` (requires storing waiters, which needs a lock-free list or...). For this project, spin; say when that is unacceptable.
9. **`Drop` safety:** `&mut self` in `Drop` means no concurrent access: so which loads in `Drop` can be `Relaxed` (or non-atomic via `get_mut`), and why?

### Compiler errors you WILL hit

| Error | Where | Why the compiler is right | Shape of the fix |
|---|---|---|---|
| **E0277** `UnsafeCell<T>` cannot be shared between threads safely | `static LOCK: SpinLock<u32>` before `unsafe impl Sync` | Lab E; `UnsafeCell` is `!Sync` on purpose. | `unsafe impl<T: Send> Sync for SpinLock<T> {}` *with* a `// SAFETY:` argument tied to the atomic protocol. |
| **E0133** call to unsafe function / dereference requires unsafe block | `&mut *self.data.get()` | `UnsafeCell::get` returns `*mut T`; deref of a raw pointer is unsafe. | One small `unsafe` block per access, with the invariant (you hold the lock) stated. |
| **E0507** cannot move out of a mutable reference; **E0509** cannot move out of type `OnceCell<T>`, which implements `Drop` | `Drop` reading `MaybeUninit` (E0507); `OnceCell::into_inner(self)` moving the field out (E0509) | `MaybeUninit::assume_init` takes `self` by value, and a type with a `Drop` impl cannot be destructured. For `into_inner`, read the value out by pointer after checking the state, and make sure `Drop` does not drop it a second time. | Inside `unsafe`, with the init-state proof: `assume_init_ref` to borrow, `assume_init_read` to copy the bits out once, or `assume_init_drop` in `Drop`. |
| **E0599** no method `compare_exchange` on `bool` | confusing `AtomicBool` field vs `bool` | Atomics are separate types. | Use `AtomicBool`, and call methods through `&self`. |
| **`invalid_atomic_ordering` (deny lint, no E-code)** | `compare_exchange(.., SeqCst, Release)` | Failed CAS does not write; `Release` has no meaning there. | `Relaxed`/`Acquire`/`SeqCst` for failure. |
| **E0277** `*mut T` cannot be sent between threads safely | a raw pointer inside `Producer<T>` | Raw pointers are `!Send` by design. | Prefer `Arc<Ring<T>>` (safe handle) so `Send` is auto-derived from `Ring<T>: Send + Sync`; implement `unsafe impl<T: Send> Sync for Ring<T> {}` with the SPSC-discipline argument. |
| **E0382** use of moved value | the value passed to `push` when full | `push` consumed it. | Return `Err(value)`: ownership flows back to the caller (compare Lab E in [project 19](19-chatd.md)). |
| **Miri: "Data race detected"/"uninitialized"** | wrong ordering or reading a slot not yet written | The Rust memory model says so; Miri reports at the *exact* pair of accesses. | Re-derive the happens-before edge; see Hint 3. |

<details><summary>Hint 1: nudge — what must be true when you hold the lock</summary>

While you hold the lock nobody else may touch `data`. So the only job of the atomics is to (a) make exactly one thread's CAS succeed at a time and (b) make writes done by the previous holder *visible* to you. Which of (a) or (b) needs an ordering stronger than `Relaxed`?
</details>

<details><summary>Hint 2: concept pointer — pairing orderings</summary>

An `Acquire` load that reads the value written by a `Release` store creates a happens-before edge from everything before the store to everything after the load. A CAS with `Acquire` success is an `Acquire` load (plus a relaxed store); `Release` on a store is the other half. For each pair in your code, name the two lines. If you cannot name the partner, the ordering is either unnecessary or a bug.
</details>

<details><summary>Hint 3: concept pointer — the SPSC protocol</summary>

The producer *owns* slots in `[tail, head + cap)`, the consumer owns `[head, tail)`. Only writing a slot and then advancing `tail` with `Release` transfers a slot to the consumer; only reading a slot and then advancing `head` with `Release` transfers it back. Each side reads the *other* counter with `Acquire`, and its own counter with whatever is cheapest (why is that safe when only one thread ever writes it?).
</details>

<details><summary>Hint 4: shape — the ABA replay API</summary>

`begin_pop` loads `head`, unpacks `(tag, idx)`, loads `next[idx]`, and returns all three in a struct (no CAS). `finish_pop` does the CAS from the snapshot word to a new word built from `next` (what tag goes into the new word? what would the *untagged* version put there?). Interleave the calls in a test body by hand, exactly in the order of the three steps in R9, and print `head` and which indices each side owns after every call.
</details>

<details><summary>Hint 5: shape — the OnceCell state machine</summary>

`UNINIT -> RUNNING` by CAS (only the winner proceeds). The winner writes the value, then stores `INIT` with `Release`. Everyone else `Acquire`-loads the state: `INIT` means the value is readable; `RUNNING` means wait; `UNINIT` (after a reset) means try again. Draw the transitions and mark which ones are performed by exactly one thread.
</details>

## Acceptance criteria

* `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` clean. **Tests are run in `--release` too** (optimisation changes timing and exposes more bugs).
* **Miri:** `cargo +nightly miri test` passes for spinlock, ticket, SPSC, and `OnceCell` with reduced iteration counts (use `cfg(miri)` constants). Run Miri with several seeds: `MIRIFLAGS="-Zmiri-many-seeds=0..16" cargo +nightly miri test`.
* **Stress tests:** each primitive has a test that runs at least 1M operations across >= 4 threads, and a "weakened ordering" experiment documented in `ORDERINGS.md` showing which weakenings tests detect and which they do not.
* **ABA:** the deterministic replay test fails on the untagged version (asserting the corruption) and passes on the tagged version; the 2-bit tag test demonstrates tag wrap.
* **Auto traits:** `assert_send/assert_sync` tests for every public type, plus the documented compile-fail cases.
* **No leaks/double drops:** drop-count tests for SPSC (full/empty/wrapped) and `OnceCell` (set, set-twice, never-set).
* **Safety audit:** `grep -c "unsafe" src/*.rs` is listed in `ORDERINGS.md` and every hit has a `SAFETY` comment; `cargo clippy` with `-W clippy::undocumented_unsafe_blocks` passes.
* **Perf notes:** benchmark table with machine description; padded vs unpadded run for ticket and SPSC.

## Reflection

Answer in `DESIGN.md`, in your own words, with evidence from your own tests and measurements.

1. Explain "synchronises-with" and "happens-before" without using the words "flush", "cache", or "barrier". (If you cannot, you are modelling hardware, not Rust's memory model; state the difference.)
2. What would break if `SpinLock::unlock` used `Relaxed` instead of `Release`? Give a concrete trace of two threads and a plain `u64` that shows the observable wrong value *on a weakly ordered CPU*, and say why you may not see it on x86-64.
3. Why does `SpinLock<T>` need `T: Send` to be `Sync`? What would happen with `SpinLock<Rc<u32>>` if the bound were `T: Sync`, or absent?
4. In your first language, how would you have built a stack safe for concurrent use (probably a mutex, or a GC-backed lock-free stack with no ABA)? Why does the ABA problem exist in Rust/C++ but largely vanishes under a tracing GC, and what did the tagged index buy you instead?
5. What does `UnsafeCell` change for the *compiler* (not for the hardware)? Why is `static mut` worse?
6. `compare_exchange_weak` can fail spuriously. Give one loop where that is fine and one place (`try_lock`?) where you would pick the strong version, and why.
7. Your SPSC `Producer`/`Consumer` are `Send` and not `Clone`. Which *safe* method signature (`&self` vs `&mut self`) carries the soundness argument, and what could a user do (with `Arc<Producer>`) if it were `&self`?
8. Which of your stress tests would still pass if you replaced every `Acquire`/`Release` by `Relaxed`? What does that say about how to test (and how not to trust) concurrent code?

## Stretch goals

1. **Raw-pointer Treiber stack** with `Box::into_raw` nodes and *deferred reclamation*: documented `unsafe`, leak-on-contention variant first, then a simple epoch scheme; verify with Miri and a ThreadSanitizer run (nightly only; it needs `RUSTFLAGS=-Zsanitizer=thread`, `-Zbuild-std` and an explicit `--target`: read the unstable-book page on sanitizers). Preview of [Module 11](../modules/11-unsafe-and-internals/README.md).
2. **MPMC bounded queue** (Vyukov-style sequence numbers per slot); compare with `sync_channel`.
3. **`park`/`unpark` waiters** for `OnceCell` and `SpinLock` to build a *hybrid* lock (spin briefly, then block); relate to futexes (`atomic-wait` concepts, no crate).
4. **Seqlock** for a small `Copy` struct (readers retry): derive the orderings and the *fences* it needs (`std::sync::atomic::fence`).
5. **Reader-writer spinlock** with writer preference; analyse starvation.
6. **A tiny model checker:** write a deterministic scheduler that explores all interleavings of your stepwise ABA API (`loom`'s idea in 100 lines) and finds the ABA bug automatically. Ties into the async executors of [Module 10](../modules/10-async/README.md), which also need hand-rolled schedulers.

## Further reading

* *Rust Atomics and Locks* by Mara Bos (free online): ch. 2 (atomics), 3 (memory ordering), 4 (spinlock), 5 (channels), 6 (`Arc`), 9 (locks). This is the primary text for the project.
* Rustonomicon: "Atomics", "Send and Sync", "Working with Uninitialized Memory".
* std docs: `std::sync::atomic` module docs (the section on memory orderings), `UnsafeCell`, `MaybeUninit`, `std::hint::spin_loop`, `std::sync::atomic::fence`.
* Rust Reference: "Behavior considered undefined" (data races) and "Memory model" notes.
* Herlihy & Shavit, *The Art of Multiprocessor Programming*, chapters on spin locks and lock-free stacks (ABA).
