# Project 11 — `ecs-lite`: a tiny entity-component-system that fights you on borrowing

You will build a small ECS (the data layout behind many game engines): entities are just ids, components are plain structs attached to entities, and systems are closures that loop over "every entity that has components A and B". The design looks trivial in a dynamic language. In Rust it forces you to confront four things at once: how to store values of *many different types* in one container (`dyn Any`, `TypeId`), how to give out several `&mut` borrows into one structure (borrow splitting), how generics and trait objects divide the work (static knowledge of `T` vs. erased storage), and how to make an API where stale handles are detected instead of dereferenced (generational ids).

* **Difficulty:** ★★★☆☆ (v1) to ★★★★☆ (v2 + `query2_mut`)
* **Estimated time:** 10–14 hours over a week
* **Prerequisites:** [Module 03 — structs, enums, patterns](../modules/03-structs-enums-patterns/README.md), [Module 05 — collections, iterators, closures](../modules/05-collections-iterators-closures/README.md), [Module 06 — traits and generics](../modules/06-traits-generics/README.md) (primary). Helpful: [Module 02 — ownership and borrowing](../modules/02-ownership-borrowing/README.md).

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must answer afterward |
|---|---|---|
| Trait bounds on generics (`C: Component`, `T: 'static`) | `World::insert::<C>` must key a map by `TypeId::of::<C>()`, which requires `C: 'static` | Why does `TypeId::of::<T>()` demand `T: 'static`, and what bug would be possible without it? |
| `dyn Any` and downcasting | v1 storage is `HashMap<TypeId, Box<dyn Any>>` | After the downcast succeeds, who guarantees the cast is right? What is the `TypeId` of a `Box<dyn Any>` itself? |
| Associated types and consts | `Component` carries `const NAME`; storage trait carries an associated item type | When do you pick an associated type over a generic parameter on a trait? |
| Trait objects vs. generics | The map holds erased storages, but queries are generic | Which operations *need* `T` (so go through generics) and which cannot know `T` (so go through a vtable)? |
| `impl Trait` in argument and return position | `query` returns `impl Iterator<Item = (Entity, &C)>`; systems take `impl FnMut` | In edition 2024, which lifetimes does a returned `impl Trait` capture, and how is that different from 2021? |
| Borrow splitting | `query2_mut::<A, B>` needs `&mut` to two storages that live in the same map | Why can the compiler not prove `A != B`, and what are three ways to make the borrows disjoint? |
| Lifetimes in iterator types | The query iterator borrows from `&self` / `&mut self` | Why does an iterator returned from `&mut self` keep the *whole* world borrowed for its lifetime? |
| Generational ids (newtype + invariants) | `Entity { index, generation }` stops use-after-despawn | What invariant does `Entity` keep, and which fields must stay private to protect it? |
| Closures stored as `Box<dyn FnMut>` | Systems are boxed closures run by a `Schedule` | Why `FnMut` and not `Fn`? Why does storing it force `'static`? |

## Ground rules

1. **No crates.** std only (`std::any`, `std::collections`).
2. **No `unsafe`** anywhere in v1 or v2. If you reach for it to get two `&mut`, you are skipping Concept lab 3.
3. **No `unwrap()` / `expect()` in the library** (`src/`). Tests may unwrap. A downcast that "cannot fail" still returns an `Option`; decide in a comment whether you map it to an error or to a `debug_assert!` plus `None`, and justify.
4. **No `clone()` on a component to dodge a borrow error** until you have written, in a comment, which borrow the compiler rejected and why. Most of these clones are the symptom of an API shape problem.
5. **No `Rc<RefCell<_>>` in v1 or v2.** It appears in a stretch goal so you can compare.
6. All fields of `Entity` and of storage types are private. The public API is the only way to construct or mutate them.

**Forbidden shortcuts** (each bypasses a lesson):

