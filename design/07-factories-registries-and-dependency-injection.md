# 07 — Factories, registries and dependency injection

Programs need to create objects whose concrete type is chosen at runtime ("the plugin named `uppercase`", "the DNS transport from the config file"), and they need to *not* hard-wire things like the clock, the random number generator or the network. In OOP languages this is the land of abstract factories, singletons and DI containers. In Rust the same needs are met by plain functions, closures, generics and passing arguments. Read this after project 14 (`plugin-bus`), and use it while building the testable seams in project 22 (`asynclib` timers) and project 32 (`dnsq` transports and transaction ids).

## The problem

You have several implementations of one behaviour and need to pick one by name, and your logic reads the current time and random numbers, which makes tests flaky.

```rust
// The pain: construction logic smeared across the program, and logic that
// reads the wall clock directly.
use std::time::{SystemTime, UNIX_EPOCH};

struct Upper; struct Reverse;
fn run(name: &str, input: &str) -> String {
    // Every new plugin means editing this function (and every other place that matches on names).
    if name == "upper" { Upper.apply(input) }
    else if name == "reverse" { Reverse.apply(input) }
    else { panic!("unknown plugin {name}") }
}
trait Apply { fn apply(&self, s: &str) -> String; }
impl Apply for Upper { fn apply(&self, s: &str) -> String { s.to_uppercase() } }
impl Apply for Reverse { fn apply(&self, s: &str) -> String { s.chars().rev().collect() } }

fn is_expired(deadline_secs: u64) -> bool {
    // Untestable without sleeping: the clock is hard-wired.
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() > deadline_secs
}

fn main() {
    println!("{}", run("upper", "abc"));
    println!("{}", is_expired(0));
}
```

## The tempting-but-wrong version

From Java or C++ the reflexes are: a `static` mutable singleton for the registry, a `create()` method on the trait itself (a "factory method"), and `getInstance()` for the clock. Each fails in Rust in an instructive way.

First, the factory method on the trait. It cannot coexist with trait objects:

```rust,compile_fail
// E0038
trait Plugin {
    fn name(&self) -> &str;
    fn create() -> Self;          // returns Self: not callable through a vtable
}
struct Upper;
impl Plugin for Upper {
    fn name(&self) -> &str { "upper" }
    fn create() -> Self { Upper }
}

fn main() {
    let v: Vec<Box<dyn Plugin>> = vec![Box::new(Upper)];
    println!("{}", v[0].name());
}
```

Second, the global mutable registry:

```rust,compile_fail
// E0133
use std::collections::HashMap;
static mut REGISTRY: Option<HashMap<String, u32>> = None;

fn register(name: &str, v: u32) {
    // Needs `unsafe`: unsynchronised global mutation is a data race waiting to happen.
    REGISTRY.get_or_insert_with(HashMap::new).insert(name.to_string(), v);
}

fn main() { register("a", 1); }
```

Wrapping it in `unsafe` "fixes" the error but gives you a data race with threads and a hidden dependency in every function that touches it (`static mut` references are additionally denied by default in edition 2024). The deeper problems with singletons are not syntactic:

- **Hidden coupling.** Function signatures no longer say what they depend on.
- **Test pollution.** Tests share state, so they cannot run in parallel and depend on order.
- **No second instance.** You cannot run two databases or two clocks in one process (a simulated clock for a test, a real one for the app).

## The idiomatic Rust version

Three ideas, each tiny:

1. A factory is just **a function** (or closure) that returns the thing. A registry is a map from names to such closures.
2. Dependencies are **arguments**: pass the clock and RNG into the constructor ("constructor injection").
3. Choose between **generics** (static dispatch, zero cost, the type shows up in signatures) and **`Box<dyn Trait>`** (one concrete type, runtime choice).

### Registry of factory closures

