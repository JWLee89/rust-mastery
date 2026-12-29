# Rust cheat sheet

Dense quick reference for edition 2024. Each section points to the module that teaches it properly.
Print it, but don't study from it: the lessons and drills build the understanding, and this page only
jogs your memory.

---

## 1. Ownership and borrowing (M02, M07)

**The three ownership rules:** every value has exactly one owner. Ownership can move. When the owner goes
out of scope, the value is dropped (in reverse declaration order; struct fields in declaration order).

**The borrowing rule (aliasing XOR mutability):** at any point you may have *either* any number of `&T`
*or* exactly one `&mut T`, and no reference may outlive what it points to.

| You have | You can | Notes |
|---|---|---|
| `T` (owned) | read, mutate (if `let mut`), move, drop | Moving is a bitwise copy plus static invalidation of the source |
| `&T` | read; copy the reference freely | `&T` is `Copy`. It means *shared*, not necessarily immutable (see `Cell`) |
| `&mut T` | read, write, `mem::swap`/`take`/`replace` | Exclusive. Not `Copy`; it is *reborrowed* (`&mut *r`) implicitly at call sites |
| `Box<T>`, `Vec<T>`, `String` | own heap data | Drop frees it. Moving moves the pointer only (3 words for `Vec`/`String`) |

- **`Copy`** types (integers, `f64`, `bool`, `char`, `&T`, tuples and arrays of `Copy`) are duplicated on
  move. `Copy` requires `Clone` and no `Drop` impl.
- **NLL:** a borrow lasts until its *last use*, not until the end of the scope.
- **Two-phase borrows:** `v.push(v.len())` compiles because the `&mut v` only activates after the args run.
- **Function signatures:** take the weakest capability that works: `&T` < `&mut T` < `T`. Accept `&str`
  rather than `&String`, and `&[T]` rather than `&Vec<T>`.
- **Moving out of a borrow:** `mem::take(&mut x)` (leaves `Default`), `mem::replace(&mut x, v)`,
  `Option::take()`, `mem::swap(&mut a, &mut b)`.
- **Two `&mut` into one slice:** `split_at_mut`, `split_first_mut`, `chunks_mut`, `get_disjoint_mut` (1.86+).
- **Partial moves:** moving a field out of a struct makes the struct unusable as a whole, but the other
  fields are still usable. Not allowed if the type implements `Drop`.

**Lifetime elision rules (M07 §3.2):** (1) each elided input lifetime gets its own parameter. (2) If there
is exactly one input lifetime, it is assigned to all elided outputs. (3) If there is `&self` or
`&mut self`, its lifetime is assigned to all elided outputs. Otherwise you must annotate.

| Syntax | Meaning |
|---|---|
| `fn f<'a>(x: &'a str) -> &'a str` | The output borrows from `x` |
| `struct S<'a> { s: &'a str }` | `S` can't outlive the `str` it borrows |
| `T: 'a` | Every reference inside `T` outlives `'a` |
| `T: 'static` | `T` holds no non-`'static` borrows (owned types qualify). Does **not** mean "lives forever" |
| `&'static T` | A reference valid for the whole program (literals, `Box::leak`, statics) |
| `'a: 'b` | `'a` outlives `'b` |
| `for<'a> F: Fn(&'a T)` | HRTB: works for *every* lifetime (what `Fn(&T)` means) |
| `impl Trait + use<'a, T>` | 2024: RPIT captures all in-scope generics and lifetimes by default; `use<..>` narrows it |
| `'_` | Elided or anonymous lifetime, made explicit (`Iter<'_, T>`, `impl Trait + '_`) |

**Variance (M07 §3.7, M11 §3.11):** `&'a T` is covariant in `'a` and `T`. `&'a mut T` is covariant in `'a`
and **invariant** in `T`. `Cell<T>`/`UnsafeCell<T>` are invariant in `T`. `fn(T)` is contravariant in
`T`. `PhantomData<T>` acts like owning `T`, `PhantomData<fn() -> T>` is covariant without owning, and
`PhantomData<fn(T) -> T>` is invariant.

