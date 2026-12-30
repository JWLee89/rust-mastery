# Project 31 — `raytrace`: a CPU ray tracer, then make it fast and parallel

Render spheres, a checkerboard plane, soft-edged lighting, hard shadows and mirror reflections to a PPM file from first principles; then **measure** three ways of organising the scene (`dyn` trait objects, an `enum`, and a BVH), spread the work over **scoped threads** writing disjoint regions of one buffer, and tune the build (`--release`, LTO, codegen units) with a profiler instead of with folklore.

Why this is a good vehicle: it is arithmetic-heavy code where Rust's *type-level* decisions have visible performance consequences. `Copy` structs and operator traits make the maths readable; the `Hittable` abstraction forces the `dyn` vs `enum` decision with numbers; `f64` forces you to meet NaN and signed zero; the multithreaded renderer is the cleanest possible demonstration that `&mut` aliasing rules and data-race freedom are *the same rule*.

**Difficulty:** ★★★☆☆ (★★★★ with the BVH and the SoA stretch)  **Estimated time:** 16–24 hours over 2 weeks  **Std only.**

**Prerequisites:** [02 ownership and borrowing](../modules/02-ownership-borrowing/README.md), [03 structs, enums, patterns](../modules/03-structs-enums-patterns/README.md), [06 traits, generics](../modules/06-traits-generics/README.md), [09 concurrency](../modules/09-concurrency/README.md) (needed from M6), [13 performance engineering](../modules/13-performance-engineering/README.md) (needed for M5–M8: benchmarking and the profiler).

---

## What you will learn

| Rust concept | Where it bites in this project | Question you must answer afterward |
|---|---|---|
| `Copy`, `Clone`, `#[derive]` | `Vec3` is used by value everywhere; without `Copy` every expression moves | When is a struct "small enough" to be `Copy`, and what does `Copy` promise about its fields? |
| Operator traits | `Add`, `Sub`, `Mul<f64>`, `Mul<Vec3> for f64`, `Neg`, `AddAssign` | Why must `impl Mul<Vec3> for f64` live in your crate, and which operand's type selects the impl? |
| `f64` semantics | `NaN` poisons images, `-0.0`, shadow acne, `0 * inf` in the slab test | Why is `f64` not `Ord`, and what does `total_cmp` define instead? |
| Trait objects vs enums | `Vec<Box<dyn Hittable + Sync>>` vs `enum Shape` | What is in a `&dyn Trait` fat pointer, what does a call through it cost, and what does an enum give up? |
| Auto traits `Send`/`Sync` | Sharing the scene across threads | Why does `dyn Hittable` need `+ Sync` spelled out, and where is that requirement checked? |
| Interior mutability vs `&mut` | PRNG state: `Cell` vs `&mut self` vs one per thread | Why is `Cell<u64>` not `Sync`, and what does that tell you about what `Cell` does *not* do? |
| Disjoint `&mut` regions | `chunks_mut` hands each thread its own rows | How does the borrow checker know two chunks do not overlap? |
| Scoped threads | Borrow the scene and the framebuffer without `Arc` | What does `thread::scope` guarantee at its end that `spawn` cannot? |
| Profiling and build profiles | `lto`, `codegen-units`, `debug = true`, samply | What evidence would show your hot loop is *actually* the bottleneck? |
| Deterministic testing | Golden hash of the image | Which floating-point operations are bit-exact across machines and which are not? |

---

## Ground rules

1. **No crates** (no `glam`, `rand`, `rayon`, `image`). `std::thread::scope` only for parallelism.
2. **`Vec3` is `Copy`** and all maths is by value; but you may not make *anything else* `Copy` or `Clone` just to appease an error until you have written, in a comment, which move or borrow the compiler rejected.
3. **No `unwrap()` on `Mutex::lock` without deciding what poisoning means**; document the decision (`unwrap_or_else(PoisonError::into_inner)` is a valid, explained choice).
4. **No `partial_cmp(..).unwrap()`** to sort floats. Use `f64::total_cmp`.
5. **No global mutable state** (`static mut`, `thread_local!` for the PRNG) in v1.
6. **Measure before optimising:** every optimisation commit message quotes a before/after number and the command that produced it.
7. `cargo clippy --all-targets -- -D warnings` clean.

**Forbidden shortcuts (and why):**