```rust
use std::collections::HashMap;

trait Plugin { fn apply(&self, input: &str) -> String; }
struct Upper;
struct Repeat(usize);
impl Plugin for Upper { fn apply(&self, s: &str) -> String { s.to_uppercase() } }
impl Plugin for Repeat { fn apply(&self, s: &str) -> String { s.repeat(self.0) } }

// A factory is "something callable that returns a boxed plugin".
// It takes the user's config string so the same registry can build parametrised plugins.
type Factory = Box<dyn Fn(&str) -> Result<Box<dyn Plugin>, String>>;

#[derive(Default)]
struct Registry { factories: HashMap<&'static str, Factory> }

impl Registry {
    fn register(&mut self, name: &'static str,
                f: impl Fn(&str) -> Result<Box<dyn Plugin>, String> + 'static) -> &mut Self {
        self.factories.insert(name, Box::new(f));
        self
    }
    fn create(&self, name: &str, cfg: &str) -> Result<Box<dyn Plugin>, String> {
        let f = self.factories.get(name).ok_or_else(|| format!("unknown plugin '{name}'"))?;
        f(cfg)
    }
}

fn main() {
    let mut reg = Registry::default();
    reg.register("upper", |_| Ok(Box::new(Upper)))
       .register("repeat", |cfg| {
           let n: usize = cfg.parse().map_err(|e| format!("bad repeat count '{cfg}': {e}"))?;
           Ok(Box::new(Repeat(n)))
       });

    println!("{}", reg.create("upper", "").unwrap().apply("abc"));
    println!("{}", reg.create("repeat", "3").unwrap().apply("ab"));
    println!("{}", reg.create("repeat", "x").err().unwrap());
    println!("{}", reg.create("nope", "").err().unwrap());
}
```

Why the types look the way they do: `Fn(&str) -> Result<Box<dyn Plugin>, String>` is the factory signature, and it returns `Result` because configuration can be invalid (a constructor that panics is not a factory, it is a trap). The closure is `'static` because the registry owns it. A closure that captures config (a database handle, a path) is the idiomatic replacement for a "factory class with fields".

### Constructor injection: generics vs `dyn`

```rust
use std::cell::Cell;
use std::time::Duration;

trait Clock { fn now(&self) -> Duration; }          // time since some epoch
trait Rng   { fn next_u64(&mut self) -> u64; }

// Blanket impls: callers may lend (`&clock`) or box a clock and it is still a `Clock`.
impl<T: Clock + ?Sized> Clock for &T { fn now(&self) -> Duration { (**self).now() } }
impl<T: Clock + ?Sized> Clock for Box<T> { fn now(&self) -> Duration { (**self).now() } }

// Production implementations
struct SystemClock;
impl Clock for SystemClock {
    fn now(&self) -> Duration {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap()
    }
}
// A tiny deterministic generator (SplitMix64) so we need no crates.
struct SplitMix(u64);
impl Rng for SplitMix {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}
// Test double: time only moves when the test says so.
struct FakeClock(Cell<u64>);
impl Clock for FakeClock { fn now(&self) -> Duration { Duration::from_secs(self.0.get()) } }

// Style 1: generics. Static dispatch, no allocation, the dependencies are visible in the type.
struct Session<C: Clock, R: Rng> { clock: C, rng: R, started: Duration, ttl: Duration, id: u64 }
impl<C: Clock, R: Rng> Session<C, R> {
    fn new(clock: C, mut rng: R, ttl: Duration) -> Self {
        let started = clock.now();
        let id = rng.next_u64();
        Session { clock, rng, started, ttl, id }
    }
    fn expired(&self) -> bool { self.clock.now() - self.started > self.ttl }
}

// Style 2: trait objects. One concrete type, so it can live in a Vec or a struct field
// without infecting every signature with type parameters.
struct DynSession { clock: Box<dyn Clock>, started: Duration }
impl DynSession { fn age(&self) -> Duration { self.clock.now() - self.started } }

fn main() {
    // Deterministic test: no sleeping, no flakiness.
    let clock = FakeClock(Cell::new(100));
    let s = Session::new(&clock, SplitMix(42), Duration::from_secs(30));
    println!("fresh: expired={}", s.expired());
    clock.0.set(131);
    println!("later: expired={}", s.expired());
    println!("same seed, same id: {}", s.id == Session::new(&clock, SplitMix(42), Duration::ZERO).id);

    let d = DynSession { clock: Box::new(SystemClock), started: SystemClock.now() };
    println!("dyn age < 1s: {}", d.age() < Duration::from_secs(1));
    println!("sizes: generic {} bytes, dyn {} bytes",
        size_of::<Session<&FakeClock, SplitMix>>(), size_of::<DynSession>());
}
```

The two blanket impls near the top are what let the test lend `&clock` (so it can keep advancing the fake time after the session exists) and let `Box<dyn Clock>` itself satisfy a `C: Clock` bound. Without the `&T` impl, `Session::new(&clock, ..)` fails with E0277.