---

## 2. Common traits (M06, M14)

| Trait | Gives you | Derive? | Notes |
|---|---|---|---|
| `Debug` | `{:?}`, `{:#?}`, `dbg!` | yes | Implement on every public type (C-DEBUG) |
| `Display` | `{}`, `.to_string()` | no | User-facing. Implementing it gives you `ToString` for free |
| `Clone` | `.clone()` | yes | Explicit, possibly expensive |
| `Copy` | implicit bitwise copy | yes | Marker. Requires `Clone`, no `Drop`, all fields `Copy` |
| `Default` | `T::default()`, `..Default::default()` | yes | `#[default]` on an enum variant |
| `PartialEq` / `Eq` | `==` | yes | `Eq`: reflexive (no NaN). Required for `HashMap` keys |
| `PartialOrd` / `Ord` | `<`, `.cmp()`, sorting | yes | Derive order is field order (lexicographic) and variant order |
| `Hash` | hashing | yes | **`a == b` ⇒ `hash(a) == hash(b)`**. Keep it consistent with `Eq` |
| `From<T>` / `Into<T>` | infallible conversion | no | Implement `From`; you get `Into` free. `?` uses `From` on errors |
| `TryFrom` / `TryInto` | fallible conversion | no | `type Error` |
| `FromStr` | `s.parse::<T>()` | no | `type Err` |
| `AsRef<T>` / `AsMut<T>` | cheap reference conversion | no | Generic inputs: `fn open(p: impl AsRef<Path>)` |
| `Borrow<T>` | `HashMap<String, _>::get(&str)` | no | Borrowed form must hash and compare identically |
| `ToOwned` | `&str → String`, `&[T] → Vec<T>` | — | Used by `Cow` |
| `Deref` / `DerefMut` | `*x`, auto-deref, method lookup | no | Only for smart pointers. Don't use it to fake inheritance |
| `Drop` | destructor | no | Can't call `.drop()` yourself. Use `drop(x)` |
| `Iterator` | `next()` plus ~75 adapters | no | `type Item` |
| `IntoIterator` | `for x in thing` | no | Implement it for `T`, `&T`, and `&mut T` |
| `FromIterator` | `.collect()` | no | |
| `Extend` | `.extend(iter)` | no | |
| `Index` / `IndexMut` | `x[i]` | no | Panics on out-of-bounds by convention. Offer `get` too |
| `Add`, `Sub`, `Mul`, `Neg`, `AddAssign`, … | operators | no | `std::ops` |
| `Fn` / `FnMut` / `FnOnce` | call `f(x)` | auto | Every closure is `FnOnce`. `FnMut` if it doesn't move out. `Fn` if it doesn't mutate |
| `Send` / `Sync` | thread safety | auto | See §6 |
| `Sized` | known size at compile time | auto | Implicit bound. Use `?Sized` to accept `str`, `[T]`, `dyn Trait` |
| `Unpin` | safe to move after pinning | auto | Almost everything. `async` blocks are `!Unpin` |
| `Error` | `source()`, works with `Box<dyn Error>` | no | Requires `Debug + Display` |
| `Any` | `downcast_ref::<T>()` | auto | `T: 'static` only |

**Dyn compatibility (M06 §3.6):** a trait can be used as `dyn Trait` if its methods have no generic type
parameters, don't return `Self` by value, have a receiver (`&self`, `&mut self`, `Box<Self>`, …), and the
trait doesn't require `Self: Sized`. Methods with `where Self: Sized` are exempt.

**Orphan rule:** you can implement trait `T` for type `X` only if `T` or `X` is local to your crate.
Workaround: a newtype `struct Wrapper(Vec<String>);`.

---

## 3. Option / Result combinators (M03, M04)

