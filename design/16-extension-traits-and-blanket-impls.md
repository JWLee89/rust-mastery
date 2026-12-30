# 16 — Extension traits and blanket impls

You cannot add a method to someone else's type, and you cannot subclass it either. Rust's answer is the extension trait: define a trait with the methods you wish existed, then write one blanket impl (`impl<T: Display> Ext for T`) that gives them to every qualifying type at once. Read this after [project 08](../projects/08-mdlite.md) (iterator chains), [project 12](../projects/12-linalg.md) (trait design and the orphan rule) and [project 14](../projects/14-plugin-bus.md) (traits over `dyn` objects).

## The problem

You want `.shout()` on anything printable, `.dedup_adjacent()` on any iterator, and `.write_line(..)` on any writer, including `&mut dyn Write`. In Ruby or JavaScript you would reopen the class or edit the prototype. In Java you would subclass or write a static helper. The requirements here are:

- the new method reads like a method (`x.shout()`, so it chains), not like `util::shout(&x)`;
- it works for types you do not own (`i32`, `str`, `Vec<T>`, every `Iterator`);
- it works for types that do not exist yet, including ones in downstream crates;
- it cannot break other people's code by existing.

```text
let report = items.iter().map(describe).dedup_adjacent().collect_sorted();
//                                       ^^^^^^^^^^^^^^^ not in std
```

## The tempting-but-wrong version

First attempt: "just implement the std trait I need for the std type". The compiler refuses, because of the orphan rule. Either the trait or the type must be local to your crate.

```rust,compile_fail E0117
use std::fmt;

impl fmt::Display for Vec<u8> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} bytes", self.len())
    }
}

fn main() {}
```

Second attempt: define your own trait, then copy-paste an impl per type. This compiles, and it is what most newcomers write.

```rust
trait Describe {
    fn describe(&self) -> String;
}

impl Describe for i32 {
    fn describe(&self) -> String { format!("<{self}>") }
}
impl Describe for f64 {
    fn describe(&self) -> String { format!("<{self}>") }
}
impl Describe for String {
    fn describe(&self) -> String { format!("<{self}>") }
}

fn main() {
    println!("{} {} {}", 1_i32.describe(), 2.5_f64.describe(), String::from("x").describe());
    // "x".describe() fails: no impl for `str`, `&str`, `Box<T>`, `u8`, ...
}
```

What is wrong with it:

- The bodies are identical; the real requirement, "anything `Display`", is nowhere in the code.
- Every new type, in your crate or a user's, needs its own impl. `str`, `&String`, `Box<i32>` and `u8` are all missing already.
- If the trait is meant for iterators, there is no list of types to write at all: the set is open-ended.

## The idiomatic Rust version

Put the behaviour in provided (default) methods and the reach in one blanket impl. Three flavours follow, each in its own program.

Flavour 1, "anything with a trait": no required methods, so the empty blanket impl is the whole implementation.

```rust
use std::fmt::Display;

trait DisplayExt: Display {
    fn shout(&self) -> String {
        format!("{}!", self.to_string().to_uppercase())
    }
    fn padded(&self, width: usize) -> String {
        format!("{self:>width$}")
    }
}

// One line gives the methods to `i32`, `str`, `String`, `&T`, your own types, ...
impl<T: Display + ?Sized> DisplayExt for T {}

fn main() {
    println!("{}", 42_i32.shout());
    println!("{}", "hello".shout());
    println!("[{}]", String::from("ab").padded(5));
    println!("[{}]", 3.5_f64.padded(6));
}
```

Flavour 2, the iterator-adapter style used by the standard library: an adapter struct that is itself an `Iterator`, plus an extension trait whose methods wrap `self` in that struct.