- `powf`, `sin`, `cos`, `tan` anywhere on the path that the *golden hash test* exercises. `+ - * / sqrt` are correctly rounded by IEEE 754 and therefore identical on every conforming machine; transcendental functions call the platform's libm and can differ in the last bit. Implement the specular exponent with an integer loop (`fn pow_u(x: f64, n: u32) -> f64`) and specify the camera by viewport size, not field-of-view angle.
- `std::hash::DefaultHasher` for the image hash: its algorithm is explicitly *not* guaranteed stable. Write FNV-1a 64-bit (`h ^= byte; h = h.wrapping_mul(0x100000001b3)` from offset `0xcbf29ce484222325`).
- Per-pixel `Vec` allocation in the render loop. Allocate once per thread.
- `Rc`/`Arc<Mutex<Vec<u8>>>` around the framebuffer: that is the "make it compile" answer; Lab 5 shows the intended one.
- Calling `thread::spawn` and `Box::leak`ing the scene to get `'static`.

---

## Concept labs (do these BEFORE the milestone that needs them)

### Lab 1 — before M1: a vector you can only use once

```rust
// check: E0382
use std::ops::Add;
struct Vec3 { x: f64, y: f64, z: f64 }
impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, o: Vec3) -> Vec3 {
        Vec3 { x: self.x + o.x, y: self.y + o.y, z: self.z + o.z }
    }
}
fn main() {
    let a = Vec3 { x: 1.0, y: 2.0, z: 3.0 };
    let b = Vec3 { x: 1.0, y: 1.0, z: 1.0 };
    let c = a + b;
    let d = a + c;
    println!("{}", d.x);
}
```

**Predict:** the error code, and *which variable* the compiler says was moved and where. **Run it.** Fix it **two different ways**: (a) make the type `Copy`; (b) keep the type move-only and change the *impl* so operands are borrowed (`impl Add for &Vec3`), then rewrite the call sites. **Explain:** `a + b` desugars to `Add::add(a, b)`, taking both by value. For each fix, count how many bytes are copied per `+` and say which one the optimiser can see through more easily. Then answer: why can `#[derive(Clone, Copy)]` not be applied if a field were a `Vec<f64>`?

### Lab 2 — before M2: the floating-point you were not taught

```rust
// check: ok
fn main() {
    let s = 0.1_f64 + 0.2;
    println!("{} {}", s == 0.3, (s - 0.3).abs() < f64::EPSILON);
    println!("{} {}", f64::NAN == f64::NAN, f64::NAN.max(1.0));
    println!("{} {}", -0.0_f64 == 0.0, 1.0 / -0.0_f64);
    let mut v = [2.0, f64::NAN, 1.0];
    v.sort_by(|a, b| a.total_cmp(b));
    println!("{:?}", v);
}
```

**Predict** all four lines. **Run it.** Then write `let mut v = [2.0_f64, 1.0]; v.sort();` and predict the error (it is `E0277`: which trait is `f64` missing, and *why* is that the right design?). **Explain:** NaN breaks reflexivity of `==`, so `f64` is `PartialOrd` only. In a ray tracer the practical rules are: reject `t < epsilon` (shadow acne), never compare for equality, and `debug_assert!(!x.is_nan())` at boundaries so a NaN fails loudly where it is *born*, not as a black pixel later.

### Lab 3 — before M4: what is a `&dyn Trait`, and how big is an enum?

```rust
// check: ok
use std::mem::size_of;
trait Hit { fn t(&self) -> f64; }
struct Sphere { c: [f64; 3], r: f64 }
struct Plane { p: [f64; 3], n: [f64; 3] }
enum Shape { Sphere(Sphere), Plane(Plane) }
fn main() {
    println!("{} {} {}", size_of::<Box<dyn Hit>>(), size_of::<&dyn Hit>(), size_of::<Box<Sphere>>());
    println!("{} {} {}", size_of::<Sphere>(), size_of::<Plane>(), size_of::<Shape>());
    println!("{}", size_of::<Option<Box<dyn Hit>>>());
}
```

**Predict** all seven numbers on a 64-bit machine; show your arithmetic (data pointer + ?; largest variant + tag + padding). **Run it.** **Explain:** a fat pointer is (data pointer, vtable pointer); the vtable holds drop glue, size, alignment and method pointers. The enum is sized to its *largest* variant, so one huge variant bloats every element of a `Vec<Shape>`. Now predict `size_of::<Shape>()` if `Plane` held a `Box<[f64; 6]>` instead — and what that does to cache lines per object. Keep these numbers for M4.