| Want | `Option<T>` | `Result<T, E>` |
|---|---|---|
| Transform the inside | `map(f)` | `map(f)`, `map_err(f)` |
| Chain fallible steps | `and_then(f)` | `and_then(f)` |
| Fallback value | `unwrap_or(v)`, `unwrap_or_else(f)`, `unwrap_or_default()` | same |
| Fallback computation | `or(o)`, `or_else(f)` | `or(r)`, `or_else(f)` |
| Map with a default | `map_or(d, f)`, `map_or_else(df, f)` | same |
| Convert between them | `ok_or(e)`, `ok_or_else(f)` → `Result` | `ok()` → `Option<T>`, `err()` → `Option<E>` |
| Test with a predicate | `is_some_and(f)`, `is_none_or(f)` | `is_ok_and(f)`, `is_err_and(f)` |
| Keep only if | `filter(p)` | — |
| Borrow the inside | `as_ref()`, `as_mut()`, `as_deref()` (`Option<String>` → `Option<&str>`) | `as_ref()`, `as_mut()`, `as_deref()` |
| Copy or clone the inside | `copied()`, `cloned()` | `copied()`, `cloned()` |
| Take it out, leave `None` | `take()`, `take_if(p)`, `replace(v)` | — |
| Lazy init in place | `get_or_insert_with(f)` | — |
| Flip nesting | `transpose()`: `Option<Result<T,E>>` ↔ `Result<Option<T>,E>` | `transpose()` |
| Flatten | `flatten()` | `flatten()` (1.89+) |
| Combine two | `zip(other)`, `xor(other)`, `and(other)` | `and(other)` |
| Side effect | `inspect(f)` | `inspect(f)`, `inspect_err(f)` |
| Propagate | `?` (in a fn returning `Option`) | `?` (calls `From::from` on the error) |
| Crash with context | `expect("why this can't fail")` | same. Prefer it over `unwrap()` |

**Control flow:**

```rust
let Some(x) = opt else { return Err(Missing) };          // let-else: must diverge
if let Some(x) = a && let Ok(y) = b(x) && y > 0 { }      // let chains (edition 2024)
while let Some(top) = stack.pop() { }
let v: Result<Vec<i32>, _> = strs.iter().map(|s| s.parse::<i32>()).collect(); // first Err wins
```

---

## 4. Iterators (M05)

`iter()` yields `&T`, `iter_mut()` yields `&mut T`, and `into_iter()` yields `T` (on `&v` it yields
`&T`). `for x in v` calls `IntoIterator::into_iter(v)`. Adapters are **lazy**: nothing runs until a
consumer pulls.

| Adapters (lazy) | Description |
|---|---|
| `map`, `filter`, `filter_map`, `flat_map`, `flatten` | transform, select, transform-and-select, expand |
| `enumerate`, `zip`, `chain`, `rev` (needs `DoubleEndedIterator`) | index, pair, concatenate, reverse |
| `take(n)`, `skip(n)`, `take_while(p)`, `skip_while(p)`, `map_while(f)`, `step_by(n)` | slicing |
| `peekable()` (`.peek()`, `.next_if(p)`), `scan(state, f)`, `inspect(f)`, `cycle()`, `fuse()` | stateful |
| `copied()`, `cloned()`, `by_ref()` | `&T`→`T`; use an iterator without consuming it |

| Consumers (eager) | Description |
|---|---|
| `collect::<C>()` | into `Vec`, `String`, `HashMap`, `HashSet`, `BTreeMap`, `Result<Vec<_>,E>`, `Option<Vec<_>>` |
| `sum`, `product`, `count`, `min`, `max`, `min_by_key`, `max_by_key`, `min_by`, `max_by` | aggregates (`max_by_key` returns the **last** max; `min_by_key` the first) |
| `fold(init, f)`, `reduce(f)`, `try_fold`, `try_for_each`, `for_each` | general folds (`try_*` short-circuit on `Err`/`None`) |
| `any`, `all`, `find`, `find_map`, `position`, `rposition`, `last`, `nth` | searches (short-circuit) |
| `partition(p)`, `unzip()`, `max_by(\|a, b\| a.total_cmp(b))` | split, unpair, float max |