```rust
struct DedupAdjacent<I: Iterator> {
    inner: I,
    last: Option<I::Item>,
}

impl<I> Iterator for DedupAdjacent<I>
where
    I: Iterator,
    I::Item: PartialEq + Clone,
{
    type Item = I::Item;

    fn next(&mut self) -> Option<I::Item> {
        for x in self.inner.by_ref() {
            if self.last.as_ref() != Some(&x) {
                self.last = Some(x.clone());
                return Some(x);
            }
        }
        None
    }
}

trait IterExt: Iterator + Sized {
    fn dedup_adjacent(self) -> DedupAdjacent<Self>
    where
        Self::Item: PartialEq + Clone,
    {
        DedupAdjacent { inner: self, last: None }
    }

    fn collect_sorted(self) -> Vec<Self::Item>
    where
        Self::Item: Ord,
    {
        let mut v: Vec<_> = self.collect();
        v.sort();
        v
    }
}

impl<I: Iterator> IterExt for I {}

fn main() {
    let words = ["b", "b", "a", "c", "c", "c", "a"];
    let runs: Vec<_> = words.iter().copied().dedup_adjacent().collect();
    println!("{runs:?}");
    let sorted = words.into_iter().dedup_adjacent().collect_sorted();
    println!("{sorted:?}");
    // The std adapters and ours chain freely, lazily, and without allocation until `collect`.
    let n = (1..=20).map(|x| x / 5).dedup_adjacent().filter(|x| x % 2 == 0).count();
    println!("{n}");
}
```

Flavour 3, a sealed extension trait: the trait has a required method, only the types you list can implement it, and you may add methods later without a breaking change.

```rust
mod units {
    mod sealed {
        pub trait Sealed {}
        impl Sealed for u32 {}
        impl Sealed for u64 {}
    }

    pub trait ByteSizeExt: sealed::Sealed + Copy {
        fn as_u64(self) -> u64;

        fn kib(self) -> u64 { self.as_u64() * 1024 }
        fn mib(self) -> u64 { self.kib() * 1024 }
    }

    impl ByteSizeExt for u32 { fn as_u64(self) -> u64 { u64::from(self) } }
    impl ByteSizeExt for u64 { fn as_u64(self) -> u64 { self } }
}

use units::ByteSizeExt;

fn main() {
    println!("{} {}", 4_u32.kib(), 2_u64.mib());
}
```

Decisions worth noticing:

- The trait is named `XxxExt` and lives in its own module, so callers opt in with one `use`.
- Flavour 1 uses `?Sized` so that `str` qualifies. Without it, the blanket impl silently excludes `str`, `[T]` and `dyn Trait`.
- Flavour 2 requires `Self: Sized` because adapters take `self` by value. The extension trait is therefore not usable as `dyn`, which is fine: nobody needs `dyn IterExt`.
- Bounds on the adapter's behaviour (`PartialEq + Clone`) sit on the method and the `Iterator` impl, not on the struct, so the struct stays constructible for any `I`.

## Why this works in Rust

- **Traits are not classes.** A trait impl is a separate item, so a type does not have to opt in at its definition. A blanket impl is a *rule* ("every `T` with this bound") rather than a list.
- **Method resolution looks at traits in scope.** `x.shout()` compiles only where `DisplayExt` is imported. That scoping is what makes extension safe: two crates can both add `.shout()` and neither breaks the other unless you import both.
- **Coherence (the orphan rule plus overlap checking)** guarantees that for any type and trait there is at most one impl in the whole program. That is why a blanket impl is allowed only in the crate that owns the trait, and why a downstream crate cannot add a second, conflicting `DisplayExt for MyType`.
- **Monomorphization** turns the blanket impl into per-type code with no vtable. The adapter is a plain struct, so it costs exactly its fields (`DedupAdjacent<Range<u32>>` is 16 bytes: an 8-byte range plus an 8-byte `Option<u32>`, checked with `size_of`).

Coherence also bites you, and the error messages are worth recognising. A blanket impl claims *every* matching type, including ones that could match in the future:

```rust,compile_fail E0119
trait Ext {
    fn hi(&self) -> &'static str { "hi" }
}

impl<T: std::fmt::Display> Ext for T {}

// `Vec<u8>` is not `Display` today, but std is allowed to add that impl in a minor release.
impl Ext for Vec<u8> {}

fn main() {}
```