### Lab 4 — before M6: a PRNG you cannot share

```rust
// check: E0277
use std::cell::Cell;
struct Counter { n: Cell<u64> }
impl Counter {
    fn bump(&self) -> u64 {
        self.n.set(self.n.get() + 1);
        self.n.get()
    }
}
fn main() {
    let c = Counter { n: Cell::new(0) };
    std::thread::scope(|s| {
        s.spawn(|| c.bump());
        s.spawn(|| c.bump());
    });
}
```

**Predict:** the code and which auto trait is missing from which type. **Run it.** Fix it **two ways**: give each thread its own `Counter` (what does that do to determinism and contention?), or change the *type* of the field (`AtomicU64`; what does `fetch_add(1, Relaxed)` guarantee here and what is the throughput cost under contention?). **Explain:** `Cell` allows mutation through `&` by never handing out references to its contents, which is sound only for one thread; `Sync` means "`&T` may be sent to another thread", and `Cell<u64>` opts out. A `&mut self` PRNG owned by one thread needs none of this: which design does your renderer use and why?

### Lab 5 — before M6: two threads, one buffer

```rust
// check: E0499
fn main() {
    let mut buf = [0u8; 4];
    std::thread::scope(|s| {
        s.spawn(|| buf[0] = 1);
        s.spawn(|| buf[1] = 2);
    });
}
```

**Predict:** the code (not E0373) and how the compiler describes the two closures. **Run it.** Fix it with `split_at_mut`, then **again** with `chunks_mut(2)` moved into the closures. **Explain:** the closures capture the *whole* `buf` mutably; the compiler cannot reason about indices. `split_at_mut` is a safe function whose implementation uses `unsafe`: why is it *sound*? Now replace `thread::scope` with `thread::spawn` and a borrowed `Vec`; you will see **E0373** (closure may outlive the function). Write one sentence on what `scope` adds to the signature of `spawn` that makes the borrow legal.

---

## Requirements

**R1 — Output.** `raytrace --width 400 --height 225 --spp 16 --scene three-spheres --engine bvh --threads 8 --out img.ppm`. Writes binary PPM (`P6\n<w> <h>\n255\n` + `w*h*3` bytes, top row first). Arguments parsed by hand (no `clap`); unknown flags are an error with usage text and exit code 2. `--out` defaults to `out.ppm` if omitted (document your choice); `--hash` additionally prints the FNV-1a 64 of the pixel bytes as 16 hex digits.

**R2 — Maths.** `Vec3` (`Copy`) with `+ - * /` (by `f64`), component `Mul<Vec3>`, `Neg`, `AddAssign`, `dot`, `cross`, `length`, `unit`. `unit` on a zero or non-finite vector must not silently produce NaN: decide between `Option<Vec3>`, a documented precondition with `debug_assert!`, or a `NonZero`-style newtype (see Decisions). `Ray { origin, dir }` with `at(t)`.

**R3 — Geometry.** `Sphere`, `Plane` (point + normal, unbounded). `Hit { t, point, normal, front_face, material: MaterialId }` where `normal` always opposes the ray. Intersection returns the nearest `t` in `(t_min, t_max)`.

**R4 — Shading (Whitted style).** For each hit: ambient + for each point light {hard shadow test via an *any-hit* query that exits early; diffuse `max(0, n·l)`; Phong specular with an integer shininess exponent} + `reflectivity * trace(reflected ray, depth - 1)`; depth limit 5. Plane material is a checkerboard from `floor(x) + floor(z)` parity. Background is a vertical gradient. Output is gamma-corrected (`sqrt` per channel, clamped to `[0, 1]`, quantised by `(255.999 * c) as u8` — or your own justified rounding).

**R5 — Anti-aliasing.** `--spp N` jittered samples per pixel using a PRNG: xorshift64 with the state never zero (seed `0` must be remapped), seeded per pixel with a splitmix64 of the pixel coordinates so that **the image is independent of the number of threads and the tile order**.

**R6 — Three scene representations behind one `Scene` API** (selectable by `--engine`):
1. `dyn`: `Vec<Box<dyn Hittable + Sync>>` with `trait Hittable { fn hit(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<Hit>; }`.
2. `enum`: `Vec<Shape>` with a `match` in a single `hit` function.
3. `bvh`: a bounding-volume hierarchy over the bounded shapes (nodes in a `Vec` addressed by index) with unbounded shapes kept in a side list.
All three must produce **byte-identical images** (same hash) for the same scene and seed.

