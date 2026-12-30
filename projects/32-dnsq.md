# Project 32 — `dnsq`: a DNS wire-format codec and stub resolver

Implement the DNS protocol (RFC 1035 and friends) from the bytes up: encode and decode headers, questions and records (`A`, `AAAA`, `CNAME`, `MX`, `TXT`, plus "unknown"), handle **name compression pointers** without ever looping or panicking, query a server over **UDP** with timeouts and retries, fall back to **TCP** when the answer is truncated, cache answers by TTL with an **injectable clock**, and test everything against a **local server on loopback** that you also write.

Why this is a good vehicle: it is the canonical "parse untrusted bytes" problem. Every byte of a response is attacker-controlled, so the decoder is where Rust's guarantees (bounds checks, no uninitialised memory, no aliasing) are most visible, and where *your* design — a reader struct with a lifetime, `TryFrom` for enums, an error type that distinguishes "short", "malformed" and "unsupported" — decides whether the code is robust or merely lucky.

**Difficulty:** ★★★★☆  **Estimated time:** 20–28 hours over 2–3 weeks  **Std only.** Needs only loopback networking for tests; querying a real resolver (`1.1.1.1`, `8.8.8.8`) is an optional manual check.

**Prerequisites:** [03 structs, enums, patterns](../modules/03-structs-enums-patterns/README.md), [04 errors, modules, testing](../modules/04-errors-modules-testing/README.md), [06 traits, generics](../modules/06-traits-generics/README.md), [07 lifetimes](../modules/07-lifetimes/README.md). Module [09 concurrency](../modules/09-concurrency/README.md) for the test server thread, [14 idioms and API design](../modules/14-idioms-api-design/README.md) for M1 and M7.

---

## What you will learn

| Rust concept | Where it bites in this project | Question you must answer afterward |
|---|---|---|
| Slices, bounds, `get` vs `[]` | Every length field in a packet can lie | Where in your decoder can an out-of-bounds index occur, and how does the type of your reader make that *impossible* rather than unlikely? |
| Lifetimes on a cursor struct | `Reader<'a>` hands out `&'a [u8]` pieces | Why must `take` return `&'a [u8]` and not a borrow of `&mut self`? |
| Integer parsing and bit fields | `u16::from_be_bytes`, flag masks, 14-bit pointer offsets | Which operations on `u8`/`u16` can overflow, and which of your arithmetic is checked? |
| `TryFrom` and `From` for enums | Opcode, RCODE, record type, class | When is a conversion fallible, and why does `RecordType::Unknown(u16)` make one infallible? |
| `#[non_exhaustive]` | Record types and `RData` will grow | What does it forbid downstream, and what does it let *you* do without a semver break? |
| Error enum design | Short buffer vs bad pointer vs bad label vs I/O vs timeout | Which errors may a caller reasonably react to differently? |
| Typestate with `PhantomData` | `Query<NoQuestion>` → `Query<Ready>` | What is checked at compile time that a runtime `Result` would check later, and what does it cost? |
| Dependency injection for time | `Clock` trait and a manual clock for TTL tests | Why can you not construct an arbitrary `Instant`, and what do you do instead? |
| `std::net` | `UdpSocket`, `TcpStream`, timeouts, `Ipv4Addr`, `Ipv6Addr` | What does a zero timeout do, and what does `connect` on a UDP socket actually do? |
| Testing hostile input | LCG-driven mutation fuzzing; truncation sweeps | What guarantee does "no panic on any input" give, and what does it *not* give? |

---

## Ground rules

