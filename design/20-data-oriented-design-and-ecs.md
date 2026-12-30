# 20 — Data-oriented design and ECS: indices, columns and no inheritance

Rust's ownership rules make graphs of mutually referencing objects painful, and its performance story rewards data laid out the way the CPU reads it. Both pressures point to the same design: store plain data in `Vec`s, refer to things by index, and write functions that loop over columns. Read this after [project 11 (ecs-lite)](../projects/11-ecs-lite.md), and again with [project 23 (slabby)](../projects/23-slabby.md) and [project 31 (raytrace)](../projects/31-raytrace.md), where layout choices show up in a profiler.

## The problem

A game has players, monsters and bullets. Each has a position; some have velocity; some have health. The object-oriented reflex is a class hierarchy where every object owns a pointer to its friends. Moving every object that has a position and a velocity becomes a virtual call per object, over memory scattered across the heap, and "a monster that flies and swims" becomes a diamond-shaped inheritance puzzle. Rust has no inheritance at all, so the OOP shape does not even have an obvious translation.

## The tempting-but-wrong version

Attempt 1: keep entities in a `Vec` and hold two of them at once. This is the first thing that breaks.

```rust,compile_fail,E0499
struct Entity { hp: i32, x: f32 }

fn main() {
    let mut world = vec![Entity { hp: 10, x: 0.0 }, Entity { hp: 10, x: 1.0 }];
    let attacker = &mut world[0];
    let target = &mut world[1]; // second &mut into the same Vec
    target.hp -= 3;
    attacker.x += 1.0;
}
```

The compiler cannot prove that indices 0 and 1 differ, so this is `E0499`. The usual "fix", `Vec<Rc<RefCell<Entity>>>`, moves the checking to runtime (`already borrowed` panics) and scatters entities over the heap.

Attempt 2: the OOP transliteration, a trait object per entity and downcasting to ask a question the type system has forgotten.

```rust
use std::any::Any;

trait GameObject { fn as_any_mut(&mut self) -> &mut dyn Any; }
struct Player { x: f32, vx: f32 }
struct Rock { x: f32 }
impl GameObject for Player { fn as_any_mut(&mut self) -> &mut dyn Any { self } }
impl GameObject for Rock { fn as_any_mut(&mut self) -> &mut dyn Any { self } }

// "Move everything that has a velocity": every new kind needs another downcast arm.
fn integrate(world: &mut [Box<dyn GameObject>]) {
    for obj in world {
        if let Some(p) = obj.as_any_mut().downcast_mut::<Player>() {
            p.x += p.vx;
        }
        // A Bullet type with velocity? Edit this function. A Rock that starts moving? Rewrite Rock.
    }
}

fn main() {
    let mut w: Vec<Box<dyn GameObject>> = vec![Box::new(Player { x: 0.0, vx: 2.0 }), Box::new(Rock { x: 5.0 })];
    integrate(&mut w);
    let _ = Rock { x: 0.0 }.x;
}
```

What is wrong: a heap allocation and a vtable call per object, a downcast chain that grows with each kind, and behavior that is locked to the type instead of to the data an entity actually has.

## The idiomatic Rust version

Entities are **generational handles** (`index` + `generation`), components live in **dense columns** inside a sparse set, and systems are plain functions that borrow the columns they need. Borrowing two *different* columns at once is fine, because they are different fields.

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Entity { index: u32, generation: u32 } // 8 bytes, Copy: no lifetimes, no Rc

#[derive(Default)]
struct Entities { generations: Vec<u32>, free: Vec<u32> }

impl Entities {
    fn spawn(&mut self) -> Entity {
        if let Some(i) = self.free.pop() {
            Entity { index: i, generation: self.generations[i as usize] }
        } else {
            self.generations.push(0);
            Entity { index: self.generations.len() as u32 - 1, generation: 0 }
        }
    }
    fn alive(&self, e: Entity) -> bool { self.generations.get(e.index as usize) == Some(&e.generation) }
    fn despawn(&mut self, e: Entity) -> bool {
        if !self.alive(e) { return false; }
        self.generations[e.index as usize] += 1; // every old handle is now stale
        self.free.push(e.index);
        true
    }
}

/// Sparse set: O(1) insert/lookup/remove, and iteration over a gap-free Vec.
struct SparseSet<T> { sparse: Vec<Option<u32>>, dense_entities: Vec<u32>, dense: Vec<T> }

impl<T> SparseSet<T> {
    fn new() -> Self { SparseSet { sparse: Vec::new(), dense_entities: Vec::new(), dense: Vec::new() } }
    fn insert(&mut self, e: Entity, v: T) {
        let i = e.index as usize;
        if self.sparse.len() <= i { self.sparse.resize(i + 1, None); }
        match self.sparse[i] {
            Some(d) => self.dense[d as usize] = v,
            None => {
                self.sparse[i] = Some(self.dense.len() as u32);
                self.dense_entities.push(e.index);
                self.dense.push(v);
            }
        }
    }
    fn get(&self, e: Entity) -> Option<&T> {
        let d = (*self.sparse.get(e.index as usize)?)?;
        self.dense.get(d as usize)
    }
    fn remove(&mut self, e: Entity) -> Option<T> {
        let d = self.sparse.get_mut(e.index as usize)?.take()? as usize;
        let last = self.dense.len() - 1;
        self.dense.swap(d, last);
        self.dense_entities.swap(d, last);
        if d != last { self.sparse[self.dense_entities[d] as usize] = Some(d as u32); }
        self.dense_entities.pop();
        self.dense.pop()
    }
}