Slice-only: `windows(n)`, `chunks(n)`, `chunks_exact(n)`, `as_chunks::<N>()`, `split(p)`,
`sort_unstable()`, `sort_by_key(f)`, `sort_unstable_by(|a, b| b.cmp(a))`, `binary_search(&x)`,
`partition_point(p)`, `dedup()`, `retain(p)`, `rotate_left(k)`, `iter().rev()`. Strings: `lines()`,
`split_whitespace()`, `split_once(':')`, `char_indices()`, `bytes()`, `trim()`, `strip_prefix()`.

**Implementing:** `impl Iterator for X { type Item = T; fn next(&mut self) -> Option<T> { … } }`.
To return one: `fn evens(&self) -> impl Iterator<Item = &u32> + '_`.

---

## 5. Smart pointer and interior mutability decision chart (M08, M09)

```text
Need heap allocation / recursive type / trait object, single owner?   -> Box<T>, Box<dyn Trait>
Need several owners?
  single thread                                                       -> Rc<T>
  across threads                                                      -> Arc<T>
  back-pointers / caches / observers that must not keep alive         -> Weak<T> (Rc::downgrade / Arc::downgrade)
Need to mutate through a shared reference (&T)?
  T: Copy, small, single thread                                       -> Cell<T>       (get/set, zero overhead)
  any T, single thread                                                -> RefCell<T>    (runtime borrow flag; panics on conflict)
  any T, threads                                                      -> Mutex<T>      (or RwLock<T> for read-heavy)
  an integer/bool/pointer, threads                                    -> AtomicUsize / AtomicBool / AtomicPtr
  initialize once, then read-only                                     -> OnceCell (1 thread) / OnceLock (threads)
  lazily computed global or field                                     -> LazyCell / LazyLock
Maybe borrowed, maybe owned (allocate only when modifying)?           -> Cow<'a, B>
Graph with cycles?                                                    -> arena: Vec<Node> + usize indices (preferred)
                                                                         over Rc<RefCell<Node>> + Weak
Building your own primitive?                                          -> UnsafeCell<T> (the only legal source of
                                                                         shared mutability; M11)
```

| Type | Size (64-bit) | Cost |
|---|---|---|
| `Box<T>` (sized) | 8 | one allocation |
| `Box<dyn Trait>`, `&dyn Trait` | 16 | data pointer + vtable pointer; indirect call |
| `&[T]`, `&str`, `Box<[T]>` | 16 | pointer + length |
| `Vec<T>`, `String` | 24 | ptr + cap + len |
| `Option<Box<T>>`, `Option<&T>`, `Option<NonZeroU32>` | same as inner | niche optimization |
| `Rc<T>` / `Arc<T>` | 8 | heap block holds strong + weak counts + `T`. `Arc` uses atomic increments |
| `RefCell<T>` | `T` + 8 (`isize` flag, plus padding) | runtime check per borrow |
| `Mutex<T>` | `T` + a small lock word + poison flag (platform-dependent) | uncontended lock ≈ one atomic CAS |

---

## 6. `Send` / `Sync` table (M09 §3.3)

`T: Send` means ownership can move to another thread. `T: Sync` means `&T` can be shared between threads
(equivalently, `&T: Send`). Both are auto traits: a struct is `Send`/`Sync` if all its fields are.