### Global state: `OnceLock` for the few legitimate cases

Sometimes one process-wide value is right: a parsed configuration, a built-in registry that never changes after startup, a compiled regex table. Use `OnceLock` (initialise once, then read-only and thread-safe) and keep it at the *edge*; pass the value inward as an argument.

```rust
use std::collections::HashMap;
use std::sync::OnceLock;

static BUILTINS: OnceLock<HashMap<&'static str, fn(f64) -> f64>> = OnceLock::new();

fn builtins() -> &'static HashMap<&'static str, fn(f64) -> f64> {
    BUILTINS.get_or_init(|| {
        println!("(initialising once)");
        HashMap::from([("sqrt", f64::sqrt as fn(f64) -> f64), ("abs", f64::abs)])
    })
}

// The core function takes the table as a parameter: tests can pass their own.
fn call(table: &HashMap<&'static str, fn(f64) -> f64>, name: &str, x: f64) -> Option<f64> {
    table.get(name).map(|f| f(x))
}

fn main() {
    println!("{:?}", call(builtins(), "sqrt", 9.0));
    println!("{:?}", call(builtins(), "abs", -2.5));
    let custom = HashMap::from([("double", (|x| x * 2.0) as fn(f64) -> f64)]);
    println!("{:?}", call(&custom, "double", 4.0));
}
```

## Why this works in Rust

- **Closures are first-class factories.** `Box<dyn Fn() -> Box<dyn T>>` replaces an entire `AbstractFactory`/`ConcreteFactory` class hierarchy. A closure can capture config by `move`, so "factory with state" needs no struct.
- **Object safety explains E0038.** A trait object calls methods through a vtable that is indexed by `&self`. A function with no receiver (`fn create() -> Self`) or one that returns `Self` has no way to be dispatched, so the trait is not dyn-compatible. The fix is a separate factory function, not a method on the trait. (You can also keep it on the trait with `where Self: Sized`, which removes just that method from the vtable.)
- **Monomorphization vs vtables.** `Session<FakeClock, SplitMix>` is compiled as a specialised type: `clock.now()` can be inlined and there is no allocation. `Box<dyn Clock>` costs one allocation plus an indirect call, and in exchange you get one type and can pick the implementation at runtime. Measured above: the generic `Session` is 56 bytes (an 8-byte `&FakeClock`, 8-byte `SplitMix`, two 16-byte `Duration`s, an 8-byte id) and `DynSession` is 32 bytes (a 16-byte fat `Box<dyn Clock>` pointer plus one `Duration`); size differences here come from the fields, while the dyn version additionally pays a heap allocation and an indirect call.
- **Ownership makes injection explicit.** Passing a clock by value, `&`, or `Rc` states who controls its lifetime. With blanket impls for `&T` and `Box<T>` all three work through the same `Clock` bound.
- **`OnceLock` closes the soundness hole of globals.** Initialization happens at most once with synchronisation; afterwards you only ever get `&T`. There is no `&mut` global, so no data race.

## Variants and trade-offs

| Technique | Dispatch | Open set of impls? | Use when |
|---|---|---|---|
| `match name { .. }` returning an enum | static | closed | Fixed, known-at-compile-time variants. Exhaustive, no allocation, best default |
| `fn(&str) -> Box<dyn T>` or closure in `HashMap` | dynamic | open (register at runtime) | Plugins, config-driven choice, user extension (project 14) |
| Generic parameter `C: Clock` | static | open (any type implementing the trait) | Hot paths, libraries that should not allocate; the dependency is visible in the type |
| `Box<dyn Clock>` field | dynamic | open | Heterogeneous collections, long-lived application objects, avoiding generic parameters on many types |
| `&dyn Clock` argument | dynamic | open | Short-lived borrow; no allocation, no generic bloat |
| `OnceLock<T>` / `LazyLock<T>` | n/a | n/a | Immutable, process-wide data initialised once (tables, config) |
| Closure injected (`impl Fn() -> Instant`) | static | open | A single operation needs injecting; lighter than a trait with one method |

Rules of thumb:

- Inject at the **seams that are nondeterministic or expensive**: time, randomness, filesystem, network, process spawning. Do not inject pure logic.
- Prefer generics inside a library and `dyn` at application boundaries; avoid putting five type parameters on a struct that is itself stored everywhere.
- A DI *container* (a type-map that resolves dependencies by type) is almost never needed in Rust. Build the object graph by hand in `main`; it is a dozen lines and the compiler checks it.

When NOT to use these:

- Do not build a registry when a `match` over an enum covers every case you know about, because you lose exhaustiveness checking.
- Do not make something global because "everything needs it": pass it, or put it in a context struct.
- Do not add a trait for a dependency that has exactly one implementation *and* no test need; add it when the second implementation (usually a fake) shows up.
- Do not use `thread_local!` globals as a way to avoid passing arguments; they carry the same hidden-coupling cost.

## Seen in the standard library

- `std::sync::OnceLock` and `LazyLock` for init-once globals; `Default::default` as the universal zero-argument factory.
- `std::hash::BuildHasher`: `HashMap<K, V, S>` is *constructor-injected with a hasher factory*, and `RandomState` is the default implementation.
- `std::thread::Builder`, `std::alloc::GlobalAlloc` registered with `#[global_allocator]` (global state, but as a `static` with `&self` methods and no `&mut`).
- `FromStr` / `str::parse::<T>()` is the type-directed factory: `"42".parse::<u8>()`.
- `Iterator::collect` uses `FromIterator`, which is a factory selected by the *return type*.

```rust
use std::collections::{HashMap, HashSet, BTreeSet};
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::sync::LazyLock;

static TABLE: LazyLock<Vec<u32>> = LazyLock::new(|| (1..=5).map(|x| x * x).collect());

fn main() {
    // Type-directed factories: same iterator, different containers.
    let v = vec![3, 1, 3, 2];
    let a: HashSet<_> = v.iter().copied().collect();
    let b: BTreeSet<_> = v.iter().copied().collect();
    println!("{} {:?}", a.len(), b);
    println!("{:?} {:?}", "42".parse::<u8>(), "x".parse::<u8>().is_err());

    // Injected hasher factory.
    let m: HashMap<&str, i32, RandomState> = HashMap::with_hasher(RandomState::new());
    println!("hasher injected, len={}", m.len());
    let h = RandomState::new();
    println!("same input, same hash within one factory: {}", h.hash_one("k") == h.hash_one("k"));

    println!("{:?}", *TABLE);
}
```

## Apply it

1. **Project 14 (`plugin-bus`, [../projects/14-plugin-bus.md](../projects/14-plugin-bus.md)).** Replace a hard-coded plugin list with a `Registry` of factory closures that return `Result<Box<dyn Plugin>, ConfigError>`. Self-check: why must the factory return `Result` rather than panic, and who should see the error?
2. **Project 22 (`asynclib`, [../projects/22-asynclib.md](../projects/22-asynclib.md)).** Make the timer thread take a `Clock` so you can test `sleep(10s)` instantly with a manually advanced fake. Self-check: with generics, where does the `Clock` type parameter appear, and would `Box<dyn Clock>` be cheaper or more expensive than the executor's own per-task allocation?
3. **Project 32 (`dnsq`, [../projects/32-dnsq.md](../projects/32-dnsq.md)).** Inject both the transport (`trait Transport { fn exchange(&self, query: &[u8]) -> io::Result<Vec<u8>>; }`) and the transaction-id `Rng`. Write a test that replays a captured response and asserts on the exact query bytes. Self-check: what would make the test flaky if the id came from `SystemTime`?
4. **Any project with a global or `thread_local!`.** Find one and remove it by passing the value as an argument or putting it in a context struct. Self-check: which test could you now run in parallel that you could not before?

## Checklist

- Can you construct every dependency in `main` (or a test) by hand, and see the whole object graph in one place?
- Do functions that read time, randomness, the filesystem or the network take it as a parameter or field?
- Is a factory a plain function or closure returning `Result`, rather than a trait method returning `Self` (not dyn-compatible) or a class hierarchy?
- If you used `Box<dyn Trait>` for a closed set of known variants, would an enum be simpler and faster?
- If you used generics, are there fewer than about three type parameters on any public type?
- Are all globals immutable after initialization (`OnceLock`/`LazyLock`/`const`), never `static mut`?
- Does the test suite run in parallel without sharing process-wide state?
- Did you add blanket impls for `&T` and `Box<T>` on your injection traits so callers can lend or box their implementations?