#[derive(Debug, PartialEq, Clone, Copy)] struct Pos { x: f32 }
#[derive(Debug, PartialEq, Clone, Copy)] struct Vel { dx: f32 }

struct World { entities: Entities, pos: SparseSet<Pos>, vel: SparseSet<Vel> }

// A "system" is just a function over columns. Iterate the smaller set, look up the other.
fn integrate(pos: &mut SparseSet<Pos>, vel: &SparseSet<Vel>) {
    for (i, v) in vel.dense_entities.iter().zip(&vel.dense) {
        if let Some(Some(d)) = pos.sparse.get(*i as usize) {
            pos.dense[*d as usize].x += v.dx;
        }
    }
}

fn main() {
    let mut w = World { entities: Entities::default(), pos: SparseSet::new(), vel: SparseSet::new() };
    let player = w.entities.spawn();
    let rock = w.entities.spawn();
    w.pos.insert(player, Pos { x: 0.0 }); w.vel.insert(player, Vel { dx: 2.0 });
    w.pos.insert(rock, Pos { x: 5.0 }); // no Vel: never touched by integrate

    integrate(&mut w.pos, &w.vel); // two disjoint field borrows: &mut pos, & vel
    assert_eq!(w.pos.get(player), Some(&Pos { x: 2.0 }));
    assert_eq!(w.pos.get(rock), Some(&Pos { x: 5.0 }));

    w.pos.remove(player);
    assert!(w.entities.despawn(player));
    let newcomer = w.entities.spawn(); // reuses index 0 with generation 1
    assert!(!w.entities.alive(player) && w.entities.alive(newcomer));
    println!("stale handle detected; {:?} replaced {:?}", newcomer, player);
}
```

Design decisions worth naming:
- `Entity` is `Copy` and holds no reference, so it can be stored anywhere without lifetimes.
- The generation makes a stale handle a checkable `false`, not a use-after-free or a silent hit on the new occupant of the slot.
- "Has a component" is the presence of a row, so adding velocity to a rock is a runtime `insert`, not a rewrite of a class.
- Removal is `swap_remove`-style, which keeps the dense column gap-free at the cost of unstable order.

## Why this works in Rust

- **Borrow checking works on fields.** `integrate(&mut w.pos, &w.vel)` borrows two fields of one struct. Inside one `Vec<Entity>` you cannot do the same for two elements, which is why the index-and-columns design fits the rules instead of fighting them.
- **Indices are `Copy` data, not borrows.** A `u32` does not extend the lifetime of anything, so there is no lifetime to name and no cycle to break. The price is that you, not the compiler, must handle staleness; the generation counter pays that price.
- **Monomorphization.** `SparseSet<Pos>` is a concrete type with a contiguous `Vec<Pos>`; there is no vtable and no per-element allocation.
- **`Vec<T>` is contiguous**, so a loop over a column is a linear scan the hardware prefetcher handles well.
- **No inheritance means composition is the default.** "Is a flying swimming monster" becomes "has Pos, Vel, Flying, Swimming rows".

## Measured: array-of-structs vs struct-of-arrays

Layout decides how much memory a loop drags through the cache. This benchmark sums one `f32` field out of a large record; compile with `-O`.

```rust
use std::hint::black_box;
use std::mem::size_of;
use std::time::Instant;

#[allow(dead_code)]
struct ParticleAos { x: f32, y: f32, z: f32, vx: f32, vy: f32, vz: f32, id: u64, name: [u8; 32], hp: i32 }

struct ParticlesSoa { x: Vec<f32>, _rest: Vec<f32> }