* A `Vec<Option<Box<dyn Any>>>` per entity ("a bag of components per entity"). It avoids `TypeId` keyed storage and the whole point of a typed-storage design: contiguous per-type data and borrow splitting between types.
* Third-party "get many mut" helpers, or hand-rolled raw-pointer tricks. Use what std provides (see Concept lab 3) and understand why it is safe.
* `std::any::type_name` as a map key. It is for diagnostics; it is not guaranteed unique. `TypeId` is the identity.
* A global `static mut` world, or `thread_local!` world, to avoid passing `&mut World` to systems.
* The `Entity` as plain `usize` index "for now". Generations are Requirement R1; retrofitting them later teaches you nothing.

## Concept labs (do these BEFORE the milestone that needs them)

Type each snippet from scratch in `/tmp` (not in your crate). Write your prediction on paper first.

### Lab 1 — before M2: what is a `TypeId`, and what does `type_id()` return?

```rust
use std::any::{Any, TypeId};
fn main() {
    let items: Vec<Box<dyn Any>> = vec![Box::new(7_i32), Box::new(String::from("hi")), Box::new(7_u32)];
    for it in &items {
        println!("{} {} {}", (**it).type_id() == TypeId::of::<i32>(),
            it.downcast_ref::<i32>().is_some(), it.downcast_ref::<String>().is_some());
    }
    let b: &Box<dyn Any> = &items[0];
    println!("{}", b.type_id() == TypeId::of::<i32>());
    println!("{}", (**b).type_id() == TypeId::of::<i32>());
}
```

**Predict:** five lines of output. Which are `true`? Note the last two lines differ only by `**`.
**Run it.** Expected: `true true false` / `false false true` / `false false false` / `false` / `true`.
**Explain:** `Any::type_id` is a trait method with a blanket impl for every `T: 'static`. Method resolution on `&Box<dyn Any>` finds the impl for `Box<dyn Any>` *itself* (a `'static` type) before auto-dereferencing to the vtable. Calling it on `dyn Any` (via `**`) dispatches through the vtable and gets the concrete type. In your storage code, a missing `*` here produces "downcast always fails" bugs with no compiler error.

### Lab 2 — before M2: the `'static` bound (deliberately broken)

```rust
use std::any::Any;
fn boxit<T>(x: T) -> Box<dyn Any> { Box::new(x) }
fn main() { let _ = boxit(1); }
```

**Predict:** the error code and the one-line fix suggestion. Why is the code wrong even though `main` only passes an `i32`?
**Run it.** It fails with `E0310` (parameter type `T` may not live long enough).
**Fix it two different ways:** (a) add a bound on `T` using the lifetime, (b) add a bound using a trait that already implies it. Then answer: why is `Box<dyn Any>` secretly `Box<dyn Any + 'static>`, and what would go wrong if a `Box<dyn Any + 'a>` holding a `&'a str` could be downcast and stored in a `HashMap` that outlives `'a`?
**Explain:** `dyn Trait` in a `Box` defaults to `+ 'static`. The type being erased must therefore be `'static`, which is exactly what `TypeId` needs: two types that differ only in lifetime would have to share a `TypeId`.

### Lab 3 — before M4: two `&mut` out of one map (deliberately broken)

```rust
use std::collections::HashMap;
fn main() {
    let mut m: HashMap<&str, Vec<i32>> = HashMap::new();
    m.insert("a", vec![1]);
    m.insert("b", vec![2]);
    let a = m.get_mut("a").unwrap();
    let b = m.get_mut("b").unwrap();
    a.push(10);
    b.push(20);
}
```

**Predict:** error code, and *which line* the compiler blames and which line it points at as the conflicting earlier borrow.
**Run it.** `E0499`.
**Fix it in two different ways,** then discuss the third:
1. Use `HashMap::get_disjoint_mut` (stable since 1.86; check its signature and what it returns when two keys are equal). What does it cost at runtime that the borrow checker version would not?
2. Restructure so that `a` and `b` live in two *fields* of a struct (`self.left`, `self.right`). Why does the compiler accept disjoint fields but reject two calls to a method?
3. (Think only) take `a`'s value *out* of the map (`remove`), use `b`, re-insert `a`. What invariant is briefly broken, and what if you `?`-return in the middle?

Then type this and predict the output: `let mut v = vec![1,2,3,4]; let (l, r) = v.split_at_mut(2); l[0] += r[1]; println!("{v:?}");` (Expected `[5, 2, 3, 4]`.) Explain how `split_at_mut` can exist in safe Rust's API while being implemented with `unsafe` inside std.