| Type | `Send` | `Sync` | Why |
|---|---|---|---|
| `i32`, `String`, `Vec<T: Send>`, `Box<T: Send>` | ✅ | ✅ (if `T: Sync`) | plain ownership |
| `&T` | if `T: Sync` | if `T: Sync` | sharing a reference = sharing `T` |
| `&mut T` | if `T: Send` | if `T: Sync` | exclusive access |
| `Rc<T>`, `rc::Weak<T>` | ❌ | ❌ | non-atomic refcount |
| `Arc<T>` | if `T: Send + Sync` | if `T: Send + Sync` | the last owner drops `T` on any thread |
| `Cell<T>`, `RefCell<T>` | if `T: Send` | ❌ | unsynchronized interior mutability |
| `UnsafeCell<T>` | if `T: Send` | ❌ | you supply the `unsafe impl Sync` |
| `Mutex<T>` | if `T: Send` | if `T: Send` | the lock serializes access |
| `RwLock<T>` | if `T: Send` | if `T: Send + Sync` | readers share `&T` concurrently |
| `MutexGuard<'_, T>` | ❌ | if `T: Sync` | some OSes require unlocking on the locking thread |
| `OnceLock<T>` | if `T: Send` | if `T: Send + Sync` | |
| `AtomicUsize`, `AtomicBool`, … | ✅ | ✅ | hardware atomics |
| `mpsc::Sender<T>` | if `T: Send` | if `T: Send` | |
| `mpsc::Receiver<T>` | if `T: Send` | ❌ | single consumer |
| `*const T`, `*mut T`, `NonNull<T>` | ❌ | ❌ | conservative default. Wrappers opt in with `unsafe impl` |
| `thread::JoinHandle<T>` | ✅ | ✅ | |

`thread::spawn` needs `F: Send + 'static` (use `move` and `Arc`). `thread::scope` drops the `'static`
requirement, so you can borrow locals. `tokio::spawn` needs `Future: Send + 'static`: don't hold a
`MutexGuard` or `Rc` across `.await`.

---

## 7. Memory ordering summary (M09 §3.10, Rust Atomics and Locks ch. 3)

| Ordering | Guarantees | Use for |
|---|---|---|
| `Relaxed` | Atomicity and a single total modification order **per variable**. No ordering of other memory | counters, statistics, ID generators |
| `Release` (store) | All writes before it become visible to a thread that `Acquire`-loads the stored value | publishing data: "the data is ready" |
| `Acquire` (load) | Reads after it see everything written before the matching `Release` | consuming published data |
| `AcqRel` | Both, for read-modify-write (`fetch_add`, `swap`, `compare_exchange`) | locks, refcount decrement-to-zero |
| `SeqCst` | Acquire/Release plus a single global order of all `SeqCst` operations | when two threads each store one flag and load the other's (Dekker / store-buffer). Rarely needed |

Rules of thumb:

- **Flag + data:** writer does `data = …; ready.store(true, Release)`, reader does
  `while !ready.load(Acquire) {} read data`.
- **Spinlock:** lock with `compare_exchange_weak(false, true, Acquire, Relaxed)` (`Relaxed` is the failure
  ordering) and unlock with `store(false, Release)`. Spin with `std::hint::spin_loop()`.
- **`Arc` drop:** `fetch_sub(1, Release)`, and if the count was 1, `fence(Acquire)` before freeing.
- **`compare_exchange_weak` in a loop** (it may fail spuriously). Use `compare_exchange` for a one-shot
  attempt. `fetch_update` wraps the CAS loop.
- On x86 every load is already Acquire and every store Release, so missing orderings hide there and break
  on ARM (Apple Silicon). Test on ARM, and use Miri or loom for confidence.

---

## 8. Common compiler errors → fixes