Rust rejects this with "upstream crates may add a new impl of trait `std::fmt::Display` for type `std::vec::Vec<u8>` in future versions". The rule protects you from a std upgrade breaking your build.

Forgetting the import is the other common failure:

```rust,compile_fail E0599
mod ext {
    pub trait Twice {
        fn twice(&self) -> String;
    }
    impl Twice for str {
        fn twice(&self) -> String { format!("{self}{self}") }
    }
}

fn main() {
    // missing: use ext::Twice;
    println!("{}", "ab".twice());
}
```

## Variants and trade-offs

**Extension trait over a trait object.** Add `?Sized` and the same blanket works for `dyn` values. This is how you give a plugin host (project 14) convenience methods on `&mut dyn Write` or `dyn Plugin` while keeping the core trait small and dyn compatible.

```rust
use std::io::{self, Write};

trait WriteExt: Write {
    fn write_line(&mut self, s: &str) -> io::Result<()> {
        self.write_all(s.as_bytes())?;
        self.write_all(b"\n")
    }
}

impl<W: Write + ?Sized> WriteExt for W {}

fn log_to(sink: &mut dyn Write, msg: &str) -> io::Result<()> {
    sink.write_line(msg) // works on the trait object itself
}

fn main() -> io::Result<()> {
    let mut buf: Vec<u8> = Vec::new();
    buf.write_line("concrete")?;
    log_to(&mut buf, "dyn")?;
    print!("{}", String::from_utf8_lossy(&buf));
    Ok(())
}
```

**Trait alias via blanket impl.** Stable Rust has no `trait Alias = A + B;`. An empty trait plus a blanket impl gives you one. [Project 12](../projects/12-linalg.md)'s `Numeric` can be written this way when you do not need per-type constants.

```rust
use std::ops::{Add, Mul};

trait Scalar: Copy + Default + Add<Output = Self> + Mul<Output = Self> {}
impl<T> Scalar for T where T: Copy + Default + Add<Output = T> + Mul<Output = T> {}

fn dot<T: Scalar>(a: &[T], b: &[T]) -> T {
    a.iter().zip(b).fold(T::default(), |acc, (&x, &y)| acc + x * y)
}

fn main() {
    println!("{} {}", dot(&[1, 2, 3], &[4, 5, 6]), dot(&[0.5], &[4.0]));
}
```

**Name collisions.** If an inherent method and a trait method share a name, the inherent method wins silently. If two traits in scope share a name, the call is ambiguous and you must disambiguate:

```rust,compile_fail E0034
trait A { fn go(&self) -> &'static str { "a" } }
trait B { fn go(&self) -> &'static str { "b" } }
impl A for u8 {}
impl B for u8 {}

fn main() {
    println!("{}", 1_u8.go()); // fix: A::go(&1_u8)
}
```

```rust
struct Meters(f64);

impl Meters {
    fn abs(&self) -> f64 { -1.0 } // inherent
}

trait AbsExt { fn abs(&self) -> f64; }
impl AbsExt for Meters { fn abs(&self) -> f64 { self.0.abs() } }

fn main() {
    let m = Meters(-3.0);
    println!("{} {}", m.abs(), AbsExt::abs(&m)); // -1 3
}
```

This has a real-world sting: if std later adds a method with the same name as your extension method, the std (inherent) one takes over without a compile error in your own code, and the compiler only warns (`unstable_name_collisions`) while the std method is still unstable. Prefix or choose distinctive names for extension methods on std types.

In short: a free function when there is one call site; a blanket extension trait when the behaviour derives from a bound; per-type impls when the logic differs per type; a sealed trait when you own the type set; a newtype ([design 01](01-newtype-and-parse-dont-validate.md)) when you must change a std trait's behaviour or add state.

**Sealing**, shown with the failure it prevents. A downstream type cannot implement a sealed trait, because it cannot name the supertrait:

```rust,compile_fail E0277
mod api {
    mod sealed {
        pub trait Sealed {}
        impl Sealed for u8 {}
    }
    pub trait Ext: sealed::Sealed {
        fn twice(self) -> Self;
    }
    impl Ext for u8 {
        fn twice(self) -> u8 { self * 2 }
    }
}

struct Mine;
impl api::Ext for Mine {
    fn twice(self) -> Mine { self }
}

fn main() {}
```

Seal when the trait is a convenience surface you want to grow. Do not seal when implementors are the point (an `Iterator` you cannot implement is useless).

## Seen in the standard library

```rust
use std::io::Read;

fn main() {
    // `ToString` is a blanket impl: impl<T: Display + ?Sized> ToString for T.
    let s = 42.to_string();
    let t = "str".to_string();

    // `Into` is a blanket impl derived from `From`: impl<T, U: From<T>> Into<U> for T.
    let wide: i64 = 7_i32.into();

    // `Iterator` is the archetype: one required method (`next`), dozens of provided
    // adapters (`map`, `rev`, `step_by`, ...), each returning a small struct (`Map`, `Rev`, ...).
    let evens: Vec<_> = (0..10).step_by(2).rev().collect();

    // `Read::by_ref` and `Read::bytes` are provided methods too, available on `&[u8]`, `File`, `&mut dyn Read`.
    let mut src: &[u8] = b"abc";
    let first_two: Vec<u8> = src.by_ref().bytes().take(2).map(Result::unwrap).collect();

    println!("{s} {t} {wide} {evens:?} {first_two:?} left={}", src.len());
}
```

Notice `left=` in the output: `by_ref` lends the reader out, so the adapter consumes only what it needs. The ecosystem version of this idea is the `Itertools`, `FutureExt` and `StreamExt` crates, which are extension traits over std's `Iterator` and `Future`. In `std::os::unix::ffi`, `OsStrExt` is a deliberately platform-gated extension trait: the base type `OsStr` stays portable and the platform-specific methods only appear when you import the trait.

## Apply it

1. In [project 08](../projects/08-mdlite.md), your parser is an `Iterator<Item = Event<'a>>`. Write `trait EventsExt<'a>: Iterator<Item = Event<'a>> + Sized` with an adapter `coalesce_text()` that merges consecutive `Text` events into one, then a `to_html()` that drives the renderer. *Self-check*: why does the adapter struct not need a `Vec` buffer, and what must it store instead (hint: look at what `Peekable` stores)?
2. In [project 12](../projects/12-linalg.md), split the operator bounds of your `Numeric` into a blanket-impl trait alias like `Scalar` above, keeping `Numeric: Scalar` for the per-type constants, then try to move `const ONE: Self` into the alias. *Self-check*: why does the blanket impl stop working once the trait needs a value that differs per type, and what do you write instead?
3. In [project 14](../projects/14-plugin-bus.md), keep `Plugin` dyn compatible and move the generic conveniences (for example `subscribe_fn<F: Fn(&dyn Event)>`) into `trait EventSinkExt: EventSink` with a `?Sized` blanket impl. *Self-check*: which methods could not live on the `dyn` trait itself, and why does the extension trait still work on a `&mut dyn EventSink`?
4. Seal one of your extension traits from exercise 1 or 3, then write a `compile_fail` doctest-style snippet that proves an outside type cannot implement it. *Self-check*: which error code do you expect, and what future change does sealing let you make without a major version bump?

## Checklist

- Do I need method syntax and chaining, or would a free function do?
- Is the blanket bound the true requirement (`T: Display`), with `?Sized` added when `str`, slices or `dyn` should qualify?
- Is the trait named `XxxExt`, kept in its own module, and imported explicitly where used?
- Could a future std method collide with my method name, and have I picked a distinctive one?
- Should this trait be sealed so I can add methods later, or are implementors the whole point?
- For iterator extensions, is the adapter a small struct that holds only its fields and stays lazy?
- Does a `where Self: Sized` or a split between a core trait and an extension trait keep the core dyn compatible?
- Do I really need a blanket impl, or is a per-type impl (or a newtype from design 01) the honest choice?
