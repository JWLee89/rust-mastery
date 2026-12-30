# 01 — Newtype and "parse, don't validate"

Most bugs that survive code review are not clever. They are a `u64` that was really an order id, a `String`
that was supposed to be non-empty, a port number of `0`. This document shows how to move those checks out of
your head and into the type system, so that an invalid value cannot be constructed and every function that
receives a value can trust it. Read it after [bitforge](../projects/01-bitforge.md) and
[jsonlite](../projects/03-jsonlite.md), and again before [ecs-lite](../projects/11-ecs-lite.md),
[linalg](../projects/12-linalg.md) and [dnsq](../projects/32-dnsq.md).

## The problem

You have a function with two `u64` parameters, and a caller who has the two values in the wrong variables.
Nothing in the language objects:

```rust
type UserId = u64;
type OrderId = u64;

fn cancel(user: UserId, order: OrderId) -> String {
    format!("user {user} cancels order {order}")
}

fn main() {
    let user: UserId = 7;
    let order: OrderId = 9001;
    // Arguments swapped. Compiles, runs, and cancels the wrong thing.
    println!("{}", cancel(order, user));
}
```

Running this prints `user 9001 cancels order 7`. A `type` alias is only a second name for the same type, so
the compiler sees two `u64`s. The same disease affects strings (`"not-an-email"` is a perfectly good
`String`), integers with a restricted range, and collections that "should never be empty".

## The tempting-but-wrong version

Coming from Java, Python or Go, the usual reaction is a `validate()` method, called by whoever remembers to:

```rust
mod wrong {
    pub struct Email {
        pub address: String, // anyone can write any string here
    }
    impl Email {
        pub fn validate(&self) -> bool {
            self.address.contains('@')
        }
    }
}

fn send_welcome(to: &wrong::Email) -> String {
    // Does this function validate? Does its caller? Does the caller's caller?
    // Re-validating everywhere is slow and noisy; skipping it is a latent bug.
    format!("welcome, {}", to.address)
}

fn main() {
    let e = wrong::Email { address: "nope".to_string() };
    println!("valid={} -> {}", e.validate(), send_welcome(&e));
}
```

What is wrong here, precisely:

- **Validation is advisory.** The struct literal `Email { address: ... }` is legal anywhere, so the invariant
  "contains an `@`" is a convention, not a fact.
- **The check and the use are separated.** Every function taking `&Email` must either re-validate (cost, and
  a new error path in functions that cannot sensibly fail) or trust its caller (a silent bug waiting).
- **The result of the check is thrown away.** `validate() -> bool` returns one bit of knowledge and then
  discards it. Alexis King's slogan is the cure: *parse, don't validate*. Return a new type that carries the
  proof.

Two things the compiler does enforce once you use newtypes, shown as intentional failures. First, a private
field cannot be forged from outside its module:

```rust,compile_fail
mod email {
    pub struct Email(String);
    impl Email {
        pub fn new(s: &str) -> Option<Email> {
            s.contains('@').then(|| Email(s.to_string()))
        }
    }
}

fn main() {
    // error[E0603]: tuple struct constructor `Email` is private
    let e = email::Email("nope".to_string());
}
```

Second, two newtypes with the same representation are different types:

```rust,compile_fail
struct UserId(u64);
struct OrderId(u64);

fn cancel(user: UserId, order: OrderId) {}

fn main() {
    // error[E0308]: mismatched types
    cancel(OrderId(9001), UserId(7));
}
```

## The idiomatic Rust version

Three tools: a tuple struct with a **private** field, a **smart constructor** (`TryFrom` / `FromStr`) that is
the only way in, and a standard-library type that already encodes the invariant (`NonZeroU16`). Put it in a
module so that privacy is the lock.

```rust
use std::fmt;
use std::num::NonZeroU16;
use std::str::FromStr;

#[derive(Debug, PartialEq, Eq)]
pub enum UsernameError {
    Empty,
    TooLong(usize),
    BadChar(char),
}

impl fmt::Display for UsernameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "username is empty"),
            Self::TooLong(n) => write!(f, "username has {n} bytes, max is {}", Username::MAX),
            Self::BadChar(c) => write!(f, "username contains {c:?}"),
        }
    }
}
impl std::error::Error for UsernameError {}

/// Invariant: 1..=32 bytes, ASCII alphanumeric or '_'. The field is private,
/// so every `Username` in the program went through `try_from`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Username(String);

impl Username {
    pub const MAX: usize = 32;
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for Username {
    type Error = UsernameError;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        if s.is_empty() {
            return Err(UsernameError::Empty);
        }
        if s.len() > Self::MAX {
            return Err(UsernameError::TooLong(s.len()));
        }
        if let Some(c) = s.chars().find(|c| !(c.is_ascii_alphanumeric() || *c == '_')) {
            return Err(UsernameError::BadChar(c));
        }
        Ok(Username(s.to_owned()))
    }
}

// FromStr makes `"bob".parse::<Username>()` work; it just delegates.
impl FromStr for Username {
    type Err = UsernameError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Username::try_from(s)
    }
}

impl fmt::Display for Username {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A TCP port that can be connected to: 0 is excluded by the type itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Port(NonZeroU16);

impl FromStr for Port {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        s.parse::<NonZeroU16>().map(Port).map_err(|e| format!("bad port {s:?}: {e}"))
    }
}

// No validation, no Result: the types already did it.
pub fn connect_line(user: &Username, port: Port) -> String {
    format!("{user}@localhost:{}", port.0)
}

fn main() {
    let u: Username = "ada_99".parse().unwrap();
    let p: Port = "8080".parse().unwrap();
    println!("{}", connect_line(&u, p));
    println!("{:?}", "".parse::<Username>());
    println!("{:?}", "a b".parse::<Username>());
    println!("{:?}", "0".parse::<Port>());
}
```