| Code | Message (short) | Usual fix |
|---|---|---|
| E0382 | use of moved value | borrow (`&x`) instead of moving; `.clone()` if you really need two; restructure so the move comes last |
| E0499 | two mutable borrows | shorten the first borrow (NLL), `split_at_mut`, split the struct borrow field by field, use indices |
| E0502 | mutable borrow while immutably borrowed | finish reading first (copy the value out), collect then mutate, use the `entry` API |
| E0505 | move out while borrowed | end the borrow before the move, or clone the borrowed part |
| E0506 | assign to borrowed value | end the borrow first |
| E0507 | move out of borrowed content / index | `.clone()`, `mem::take`, `Option::take`, iterate by reference, `&v[i]` |
| E0515 | return reference to local | return the owned value (`String`, `Vec`) instead |
| E0597 | borrowed value does not live long enough | move the owner to an outer scope; return owned data |
| E0716 | temporary dropped while borrowed | bind the temporary with `let` first |
| E0106 | missing lifetime specifier | add `<'a>` and tie the output to the right input; or return an owned type |
| E0621 / "lifetime may not live long enough" | explicit lifetime required / output not tied to the input | add or adjust the lifetime parameters; check which input you actually borrow from |
| E0310 | `T` may not live long enough | add `T: 'static` (e.g. for `thread::spawn`, `Box<dyn Any>`) or use scoped threads |
| E0373 | closure may outlive the function | `move \|\| …` (and clone `Arc`s before the closure) |
| E0277 | trait bound not satisfied | add a bound (`T: Display`), derive the trait, convert the type; read which trait and which type |
| E0308 | mismatched types | check `&` vs owned, `;` turning an expression into `()`, `Option<T>` vs `T` |
| E0369 / E0599 | operator or method not found | add a bound (`T: Add<Output = T>`), import the trait (`use std::io::Write`) |
| E0282 | type annotations needed | `collect::<Vec<_>>()`, `parse::<i64>()`, annotate the `let` |
| E0384 / E0596 | assign twice / borrow immutable as mutable | `let mut` |
| E0381 | used binding isn't initialized | initialize on every path |
| E0004 | non-exhaustive patterns | handle the missing variants; `_` only if new variants really should fall through |
| E0023 / E0026 | wrong pattern fields | match the variant's actual shape |
| E0038 | trait is not dyn compatible | add `where Self: Sized` to the offending method, or use generics instead of `dyn` |
| E0117 / E0119 | orphan rule / conflicting impls | newtype wrapper; narrow the blanket impl |
| E0072 | recursive type has infinite size | `Box<Self>` (or `Rc`, `Vec`) |
| E0204 | `Copy` impl on non-`Copy` field | derive only `Clone`, or make the fields `Copy` |
| E0425 / E0433 / E0432 / E0603 | unresolved name / path / import, private item | `use` the right path; `pub` or `pub(crate)` the item; check `mod` declarations |
| E0133 | call to unsafe fn without `unsafe` | `unsafe { … }` with a `// SAFETY:` comment. In 2024 you need it inside `unsafe fn` bodies too (lint) |
| (lint) `static_mut_refs` | reference to `static mut` (deny in 2024) | `AtomicXxx`, `Mutex`, `OnceLock`, or `&raw const`/`&raw mut` |

**How to read any error:** read the first line, then the primary span (`^^^`), then every `note:` and
`help:`, then run `rustc --explain E0XXX`. Fix the **first** error and recompile. Later errors are often
caused by the first one.

---

## 9. Performance checklist (M13)

1. **Measure first:** `--release`, a realistic input, `std::hint::black_box`, several runs, median.
   Profile (`samply record`, `cargo flamegraph`) before changing anything. Estimate the floor (I/O, memory
   bandwidth).
2. **Algorithm and data structure** first: O(n²) → O(n log n) beats every micro-optimization.
3. **Allocation:** `Vec::with_capacity`, reuse buffers (`clear()` keeps capacity), `read_line` into one
   `String`, avoid `format!` and `to_string()` in loops (`write!` into a buffer), `&str` instead of
   `String` keys, `Cow`, `SmallVec`/arrays for small fixed sizes.
4. **Hashing:** default SipHash is DoS-resistant but slow. For integer keys use FxHash-style or
   `BTreeMap`, or for dense keys, a `Vec` indexed by key. Use `entry()` to avoid double lookups.
5. **Memory layout:** contiguous `Vec<T>` beats linked structures. Use struct-of-arrays for hot loops, a
   flat `Vec` with `y * w + x` for grids, smaller integer types, and keep hot fields together.
6. **Bounds checks:** iterate instead of indexing; `chunks_exact`/`as_chunks`; `zip` slices; assert lengths
   up front so LLVM can hoist the checks. Check the asm (`cargo asm`, godbolt).
7. **Dispatch:** generics (monomorphized, inlinable) in hot loops; `dyn` at boundaries. Use `#[inline]`
   for small cross-crate functions only.
8. **I/O:** `BufReader`/`BufWriter`, `stdout().lock()`, read the whole file as bytes (`fs::read`), parse
   bytes rather than `str` when the input is ASCII.