fn main() {
    const N: usize = 2_000_000;
    println!("size_of::<ParticleAos>() = {} bytes", size_of::<ParticleAos>());
    let aos: Vec<ParticleAos> = (0..N)
        .map(|i| ParticleAos { x: i as f32, y: 0.0, z: 0.0, vx: 0.0, vy: 0.0, vz: 0.0, id: i as u64, name: [0; 32], hp: 1 })
        .collect();
    let soa = ParticlesSoa { x: (0..N).map(|i| i as f32).collect(), _rest: vec![0.0; N] };

    for round in 0..3 {
        let t = Instant::now();
        let s1: f32 = black_box(&aos).iter().map(|p| p.x).sum();
        let a = t.elapsed();
        let t = Instant::now();
        let s2: f32 = black_box(&soa).x.iter().sum();
        let b = t.elapsed();
        assert_eq!(s1, s2);
        println!("round {round}: AoS {a:?}  SoA {b:?}");
    }
}
```

Measured on an Apple-silicon laptop (your numbers will differ, the direction will not):

```text
size_of::<ParticleAos>() = 72 bytes
round 0: AoS 29ms   SoA 2.8ms     (cold: page faults and cache misses)
round 2: AoS 3.5-5.5ms   SoA 1.8-2.0ms
```

AoS streams 72 bytes per element to use 4 of them, while SoA streams 4 bytes per element, so SoA moves 18 times less memory here. The warm speed-up is only about 1.3 to 3 times (it varied between runs), not 18, because the float sum is also limited by its chain of dependent additions, which caps what the smaller memory traffic can buy. Treat the ratio as something you must measure on your own hardware rather than a constant. Rule of thumb: **SoA wins when a hot loop touches few fields of many records; AoS wins when you usually touch all fields of one record at a time.**

## Variants and trade-offs

| Choice | Good for | Cost |
|---|---|---|
| `Vec<T>` + `usize` index | static graphs, trees built once, AST arenas | index invalid after `remove`/reorder |
| Generational index (as above) | long-lived handles with deletion | 8-byte handle, a check per access |
| Slab / free list ([project 23](../projects/23-slabby.md)) | stable slots, frequent insert/remove | holes; iteration skips vacant slots |
| Sparse set | few entities have the component, fast iteration over it | two indirections for random lookup |
| Archetype table (Bevy, Flecs style) | iterate many components together | moving an entity between tables on add/remove |
| `Rc<RefCell<T>>` graph | true shared ownership, small data | runtime borrow panics, pointer chasing, cycles leak |
| `enum` of kinds in one `Vec` | closed set of kinds, whole-record access | every value has the size of the largest variant |
| `dyn Trait` per object | open set of behaviors, plugins ([project 14](../projects/14-plugin-bus.md)) | heap per object, vtable call, no bulk operations |

Data-oriented design in a ray tracer ([project 31](../projects/31-raytrace.md)) means keeping spheres in a `Vec<Sphere>` or a BVH of indices rather than `Vec<Box<dyn Hittable>>`; measure both.

**When NOT to use this:** a program with a few hundred objects and no hot loop does not need columns; a plain `Vec<Struct>` or even a `HashMap<Id, Struct>` is clearer. ECS pays off when there are many entities, many optional capabilities and systems that iterate by capability. Do not adopt it for a config tree or a parser.

## Seen in the standard library

- `Vec<T>` and slices are the dense-column primitive; `Vec::swap_remove` is the O(1) unordered removal used above.
- `slice::split_at_mut`, `chunks_mut` and `split_first_mut` give disjoint `&mut` inside one slice, the fix for the E0499 above when you really need two entries.
- `std::mem::take` and `Option::take` move a value out of a slot while leaving a valid one.
- `std::collections::BTreeMap` and `HashMap` keyed by an id newtype are the "sparse" alternative.
- `BinaryHeap` and `VecDeque` store contiguous buffers rather than nodes; contrast with `LinkedList`, which allocates per element.

```rust
fn main() {
    let mut v = vec![10, 20, 30];
    let (a, rest) = v.split_first_mut().unwrap();
    let b = &mut rest[0];
    std::mem::swap(a, b); // two &mut into one Vec, proven disjoint by the API
    assert_eq!(v, [20, 10, 30]);
    assert_eq!(v.swap_remove(0), 20); // O(1), moves the last element in
    assert_eq!(v, [30, 10]);
}
```

## Apply it

1. **Generational handles** ([project 11](../projects/11-ecs-lite.md)). Make `World::get_mut` reject a handle whose generation is stale and add a test that despawns, respawns and then uses the old handle. Self-check: what exactly would the same test do with a plain `usize` index?
2. **Query borrowing** ([project 11](../projects/11-ecs-lite.md)). Implement a `query2(&mut A, &B)` iterator. Self-check: why can the function take `&mut` for one column and `&` for another, but not `&mut` for both when `A == B`?
3. **Slab versus sparse set** ([project 23](../projects/23-slabby.md)). Benchmark iteration over 1 million items with 10 percent removed, for the generational slab and for the sparse set. Self-check: which one iterates faster and which one looks up faster, and why?
4. **Scene layout** ([project 31](../projects/31-raytrace.md)). Store sphere centers and radii as separate `Vec<f32>` columns and run the hit test over them. Self-check: does the speed-up survive when the scene has 5 objects instead of 50,000?

## Checklist

- Do two things need to reference each other, and could an index plus a lookup replace the reference?
- Is the handle `Copy`, and does it carry a generation if entries can be deleted?
- Does the hot loop touch most fields of each record, or only a few?
- Can a system borrow the columns it needs without borrowing the whole world?
- Did I measure with `--release` and a realistic size before changing the layout?
- Is a `dyn Trait` really needed here, or is the set of kinds closed so an `enum` or a column works?
- Is removal order observable to callers, and if so is `swap_remove` acceptable?