**R7 — Parallel renderer.** `--threads N` (default `std::thread::available_parallelism()`, falling back to 1) using `std::thread::scope`; the framebuffer is split into row bands handed out dynamically; no `Arc`, no `unsafe`. Hash with 1 thread == hash with N threads.

**R8 — Scenes.** Built-in: `three-spheres` (3 spheres + checkerboard plane + 2 lights) and `many-spheres` (`--n 2000`, positions from an LCG so it is reproducible). Scene description files are a stretch.

**R9 — Instrumentation.** `--stats` prints: wall time, primary rays, shadow rays, secondary rays, primitive tests, BVH nodes visited, rays/second. Counters are per thread and summed after the scope ends.

**R10 — Benchmarks.** A `bench` binary (or `--bench`) runs each engine 5× on `many-spheres`, reports the **median** and the spread, and uses `std::hint::black_box` on inputs and outputs. Results go in `DESIGN.md` with `uname -m`, core count and the exact command.

---

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `Vec3`, `Ray`, PPM writer, gradient background | an image viewable in any PPM viewer; unit tests for `dot/cross/unit`; write the Lab 1 fix |
| M2 | Sphere intersection, normals, flat-colour render | three spheres visible; no acne at `t_min = 0`? (try it, then fix with a measured epsilon) |
| M3 | Plane, Phong lighting, shadows, reflection, checkerboard | all R4; scene `three-spheres` looks right; golden hash recorded |
| M4 | `Hittable` trait (`dyn`) *and* `enum Shape`; `--engine` switch; `many-spheres`; benchmark harness | equal hashes; first comparison table in `DESIGN.md` |
| M5 | BVH (build + traverse) | equal hashes; ≥ 5× faster than brute force at 2 000 spheres (or an explanation) |
| M6 | Scoped-thread renderer; per-pixel seeding | R7: hash equal for 1, 2, 7 threads; speedup curve recorded |
| M7 | Profile with samply; build-profile experiments | one table with ≥ 6 build configurations; one profile screenshot or text summary identifying the top function |
| M8 | Stats, polish, optional SoA experiment | R9 correct (counts equal across thread counts); docs |

*Rough effort per milestone:* M1 2h, M2 2h, M3 3h, M4 3h, M5 3h, M6 3h, M7 2h, M8 2h (about 20 h).

**Think first / Checkpoint:**

- **M1.** *Think first:* Which `Vec3` operations take `self` by value and why is that fine? What does `impl Mul<Vec3> for f64` look like and why is it not `impl Mul<f64> for Vec3`? *Checkpoint:* explain what `a * b` means for `Vec3 * Vec3` in your crate and why you chose it (component-wise? dot? neither?).
- **M2.** *Think first:* Solve `|o + t d - c|² = r²` on paper. Which root do you want, and in which order do you test them? What are the preconditions on `t_min`/`t_max`? *Checkpoint:* why is `t > 0` the wrong test and what size of epsilon works for your scene scale?
- **M3.** *Think first:* What is `Hit.material`: a reference (`&'a Material`, so `Hit<'a>`), a clone, or an index? Compare lifetimes, size of `Hit`, and what each does to the `dyn` signature. *Checkpoint:* where does recursion depth live (parameter vs field), and what does the compiler do about stack use at depth 5 vs 50?
- **M4.** *Think first:* Predict, with reasons, which of `dyn` and `enum` is faster for 1 000 spheres and by how much. Write the number down. *Checkpoint:* compare with your measurement; if wrong, find out *why* (inlining? branch prediction? memory layout?). The two may land within noise of each other (a reference build measured them within a few percent at 1 000 spheres, because the cost is dominated by the sphere maths and a linear scan predicts the indirect call well), so use the median of 5 and say honestly when the difference is not significant.
- **M5.** *Think first:* What is the type of a BVH node and how do children refer to each other? What do you do with an unbounded `Plane`? How do you split — by median index, by centroid midpoint, by SAH (stretch)? *Checkpoint:* what is the traversal order and why does visiting the nearer child first (and passing the shrunk `t_max`) matter?
- **M6.** *Think first:* Who owns the framebuffer, and what type does each thread receive? Static partition (thread *i* gets rows *i*, *i+N*, …) or dynamic (shared queue of bands)? Write which shared state each design needs. *Checkpoint:* why is the claim counter's memory ordering allowed to be `Relaxed`, and what synchronises the *pixel writes* with the main thread reading them afterwards?
- **M7.** *Think first:* Write the hypothesis ("90% of time is in `Sphere::hit`"). *Checkpoint:* what did the profile say, and was it the function you expected?
- **M8.** *Think first:* Why per-thread counters rather than one shared `AtomicU64`? Predict the slowdown of the shared version. *Checkpoint:* measure it. What is the name of the effect?