### Lab 4 — before M3: associated types and consts

```rust
trait Component { const NAME: &'static str; type Id: Copy + std::fmt::Debug; fn id(&self) -> Self::Id; }
struct Hp(u32);
struct Tag(char);
impl Component for Hp  { const NAME: &'static str = "hp";  type Id = u32;  fn id(&self) -> u32  { self.0 } }
impl Component for Tag { const NAME: &'static str = "tag"; type Id = char; fn id(&self) -> char { self.0 } }
fn describe<C: Component>(c: &C) -> String { format!("{}={:?}", C::NAME, c.id()) }
fn main() { println!("{} {}", describe(&Hp(3)), describe(&Tag('x'))); }
```

**Predict:** output. Then change `describe` to take `&dyn Component`: **predict** the error code (hint: there are two separate reasons this is not allowed; name both). The compiler reports `E0191` first; then delete `type Id` and its method and see which code the associated const alone produces (`E0038`). Expected first output: `hp=3 tag='x'`.
**Explain:** an associated const and an associated type are both properties of the *type*, so they need a concrete `Self` to be named. A trait with an associated const is not dyn compatible (`E0038`), and one with an associated type can only be used as `dyn Trait<Id = ..>` (`E0191` otherwise). This is exactly why v2 needs a *second*, smaller trait for erased storage.

### Lab 5 — before M5: upcasting to `Any`

Type a trait `Bag: Any { fn len(&self) -> usize; }`, a generic struct `Items<T>(Vec<T>)` with `impl<T: 'static> Bag for Items<T>`. In `main`, make `Box<dyn Bag>` from `Items(vec![1u8, 2])`, then take `let a: &dyn Any = &*b;` and call `a.downcast_ref::<Items<u8>>()`.
**Predict:** does the coercion `&dyn Bag -> &dyn Any` compile on your toolchain (trait upcasting is stable since Rust 1.86)? What does `downcast_ref::<Items<u8>>().is_some()` print? What about `::<Items<u16>>`?
**Run it,** then also do the same with `&mut`, pushing through `downcast_mut`.
**Explain:** before 1.86 people wrote `fn as_any(&self) -> &dyn Any` boilerplate in every impl. Find that pattern in older code and say why it is no longer needed. (You still need `Any` as a *supertrait*; why?)

## Requirements

**R1. Entities.** `Entity` is `Copy + Eq + Hash + Debug` and contains `index: u32` and `generation: u32`. `World::spawn() -> Entity`. Despawning bumps the slot's generation and puts the index on a free list; the next `spawn` reuses the index with the *new* generation. A stale `Entity` must be rejected everywhere (`is_alive` is `false`, `get` returns `None`, `insert` returns `Err(EcsError::Stale(e))`).

**R2. Components.** `pub trait Component: 'static {}` with a blanket impl **or** an opt-in `impl` (decide; see M1 "Think first"). `World::insert<C: Component>(&mut self, e: Entity, c: C) -> Result<Option<C>, EcsError>` returns the previous value of that component if present. `remove::<C>`, `get::<C>`, `get_mut::<C>`, `has::<C>`.

**R3. Despawn removes all components.** `despawn(e)` must delete `e`'s components from *every* storage without knowing their types at the call site.

**R4. Queries.** All return `impl Iterator` (the `query2_mut*` forms wrap it in `Result`, see below):
* `query::<A>() -> Item = (Entity, &A)`
* `query_mut::<A>() -> Item = (Entity, &mut A)`
* `query2::<A, B>() -> Item = (Entity, &A, &B)` (entities having both)
* `query2_mut::<A, B>() -> Result<impl Iterator<Item = (Entity, &mut A, &B)>, EcsError>` and `query2_mut_mut::<A, B>()` (item `(Entity, &mut A, &mut B)`, same `Result` shape). If a component type has never been inserted, the query must yield an empty iterator, not an error (your lazily-creating storage step must not borrow the map twice). If `A` and `B` are the same type, return `Err(EcsError::AliasedQuery)` (you cannot make an iterator of two `&mut` to the same storage). Document why this is a runtime check and not a compile-time one.