It prints `ada_99@localhost:8080`, then `Err(Empty)`, `Err(BadChar(' '))` and `Err("bad port \"0\": number would be zero for non-zero type")`.
Notice that `connect_line` has no error path at all. The parsing happened once, at the boundary, and the
type is the receipt.

Identifier newtypes are the other everyday case. One generic `Id<T>` gives you a distinct id type per entity, at zero runtime
cost:

```rust
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

pub struct Id<T> {
    raw: u32,
    // fn() -> T: "names a T" without owning one; Send/Sync/covariant for any T.
    _marker: PhantomData<fn() -> T>,
}

// Manual impls: derive would add `T: Clone` etc., wrong for a handle.
impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Id<T> {}
impl<T> PartialEq for Id<T> {
    fn eq(&self, o: &Self) -> bool {
        self.raw == o.raw
    }
}
impl<T> Eq for Id<T> {}
impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.raw.hash(h)
    }
}
impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({})", self.raw)
    }
}

pub struct Arena<T> {
    items: Vec<T>,
}
impl<T> Default for Arena<T> {
    fn default() -> Self {
        Arena { items: Vec::new() }
    }
}
impl<T> Arena<T> {
    pub fn alloc(&mut self, v: T) -> Id<T> {
        self.items.push(v);
        Id { raw: (self.items.len() - 1) as u32, _marker: PhantomData }
    }
    pub fn get(&self, id: Id<T>) -> &T {
        &self.items[id.raw as usize]
    }
}

struct User(&'static str);
struct Order(u32);

fn main() {
    let mut users = Arena::default();
    let mut orders = Arena::default();
    let u = users.alloc(User("ada"));
    let o = orders.alloc(Order(42));
    let u2 = u; // Copy, although User is not Copy
    println!("{} {} {:?} {:?}", users.get(u).0, orders.get(o).0, u, u2 == u);
    println!(
        "size_of Id<User>={} Option<Id<User>>={}",
        std::mem::size_of::<Id<User>>(),
        std::mem::size_of::<Option<Id<User>>>()
    );
    // orders.get(u);  // error[E0308]: expected Id<Order>, found Id<User>
}
```

This prints `ada 42 Id(0) true` and `size_of Id<User>=4 Option<Id<User>>=8`. The last line shows a limit
worth knowing: `Id` wraps a `u32`, which has no niche, so `Option<Id<_>>` doubles in size. If ids start at 1,
store a `NonZeroU32` instead and the option is free:

Checked on a 64-bit target: `size_of::<NonZeroU32>()` and `size_of::<Option<NonZeroU32>>()` are both 4, while
`Option<u32>` is 8. `Option<Box<u8>>` and `Option<&u8>` are 8, the same as the pointer.

## Why this works in Rust

- **Privacy is per module, not per object.** A tuple struct whose field is private can only be built by code
  in the defining module. That makes the constructor the single choke point for the invariant; the compiler
  enforces what a comment cannot (`E0603` above).
- **Newtypes are free.** `struct Port(NonZeroU16)` has the same size and layout as the `u16` inside it
  (`size_of::<Port>() == 2`), and LLVM sees no wrapper. The cost of "type safety" is zero at run time.
- **Nominal typing.** Two structs with identical fields are unrelated types, so `UserId` and `OrderId` can
  never be swapped (`E0308`).
- **Niches.** `NonZero*` types, references, `Box` and `NonNull` declare an unused bit pattern, so
  `Option<NonZeroU16>` fits in two bytes. The invariant you encode is also a compiler-visible optimisation.
- **`TryFrom`/`FromStr`** give callers `.try_into()?` and `.parse()?`, and let generic code say `T: FromStr`.

## Variants and trade-offs