---

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs        pub mod vec3, ray, geom, material, camera, scene, render, rng, ppm, fnv
src/vec3.rs       #[derive(Clone, Copy, Debug, PartialEq)] pub struct Vec3 { pub x: f64, pub y: f64, pub z: f64 }
src/geom.rs       pub trait Hittable; pub struct Sphere; pub struct Plane; pub enum Shape; pub struct Aabb
src/bvh.rs        pub struct Bvh { nodes: Vec<Node>, prims: Vec<Shape> }
src/render.rs     pub fn render(scene: &Scene, cam: &Camera, opts: &Options, out: &mut [u8])
src/rng.rs        pub struct Rng { state: u64 };  impl Rng { pub fn seeded(seed: u64) -> Rng; pub fn next_f64(&mut self) -> f64 }
src/main.rs       argument parsing, PPM writing; src/bin/bench.rs
tests/golden.rs   renders 64x36 at spp 4 and compares the FNV hash
```
```rust
pub trait Hittable { fn hit(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<Hit>; fn bounding_box(&self) -> Option<Aabb>; }
pub struct Hit { pub t: f64, pub point: Vec3, pub normal: Vec3, pub front_face: bool, pub material: MaterialId }
pub fn render_band(scene: &Scene, cam: &Camera, y0: usize, rows: &mut [u8], opts: &Options, counters: &mut Counters);
```

### Decisions you must make and justify in `DESIGN.md`

- **Unit vectors:** `unit(self) -> Vec3` (garbage-in, NaN-out) vs `-> Option<Vec3>` vs a `Unit<Vec3>` newtype that can only be built by normalising. Trade-off: type-level proof of "normalised" removes redundant normalisations and a class of bugs, but adds conversion noise in the maths code. Which helps *you* more?
- **`Hit` carries a reference or an id?** `Hit<'a>` with `&'a Material` is zero-lookup but infects the trait with a lifetime; `MaterialId(u32)` needs a table lookup but keeps `Hittable` simple and `Hit: Copy`.
- **Where does randomness come from during shading?** Pass `&mut Rng` down the call chain (explicit, deterministic, no sharing) or give `Scene` a `Cell<Rng>` (breaks `Sync`, Lab 4). Decide and defend.
- **Band hand-out strategy** (Think first M6). Dynamic needs shared mutable state *for the work queue only* — can you build that without a `Mutex` around the `&mut` slices? (Hint: pre-split with `chunks_mut` into a `Vec`, wrap each element's availability, or hand out indices with an atomic and give each thread `&mut` access through a different mechanism. Compare complexity honestly.)
- **BVH layout:** `enum Node { Leaf{..}, Inner{..} }` in a `Vec`, or a struct with `left_or_first: u32` and `count: u32` (count 0 = inner)? Measure `size_of::<Node>()` for each and note cache-line effects (64 bytes).
- **SoA or AoS for spheres** (stretch): which makes the ray-sphere loop vectorisable, and which makes the BVH easier?

### Compiler errors you WILL hit

- **E0382 use of moved value** on `Vec3` before `Copy` (Lab 1). Also on `Vec<Shape>` when you pass the scene by value into a thread closure: the compiler is telling you to *borrow* it (scope).
- **E0373 closure may outlive the current function** with `thread::spawn` (Lab 5): `spawn` demands `'static`; `scope` relaxes that for threads it joins.
- **E0277 `dyn Hittable` cannot be shared between threads safely**: you wrote `Box<dyn Hittable>`; trait objects carry *only* the auto traits you list. Shape: `Box<dyn Hittable + Sync>` (and `+ Send` if you move them).
- **E0499 cannot borrow as mutable more than once** (Lab 5), and **E0502** when you write rows into `buf` while another closure reads its length: take `let width = …;` before splitting.
- **E0689 can't call method `sqrt` on ambiguous numeric type `{float}`**: `let x = 2.0; x.sqrt()` needs `2.0_f64`. Shape: annotate the literal or the binding.
- **E0277 cannot multiply `{float}` by `Vec3`** until you write `impl Mul<Vec3> for f64`: the compiler is right that no impl exists. Writing it in *your* crate is permitted by the orphan rule even though `f64` and `Mul` are foreign; find out why (hint: look at where `Vec3` appears in the impl header).
- **E0507 cannot move out of a shared reference** when you write `match *shape { Shape::Sphere(s) => … }` on a `&Shape` and the payload is not `Copy`. (Plain `match shape { Shape::Sphere(s) => … }` binds `s: &Sphere` through default binding modes and compiles; passing that `s` where a `Sphere` is expected is E0308 instead.) Shape: match on the reference, bind `&Sphere`, call `&self` methods.
- **Overflow of `usize` pixel indices**: `(y * width + x) * 3` as `u32` silently wraps in release for big images. Shape: stay in `usize`; convert coordinates once with `usize::try_from`.

### Hints

<details><summary>Hint 1 (nudge): acne</summary>
If the surface looks like it is shadowing itself with dotted patterns, the ray origin sits *on* the surface and the intersection finds `t ≈ 1e-16`. You have two knobs: a `t_min` greater than zero, or an origin nudged along the normal. Try each and see which one fails first on grazing angles.
</details>

<details><summary>Hint 2 (concept): any-hit vs closest-hit</summary>
A shadow ray only needs to know *whether* anything blocks the light before the light's distance. Give the trait (or a second method) an `occluded(&self, ray, t_max) -> bool` that stops at the first hit. For the BVH this prunes traversal enormously; check the effect with your counters.
</details>

<details><summary>Hint 3 (concept): the slab test and `0 * inf`</summary>
Precompute `inv_d = 1.0 / d` per axis. When `d == 0` this is `±inf`, and `(min - o) * inv_d` is `±inf`, fine — unless `min - o == 0`, which gives `0 * inf = NaN`. Compare how `f64::min`/`f64::max` treat NaN (Lab 2) and decide whether your test accidentally *accepts* or *rejects* such rays. Write a unit test for a ray lying exactly in a bounding face plane.
</details>

<details><summary>Hint 4 (concept): getting disjoint `&mut` into threads</summary>
`buf.chunks_mut(rows_per_band * width * 3)` is an iterator of non-overlapping `&mut [u8]`. An iterator can be *shared* between threads if it is behind a lock: the lock hands out one `&mut [u8]` at a time, and the chunk's lifetime is that of `buf`, not of the lock guard. Ask yourself why that is allowed, and how long the guard needs to be held.
</details>

<details><summary>Hint 5 (shape): the worker loop</summary>
Each worker: create its own `Rng` scratch and `Counters`; loop { lock the iterator; take the next `(band_index, chunk)`; release the lock; render into `chunk`; } return the counters from the closure (`ScopedJoinHandle::join` gives them back). The main thread sums them after the scope. No shared mutable state remains except the iterator.
</details>

<details><summary>Hint 6 (shape): measuring honestly</summary>
Run each configuration 5 times, discard the first (cold caches), report the median. Pin the problem: same scene, same seed, same `--threads`. Use `--release` with `[profile.release] debug = "line-tables-only"` for the profiler build so symbols resolve without changing the optimised code much. Verify the output hash is unchanged after each tweak: an "optimisation" that changes the image is a bug.
</details>

---

## Acceptance criteria

- `cargo test` green: `Vec3` property tests (LCG-generated: `a·(b×c)` identities, `unit(v).length() ≈ 1` with tolerance), sphere/plane intersection edge cases (tangent ray, ray starting inside a sphere, parallel to plane, behind origin), AABB slab test cases (including the `0 * inf` face case), PPM header/size test, FNV-1a test vectors (`""` → `cbf29ce484222325`, `"a"` → `af63dc4c8601ec8c`), and the golden hash test.
- **Hash equality tests:** `dyn == enum == bvh` on both scenes; `threads=1 == 2 == 7`; `spp=1` run twice equal.
- No NaN pixels: a debug-assert (or counter) verifies every channel is finite before quantisation; the render of both scenes reports zero.
- `cargo clippy --all-targets -- -D warnings` clean; **no `unsafe`** in the crate.
- **Performance evidence:** a table in `DESIGN.md` of (engine × threads × build-profile) with ms/frame and rays/s; BVH ≥ 5× over brute force on `many-spheres --n 2000`; parallel speedup within 70% of the core count at 4 cores *or* a profiler-backed explanation (what is the serial part?).
- A profile (samply flamegraph or text report) identifying the top function and what you changed because of it.
- Allocation check: after the scene is built, rendering performs a bounded number of allocations independent of image size (count with a wrapper `GlobalAlloc` in a test; explain the constant). The counting allocator is process-global, so put this test alone in its own `tests/alloc.rs` file (each `tests/*.rs` is a separate process) and make it the only `#[test]` there, or other tests running in parallel will inflate the count. Implementing `GlobalAlloc` needs `unsafe` in that test file; the "no `unsafe`" rule applies to the library and binaries, not to this one test harness.

---

## Reflection (write in DESIGN.md)

1. Why does `Vec3` get `Copy` but `Scene` must not? State the rule you applied, in terms of what a bitwise copy would mean.
2. What is in a `&dyn Hittable`, and what extra instruction(s) does a call through it execute compared with a `match` on `Shape`? What did your benchmark say, and what *else* could explain the difference besides the indirect call?
3. Why does `thread::scope` allow borrowing locals while `thread::spawn` does not? What does the scope do at its closing brace that makes this sound?
4. **What would break if** the per-pixel RNG seed were derived from the *thread id* or from a shared counter instead of the pixel coordinates? Which of your tests fails, and why is the output still a valid-looking image?
5. `chunks_mut` gives you `&mut [u8]` pieces. Explain, without using the word "unsafe", why handing them to different threads is not a data race; then explain what the standard library's implementation does beneath that guarantee.
6. **How would this look in your first language and why is the Rust version different?** Consider polymorphic shapes (virtual methods, interfaces), shared scene data between threads, and what exactly prevents a data race in the pixel buffer.
7. Which `f64` operations did you avoid for the golden test and why? Would you trust the same hash across x86-64 and aarch64? What experiment would settle it?
8. When you changed `lto` or `codegen-units`, did the image hash change? Predict first, then measure; explain what the compiler is and is not allowed to do to floating-point code.

---

## Stretch goals

1. **Struct-of-arrays spheres:** store `cx[], cy[], cz[], r[]` as separate `Vec<f64>` and write the brute-force loop over them. Inspect the generated code (`cargo rustc --release -- --emit asm`, or compare timings) to see whether LLVM vectorised the loop; explain what in the *first-hit* logic prevents or permits it. Try `chunks_exact(4)` on the arrays as a manual hint to the autovectoriser.
2. **Surface-area-heuristic BVH build** and a comparison with median split on a clustered scene.
3. **Path tracing:** diffuse bounce with rejection-sampled random directions, a `Lambertian`/`Metal`/`Dielectric` material trait vs enum (module 06 revisited), noise vs spp curves.
4. **Triangle meshes and a tiny OBJ loader** (read as bytes, parse by hand); watch your `Hit`/`Shape` sizes (Lab 3) and cache behaviour change.
5. **Work-stealing-free but better load balance:** compare static interleaved rows, dynamic bands and dynamic *tiles*; plot per-thread busy time.
6. **`std::simd` preview (module 11/13):** `std::simd` was still unstable when this was written (check the current status); on stable, write a 4-wide batch using plain arrays and compare, and read what `core::arch` would need (`unsafe`, `#[target_feature]`) and why the safe route stops here.

---

## Further reading

- Peter Shirley, *Ray Tracing in One Weekend* (raytracing.github.io) for the maths and the camera model; this spec deliberately differs (Whitted shading first, no randomness in the first milestones).
- The Rust Book chapters on trait objects, "Fearless Concurrency", and ch. 3.2 (floating-point types).
- std docs: `std::thread::scope`, `slice::chunks_mut`, `slice::split_at_mut`, `f64::total_cmp`, `std::ops`, `std::hint::black_box`, `std::mem::size_of`.
- *The Rust Performance Book* (nnethercote.github.io/perf-book/), chapters "Build Configuration" and "Profiling".
- Cargo Book, "Profiles" (`lto`, `codegen-units`, `debug`, `panic`).
- *Rust Atomics and Locks* (Mara Bos), ch. 1–3 for why `Relaxed` suffices for a work counter and what `scope` synchronises.
- Jacco Bikker's BVH tutorial series ("How to build a BVH") for the data-structure side.
