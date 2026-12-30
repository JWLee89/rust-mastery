# 06 — RAII guards and scope-based cleanup

Every resource that must be released (a lock, a file, a temporary directory, a half-finished transaction, a timer span) has the same bug shape: some path out of the function forgets the cleanup. Rust solves this with `Drop` and ownership, so that cleanup is attached to a *value* and runs exactly once when the value goes out of scope, on every exit path including `?` and panics. Read this after the concurrency work in projects 17 and 19, and while building the storage and shell code of projects 23, 24, 29 and 33.

## The problem

A function acquires something, does fallible work, then releases. Any early return between the two leaks the resource.

```rust
use std::cell::Cell;

struct Pool { in_use: Cell<u32> }
impl Pool {
    fn acquire(&self) { self.in_use.set(self.in_use.get() + 1); }
    fn release(&self) { self.in_use.set(self.in_use.get() - 1); }
}

fn work(p: &Pool, fail: bool) -> Result<(), String> {
    p.acquire();
    if fail { return Err("boom".into()); } // BUG: release() never runs on this path
    p.release();
    Ok(())
}

fn main() {
    let p = Pool { in_use: Cell::new(0) };
    let _ = work(&p, false);
    let _ = work(&p, true);
    println!("leaked slots: {}", p.in_use.get()); // 1
}
```

With `?` in the body this gets worse: every `?` is a hidden early return.

## The tempting-but-wrong version