| Technique | Use when | Cost / catch |
|---|---|---|
| `struct Meters(f64)` with a public field | You only want distinct types, no invariant (a unit tag) | Anyone can construct any value; fine for "units", wrong for "validated" |
| Private field + `TryFrom`/`FromStr` | A real invariant (range, charset, non-empty) | Boilerplate; add `as_str`/`get` accessors and a few trait impls |
| `NonZero*`, `NonNull`, `Ordering`, enums | The standard library already has the type | Less flexible than your own type, but free and well-known |
| `Id<T>` with `PhantomData` | Many entity kinds sharing one representation (arena indices, ECS entities) | Manual `Clone`/`Copy`/`Eq`/`Hash` impls (derives add `T: Trait` bounds) |
| Generational index `{ index, generation }` | Ids may outlive the thing they name ([ecs-lite](../projects/11-ecs-lite.md)) | Two fields; check the generation on every lookup |
| Const generics (`Matrix<R, C>`) | The invariant is a number known at compile time ([linalg](../projects/12-linalg.md)) | Error messages get long; sizes must be constants |

**When NOT to use it.** Do not wrap every `i32` in your program. A newtype pays off when (a) there is a real
invariant, or (b) mixing two values up is plausible and costly. Local variables inside one function rarely
need it. Avoid implementing `DerefMut` or a public `&mut` accessor that lets callers break the invariant
after construction; if mutation is needed, provide methods that re-check (or cannot break) it. Do not build
elaborate `Validated<T, Validator>` frameworks before you have three real uses.

## Seen in the standard library

Every one of these is a parse-once, carry-the-proof type, and the program below exercises each:

```rust
use std::net::{IpAddr, Ipv4Addr};
use std::num::NonZeroU32;

fn main() {
    // NonZero*: invariant in the type; zero is rejected at the boundary.
    assert!(NonZeroU32::new(0).is_none());
    assert_eq!(NonZeroU32::new(5).unwrap().get(), 5);

    // FromStr: text -> typed value, once.
    let ip: IpAddr = "127.0.0.1".parse().unwrap();
    assert_eq!(ip, IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert!("999.1.1.1".parse::<Ipv4Addr>().is_err());

    // TryFrom between integer widths: no silent truncation.
    assert!(u8::try_from(300_i32).is_err());
    assert_eq!(u8::try_from(200_i32), Ok(200));

    // str is "bytes proven to be UTF-8": the proof is the type.
    let bad: Vec<u8> = vec![0xff, 0xfe];
    assert!(std::str::from_utf8(&bad).is_err());
    assert_eq!(String::from_utf8(vec![104, 105]).unwrap(), "hi");

    println!("all std checks passed");
}
```

`String` itself is a newtype over `Vec<u8>` with the invariant "valid UTF-8", and `Duration` and `Wrapping<T>`
follow the same idea.

## Apply it

1. **bitforge ([01](../projects/01-bitforge.md)).** Wherever your API accepts a bit position or width as
   `u32`, introduce `BitIndex<const WIDTH: u32>` or a `Width(NonZeroU8)` with `TryFrom<u32>`.
   *Self-check:* which of your functions can now drop a `debug_assert!` or an `Option` return?
2. **jsonlite ([03](../projects/03-jsonlite.md)).** Make `parse` return a `Json` whose numbers are a
   `Number` newtype that cannot hold `NaN` or infinity (JSON has no such literals), and whose object keys
   are unique by construction. *Self-check:* can your printer still produce invalid JSON? If yes, which
   invariant is missing from the type?
3. **ecs-lite ([11](../projects/11-ecs-lite.md)).** Replace raw `usize` entity ids with a generational
   `Entity` newtype whose fields are private, and make `Id<Position>` and `Id<Velocity>` for component
   handles distinct. *Self-check:* what exactly does a stale `Entity` do now, and why is that better than
   reading a reused slot?
4. **dnsq ([32](../projects/32-dnsq.md)).** Parse a DNS name into `Name(Vec<Label>)` where `Label` is
   1..=63 bytes and the whole name is at most 255 bytes. Make the encoder infallible. *Self-check:* where in
   your encoder did an `Err` path disappear, and where did it reappear (in parsing)?
   Also revisit [linalg](../projects/12-linalg.md): which dimension mistakes now fail to compile?

## Checklist

- Is there a type, a private field and a constructor for every invariant I currently enforce with a comment?
- After parsing, does downstream code take the parsed type rather than `&str` or `u64` plus "must be valid"?
- Does any function both validate and use its input, instead of splitting "parse" from "run"?
- Are all constructors (including `Default`, `Deserialize`-like paths and `From` impls) honouring the invariant?
- Did I accidentally expose the invariant via `pub` fields, `DerefMut`, or `&mut` getters?
- Could `NonZero*`, `Ordering`, an enum, or another std type replace my hand-rolled check?
- For ids: are `Clone`/`Copy`/`Eq`/`Hash` implemented without needless `T: Trait` bounds?
- Is the error type specific enough to say which rule failed (see [03](03-error-design-layers.md))?