9. **Parallelism:** `thread::scope` with chunks (or rayon in real projects), and per-thread accumulators
   merged at the end. Avoid false sharing (pad hot atomics to 128 bytes on Apple Silicon). Amdahl's law
   caps the speedup.
10. **Build:** `lto = "fat"`, `codegen-units = 1`, `panic = "abort"` where acceptable, `-C target-cpu=native`
    for local runs. Keep `debug = 1` so profiles symbolize.

---

## 10. Idiom checklist (M14 §9.1, Rust API Guidelines)

- [ ] **Naming:** `as_` (free, borrowed→borrowed), `to_` (expensive or owned), `into_` (consumes self);
      getters without `get_`; `iter`/`iter_mut`/`into_iter`; `new`/`with_capacity`/`from_*` constructors;
      `UpperCamelCase` types, `snake_case` functions, `SCREAMING_SNAKE` consts.
- [ ] **Inputs are general:** `&str`, `&[T]`, `impl AsRef<Path>`, `impl Into<String>`, `impl IntoIterator`.
- [ ] **Outputs are owned when created** and borrowed when stored. No defensive `.clone()` to quiet the
      borrow checker (rethink ownership instead).
- [ ] **Parse, don't validate:** newtypes with private fields and `TryFrom`/`FromStr` constructors make
      illegal states unrepresentable. Use enums instead of `bool` parameters and state flags.
- [ ] **Errors:** libraries return a concrete error enum (`Display` + `Error` + `source`,
      `#[non_exhaustive]`); applications use `Box<dyn Error + Send + Sync>` or `anyhow`. No `unwrap()` on
      external input; `expect("reason")` only on real invariants.
- [ ] **Common traits derived:** `Debug` always; `Clone`, `PartialEq`, `Eq`, `Hash`, `Default`,
      `PartialOrd`, `Ord` where they make sense. `Send + Sync` unless there's a reason not to be.
- [ ] **Builders** for more than ~3 optional parameters; `Default` + struct update syntax for plain configs.
- [ ] **RAII** for cleanup (guards with `Drop`), not "remember to call `close()`".
- [ ] **`#[must_use]`** on pure functions and on types whose being ignored is a bug.
- [ ] **Return iterators** (`impl Iterator<Item = …> + '_`) instead of collecting into a `Vec` you don't need.
- [ ] **Exterior mutability by default** (`&mut self`). Use interior mutability only for caches,
      counters, and shared state, and document it.
- [ ] **Pattern matching over flag-checking:** `match`, `let-else`, `if let … &&` chains; exhaustive enums.
- [ ] **No `unsafe`** without a `// SAFETY:` comment proving the contract; keep it in small, tested,
      Miri-checked modules behind safe APIs.
- [ ] **Docs:** crate-level `//!`, an example on every public item, `# Errors`, `# Panics`, and `# Safety`
      sections. Doc tests pass.
- [ ] **Tooling clean:** `cargo fmt`, `cargo clippy --all-targets -- -D warnings` (and look at
      `-W clippy::pedantic`), `[lints]` in `Cargo.toml`, tests green, Miri for unsafe code.

---

## 11. Toolchain commands you'll type constantly (M00)

```sh
cargo test -p m05-exercises ex07 -- --nocapture   # one exercise, show prints
cargo watch -c -x 'test -p m05-exercises ex07'     # re-run on save
cargo clippy --all-targets -- -D warnings          # lint like CI
cargo fmt                                          # format
cargo doc --open                                   # your docs + deps
cargo build --release && ./target/release/app      # optimized build
cargo +nightly miri test -p m11-exercises          # UB checker (M08, M11)
rustc --explain E0502                              # long-form error explanation
rustc --edition 2024 --crate-type lib broken/x.rs  # compile a broken/ file
cargo rustc --release -- --emit=asm                # see the assembly (or cargo-show-asm / godbolt.org)
samply record ./target/release/app input.txt       # profile (macOS / Linux)
```