Languages with `finally` (Java, Python, JS) or `using`/`defer` (C#, Go) put cleanup in a block attached to the *call site*. The Rust transliteration is a callback or a paired `lock()`/`unlock()` API:

```rust
use std::cell::Cell;

struct Lock { held: Cell<bool> }
impl Lock {
    fn lock(&self) { assert!(!self.held.replace(true), "already held"); }
    fn unlock(&self) { self.held.set(false); }
    // "try/finally as a closure": safe on early return, but ...
    fn with<R>(&self, f: impl FnOnce() -> R) -> R {
        self.lock();
        let r = f();
        self.unlock(); // ... skipped if `f` panics, and `?`/`return` inside the closure only leave the closure
        r
    }
}

fn main() {
    let l = Lock { held: Cell::new(false) };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| l.with(|| panic!("oops"))));
    println!("panicked: {}, lock still held: {}", r.is_err(), l.held.get());
}
```

Problems:

- Manual pairs are forgettable and the compiler does not notice.
- The closure form cannot be used when the guarded region is the *rest of the function*; it forces `return`/`?`/`break` to be re-plumbed and borrows of local variables become awkward.
- It is not panic-safe as written (the output above prints `lock still held: true`).
- A second classic mistake is releasing a resource that a borrow still uses. In Rust that is a compile error rather than a use-after-free, as long as the guard borrows from its owner:

```rust,compile_fail
// E0505
use std::cell::RefCell;

fn main() {
    let data = RefCell::new(vec![1, 2, 3]);
    let guard = data.borrow_mut();
    drop(data);                 // moving `data` while `guard` still borrows it
    println!("{}", guard.len());
}
```

## The idiomatic Rust version

Make the resource a value whose `Drop` impl performs the release. Hold the value in a local and let scope do the rest. Here are three guards you will actually write: a temp directory, a transaction that rolls back unless committed, and a span timer. A tiny generic `defer` at the end covers everything else.

```rust
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::Instant;
use std::{fs, io};

// ---- 1. Owned resource: a temp dir removed on drop (cf. project 29 tests) ----
pub struct TempDir(PathBuf);
impl TempDir {
    pub fn new(tag: &str) -> io::Result<Self> {
        let p = std::env::temp_dir().join(format!("raii-{tag}-{}", std::process::id()));
        fs::create_dir_all(&p)?;
        Ok(TempDir(p))
    }
    pub fn path(&self) -> &Path { &self.0 }
}
impl Drop for TempDir {
    // Drop cannot return errors; best-effort cleanup is the convention here.
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

// ---- 2. Rollback-unless-committed (the "commit" consumes the guard) ----
pub struct Tx<'a> { log: &'a RefCell<Vec<String>>, mark: usize, done: bool }
impl<'a> Tx<'a> {
    pub fn begin(log: &'a RefCell<Vec<String>>) -> Self {
        Tx { mark: log.borrow().len(), log, done: false }
    }
    pub fn write(&self, s: &str) { self.log.borrow_mut().push(s.to_string()); }
    // `self` by value: cannot be used after commit, and Drop sees done == true.
    pub fn commit(mut self) { self.done = true; }
}
impl Drop for Tx<'_> {
    fn drop(&mut self) {
        if !self.done { self.log.borrow_mut().truncate(self.mark); } // rollback
    }
}

// ---- 3. Span timer: measures whatever scope it lives in ----
pub struct Span { name: &'static str, start: Instant }
impl Span { pub fn enter(name: &'static str) -> Span { Span { name, start: Instant::now() } } }
impl Drop for Span {
    fn drop(&mut self) {
        // Printing elapsed time would be non-deterministic; print only that it ran.
        let _elapsed = self.start.elapsed();
        println!("span '{}' closed", self.name);
    }
}

fn update(log: &RefCell<Vec<String>>, fail: bool) -> Result<(), String> {
    let _span = Span::enter("update");       // NAMED binding: lives to end of scope
    let tx = Tx::begin(log);
    tx.write("a");
    if fail { return Err("failed midway".into()); } // tx dropped here -> rollback
    tx.write("b");
    tx.commit();
    Ok(())
}

fn main() -> io::Result<()> {
    let dir = TempDir::new("demo")?;
    let file = dir.path().join("x.txt");
    fs::write(&file, "hi")?;
    println!("exists inside scope: {}", file.exists());
    let saved = dir.path().to_path_buf();
    drop(dir);                                // explicit early release
    println!("exists after drop: {}", saved.exists());

    let log = RefCell::new(vec![]);
    let _ = update(&log, true);
    println!("after failure: {:?}", log.borrow());
    let _ = update(&log, false);
    println!("after success: {:?}", log.borrow());
    Ok(())
}
```

### A hand-written scope guard (`defer`)

You do not need a crate for Go-style `defer`. A closure stored in an `Option` and taken in `Drop` is about 15 lines:

```rust
pub struct Defer<F: FnOnce()>(Option<F>);
pub fn defer<F: FnOnce()>(f: F) -> Defer<F> { Defer(Some(f)) }
impl<F: FnOnce()> Drop for Defer<F> {
    fn drop(&mut self) {
        // Option::take because FnOnce must be *moved* out of &mut self.
        if let Some(f) = self.0.take() { f(); }
    }
}

fn main() {
    let _a = defer(|| println!("cleanup A (runs last: declared first)"));
    let _b = defer(|| println!("cleanup B (runs first: declared last)"));
    println!("body");
    // Panic safety: the guard runs during unwinding too.
    let r = std::panic::catch_unwind(|| {
        let _g = defer(|| println!("cleanup during unwind"));
        panic!("boom");
    });
    println!("caught: {}", r.is_err());
}
```

### Drop order and the underscore trap

Locals drop in **reverse declaration order**; struct fields drop in **declaration order**; a tuple or array drops elements front to back. And one trap bites everyone once: `let _ = guard_expr;` drops the value *immediately* (the `_` pattern does not bind), while `let _g = guard_expr;` keeps it alive until the end of scope.

```rust
struct Noisy(&'static str);
impl Drop for Noisy { fn drop(&mut self) { println!("drop {}", self.0); } }

struct Pair { first: Noisy, second: Noisy }

fn main() {
    let _x = Noisy("x");
    let _y = Noisy("y");
    let _ = Noisy("underscore");     // dropped on this very line
    let _p = Pair { first: Noisy("field1"), second: Noisy("field2") };
    let moved = Noisy("moved");
    std::mem::forget(Noisy("forgotten")); // never dropped: leaks, but is safe
    drop(moved);
    println!("end of main");
}
```

Expected order printed: `drop underscore`, `drop moved`, `end of main`, then (reverse of declaration) `drop field1`, `drop field2` (the `Pair`), `drop y`, `drop x`. `forgotten` never appears.

## Why this works in Rust

- **Single ownership means exactly-once cleanup.** A value has one owner, so `Drop::drop` runs once, when that owner goes out of scope or the value is moved into something that is dropped. Moving a guard (returning it, storing it in a struct) *transfers* the obligation; there is no double free and no "who releases it" question.
- **Cleanup is on all exit paths.** `return`, `?`, `break` and panic unwinding all run the destructors of live locals. That is why Rust needs neither `finally` nor `using`: the scope *is* the `finally`.
- **Lifetimes tie guards to their owner.** `MutexGuard<'a, T>`, `Tx<'a>` above and `RefMut<'a, T>` borrow from what they protect, so the borrow checker rejects using the data after the lock is gone (E0505 above) and rejects returning a reference that outlives its guard (E0597/E0515).
- **Consuming methods end the lifetime early.** `fn commit(mut self)` moves the guard in; afterwards the compiler rejects any use (E0382), and `Drop` still runs at the end of `commit`, observing `done = true`.
- **Panic safety.** During unwinding destructors run, which is why `defer` above prints "cleanup during unwind". Two limits: a panic *inside* a destructor while already unwinding aborts the process, so destructors must not panic; and `std::mem::forget`, `Rc` cycles or `process::exit` skip destructors, so safety must never depend on `Drop` running (the "leakpocalypse" decision). Use `Drop` for cleanup and correctness of *your own* invariants, not for memory safety of unsafe code that a leak could violate.
- **Zero cost.** The compiler inlines `drop` calls at each scope exit; `defer` above is a plain struct holding a closure with no heap allocation, and types without drop glue (`!needs_drop`) generate nothing.

## Variants and trade-offs

| Need | Tool | Notes |
|---|---|---|
| Release at scope end | `impl Drop` on a guard | Default. Name the binding (`_g`, never `_`) |
| Roll back unless committed | guard with `done` flag, `commit(self)` | Same shape as database transaction types |
| Report errors from cleanup | explicit `close(self) -> Result` plus best-effort `Drop` | `Drop` cannot return `Result`; `File` and `BufWriter` ignore errors on drop |
| One-off cleanup inline | `defer(|| ..)` closure guard | Handy for FFI handles and tests; a named type is clearer for reusable resources |
| Scope-limited borrow of many things | `std::thread::scope` | Joins all threads when the scope ends, so non-`'static` borrows are allowed |
| Run closure while resource is held | `with_x(|x| ..)` callback | Good when the guard must not escape (a handle valid only inside), at the cost of control-flow plumbing |

When NOT to rely on `Drop`:

- **Must-run effects with failure handling.** Flushing a `BufWriter` in `Drop` swallows errors. Call `flush()` (or `into_inner`) yourself and handle the `Result`.
- **Process exit.** `std::process::exit` and `abort` skip destructors; write durability code (project 29's WAL fsync) as explicit steps.
- **Async cancellation.** Futures can be dropped mid-await; an async guard's `Drop` cannot `.await` (project 22).
- **Cycles.** Guards stored in `Rc` cycles never drop.
- **Unsafe soundness.** Do not rely on a destructor to restore invariants that `mem::forget` could skip.

## Seen in the standard library

- `MutexGuard`/`RwLock*Guard`: unlock on drop, and mark the mutex *poisoned* if dropped while panicking.
- `File`, `TcpStream`, `OwnedFd`: close the descriptor on drop (the heart of project 33's file-descriptor ownership story).
- `BufWriter`: flushes on drop and ignores errors (documented); `Vec::drain` has a guard that restores the tail of the vector, even on panic.
- `std::thread::scope`: guarantees joins even if the closure panics.

```rust
use std::io::{BufWriter, Write};
use std::sync::{Arc, Mutex};
use std::thread;

fn main() {
    // Poisoning: the guard was dropped during a panic.
    let m = Arc::new(Mutex::new(0));
    let m2 = Arc::clone(&m);
    let _ = thread::spawn(move || { let _g = m2.lock().unwrap(); panic!("die holding lock"); }).join();
    println!("poisoned: {}", m.is_poisoned());
    let v = *m.lock().unwrap_or_else(|e| e.into_inner());
    println!("recovered value: {v}");

    // BufWriter flushes on drop.
    let mut sink = Vec::new();
    { let mut w = BufWriter::new(&mut sink); w.write_all(b"flushed by drop").unwrap(); }
    println!("{}", String::from_utf8(sink).unwrap());

    // Scoped threads borrow locals and are joined at scope end.
    let mut total = 0;
    thread::scope(|s| { s.spawn(|| total += 5); });
    println!("total = {total}");

    // Vec::drain restores the tail when dropped early.
    let mut v = vec![1, 2, 3, 4];
    { let mut d = v.drain(1..3); d.next(); }
    println!("{v:?}");
}
```

## Apply it

1. **Project 19 (`chatd`, [../projects/19-chatd.md](../projects/19-chatd.md)).** Replace manual "remove client from room map" calls on every disconnect path with a `Membership` guard whose `Drop` leaves the room. Self-check: what happens to the room map if the client thread panics mid-message, and how would you test it?
2. **Project 29 (`lsmlite`, [../projects/29-lsmlite.md](../projects/29-lsmlite.md)).** Give your test suite a `TempDir` guard and your memtable flush a `WriteBatch` that rolls back unless committed. Self-check: which cleanup belongs in `Drop` and which must be an explicit `sync()` returning `Result`?
3. **Project 17 (`domtree`, [../projects/17-domtree.md](../projects/17-domtree.md)) and project 24 (`ilist`, [../projects/24-ilist.md](../projects/24-ilist.md)).** Write the `Drop` impl for the structure and test it with a counting `Noisy`-style element. Self-check: can a deep tree or long list overflow the stack in `Drop`, and how would an iterative drop fix it?
4. **Project 23 (`slabby`, [../projects/23-slabby.md](../projects/23-slabby.md)).** Add a `Span`-style guard that records allocator calls per scope. Self-check: why must this guard avoid allocating inside its own `Drop` when it is used inside a `GlobalAlloc`?
5. **Project 33 (`sshell`, [../projects/33-sshell.md](../projects/33-sshell.md)).** Wrap each pipe end in an owner type so a forgotten `close` is impossible. Self-check: why does a reader of a pipe hang forever if the parent keeps an extra write end open?

## Checklist

- Is every acquire/release pair a single type whose constructor acquires and whose `Drop` releases?
- Is every guard bound to a **named** variable (`_g`), never bare `_`?
- Do your guards have `#[must_use]` (or return types that are already must-use) so a discarded guard warns?
- Can `Drop` panic? (It must not.) Does it avoid blocking, `.await`, or fallible work without a fallback?
- Where cleanup can fail and the caller cares, is there an explicit consuming `close()`/`commit()` returning `Result`?
- Do you rely on drop *order*? If so, is it documented by field order or a comment?
- Would anything break if the value were leaked with `mem::forget`? (If it is only a leak, fine; if it is unsoundness, redesign.)
- Does the guard borrow its owner (a lifetime parameter) so the compiler enforces "no use after release"?