1. **The decoder module contains no panicking operation.** Put `#![deny(clippy::indexing_slicing, clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::arithmetic_side_effects)]` at the top of `decode.rs` (they are in clippy's *restriction* group; enabling them is explicit) and make it pass. Where you use an arithmetic operation that cannot overflow, use a named checked/saturating method anyway or write a one-line `// INVARIANT:` comment in an `#[allow]` with a reason.
2. **`#![forbid(unsafe_code)]`** in the library. No `transmute`, no `#[repr(C)]` header struct cast from bytes (it would invite unsafe *and* endianness bugs).
3. **No allocation sized from untrusted data before it is bounded.** `Vec::with_capacity(count)` where `count` came from the header (up to 65 535 × record size) is a bug; cap by the remaining bytes.
4. **No `clone()` in the decoder or the cache hit path** until a comment says which borrow was rejected.
5. **Names are bytes.** A DNS label is up to 63 arbitrary bytes, not a `String`. No `String::from_utf8(..).unwrap()` anywhere on wire data.
6. `cargo clippy --all-targets -- -D warnings` clean (in addition to rule 1).

**Forbidden shortcuts (and why):**

- `ToSocketAddrs` for *host names* (it calls the system resolver, i.e. the thing you are replacing). Parsing `"1.1.1.1:53"` with `SocketAddr::from_str` is fine.
- `slice[a..b]` with computed bounds in the decoder: use `get(a..b)`. A panic in a network service is a remote denial of service.
- `u16::from_be_bytes(buf[i..i + 2].try_into().unwrap())` sprinkled around. Put it once in `Reader::u16()` returning `Result`.
- `std::thread::sleep` in tests that wait for TTL expiry. You will inject the clock instead.
- Treating recursion as the loop protection for compression pointers ("if it overflows the stack, it was malicious"). Prove termination with an explicit rule (strictly-backward pointers) *and* a hop cap, and test both.
- A `HashMap<String, _>` cache keyed by `name.to_string()`: DNS names compare ASCII-case-insensitively; decide what your key type is and implement `Eq`/`Hash` consistently.

---

## Concept labs (do these BEFORE the milestone that needs them)

### Lab 1 — before M1: bytes to integers without indexing

```rust
// check: ok
fn main() {
    let buf = [0x12u8, 0x34, 0x01];
    println!("{} {}", u16::from_be_bytes([buf[0], buf[1]]), u16::from_le_bytes([buf[0], buf[1]]));
    println!("{:?} {:?}", buf.get(1..3), buf.get(2..4));
    let arr: Result<[u8; 2], _> = <[u8; 2]>::try_from(&buf[..1]);
    println!("{}", arr.is_err());
    let ver_ihl = 0x45u8;
    println!("{} {}", ver_ihl >> 4, (ver_ihl & 0x0f) * 4);
}
```

**Predict** all four lines (the last is the first byte of an IPv4 header: version and header length in 32-bit words). **Run it.** Then add `println!("{}", buf[2..4].len());` and predict the panic message and *where* it points. **Explain:** `get` returns `Option`, the range index panics; `try_from` on a slice is the length-checked slice-to-array conversion. Write down which of the three styles you will allow inside the decoder.

### Lab 2 — before M1: why `take` must return `&'a [u8]`

```rust
// check: E0499
struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> &[u8] {
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        s
    }
}
fn main() {
    let data = [1u8, 2, 3, 4];
    let mut r = Reader { buf: &data, pos: 0 };
    let a = r.take(2);
    let b = r.take(2);
    println!("{a:?} {b:?}");
}
```

**Predict:** the code and *which borrow* it says is still alive at the second `take`. **Run it.** Fix it **two ways**: (a) write the return type as `&'a [u8]` and see what else the compiler now demands inside the body (it may accept it directly; find out why reborrowing *through* a shared reference stored in `self` is allowed to outlive `&mut self`); (b) copy the inner reference out first (`let buf: &'a [u8] = self.buf;`). Also make the body non-panicking with `get` and `checked_add`, returning `Option` or `Result`. **Explain:** elision gave the return value the lifetime of `&mut self` (rule: "if there is `&self` or `&mut self`, its lifetime is assigned to all elided output lifetimes"). That is the right default for a *lending* method and the wrong one for a cursor over borrowed input.

### Lab 3 — before M2: you cannot `as`-cast *into* an enum

```rust
// check: E0605
#[repr(u16)]
#[derive(Debug)]
enum RecordType {
    A = 1,
    Ns = 2,
}
fn main() {
    let t = 1u16 as RecordType;
    println!("{t:?}");
}
```

**Predict** the code. **Run it.** (Casting *out* of a field-less enum, `RecordType::A as u16`, is fine; try it.) Fix it **two ways**: `impl TryFrom<u16> for RecordType`, and a `match` in a free function `fn from_wire(x: u16) -> Option<RecordType>`. **Explain:** an `as` cast would let `99u16 as RecordType` fabricate a value that is not one of the variants — instant UB in any language that allowed it. Then redesign the enum with an `Unknown(u16)` variant and say what happens to `TryFrom` (hint: it becomes `From`), what happens to `RecordType::A as u16` (casting out of an enum that has data-carrying variants no longer compiles, so you need a `u16::from(RecordType)` impl instead), and what you now must write for `u16::from(RecordType)`.

### Lab 4 — before M7: typestate, step one — an unused type parameter

```rust
// check: E0392
struct Query<S> {
    id: u16,
}
fn main() {}
```

**Predict** the code and what the compiler suggests. **Run it.** Fix it **two ways**: `PhantomData<S>`; or storing a real value of type `S` (what would that let you do that `PhantomData` does not?). **Explain:** variance and drop-check need to know how `S` is used, so Rust refuses a type parameter that appears nowhere. `PhantomData<S>` is zero-sized: check with `size_of::<Query<Ready>>() == size_of::<u16>()` (add the marker types and assert it).

### Lab 5 — before M7: typestate, step two — calling the wrong method

```rust
// check: E0599
use std::marker::PhantomData;
struct NoQuestion;
struct Ready;
struct Query<S> {
    id: u16,
    _s: PhantomData<S>,
}
impl Query<NoQuestion> {
    fn new(id: u16) -> Self { Query { id, _s: PhantomData } }
    fn question(self) -> Query<Ready> { Query { id: self.id, _s: PhantomData } }
}
impl Query<Ready> {
    fn build(&self) -> Vec<u8> { self.id.to_be_bytes().to_vec() }
}
fn main() {
    let q = Query::new(1);
    let _ = q.build();
}
```

**Predict** the code and read the *whole* message: does the compiler tell you which `impl` has the method? **Run it.** Fix it by changing the call sequence, then answer: what does `question(self)` taking `self` by value (not `&mut self`) prevent? What would you need to change so that a caller can call `question` twice to add two questions (is that even desirable for DNS, where almost every real server accepts exactly one)? Where does a typestate API become a nuisance instead of a help (hint: storing queries in a `Vec`, or building them from a loop)?

---

## Requirements

**R1 — Codec types.**
```rust
pub struct Message { pub header: Header, pub questions: Vec<Question>, pub answers: Vec<Record>, pub authority: Vec<Record>, pub additional: Vec<Record>, pub trailing: usize }  // trailing = ignored bytes after the last record (R2); 0 for built messages
pub struct Header { pub id: u16, pub flags: Flags }          // section counts are derived, never stored
pub struct Flags(u16);  // methods: qr(), opcode() -> Result<Opcode, _>, aa(), tc(), rd(), ra(), rcode() -> Rcode, and builders
pub struct Question { pub name: Name, pub rtype: RecordType, pub class: Class }
pub struct Record { pub name: Name, pub class: Class, pub ttl: u32, pub data: RData }
#[non_exhaustive] pub enum RecordType { A, Ns, Cname, Mx, Txt, Aaaa, Unknown(u16) }
#[non_exhaustive] pub enum RData { A(Ipv4Addr), Aaaa(Ipv6Addr), Cname(Name), Ns(Name), Mx { preference: u16, exchange: Name }, Txt(Vec<Vec<u8>>), Unknown { rtype: u16, data: Vec<u8> } }
```
`Name` is a validated sequence of labels (≤ 63 bytes each, ≤ 255 bytes total in wire form, *including* the length bytes and the final root `00`: three 63-byte labels plus one 61-byte label is the longest legal name), compares and hashes ASCII-case-insensitively, displays as `www.example.com.` with escapes for non-printable bytes (`\032`) and dots inside labels (`\.`), and parses from text.

**R2 — Decoding.** `Message::decode(bytes: &[u8]) -> Result<Message, DecodeError>`. Supports compression pointers in *any* name field, including inside `CNAME`, `NS` and `MX` rdata. `rdlength` is authoritative: decoding an `RData` that consumes more or fewer bytes than `rdlength` is `DecodeError::RdataLength`. Unknown types are preserved as `RData::Unknown`. A truncated `RData` (an `A` with `rdlength` 3, a name or TXT string that runs past the end of its `rdlength` window) is `RdataLength`, but an `rdlength` that runs past the end of the *packet* is `Short`. Trailing garbage after the last record is **accepted** (document why) but counted in the `Message::trailing` field so you can assert on it.

**R3 — Pointer safety.** A pointer must point strictly *before* the offset the previous hop came from (for the first hop: before the start of the name currently being read), so the "ceiling" only ever moves down; at most 128 pointer hops per name; total expanded name ≤ 255 bytes. A pointer target must also be at least 12 (never into the header). Reserved label types (`0b01…`, `0b10…` in the top two bits) are `DecodeError::BadLabelType`; note that a length byte of 64 is `0x40`, so a "64-byte label" can never reach a separate `LabelTooLong` while *decoding* (that error belongs to `Name` construction and `encode`). Write a test with a hand-built packet for each of: self-pointer, forward pointer, two-pointer cycle, pointer into the header, pointer past the end, 64-byte label, 256-byte name, and 129 hops. Decide which violations share a variant: with the strictly-backward rule a self-pointer, a cycle and a pointer past the end are all "target is not below the ceiling" and will naturally be one variant, so what you are testing is that each *packet* is rejected for the right reason. The hop cap needs a packet where every hop is legally backward: a chain of 129 pointers, each aimed at the previous one. It cannot sit inline in the name being read, so hide the chain inside an earlier record's (unknown-type) rdata and have a later record's name point at its end.

**R4 — Encoding.** `Message::encode(&self) -> Result<Vec<u8>, EncodeError>` with name compression: a suffix that was written before at an offset < 0x4000 is replaced with a pointer. Round trip: `decode(encode(m)) == m` for 5 000 LCG-generated messages (R9). Generators must produce only values the decoder would return (canonical): no `RData::Unknown { rtype: 1, .. }` for a type you decode as `A`, no `RecordType::Unknown(1)`, no empty labels. `encode` with `compress = false` (via `EncodeOptions`) writes every name in full. Errors: label too long, name too long, TXT string > 255 bytes, counts > 65 535.

**R5 — Golden bytes.** The query for `example.com` type `A`, id `0x1234`, RD set encodes to exactly these 29 bytes, and decodes back:
```text
12 34 01 00 00 01 00 00 00 00 00 00 07 65 78 61 6d 70 6c 65 03 63 6f 6d 00 00 01 00 01
```
Add a hand-written *response* golden (answer name as pointer `c0 0c`, type A, class IN, TTL 300, rdata `5d b8 d8 22`) and decode it.

**R6 — UDP resolver.** `Resolver::new(server: SocketAddr)` with `timeout(Duration)` (total per attempt, default 2 s), `retries(u32)` (default 2), `tcp_fallback(bool)` (default true). `Resolver::query(&self, name, rtype) -> Result<Message, ResolveError>`:
1. bind a UDP socket on the unspecified address of the *server's family*, `connect` it to the server, set the read/write timeouts, send, `recv` into a 512-byte buffer.
2. Responses whose id or question does not match are *ignored* (the wait continues until the attempt's deadline, computed once from an `Instant`, not restarted per `recv`).
3. Timeout → next attempt, with the id regenerated. `retries(n)` means *n further* attempts, so the default makes 3 attempts in total and a total failure is `Timeout { attempts: 3 }`. A connected UDP socket whose peer port is closed reports `ConnectionRefused` from `recv` (observed on macOS); that is an `Io` error, not a timeout.
4. If the response has TC=1 and fallback is enabled, repeat over TCP: `connect_timeout`, 2-byte big-endian length prefix on both directions, `read_exact` for the reply.
5. Errors: `Timeout { attempts }`, `Io(io::Error)`, `Decode(DecodeError)`, `ServerFailure(Rcode)` for rcodes other than `NoError`/`NxDomain` (NXDOMAIN is returned as `Ok(message)` — explain why in docs).

**R7 — Cache.** `CachingResolver<C: Clock>` wraps a `Resolver`. Key = (lower-cased name, type, class). An entry lives for the *minimum TTL* across the answer records, capped by `max_ttl` (default 1 day); TTL 0 is not cached; TTLs with the top bit set are treated as 0 (RFC 2181 §8). Expiry uses `Clock::now()`; a `ManualClock` test advances time without sleeping. A hit does not touch the network (assert with a counting test server) and returns records with **TTLs reduced by the elapsed time**.

**R8 — Test server.** `TestServer::start(zone: Zone) -> TestServer` binds UDP *and* TCP on `127.0.0.1` with the same ephemeral port, serves answers from an in-memory zone using your own encoder, can be told to: drop the first *n* queries, answer with TC=1 over UDP, send a wrong-id packet first, delay replies, count queries. `Drop` stops its thread(s) and joins them (the server must not outlive the test; no leaked threads when a test panics).

**R9 — Robustness tests with an LCG.** (a) Mutation fuzz: take 6 valid messages (queries, responses with compression, MX, TXT, AAAA, unknown type), apply 100 000 random mutations (bit flips, byte overwrites, truncation, insertion, duplicating a slice, replacing a length byte with `0xFF`) and assert `Message::decode` returns without panic and within a time budget; (b) truncation sweep: every proper prefix of each message is `Err`; (c) 20 000 purely random byte strings of random lengths 0..600; (d) generation-based round trips (R4). Decode must also finish within 1 ms on any 512-byte input in release mode (guards against quadratic pointer chains).

**R10 — CLI.** (with no `@server`, use a default you document, for example the first `nameserver` in `/etc/resolv.conf` or `1.1.1.1`; tests always pass `@`.) `dnsq [@server[:port]] <name> [A|AAAA|MX|TXT|CNAME|NS|TYPEnnn] [+tcp] [+norecurse] [+short]`, `dig`-like output:
```text
$ dnsq @127.0.0.1:5353 example.com MX
;; opcode: QUERY, status: NOERROR, id: 4660, flags: qr rd ra; QUERY: 1, ANSWER: 1
;; QUESTION
example.com.            IN  MX
;; ANSWER
example.com.     300    IN  MX  10 mail.example.com.
```
Exit code 0 on success, 1 for resolution errors, 2 for usage errors.

---

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `Reader<'a>`, `Header`/`Flags`, `Name` (no compression yet), `Question` | R5 query golden both directions; header bit-field tests |
| M2 | `Record`, `RecordType`/`Class` conversions, `RData` for all kinds; decode with compression | R2, R3 hand-built packets; response golden |
| M3 | Encoder with compression; round-trip generation test | R4; compressed output is *shorter* than uncompressed for a repeated-suffix message (assert sizes) |
| M4 | Fuzz and truncation harness (R9) | clean at 100 000 mutations; failures print seed and hex of the packet |
| M5 | `TestServer` + UDP resolver + retries | R6 steps 1–3 over loopback, including dropped first query |
| M6 | TCP fallback and length framing | TC=1 test passes; reply larger than 512 bytes arrives complete |
| M7 | Typestate `Query` builder, `Clock`, `CachingResolver`, CLI | R7, R10; doc-tests show the builder; compile-fail example in docs |

*Rough effort per milestone:* M1 4h, M2 4h, M3 3h, M4 2h, M5 4h, M6 2h, M7 4h (about 23 h).

**Think first / Checkpoint:**

- **M1.** *Think first:* What is the type of a `Reader`'s methods' output and *which borrow* does each return? Is `Name` owned or borrowed — remember a name can be spread over *several* places in the packet when compressed. Can it be a single `&'a [u8]`? Sketch the three alternatives (`Vec<u8>` owned, `Cow`, lazy `NameRef<'a> { packet: &'a [u8], offset: usize }`). *Checkpoint:* which did you choose and what does it do to `Message`'s lifetime parameter?
- **M2.** *Think first:* List every place a length or offset in the packet is read. For each, write the exact condition under which you return `Err` and which variant. *Checkpoint:* explain why strictly-backward pointers cannot loop, and why the hop cap is *still* worth having.
- **M3.** *Think first:* What data structure maps "suffix seen before" to its offset, and what is its key type (`Vec<u8>`, `&[u8]` borrowed from the output buffer — which you are mutating)? Does the borrow checker allow the latter? *Checkpoint:* what is the maximum offset a pointer can encode, and what do you do for names written after it?
- **M4.** *Think first:* How will the harness make failures reproducible? What does it print? *Checkpoint:* which three bugs did the fuzzer find that your hand-written tests missed? (If none, increase mutation variety until it finds one — or explain with evidence why none exist.)
- **M5.** *Think first:* Draw the sequence of one query with a lost first reply and an attacker's wrong-id packet. Which time values are computed once and which per `recv`? *Checkpoint:* what is the failure if you pass the *same* `timeout` to every `recv`?
- **M6.** *Think first:* A TCP read may return fewer bytes than asked. Which std method handles this and what does it do on EOF? *Checkpoint:* what do you do if the length prefix says 65 535 but the peer closes after 10 bytes?
- **M7.** *Think first:* Where does the `Clock` live (generic parameter, `Box<dyn Clock>`, a function pointer)? What are the costs of each in the type of `CachingResolver`? *Checkpoint:* how do you construct a `ManualClock` when `Instant` has no public constructor?

---

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs        #![forbid(unsafe_code)]; pub use …
src/reader.rs     pub(crate) struct Reader<'a> { packet: &'a [u8], pos: usize, end: usize }  // see Hint 2
src/name.rs       pub struct Name;  impl FromStr, Display, PartialEq, Eq, Hash
src/wire.rs       Header, Flags, Opcode, Rcode, RecordType, Class
src/decode.rs     impl Message { pub fn decode(&[u8]) -> Result<Message, DecodeError> }
src/encode.rs     struct Encoder { out: Vec<u8>, names: HashMap<…> }
src/resolver.rs   Resolver, ResolveError;  src/cache.rs  Clock, SystemClock, ManualClock, CachingResolver
src/query.rs      typestate builder;  src/bin/dnsq.rs;  tests/{golden,fuzz,loopback}.rs;  tests/support/server.rs
```
```rust
impl<'a> Reader<'a> {
    pub(crate) fn new(buf: &'a [u8]) -> Reader<'a>;
    pub(crate) fn u8(&mut self) -> Result<u8, DecodeError>;
    pub(crate) fn u16(&mut self) -> Result<u16, DecodeError>;
    pub(crate) fn u32(&mut self) -> Result<u32, DecodeError>;
    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError>;
    pub(crate) fn sub(&mut self, n: usize) -> Result<Reader<'a>, DecodeError>;  // bounded view for rdlength
}
pub trait Clock { fn now(&self) -> std::time::Instant; }
```

### Decisions you must make and justify in `DESIGN.md`

- **`Name` representation** (Think first M1) and the case-insensitive `Hash`: implementing `Hash` by lower-casing bytes as they are fed to the hasher avoids an allocation; verify `a == b ⇒ hash(a) == hash(b)` with a test.
- **`rdlength` handling:** decode rdata through a `sub` reader limited to `rdlength` bytes *but still able to follow pointers into the whole packet*. That requires two views (the bounded cursor and the whole packet). What does that do to the shape of `Reader`?
- **Error enum shape:** `Short { needed, at }`, `BadPointer{..}`, … vs a single `Malformed(&'static str)`. Which can a caller `match` on usefully (a resolver may retry on `Short` over TCP; it should never retry on `BadPointer`)? Consider `#[non_exhaustive]` for the public one.
- **Is `Flags` a struct of bools or a `u16` wrapper with accessors?** One round-trips unknown reserved bits, the other discards them. Which does a *proxy* need? Which does a *client* need?
- **Clock injection mechanism** (Think first M7), and what happens to `Send`/`Sync` of `CachingResolver` depending on your choice (`Cell` inside `ManualClock`?).
- **Where does randomness for ids come from** with no crates? Options: LCG seeded from the clock (predictable), `std::collections::hash_map::RandomState` (per-process random keys; fine for a toy, not a CSPRNG guarantee), reading `/dev/urandom` via `File` (Unix-only, honest). Choose and document the threat you are *not* defending against.

### Compiler errors you WILL hit

- **E0499 cannot borrow `*self` as mutable more than once** from a cursor method returning a slice (Lab 2). The compiler is right: the elided lifetime ties the slice to the `&mut self` borrow.
- **E0502 cannot borrow `out` as mutable because it is also borrowed as immutable** when you store `&[u8]` suffixes of the *output buffer you are still writing to* as hash-map keys (M3). The compiler prevents a dangling key after `Vec` growth. Shape: key by an owned copy, by a hash plus offset, or by (start, len) indices into the buffer.
- **E0605 non-primitive cast** (Lab 3).
- **E0308 expected `usize`, found `u16`** — widths are never implicit. Resist `as usize` at 30 sites: convert in `Reader` once; for the reverse direction use `u16::try_from(len)` and map the failure to `EncodeError`.
- **E0392 parameter `S` is never used** and **E0599 no method found for `Query<NoQuestion>`** (Labs 4–5).
- **E0382 use of moved value `socket`** when a `TcpStream` is passed by value into a framing helper; shape: helpers take `&mut impl Read`/`Write`.
- **E0373 closure may outlive the current function** in the test server when a spawned thread borrows the zone from the test function. Shape: the server owns its zone (`move`), exposing counters via `Arc<AtomicUsize>`.
- **E0277 `?` couldn't convert** between `DecodeError` and `ResolveError`: add `From<DecodeError> for ResolveError`, and ask what context (which server? which attempt?) the bare conversion loses.

### Hints

<details><summary>Hint 1 (nudge): parse names with an explicit cursor, not recursion</summary>
Read the first byte. If it is 0, you are done. If the top two bits are `00`, it is a length (take that many bytes). If they are `11`, combine the low 6 bits with the next byte into a 14-bit offset and *continue reading from there with a separate position variable* — but remember the position in the *original* stream must resume after the two pointer bytes, not after the target.
</details>

<details><summary>Hint 2 (concept): bounded views</summary>
A pointer target is an absolute offset into the whole packet. Keep `packet: &'a [u8]` in a struct and a separate `pos`; for rdlength-limited reads keep an `end: usize` and make every `take` check `pos + n <= end` using `checked_add`. A single `Reader { packet, pos, end }` serves both needs and `sub(n)` just returns a copy with a smaller `end` (and advances the parent).
</details>

<details><summary>Hint 3 (concept): what "strictly backward" buys</summary>
Record the offset where the current name *started*. Every pointer you follow must satisfy `target < ceiling`, where `ceiling` starts at the name's start offset and becomes the pointer's own offset after each hop. Then each hop moves the "ceiling" strictly down, so at most `packet.len()` hops can occur; in practice the 128-hop cap bites first. Write the loop so the cap is a `for _ in 0..MAX_HOPS` with an error after it, not a `while true`.
</details>

<details><summary>Hint 4 (concept): `Instant` has no constructor</summary>
You cannot build an `Instant` from a number, but you *can* take one real `Instant::now()` at construction of the manual clock and add `Duration`s to it. `Instant + Duration` panics on overflow; use `checked_add` and decide what a TTL of 136 years means for your cache.
</details>

<details><summary>Hint 5 (shape): the UDP loop</summary>
`let deadline = Instant::now() + timeout;` once. Loop: `let left = deadline.saturating_duration_since(Instant::now());` if `left.is_zero()` → timeout; `socket.set_read_timeout(Some(left))` (a zero `Duration` is an *error* — try it, then explain), `recv`; on `WouldBlock`/`TimedOut` → timeout; decode; compare id and question; mismatch → `continue`. Which `ErrorKind`s represent a timeout on your platform? Print them from a test and handle exactly the observed ones.
</details>

<details><summary>Hint 6 (shape): the test server</summary>
One thread blocks in `recv_from` with a short read timeout and checks an `AtomicBool` stop flag each wake-up; `Drop` sets the flag and `join`s. `TcpListener::accept` has no timeout, so the TCP thread must use `set_nonblocking(true)` and poll (a short sleep on `WouldBlock` is fine in the *server*), otherwise `Drop` hangs in `join`. For the shared port, bind UDP to `127.0.0.1:0`, read `local_addr()`, then bind TCP to that same port; if that fails (port taken), retry with a new UDP port a few times. Memory ordering for the stop flag: is `Relaxed` enough here, and why?
</details>

---

## Acceptance criteria

- `cargo test` green: R5 goldens, ≥ 60 decode/encode unit tests, all R3 hostile-packet tests, R9 fuzz (fixed seeds, < 20 s in debug), loopback tests (R6, R7) each finishing within 3 s.
- `cargo clippy --all-targets -- -D warnings` clean **and** the restriction lints in rule 1 pass for `decode.rs`/`reader.rs`.
- **No panics:** the R9 harness runs under `std::panic::catch_unwind` per input and reports the offending bytes; zero reports. Run the pure codec tests once under Miri if you have it installed, and record whether it found anything (with `forbid(unsafe_code)` it should not; say why you ran it anyway).
- **Allocation bound test:** decoding a 512-byte hostile packet allocates at most `O(packet length)` bytes (count with a wrapper `GlobalAlloc`), independent of header counts.
- **Compression test:** a response with 20 answers sharing a suffix encodes ≥ 40% smaller with compression than without (use 20 answers with the *same* owner name, e.g. `www.example.com`; that measures about 46%. Twenty *distinct* `hostN.example.com` owners only reach about 31%, because each still spells its own first label); decoding both yields equal `Message`s.
- **Cache tests with `ManualClock`:** miss → hit → TTL-reduced hit → expiry → miss; two names differing only in case share an entry; TTL 0 and TTL `0x8000_0000` are not cached; `max_ttl` cap works.
- **Loopback tests:** dropped first query + retry; wrong-id packet ignored; TC=1 → TCP fallback with a >512-byte answer; timeout error reports the attempt count; server stops and joins on drop (assert via a thread counter).
- Optional manual check against a real resolver (`dnsq @1.1.1.1 example.com A`) shown in `DESIGN.md`.

---

## Reflection (write in DESIGN.md)

1. In your `Reader`, which method returns `&'a [u8]` and which returns a borrow of `self`? What exactly would go wrong in the *callers* if you swapped them?
2. Why can `TryFrom<u16>` for an enum with an `Unknown(u16)` variant not fail, and what design pressure does that put on code that matches on the enum? How does `#[non_exhaustive]` change what *downstream* crates must write?
3. **What would break if** you changed the pointer rule from "strictly backward" to "any offset inside the packet" while keeping the hop cap at 128? Construct a packet that is accepted by one rule and rejected by the other, and say which behaviour a real resolver should have.
4. Where are the integer-width conversions in your code, and what happens at each if the value is out of range? Compare to a language with silent wrap-around or implicit widening.
5. Your typestate builder prevents calling `build` before `question`. What did it fail to prevent (e.g. a name that is too long)? Which of the two checks belongs in the type and which in a `Result`, and why?
6. **How would this look in your first language and why is the Rust version different?** Think about: a packet parser written with pointer arithmetic or struct casts, a null-terminated name, and the lifetime of the buffer a parsed name points into.
7. The fuzz test found no panic. Write a paragraph on what that proves, what it does not (timing, memory, semantic correctness), and what you would add to cover each.
8. `Instant` is opaque and monotonic; `SystemTime` is neither. Which should a TTL cache use, and what does an NTP clock jump do to the other?

---

## Stretch goals

1. **EDNS(0)** (RFC 6891): an OPT pseudo-record in `additional`, advertised UDP size 1232, and a receive buffer sized to match; observe the drop in TCP fallbacks against a real resolver.
2. **Recursive iterative resolver:** start at a root server, follow NS referrals and glue records, restart on CNAME; protect against referral loops with a depth budget (graph traversal with a visited set — compare with gitlet's merge-base BFS in [project 30](30-gitlet.md)).
3. **Async stub resolver** (module 10 preview): the same `Resolver` over a hand-written executor or tokio, with one socket multiplexing many in-flight queries keyed by id. What must be `Send`?
4. **Zero-copy decoding:** `MessageRef<'a>` with lazy `NameRef<'a>` iterating labels directly out of the packet; benchmark against the owned decoder with `black_box` (module 13).
5. **DNS-over-TCP server mode with pipelining** and an idle timeout using `set_read_timeout`; test with 1 000 queries on one connection.
6. **Negative caching** (RFC 2308) using the SOA minimum from the authority section, and a bounded cache with LRU eviction reusing your module 08 LRU.

---

## Further reading

- RFC 1034 and RFC 1035 (concepts and implementation; §4.1.4 is the message compression section), RFC 3596 (AAAA), RFC 2181 §8 (TTL semantics), RFC 7766 (DNS over TCP), RFC 6891 (EDNS0).
- Rust Book ch. 10.3 (lifetimes), ch. 9 (errors), ch. 11 (tests); `PhantomData` is covered in the Rustonomicon (below) and the std docs.
- Rust API Guidelines: "Type safety" (C-NEWTYPE, C-CUSTOM-TYPE), "Future proofing" (C-STRUCT-PRIVATE, `#[non_exhaustive]`).
- std docs: `std::net::{UdpSocket, TcpStream, Ipv4Addr, Ipv6Addr}`, `std::time::Instant`, `std::io::Read::read_exact`, `u16::from_be_bytes`, `std::marker::PhantomData`, `std::convert::TryFrom`.
- Clippy lint list (rust-lang.github.io/rust-clippy): `indexing_slicing`, `arithmetic_side_effects`, `unwrap_used`.
- The Rustonomicon on `PhantomData` and variance, for why Lab 4's error exists.