Order of iteration: by increasing storage position (v1: whatever the map gives, document it; v2: dense order).

**R5. Systems.** `Schedule::add<F: FnMut(&mut World) + 'static>(&mut self, name: &'static str, f: F)` and `Schedule::run(&mut self, world: &mut World)`, running in insertion order. `Schedule::add_before(name, other, f)` is optional (stretch).

**R6. Resources (small).** `World::insert_resource<R: 'static>(r)`, `resource::<R>() -> Option<&R>`, `resource_mut::<R>()`. One value per type. Implement it with the *same* mechanism as v1 components and note the duplication.

**R7. Two storages behind one trait (v2).** `SparseSet<T>`: `sparse: Vec<Option<u32>>` indexed by `Entity::index`, `dense: Vec<T>`, `dense_entities: Vec<Entity>`. `insert`, `remove` (swap-remove, fixing up the moved item's sparse slot), `get`, `get_mut`, `iter`, `iter_mut`, all O(1) except iteration (O(dense)).

**Example session (the integration test you should be able to write on day one):**

```text
let mut w = World::new();
let a = w.spawn(); let b = w.spawn();
w.insert(a, Pos { x: 0.0, y: 0.0 })?;  w.insert(a, Vel { dx: 1.0, dy: 2.0 })?;
w.insert(b, Pos { x: 5.0, y: 5.0 })?;                       // b has no Vel
for (_, p, v) in w.query2_mut::<Pos, Vel>()? { p.x += v.dx; p.y += v.dy; }
assert_eq!(w.get::<Pos>(a), Some(&Pos { x: 1.0, y: 2.0 }));
assert_eq!(w.get::<Pos>(b), Some(&Pos { x: 5.0, y: 5.0 }));  // untouched
w.despawn(a);  let c = w.spawn();                            // c reuses a's index
assert_eq!(c.index(), a.index());  assert_ne!(c, a);
assert!(w.get::<Pos>(a).is_none());                          // stale handle is inert
```

## Milestones

| # | What | Done when | Think first (write in DESIGN.md before coding) | Checkpoint question |
|---|---|---|---|---|
| M1 | `Entity` + allocator (R1) with generation checks, no components yet | Spawn/despawn/reuse tests pass, including 10k spawn/despawn cycles keeping `len` of the slot table bounded | Who owns the free list? Is `Entity` `Copy`; what *breaks* if it were not? Which fields are `pub`? How do you handle generation overflow of `u32`? | Draw the state of slots and free list after `spawn, spawn, despawn(0), spawn`. |
| M2 | v1 typed storage: `HashMap<TypeId, Box<dyn Any>>`, `insert/get/get_mut/remove` (R2) | Component tests pass for 3+ component types; `get::<C>` returns `None` (not panic) for an unused type | What is the *value* type behind each `TypeId` entry (a `Vec<Option<C>>`? a `HashMap<Entity, C>`)? Where exactly does a downcast happen, and what is the type after it? | Why can `get::<C>` never hit a *wrong-type* downcast if only your code inserts? What property of `TypeId` does that rely on? |
| M3 | Single-type queries (`query`, `query_mut`) returning `impl Iterator` | Queries visit exactly the entities holding `C`; mutation through `query_mut` is visible via `get` | What is the lifetime of the returned iterator and what does it borrow? Who borrows what while a `query_mut` iterator is alive? Write the signature with explicit lifetimes first, then see if elision gives you the same. | Why can you not call `w.spawn()` inside a `for` loop over `w.query::<Pos>()`? Quote the borrow. |
| M4 | Two-type queries including `query2_mut` (R4) with the aliasing check | Example session passes; `query2_mut::<Pos, Pos>` returns `Err`; no `unsafe` | List the 3 techniques from Lab 3. Pick one for v1, justify. What would `query2_mut` need if both storages sat in the same `Vec`? | Why is "A and B are different types" not something the type checker can see, but "two different struct fields" is? |
| M5 | Erased `despawn` (R3) + systems/`Schedule` (R5) + resources (R6) | Despawn leaves no component behind (test with a `Drop`-counting component); schedule test shows ordering | `despawn` has no `C`. What trait-object interface lets you say "remove entity e" to a storage whose element type you do not know? Is that trait dyn-compatible? | Why `Box<dyn FnMut(&mut World) + 'static>`: which of `Fn`/`FnMut`/`FnOnce` does a *repeatedly run* system need? |
| M6 | v2: `SparseSet<T>` replaces the per-type container; the v1 public API is unchanged | All v1 tests pass unmodified; a micro-benchmark (below) shows iteration is faster than v1 | What is the invariant between `sparse`, `dense`, `dense_entities`? What does `remove` do to keep it? Should the storage be generic over `T` *and* erased behind a trait? | What does `swap_remove` change about iteration order, and who may depend on it? |

## Implementation guidance

### Suggested layout (signatures only)

```rust
// entity.rs
pub struct Entity { /* index: u32, generation: u32  (private) */ }
impl Entity { pub fn index(self) -> u32; pub fn generation(self) -> u32; }
pub(crate) struct Allocator { /* generations: Vec<u32>, free: Vec<u32> */ }
impl Allocator { pub(crate) fn alloc(&mut self) -> Entity; pub(crate) fn free(&mut self, e: Entity) -> bool; pub(crate) fn is_alive(&self, e: Entity) -> bool; }

// storage.rs
pub trait Component: 'static {}
pub(crate) trait ErasedStorage: std::any::Any { fn remove_entity(&mut self, e: Entity); /* what else must be type-agnostic? */ }
pub(crate) struct SparseSet<T> { /* ... */ }
impl<T: 'static> ErasedStorage for SparseSet<T> { /* ... */ }

// world.rs
pub struct World { /* allocator, storages: HashMap<TypeId, Box<dyn ErasedStorage>>, resources */ }
impl World {
    pub fn query<C: Component>(&self) -> impl Iterator<Item = (Entity, &C)>;
    pub fn query2_mut<A: Component, B: Component>(&mut self)
        -> Result<impl Iterator<Item = (Entity, &mut A, &B)>, EcsError>;
    fn storage<C: Component>(&self) -> Option<&SparseSet<C>>;      // downcasts (shared)
    fn storage_mut<C: Component>(&mut self) -> &mut SparseSet<C>;  // downcasts (mut), creating lazily; `query2_mut` must split the map itself, so it downcasts too: keep that to one helper
}

// schedule.rs
pub struct Schedule { /* Vec<(&'static str, Box<dyn FnMut(&mut World)>)> */ }
```

### Key design decisions (choose, then justify in DESIGN.md)

1. **Blanket `impl<T: 'static> Component for T` vs. opt-in `impl Component for Pos {}`.** Blanket: zero ceremony, but `Entity`, `String`, and `i32` become components, and you can never add per-component behaviour (`NAME`) later without specialization. Opt-in: noise, but a place to hang associated items and a defence against typos like inserting `&str`. Which will you pick, and what does the orphan rule (Module 06) say about users implementing it for foreign types?
2. **Where the downcast lives.** Option A: scatter `downcast_ref::<SparseSet<C>>()` calls. Option B: exactly two private functions (`storage`, `storage_mut`). B localises the only "stringly-typed" step in the crate. Argue why B is safer *even with no `unsafe`*.
3. **Erased trait scope.** `ErasedStorage` must hold only operations that do not mention `T`. List your candidates (`remove_entity`, `len`, `clear`) and classify each: needs `T`? then it goes through generics (called as `storage::<C>().foo()`), else vtable.
4. **Static vs. dynamic dispatch for systems.** `Vec<Box<dyn FnMut(&mut World)>>` pays one indirect call per system per frame; a tuple-of-closures generic would be monomorphised and inlined but cannot be built at runtime. Say which costs matter for ~100 systems per frame and why.
5. **Borrow splitting for `query2_mut`.** Options: (i) `get_disjoint_mut` on the map with both `TypeId`s, then downcast each half; (ii) store `storages` as `Vec<Box<dyn ...>>` indexed by a per-type id and use `split_at_mut`; (iii) temporarily `remove` one storage from the map and re-insert after the iteration (needs a guard type with `Drop`; what happens if the user `break`s out of the loop?). Compare panic-safety, API shape and cost.

### Compiler errors you WILL hit (and why the compiler is right)

* **`E0499` / `E0502` on `query2_mut`.** Two `self.storages.get_mut(..)` calls overlap. The compiler is right: it does not know the keys differ, and `HashMap::get_mut` borrows the *whole map*. Fix shape: get both through one call that proves disjointness (runtime check, returns `Option`/array of `Option`), or split ownership so they sit in different borrows.
* **`E0310` on `fn insert<C>(...)`** when you box `C` as `dyn ...`. See Lab 2; the bound belongs on the trait (`Component: 'static`) so callers cannot forget it.
* **`E0038` "not dyn compatible"** when you add `fn get<T>(&self, e: Entity) -> Option<&T>` to the erased trait. A generic method has infinitely many vtable slots. Fix shape: keep it off the erased trait, or add `where Self: Sized` and accept it is not callable through `dyn`.
* **`E0282` / `E0283` "type annotations needed" on `w.query()`** when `A` appears only in the return type (which code you get depends on whether `A` has trait bounds). This is correct: nothing constrains it. Fix shape: turbofish `w.query::<Pos>()` or annotate the pattern.
* **`E0502` when you try to `despawn` inside a loop over `query`.** The iterator holds `&World`. Fix shape: collect `Vec<Entity>` first (`let dead: Vec<_> = ...collect();`) and then despawn. Ask yourself why this is the *same* rule as iterator invalidation in other languages but a compile error here.
* **"captures lifetime that does not appear in bounds" or an unexpected `'static` demand** when returning `impl Iterator` that holds `&self`. Understand the 2024 capture rules before sprinkling `+ '_`.

### Hints (open one at a time, only after 30 minutes stuck)

<details><summary>Hint 1: nudge — storing different types in one map</summary>

The map's value type must be *one* type. Which one type can hold a `SparseSet<Pos>` and a `SparseSet<Vel>`? Think of what `Box<dyn ...>` erases and what you must therefore ask the *key* to remember.
</details>

<details><summary>Hint 2: concept pointer — getting the type back</summary>

`Any` offers `downcast_ref::<T>()` / `downcast_mut::<T>()` on `dyn Any`. You hold `Box<dyn ErasedStorage>`; after Lab 5 you know how to reach `dyn Any` from it. The `T` you downcast to is `SparseSet<C>`, *not* `C`. Write a one-line comment on why the key and the cast type must agree.
</details>

<details><summary>Hint 3: concept pointer — two mutable borrows</summary>

You need an API that takes *several keys at once* and returns *several `&mut` at once*; the map can check at runtime that the keys differ. Read the docs of the std method from Lab 3 and note the conditions: it panics on duplicate keys and yields `None` for absent ones, so create both storages first. For the Vec-based alternative, `split_at_mut` makes two disjoint sub-slices.
</details>

<details><summary>Hint 4: shape of the solution — the zipped iterator</summary>

For `query2_mut::<A, B>`: the driver must be the *mutable* side `A` (you cannot drive from `B` and call `get_mut` on `A` per item without `unsafe`, so the "iterate the smaller set" optimisation is only available for `query2`). Iterate `A`'s `(Entity, &mut A)` pairs, and for each entity ask the other (shared) storage `get(entity)`; `filter_map` out the misses. The returned iterator's lifetime is that of the `&mut self` borrow, and it holds both storage borrows. No `unsafe` needed because `&mut A`-storage and `&B`-storage came out of the map as *different* borrows.
</details>

<details><summary>Hint 5: shape of the solution — erased despawn</summary>

A method whose signature mentions only `Entity` (no `T`) is dyn-compatible, so it can live on the erased trait. Ask: which collection method lets you visit every `Box<dyn ErasedStorage>` mutably, and where does `T` come back into scope? (Inside the `impl<T> ErasedStorage for SparseSet<T>` body.)
</details>

## Acceptance criteria

* `cargo test` passes with at least these named tests: `stale_entity_is_inert`, `index_reuse_bumps_generation`, `despawn_removes_all_components` (uses a component whose `Drop` increments a counter), `query2_skips_entities_missing_one_component`, `query2_mut_same_type_is_error`, `swap_remove_keeps_sparse_consistent` (random ops vs. a `HashMap` model, using a tiny hand-written LCG, no `rand` crate), `resource_roundtrip`, `schedule_runs_in_order`.
* `cargo clippy --all-targets -- -D warnings` is clean. No `#[allow]` without a comment.
* `grep -rn "unsafe" src/` returns nothing. `grep -rnE "unwrap\(|expect\(" src/` returns nothing.
* A test asserts `size_of::<Entity>() == 8`. In DESIGN.md record `size_of::<Option<Entity>>()` (it is not 8; say why) and what would make it 8 (see stretch 4).
* Micro-benchmark (a `src/bin/bench.rs` using `std::time::Instant` and `std::hint::black_box`): 100k entities, `Pos` on all, `Vel` on half; time one `query2_mut` pass in v1 and v2. Record numbers and one sentence explaining the difference *in terms of memory layout*.
* Optional: `cargo +nightly miri test` is expected to pass trivially since there is no `unsafe`. If it does not, you found a bug in your own reasoning.

## Reflection (write in DESIGN.md)

1. Why is `HashMap<TypeId, Box<dyn Any>>` a "closed-world" container where the compiler cannot help you, and where in your code is the single place a type confusion could happen?
2. Explain in your own words why `query2_mut::<Pos, Pos>` cannot be rejected at compile time with the type system you used, and what language feature (if any) would be needed to reject it.
3. **What would break if you changed `Entity` from `{index, generation}` to a bare `u32` index?** Write the exact sequence of operations that exhibits the bug.
4. **How would this look in your first language and why is the Rust version different?** (E.g. a `Map<Class, List>` with casts, or a dynamic bag of fields.) Which checks moved from runtime to compile time and which stayed at runtime?
5. Why must the erased trait leave out `get::<T>`? How does the generic wrapper `World::get::<C>` get the typed access back?
6. What does `-> impl Iterator<Item = (Entity, &C)>` mean for how long `&self` stays borrowed? Show a snippet that compiles and one that does not.
7. Closures in the schedule are `'static`. What can a system capture, and how would you give a system access to *state of its own* across frames?

## Stretch goals

1. **Archetype-lite preview:** group entities with the same component set so `query2` becomes a zip of two dense slices. Concept: memory layout and cache behaviour (preview of [Module 13](../modules/13-performance-engineering/README.md)).
2. **Typed system parameters:** `impl<A: Component, F: FnMut(&A)> System for F`-style adapters so `schedule.add(|pos: &mut Pos, vel: &Vel| ...)` works for 1–3 params. Concept: blanket impls over closures, and why this needs a macro for N parameters (preview of [Module 12](../modules/12-macros-and-advanced-types/README.md)).
3. **`RefCell`-per-storage variant:** `World::get_mut` through `&self`, with runtime borrow checking. Compare ergonomics and failure modes (panics) with your borrow-splitting design (preview of [Module 08](../modules/08-smart-pointers-interior-mutability/README.md)).
4. **`NonZeroU32` niche:** store the generation as `NonZeroU32` (start at 1) so `Option<Entity>` is 8 bytes instead of 12; verify with `size_of`. Concept: niche optimisation and layout.
5. **Change detection:** a per-component "changed tick" and `query_changed::<C>()`. Concept: where to put extra data without breaking the iterator item type.
6. **Parallel systems preview:** which pairs of systems could run concurrently, given their declared reads/writes? Write the conflict check as a function over `TypeId` sets (preview of [Module 09](../modules/09-concurrency/README.md): `Send`/`Sync` on `World`).

## Further reading

* The Rust Book: the chapters "Generic Types, Traits, and Lifetimes", "Closures", and the trait-objects section of "Object-Oriented Programming Features of Rust" (chapter numbers shift between book editions).
* std docs: `std::any` (`Any`, `TypeId`), `HashMap::get_disjoint_mut`, `slice::split_at_mut`, `slice::get_disjoint_mut`.
* The Rust Reference: "Trait objects", "Dyn compatibility", and "Lifetime bounds" (default object lifetime bounds).
* The Rustonomicon: "Splitting Borrows".
* Edition Guide, 2024: "RPIT lifetime capture rules".
