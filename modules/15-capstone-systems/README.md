# Module 15 — Capstone: Build Real Systems by Hand

> Prerequisites: Modules 00–14. You will use everything: ownership (02), enums and matching
> (03), errors and testing (04), iterators (05), traits (06), lifetimes (07), smart pointers
> (08), threads (09), async (10), layout knowledge (11), and the API and performance habits of
> 13–14.
>
> In this folder: `README.md` (this lesson: a method for going from requirements to working
> code), `exercises/` + `solutions/` (17 graded system components with tests: crate
> `m15-exercises` / `m15-solutions`), `broken/` (8 "make it compile" files built from real
> mistakes people make while writing systems), `drills.md` (14 timed katas plus a list of 30
> "system design katas"), and `project.md` (six capstone project specs).

---

## 1. Why this matters

Until now, every module handed you a concept and asked you to apply it. Real work runs the other
way: someone gives you a paragraph of requirements ("we need a cache in front of the pricing
service that survives restarts") and a blank file. The hard part is not syntax. It is deciding
**what the data is, who owns it, which thread touches it, where the boundaries go, and how you
will know it works**, and making those decisions *before* the borrow checker forces them on you
halfway through. Rust punishes late design decisions more than most languages: an ownership graph
you did not plan turns into a wall of `E0502` and a pile of `Rc<RefCell<_>>`. It also rewards
early decisions more: once the types are right, the compiler checks the architecture for you,
every time you change it. This module gives you a repeatable method for those decisions, the
dozen patterns that keep coming up in real systems (incremental parsers, pure cores, injected
clocks, index-based graphs, append-only logs, worker pools, actors), and enough practice
building real components that "write me a Redis/HTTP server/interpreter/database from scratch"
becomes a plan you can carry out, not a scary prompt.

---

## 2. Mental model: intuition first

### 2.1 Every system is a pure core inside an I/O shell

Every one of the six capstones has the same shape:

```text
           ┌─────────────────── I/O SHELL (thin, boring, hard to test) ───────────────────┐
           │ sockets, files, clocks, threads, signals, tokio, CLI args, env vars          │
           │                                                                              │
bytes ───► │ decode ─► request ─► ┌─────────── PURE CORE ────────────┐ ─► reply ─► encode │ ─► bytes
           │                      │ plain structs + enums + methods  │                    │
           │                      │ no I/O, no clock reads, no locks │                    │
           │                      │ deterministic: same in, same out │                    │
           │                      └──────────────────────────────────┘                    │
           └──────────────────────────────────────────────────────────────────────────────┘
```

The core is where the bugs live and where the value is, so make it the part that is trivial to
test: a `struct` with `&mut self` methods that take *everything* they need as arguments,
including the current time. The shell's only job is moving bytes and events into and out of the
core. Look at `ex09_kv_engine.rs`: `Db::execute(client, command, now_ms) -> Frame` is the whole
Redis brain, and it never touches a socket. The threaded server and the tokio server in
capstone 3 both wrap the *same* `Db`. Changing the concurrency model then means rewriting only
the shell, about 100 lines.

A practical consequence: **you can test 95% of a server without opening a port**, and those
tests run in microseconds and never flake.

### 2.2 The ownership graph *is* the architecture

In a garbage-collected language, objects point at each other freely and the runtime sorts it out.
In Rust, every value has exactly one owner, so your data must form a **tree of ownership** (with
`Arc` for the few places where sharing is real). Draw it before you write code:

```text
   Server ─owns─► ThreadPool ─owns─► Vec<Worker> ─owns─► JoinHandle
     │                          └──► Option<Sender<Job>>   (Option so Drop can close it first)
     ├─owns─► Router ─owns─► Vec<(Route, Box<dyn Handler>)>
     │          ▲
     │          └──── Arc<Router> shared (read-only) by every connection job
     └─owns─► Arc<AtomicBool>  shutdown flag, also shared with the accept thread
```

When the problem is genuinely a *graph* (a doubly linked list, a tree with parent pointers, a
graph of nodes), do not reach for `Rc<RefCell<Node>>` first. Put all nodes in a `Vec` owned by
one struct and link them with **indices**. That is what `ex03_lru_cache.rs` (doubly linked list),
`ex04_trie_autocomplete.rs` (tree) and every ECS (capstone 6) do:

```text
   Rc<RefCell<_>> version                      arena + index version (ex03)
   ┌──────┐  Rc  ┌──────┐                      nodes: Vec<Option<Node>>   map: HashMap<K, usize>
   │ node │ ───► │ node │  refcount inc/dec    ┌────┬────┬────┬────┐
   │      │ ◄─── │      │  on every clone,     │ n0 │ n1 │ n2 │ -- │  one allocation, contiguous,
   └──────┘ Weak └──────┘  runtime borrow      └────┴────┴────┴────┘  prev/next are `usize`,
   leaks if you get Weak wrong;                 free: Vec<usize> (slot reuse)
   borrow panics at runtime                     borrow checker sees ONE owner: plain &mut self
```

The trade-off: an index can go stale (point at a reused slot). Generational indices (an index
plus a generation counter, as used by `slotmap` and most ECS crates) catch that. You lose
nothing in safety that you had with raw pointers, and you gain cache locality.

### 2.3 Bytes in, bytes out: every protocol is a layered pipeline

```text
  Redis (cap. 3)  TCP bytes ─► Frame (ex07)   ─► Command (ex08) ─► Db::execute (ex09) ─► Frame ─► bytes
  HTTP  (cap. 2)  TCP bytes ─► Request (ex17) ─► Router ─► Handler ─► Response (ex17) ─► bytes
  calc  (cap. 4)  source    ─► Tokens (ex10)  ─► AST (ex11) ─┬─► Value (ex12)
                                                            └─► Ops (ex13) ─► VM ─► Value
  KV    (cap. 1)  API call  ─► Record (ex14)  ─► append to log + index (ex15) ─► Record ─► value
```

Each arrow is a function with a precise type and its own error type. Each layer can be tested
alone. Each layer *narrows* the space of possible values: raw bytes can be anything; a `Frame`
is well-formed RESP; a `Command` is a valid command with validated options. This is "parse,
don't validate" (Module 14) applied at system scale. Once data crosses a boundary into a
stronger type, the code behind that boundary needs no defensive checks.

---

## 3. Core concepts

### 3.1 The requirements-to-design method (seven steps)

Use this every time, on paper or in a `DESIGN.md`, before writing code. For a kata it takes 5
minutes; for a capstone, an hour. Each step is a list of questions to answer in writing.

**Step 1: Clarify the requirements.** Turn adjectives into numbers and verbs into an API.

- What are the operations, exactly? Write their signatures in pseudo-Rust.
- What are the inputs and their limits (max key size, max request size, max connections)?
- What must survive a crash? A restart? What may be lost?
- Consistency: is reading your own write required? Is ordering between clients required?
- Non-goals: write down what you will *not* build (auth, clustering, Unicode case folding...).
- Scale: requests/second, data size, latency target (p50 and p99).

**Step 2: Data model and ownership graph.**

- List the nouns. Each becomes a struct, an enum, or a newtype (`ClientId(u64)`, not `u64`).
- Which values are *states* (an enum per state: `Connection::{ReadingHead, ReadingBody{..}, Writing}`)?
- Draw the ownership tree (§2.2). Mark what must be shared (`Arc`), what is a graph (arena +
  indices), what is borrowed only temporarily (`&str` into a buffer).
- Choose the collections: `HashMap` (lookup), `BTreeMap` (ordered, range or successor queries,
  ex06), `VecDeque` (queues), `Vec` + indices (graphs), `BinaryHeap` (timers, top-k).

**Step 3: Concurrency model.** Pick from the menu in §3.9 and write one sentence of
justification. Default to the simplest model that meets the scale numbers from step 1.

**Step 4: Module boundaries and traits.**

- One module per layer of the pipeline (§2.3). Each exposes a small API and hides its
  representation.
- Introduce a trait only at a real seam: something you will swap (storage backend, clock,
  output sink) or something tests must fake. Not "because interfaces are good".
- Decide static vs dynamic dispatch (Module 06): generics for hot paths and a single impl per
  program, `Box<dyn Trait>` for heterogeneous collections (a router's handlers).

**Step 5: Error strategy.**

- One error enum per layer (`RespError`, `CommandError`, `ParseError`, `EvalError`), converted at
  boundaries with `From` so `?` works.
- Classify every failure: *client error* (reply with an error, keep the connection), *connection
  error* (close this connection, keep the server), *fatal* (corrupt data file, cannot bind the
  port: exit with a message).
- Decide where panics are acceptable: only for violated *internal invariants* (bugs). Never on
  input. A panic in a worker thread must not take the server down (ex16 uses `catch_unwind`).

**Step 6: Test plan.**

- Unit tests on the pure core with an injected clock.
- Round-trip and property tests on codecs: `decode(encode(x)) == x`, and "every prefix of a valid
  frame returns `Ok(None)`" (ex07 and ex14 test exactly this).
- Differential tests when you have two implementations (tree-walker vs VM, ex13).
- Crash tests for storage: truncate the file at every offset and reopen (ex15).
- A few end-to-end tests over a real socket on port 0 (the OS picks a free port).

**Step 7: Performance budget.** Napkin math before code (numbers in §6). How many syscalls,
allocations, and disk syncs per request? What is the memory per key or per connection? Write the
budget down so you can measure against it later.

### 3.2 Worked example: a StatsD-style metrics aggregator

Requirements as given: *"Services send metrics over UDP as text lines like `api.hits:1|c`
(counter), `queue.depth:17|g` (gauge) or `db.query:12.5|ms` (timer). Every 10 seconds, write
per-metric aggregates to a sink."*

**Step 1, clarified.** Counters sum within a window; gauges keep the last value; timers report
count/min/max/p50. One datagram may hold many lines separated by `\n`. Malformed lines are
*counted*, never fatal. Windows are aligned to multiples of 10 s. Target: 200k lines/s on one
core, memory proportional to distinct metric names per window. Non-goals: sampling rates (`|@0.1`),
tags, persistence (losing one window on crash is acceptable).

**Step 2, data model.**

```rust
pub enum Kind { Counter, Gauge, Timer }
pub struct Sample<'a> { pub name: &'a str, pub value: f64, pub kind: Kind } // borrows the datagram
pub struct Window {                     // one aggregation period
    counters: HashMap<String, f64>,
    gauges: HashMap<String, f64>,
    timers: HashMap<String, Vec<f64>>,
    pub malformed: u64,
}
pub struct Aggregator { window_ms: u64, window_start_ms: u64, current: Window }
```

Note the lifetime on `Sample<'a>`: parsing allocates nothing; `name` points into the received
datagram. Only when a *new* metric name appears does the window allocate an owned `String` key.
The ownership tree is trivial: the aggregator owns the window; the window owns its maps.

**Step 3, concurrency.** UDP receive is one blocking syscall per datagram; aggregation is a few
hash operations per line. One aggregator thread is enough for 200k lines/s, so **the aggregator
is owned by a single thread and needs no lock**. A network thread and a ticker thread send it
messages over a *bounded* channel (`sync_channel`), so a slow sink causes backpressure (dropped
datagrams, the correct behavior for UDP metrics) instead of unbounded memory growth.

```text
  [udp recv thread] ──Msg::Datagram──┐
                                     ├──► sync_channel(10_000) ──► [aggregator thread]
  [ticker thread]   ──Msg::Tick──────┘                               owns Aggregator + Sink
```

**Step 4, boundaries.** `parse` (pure function), `aggregate` (pure state machine taking
`now_ms`), `sink` (a trait, because tests use a `Vec` and production writes a file or HTTP), and
`main` (the shell). The only trait is `Sink`:

```rust
pub trait Sink {
    fn flush(&mut self, snap: &Snapshot) -> std::io::Result<()>;
}
```

**Step 5, errors.** `ParseError` is an enum (`MissingColon`, `MissingPipe`, `BadValue`,
`UnknownKind`) implementing `Display` and `Error`. The aggregator converts it into a counter
increment: bad input is *data*. Sink I/O errors are logged and the snapshot is dropped. Binding
the socket failing is fatal and returned from `main`.

**Step 6, tests.** Because time is injected, a test can simulate an hour in a microsecond:

```rust
#[test]
fn window_rolls_over() {
    let mut agg = Aggregator::new(10_000, 3_000); // window 10 s, "now" = 3 s
    assert!(agg.ingest("hits:1|c\nhits:2|c\nlat:5|ms\nlat:1|ms\nbad line", 4_000).is_none());
    let snap = agg.tick(10_000).expect("window closed");
    assert_eq!(snap.window_start_ms, 0);
    assert_eq!(snap.counters, vec![("hits".to_string(), 3.0)]);
    assert_eq!(snap.timers[0].1, TimerStats { count: 2, min: 1.0, max: 5.0, p50: 5.0 });
    assert_eq!(snap.malformed, 1);
    assert!(agg.tick(20_000).is_some_and(|s| s.counters.is_empty()));
}
```

**Step 7, budget.** 200k lines/s = 5 µs per line. A `recv` syscall costs roughly 1–5 µs, but it
carries up to ~1,400 bytes of lines in a typical datagram, so it amortizes. A SipHash lookup on
a short key is tens of nanoseconds. The budget is met with an order of magnitude to spare, so no
need for sharding or a faster hasher until profiling says otherwise.

The core, in full (compiled and tested while writing this lesson):

```rust
pub fn parse_line(line: &str) -> Result<Sample<'_>, ParseError> {
    let (name, rest) = line.split_once(':').ok_or(ParseError::MissingColon)?;
    let (value, kind) = rest.split_once('|').ok_or(ParseError::MissingPipe)?;
    let value: f64 = value.parse().map_err(|_| ParseError::BadValue)?;
    let kind = match kind {
        "c" => Kind::Counter,
        "g" => Kind::Gauge,
        "ms" => Kind::Timer,
        _ => return Err(ParseError::UnknownKind),
    };
    Ok(Sample { name, value, kind })
}

impl Window {
    pub fn record(&mut self, s: &Sample<'_>) {
        match s.kind {
            // `entry()` needs an owned key, which would allocate on EVERY line.
            // get_mut first: allocate only for a new name.
            Kind::Counter => match self.counters.get_mut(s.name) {
                Some(v) => *v += s.value,
                None => { self.counters.insert(s.name.to_owned(), s.value); }
            },
            Kind::Gauge => { self.gauges.insert(s.name.to_owned(), s.value); }
            Kind::Timer => self.timers.entry(s.name.to_owned()).or_default().push(s.value),
        }
    }
}

impl Aggregator {
    pub fn new(window_ms: u64, now_ms: u64) -> Self {
        Self { window_ms, window_start_ms: now_ms - now_ms % window_ms, current: Window::default() }
    }

    /// Feed one datagram. Returns a snapshot if `now_ms` closed the previous window.
    pub fn ingest(&mut self, datagram: &str, now_ms: u64) -> Option<Snapshot> {
        let closed = self.tick(now_ms);
        for line in datagram.lines().filter(|l| !l.is_empty()) {
            match parse_line(line) {
                Ok(sample) => self.current.record(&sample),
                Err(_) => self.current.malformed += 1, // bad input is data, not a crash
            }
        }
        closed
    }

    pub fn tick(&mut self, now_ms: u64) -> Option<Snapshot> {
        if now_ms < self.window_start_ms + self.window_ms {
            return None;
        }
        let start = self.window_start_ms;
        self.window_start_ms = now_ms - now_ms % self.window_ms;
        // mem::take swaps in an empty Window and hands us the old one by value:
        // no clone, and `into_snapshot(self)` can move the maps out.
        Some(std::mem::take(&mut self.current).into_snapshot(start))
    }
}
```

(`Snapshot`, `TimerStats` and `into_snapshot`, which sorts everything by name so output is
deterministic, are left for you; the full version is the first warm-up of your capstone season.)

Notice how little of this is "Rust tricks". The design work (single owner, injected time,
borrowed parse results, bad input as a counter) is what made the code short.

### 3.3 Pattern: incremental parsing (`Result<Option<(T, usize)>, E>`)

TCP is a **byte stream**, not a message stream. One `read` may return half a request, or three
requests and a bit (pipelining). Every protocol parser in this module has the same signature:

```text
  parse(buf: &[u8]) -> Result<Option<(T, usize)>, E>
      Ok(Some((value, consumed)))  a complete message; drop `consumed` bytes from the buffer
      Ok(None)                     need more bytes; DON'T consume anything
      Err(e)                       garbage; close the connection (or truncate the log)
```

It is used by ex07 (RESP), ex14 (log records) and ex17 (HTTP). The read loop around it is
always the same, and it is worth memorizing (drill D7 practices it):

```rust
pub fn serve_connection<S: Read + Write>(mut stream: S) -> io::Result<()> {
    let mut buf: Vec<u8> = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    loop {
        // 1. Drain every complete message already buffered (pipelining!).
        let mut start = 0;
        loop {
            match parse_line(&buf[start..]) {
                Ok(Some((msg, used))) => {
                    start += used;
                    writeln!(stream, "echo: {msg}\r")?;
                }
                Ok(None) => break,
                Err(ProtocolError) => {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "bad frame"));
                }
            }
        }
        buf.drain(..start); // shift the unparsed tail to the front (one memmove)

        // 2. Only then block for more bytes.
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Ok(()); // peer closed
        }
        buf.extend_from_slice(&chunk[..n]);
    }
}
```

Three rules make it robust:

1. **Generic over `Read + Write`.** Tests pass an in-memory mock that returns 3 bytes per `read`,
   which exercises every partial-frame path. Production passes a `TcpStream`.
2. **Bound the buffer.** If no complete message appears within N bytes, return an error. An
   unbounded buffer is a memory-exhaustion attack (ex17 has `MAX_HEAD`-style limits).
3. **Never `unwrap` on input.** `from_utf8`, integer parsing and length fields are all fallible.
   Test with truncated, oversized, and random input.

A subtle performance point: `buf.drain(..start)` moves the tail once per `read`, not once per
message. Parsing many small pipelined messages from one read therefore stays linear. (A
`VecDeque` or a `bytes::BytesMut`, which tokio's mini-redis uses, avoids even that copy.)

### 3.4 Pattern: parse, don't validate; let `match` be your checklist

ex08 turns `Frame::Array([Bulk("SET"), Bulk("k"), Bulk("v"), Bulk("EX"), Bulk("10")])` into:

```rust
Command::Set { key, value, expire_ms: Some(10_000), condition: SetCondition::Always }
```

After that, `Db::execute` matches on `Command` with no wildcard arm. When you add `Command::Incr`
to the enum, the compiler lists every `match` that must handle it (E0004, see `broken/b06`). That
is why idiomatic Rust avoids `_ =>` on enums you own (clippy: `wildcard_enum_match_arm`,
restriction group; `match_wildcard_for_single_variants`, pedantic). On a protocol, exhaustiveness
is a requirement-tracking tool.

### 3.5 Pattern: inject time (and randomness)

Never call `Instant::now()` or `SystemTime::now()` inside core logic. Pass `now_ms: u64` as an
argument (ex02, ex09, the aggregator above), or, if many functions need it, hold a `Clock`:

```rust
pub trait Clock {
    fn now_ms(&self) -> u64;
}

pub struct SystemClock(std::time::Instant);   // created once at startup
impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        self.0.elapsed().as_millis() as u64 // monotonic: never jumps backwards
    }
}

pub struct FakeClock(pub std::cell::Cell<u64>); // tests: set it to anything
impl Clock for FakeClock {
    fn now_ms(&self) -> u64 {
        self.0.get()
    }
}
```

Two precision points. Use `Instant` (monotonic) for durations, timeouts and TTLs; use
`SystemTime` only when you need wall-clock dates (log timestamps, an HTTP `Date` header), because
NTP can move it backwards. Second, prefer the plain argument when only one or two functions need
time: it is the simplest form of dependency injection and costs nothing. The same goes for
randomness: take a seed or an `impl FnMut() -> u64`.

### 3.6 Pattern: arenas and indices for graph-shaped data

The LRU cache (ex03) is the canonical example. Its struct in the solution:

```rust
pub struct LruCache<K, V> {
    capacity: usize,
    map: HashMap<K, usize>,            // key -> slot index
    nodes: Vec<Option<Node<K, V>>>,    // the arena; None = free slot
    free: Vec<usize>,                  // recycled slots: no allocation after warm-up
    head: usize,                       // most recently used (NIL = usize::MAX when empty)
    tail: usize,                       // least recently used
}
```

Every operation is O(1): hash lookup → index → unlink/relink by rewriting four `usize` fields.
The borrow checker is happy because only `&mut self` is ever borrowed. You can't hold two `&mut`
into `nodes` at once, but you don't need to: read the neighbor indices, then write each node in
turn. The trie (ex04) uses the same idea: `Vec<Node>` where `children: BTreeMap<char, usize>`.

This is also how you will write graph algorithms, ECS worlds (capstone 6: components in `Vec`s
indexed by entity id), compilers (AST nodes in an arena; see `rustc`'s own `IndexVec`), and
scene graphs.

### 3.7 Pattern: recursive data and the interpreter pipeline

A recursive enum needs indirection, because a value type cannot contain itself (E0072,
`broken/b01`):

```rust
pub enum Expr {
    Int(i64),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    // ...
}
```

**Pratt parsing** handles precedence and associativity with a table of *binding powers* instead
of one grammar function per precedence level. The entire algorithm, on single digits (compiled
and tested):

```rust
fn infix_bp(op: char) -> Option<(u8, u8)> {
    match op {
        '+' | '-' => Some((1, 2)),   // left bp < right bp  => left-associative
        '*' | '/' => Some((3, 4)),
        '^' => Some((6, 5)),         // right bp < left bp  => right-associative
        _ => None,
    }
}

fn expr(t: &[char], pos: &mut usize, min_bp: u8) -> i64 {
    let mut lhs = match t[*pos] {
        '(' => { *pos += 1; let v = expr(t, pos, 0); *pos += 1; v } // skip ')'
        '-' => { *pos += 1; -expr(t, pos, 5) }                      // prefix bp 5: -2^2 = -(2^2)
        c => { *pos += 1; i64::from(c.to_digit(10).unwrap()) }
    };
    while let Some(&op) = t.get(*pos) {
        let Some((l_bp, r_bp)) = infix_bp(op) else { break }; // ')' or end
        if l_bp < min_bp { break; }                            // our caller binds tighter
        *pos += 1;
        let rhs = expr(t, pos, r_bp);
        lhs = match op {
            '+' => lhs + rhs,
            '-' => lhs - rhs,
            '*' => lhs * rhs,
            '/' => lhs / rhs,
            _ => lhs.pow(rhs as u32),
        };
    }
    lhs
}
```

Trace `1 + 2 * 3` with `min_bp = 0`: `lhs = 1`; see `+` (1, 2), 1 ≥ 0, recurse with `min_bp = 2`:
`lhs = 2`; see `*` (3, 4), 3 ≥ 2, recurse with 4: returns 3; `lhs = 6`; end; return 6; back at
the top, `lhs = 1 + 6`. The `*` "won" because its left binding power (3) beat the `min_bp` (2)
that `+` handed down. In ex11 you build an AST instead of evaluating, and add comparison,
logic, `if`, blocks and `let`.

**Tree-walking vs bytecode.** The tree-walker (ex12) recursively matches on `&Expr`: simple, and
easy to get right, but every node is a pointer chase to a separate heap allocation and a fresh
`match`. The VM (ex13) compiles once to a flat `Vec<Op>` and runs one `match` in a loop over a
dense array, with an operand stack in a `Vec<Value>`:

```text
  let x = 1 + 2; x * 3       compiles (ex13's scheme) to:

  0 Push(Int(1))
  1 Push(Int(2))
  2 Binary(Add)        stack [3]
  3 DefineLocal        stack []      locals [3]
  4 GetLocal(0)        stack [3]
  5 Push(Int(3))
  6 Binary(Mul)        stack [9]
  7 PopLocals(1)       result 9
```

(That is the actual output of `compile` in the solution.) Jumps for `if`, `&&` and `||` are
emitted with a placeholder target and *back-patched* once the target is known. The two engines
must agree, which gives you a free **differential test oracle**: run every program through both.

### 3.8 Pattern: durable storage with an append-only log

Bitcask (capstone 1, ex14–ex15) is the simplest correct durable store:

```text
  data.log  ┌─────────────┬─────────────┬─────────────┬───────────┐
            │ PUT a = 1   │ PUT b = hi  │ PUT a = 2   │ DEL b     │   append only
            └─────────────┴─────────────┴─────────────┴───────────┘
  index     a ─► offset of "2"         (b removed)                   HashMap in RAM
  record    [crc32 u32][key_len u32][val_len u32][key][value]        val_len = u32::MAX: tombstone
```

- **Write**: encode, `write_all` at the end of the file, update the index. Sequential writes are
  the fastest thing any disk does.
- **Read**: one hash lookup, `seek` + `read_exact`. One disk access at most.
- **Recovery**: replay the log from offset 0. A crash mid-write leaves a *torn tail*: the CRC
  catches it, and you truncate to the last good record with `File::set_len`. Ex14's `decode`
  distinguishes "incomplete" (`Ok(None)`) from "corrupt" (`Err`). Both stop replay.
- **Compaction**: write live records to `data.log.compact`, `sync_all` it, then `rename` it over
  `data.log`. On POSIX, `rename` within one filesystem atomically replaces the target, so a crash
  leaves either the complete old file or the complete new one. (For full durability of the
  rename itself you would also fsync the directory; mention this in your design doc.)
- **Durability knobs**: `File::flush` is a no-op (a `File` has no user-space buffer); `sync_all`
  (fsync) is the durability barrier and costs from tens of microseconds to milliseconds. Real
  stores batch: fsync every N ms or every N writes ("group commit"). That is a *requirement*
  question (step 1: what may be lost?), not an implementation detail.

The CRC table in ex14 is computed by a `const fn` at compile time, a nice use of Module 12's
const evaluation: zero startup cost and no `lazy_static`.

### 3.9 Concurrency models: a menu

| Model | Shape | Use when | Rust building blocks |
|---|---|---|---|
| Single-threaded loop | one thread, one connection at a time | CLIs, batch jobs, the KV store core | nothing |
| Thread per connection | `spawn` per accept | < ~1k concurrent connections, simplicity first | `thread::spawn`, `Arc` |
| Thread pool | fixed N workers pulling jobs | bound resource use (capstone 2) | `mpsc` + `Arc<Mutex<Receiver>>` (ex16) |
| Shared state + lock | every thread locks the core | short critical sections, low contention | `Arc<Mutex<Db>>` / `RwLock` |
| Sharded locks | N maps, key hash picks one | high contention on one map | `Vec<Mutex<HashMap>>` |
| Actor / owner thread | one thread owns the core, others send messages | complex state, strict ordering, pub/sub | `mpsc` + reply channels |
| Fork-join data parallel | split work, join results | file search (capstone 5) | `thread::scope`, work queue, `rayon` |
| Async tasks | many tasks on few threads | 10k+ mostly idle connections (capstone 3b) | `tokio`, `select!`, channels |

The two you will use most, side by side (both compiled and tested):

```rust
// Model A: shared state. Every connection thread locks the one Db.
let db = Arc::new(Mutex::new(Db::default()));
let handles: Vec<_> = (0..4)
    .map(|i| {
        let db = Arc::clone(&db);
        thread::spawn(move || {
            // Lock, execute, unlock in one statement: the guard is a temporary
            // dropped at the `;`. Never hold it across socket I/O.
            db.lock().unwrap().execute(Cmd::Set(format!("k{i}"), i.to_string()))
        })
    })
    .collect();

// Model B: actor. One thread owns the Db; others send (command, reply channel).
type Request = (Cmd, mpsc::Sender<Option<String>>);

pub fn spawn_db_actor() -> mpsc::Sender<Request> {
    let (tx, rx) = mpsc::channel::<Request>();
    thread::spawn(move || {
        let mut db = Db::default(); // owned by this thread alone: no Mutex at all
        for (cmd, reply) in rx {
            let _ = reply.send(db.execute(cmd)); // the client may have hung up: ignore
        }
        // every Sender dropped -> loop ends -> Db dropped: clean shutdown for free
    });
    tx
}
```

Model A is less code and has lower latency per operation when contention is low. Model B
serializes everything through one thread (so throughput is capped by one core), but there are no
locks to get wrong, ordering is total, and features like pub/sub (which must push to *other*
clients) fall out naturally. Redis itself is essentially model B with an event loop.

**Graceful shutdown** is a requirement, not polish: stop accepting, let in-flight work finish,
flush, exit. The recurring trick for blocking `accept` is a flag plus a self-connection to wake it
up:

```rust
pub fn shutdown(mut self) -> usize {
    self.stop.store(true, Ordering::Release);
    // `accept` blocks in the kernel: wake it with one throwaway connection so the
    // loop runs once more, sees the flag (loaded with Acquire), and breaks.
    let _ = TcpStream::connect(self.addr);
    self.accept_thread.take().unwrap().join().unwrap()
}
```

Then dropping the pool's `Sender` (ex16) makes each worker's `recv()` return `Err` once the
queue is drained, so workers exit and `join` returns. The alternative to the self-connect trick is
`listener.set_nonblocking(true)` and polling with a short sleep, which is simpler but wakes up
constantly.

### 3.10 Going async: same core, different shell

Capstone 3 asks you to build the Redis server twice. Here is the shape of the tokio version
(compiled against tokio 1.x while writing this lesson):

```rust
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;

type Db = Arc<Mutex<HashMap<String, Vec<u8>>>>; // stand-in for ex09's Db

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:6380").await?;
    let db: Db = Arc::default();
    let (shutdown_tx, _) = broadcast::channel::<()>(1);
    loop {
        tokio::select! {
            res = listener.accept() => {
                let (socket, _peer) = res?;
                let db = Arc::clone(&db);
                let shutdown = shutdown_tx.subscribe();
                tokio::spawn(async move {
                    if let Err(e) = handle(socket, db, shutdown).await {
                        eprintln!("connection error: {e}");
                    }
                });
            }
            _ = tokio::signal::ctrl_c() => break,
        }
    }
    drop(shutdown_tx); // every connection's `recv()` now resolves: they all exit
    Ok(())
}

async fn handle(
    mut socket: TcpStream,
    db: Db,
    mut shutdown: broadcast::Receiver<()>,
) -> std::io::Result<()> {
    let mut buf = Vec::with_capacity(4096);
    loop {
        tokio::select! {
            n = socket.read_buf(&mut buf) => {
                if n? == 0 { return Ok(()); }           // peer closed
                // real version: Decoder (ex07) -> Command (ex08) -> Db::execute (ex09)
                let reply = {
                    // std Mutex: fine as long as it is never held across an .await
                    let mut guard = db.lock().unwrap();
                    guard.insert("last".into(), buf.clone());
                    b"+OK\r\n".to_vec()
                };                                      // guard dropped here, before the await
                buf.clear();
                socket.write_all(&reply).await?;
            }
            _ = shutdown.recv() => return Ok(()),
        }
    }
}
```

Points to notice (Module 10 explains why):

- The core is unchanged; only the read loop gained `.await`s.
- A `std::sync::Mutex` is correct and faster than `tokio::sync::Mutex` *as long as the guard is
  never held across an `.await`*. The block scope makes that structural. clippy's
  `await_holding_lock` catches violations.
- `tokio::spawn` requires `Send + 'static` futures, for the same reason `thread::spawn` does
  (`broken/b02`, `b08`). A `MutexGuard` alive across an `.await` would also make the future
  `!Send`.
- Shutdown uses a `broadcast` channel: dropping the sender resolves every receiver.

### 3.11 Error strategy per layer, in code

```text
  RespError  ──┐                        ┌── reply "-ERR ..." and keep the connection
  CommandError ┼─► classify in the shell ┼── close this connection (protocol violation, I/O error)
  io::Error  ──┘                        └── exit the process (bind failed, data file corrupt
                                            beyond the tail)
```

- Library-style layers return precise enums (`#[derive(Debug, PartialEq)]` so tests can
  `assert_eq!` on errors). `impl From<LexError> for ParseError` lets the parser use `?` on the
  lexer.
- The binary's `main` returns `Result<(), Box<dyn Error>>` (or uses `anyhow` in a real project) and
  adds context at the top.
- `EvalError::Overflow` vs a panic: the interpreter (ex12) uses `checked_add`/`checked_pow`
  because overflow on *user* input is an expected error. In release builds, plain `+` would
  silently wrap; in debug builds it panics. Neither is acceptable for an interpreter.

### 3.12 A test plan that actually catches bugs

| Technique | Where in this module | What it catches |
|---|---|---|
| Example-based unit tests | everywhere | the spec, edge by edge |
| Every-prefix test | ex07, ex14, ex17 | off-by-one in "need more bytes" logic |
| Round-trip `decode(encode(x)) == x` | ex07, ex14 | asymmetric codecs |
| Injected clock | ex02, ex09 | TTL and refill math without sleeping |
| Differential testing | ex12 vs ex13 | compiler/VM bugs (two engines must agree) |
| Crash simulation | ex15 (truncate and reopen) | recovery bugs |
| Concurrency tests with barriers/channels | ex16 | deadlocks, lost jobs, panics killing workers |
| Distribution tests | ex06 | bad hashing (keys moved after adding a node ≈ 1/N) |
| End-to-end over port 0 | capstones 2, 3 | shell wiring |

Tests that sleep are slow *and* flaky; inject time instead. Tests that use the filesystem must use
a unique directory under `std::env::temp_dir()` and clean up (ex15 uses a guard struct whose
`Drop` removes the directory, so cleanup also happens when the test panics).

---

## 4. Under the hood

**Sizes of the types you build in this module** (measured with `size_of` on aarch64, Rust 1.101):

| Type | Size | Why |
|---|---|---|
| `ex07::Frame` | 32 B | largest payload is a `Vec` (24 B) + tag; `Option<Vec<_>>` adds nothing (niche in `Vec`'s capacity) |
| `ex08::Command` | 72 B | `Set { key, value, expire_ms, condition }`: two `Vec<u8>` + `Option<u64>` + tag |
| `ex10::TokenKind` / `Token` | 24 / 32 B | an `Ident(String)` variant dominates; `Token` adds a position |
| `ex11::Expr` | 32 B | `Box<Expr>` children are 8 B each, so the enum stays small however deep the tree |
| `ex12::Value` | 16 B | `Int(i64)` + tag, padded to 8-byte alignment |
| `ex13::Op` | 16 B | `Push(Value)` is the largest; `Op`'s tag fits in `Value`'s unused tag values (niche), so no growth |
| `Box<dyn FnOnce() + Send>` (ex16 job) | 16 B | fat pointer: data pointer + vtable pointer |
| `Option<Box<T>>` | 8 B | null-pointer niche |
| `mpsc::Sender<T>` | 16 B | |

Why this matters: a `Vec<Op>` of 1,000 instructions is 16 KB, contiguous, which fits in L1
cache. The equivalent AST is a thousand separate heap allocations of 32 B each, scattered across
memory. That, plus one `match` per instruction instead of a recursive call per node, is the
mechanical reason bytecode VMs beat tree-walkers. `clippy::large_enum_variant` warns when one
variant makes every value of an enum big (box the large payload).

**TCP and the kernel.** `TcpStream::read` is a `read(2)` syscall that returns whatever bytes the
kernel has buffered, from 1 byte up to your buffer size. Writes are similar: `write` may write
fewer bytes than asked, which is why `write_all` exists. For request/response protocols, small
writes interact badly with Nagle's algorithm plus delayed ACKs (a ~40 ms stall on some systems):
build the whole response in one `Vec<u8>` and write it once, or `set_nodelay(true)`.

**Files and the page cache.** `write` copies into the kernel page cache and returns. The data
reaches the disk later. `sync_all` (fsync) forces it, and is the only durability guarantee.
`BufWriter` reduces syscalls for many small writes. A `File` itself has no buffer, which is why
`File::flush` does nothing. On macOS, the plain `fsync(2)` syscall does not flush the drive's own
write cache. Rust's `sync_all`/`sync_data` therefore use `fcntl(F_FULLFSYNC)` on Apple platforms
(see `library/std/src/sys/fs/unix.rs`). That is why fsync-heavy benchmarks look much slower on a
Mac than on Linux: the Mac is doing the honest, more expensive thing.

**`mpsc::Receiver` is `Send` but not `Sync`.** One receiver can move to another thread, but
it can't be shared by reference. That is why ex16's workers share `Arc<Mutex<Receiver<Job>>>`.
(`Sender` has been `Sync` since Rust 1.72.) Moving the receiver into each worker is E0382
(`broken/b03`).

**Temporaries in `while let`.** Even in edition 2024 (which shortened `if let` temporaries), the
scrutinee of `while let Ok(job) = rx.lock().unwrap().recv()` keeps its `MutexGuard` alive for the
*whole loop body*. Verified: `try_lock()` inside the body fails. Your pool would then run one job
at a time. Write `let job = rx.lock().unwrap().recv();` as its own statement so the guard drops at
the `;`. clippy has `significant_drop_in_scrutinee` (nursery) for this.

**Std source pointers worth reading**: `library/std/src/sync/mpmc/` (the channel implementation
behind `mpsc`), `library/std/src/net/tcp.rs` (thin wrappers over the OS socket), and
`library/std/src/thread/scoped.rs` (how `thread::scope` makes borrowing sound).

---

## 5. Idiomatic Rust for systems code

| Don't | Do | Lint / guideline |
|---|---|---|
| `Rc<RefCell<Node>>` linked structures | arena `Vec<Node>` + indices | (design) |
| `Instant::now()` inside logic | pass `now_ms` / a `Clock` | (testability) |
| `_ =>` arm on your own enums | list every variant | `wildcard_enum_match_arm` (restriction) |
| `.unwrap()` on input, lengths, UTF-8 | return a typed error | `unwrap_used`, `indexing_slicing` (restriction) |
| `as u32` on lengths from the wire | `u32::try_from(len)?` | `cast_possible_truncation` (pedantic) |
| `while let .. = m.lock().unwrap().recv()` | bind the result in its own `let` | `significant_drop_in_scrutinee` |
| Holding a `MutexGuard` across `.await` | scope the guard in a block | `await_holding_lock` |
| One giant `Error(String)` | one enum per layer + `From` | C-GOOD-ERR |
| `Mutex<bool>` / `Mutex<usize>` flag | `AtomicBool` / `AtomicUsize` | `mutex_atomic` (restriction) |
| `pub fn new()` without `Default` | derive or implement `Default` | `new_without_default` |
| `len()` without `is_empty()` | provide both | `len_without_is_empty` |
| Plain `+` on user-controlled numbers | `checked_*` and an error | `arithmetic_side_effects` (restriction) |
| `if let Some(x) = .. { .. } else { return .. }` | `let Some(x) = .. else { return .. };` | `manual_let_else` (pedantic) |

Habits that separate senior systems code:

- **State machines as enums**, not as a bag of booleans. A connection is `ReadingHead`,
  `ReadingBody { remaining }` or `Closing`, never "`head_done: bool, body_left: usize, closing: bool`".
- **Newtypes for ids** (`ClientId(u64)`, `EntityId(u32)`): no mixing up a client and a channel.
- **Constants for limits** (`const MAX_HEAD: usize = 8 * 1024;`) at the top of the module, named
  and documented: they are part of the spec.
- **`#[must_use]`** on builders and on results callers might drop (a `JobHandle`).
- **Lints at the crate root** for production code: `#![warn(clippy::pedantic)]` and a few
  restriction lints (`unwrap_used` in non-test code), as in Module 14.

---

## 6. Performance notes

**Napkin numbers** (order of magnitude, modern hardware; use them for step 7, then measure):

| Operation | Approx. cost |
|---|---|
| L1 hit / main-memory access | ~1 ns / ~100 ns |
| `HashMap` lookup, short key (SipHash) | ~20–50 ns |
| Small heap allocation + free | ~20–50 ns |
| Uncontended `Mutex` lock + unlock | ~20 ns |
| Channel send + receive across threads | ~100 ns – a few µs (thread wake-up dominates) |
| Syscall (`read` on a ready socket) | ~1–5 µs |
| Thread spawn | ~10–20 µs |
| Context switch | ~1–5 µs |
| `fsync` on an SSD | ~50 µs – several ms |
| Same-datacenter round trip | ~0.5 ms |

**Where the time goes in these systems, and what to do about it**:

- **Syscalls dominate network servers.** Read big chunks (≥ 4–16 KB), parse everything buffered
  before reading again (§3.3), write each response with one `write_all`, or batch pipelined
  responses into one write.
- **Allocation per request.** Reuse buffers (`buf.clear()` keeps capacity), parse into borrowed
  `&str`/`&[u8]` where lifetimes allow (`Sample<'a>`), and allocate an owned key only when
  inserting a *new* key (§3.2).
- **Hashing.** The default SipHash is DoS-resistant but not the fastest. For internal keys that
  attackers can't choose, `FxHash`/`ahash` (crates) are faster. Measure first.
- **fsync** is the dominant cost of a durable store. Group commit (sync every N ms) trades a
  bounded data-loss window for orders of magnitude more throughput.
- **Locks.** A single `Mutex<Db>` caps throughput around a few million ops/s even when
  uncontended. Under contention, shard by key hash, or move to an actor.
- **Interpreters**: bytecode over AST (§4), a `Vec<Value>` stack reused across calls, `Value`
  kept at 16 B, and no allocation in the dispatch loop.
- **File search** (capstone 5): the work is I/O plus memchr-style scanning. Parallelize directory
  walking and searching, read files into a reused buffer, skip binary files early, and never
  build a `String` per line.

**How to measure**: `cargo build --release` first, always. Then `hyperfine` for whole-program
timing of CLIs; a load generator (`redis-benchmark` works against your capstone 3 server;
`wrk` or `oha` for HTTP); `criterion` for micro-benchmarks of the core; `samply` or
`cargo flamegraph` to see where time goes (Module 13). Compare against your step 7 budget, not
against vibes.

---

## 7. Common compiler errors (real output, rustc 1.101)

Every one of these comes from `broken/`. Run `rustc --edition 2024 --crate-type lib broken/<file>.rs`,
read the whole message, fix it, then compare with `solutions/broken_fixed/`.

**E0072, recursive type has infinite size** (`b01_recursive_ast.rs`)

```text
error[E0072]: recursive type `Expr` has infinite size
  --> broken/b01_recursive_ast.rs:9:1
   |
 9 | pub enum Expr {
   | ^^^^^^^^^^^^^
10 |     Int(i64),
11 |     Neg(Expr),
   |         ---- recursive without indirection
```

Cause: an enum's size is the size of its largest variant, so `Expr` would contain itself. Fix:
`Box<Expr>` (8 bytes, heap-allocated child).

**E0277, `Rc<..>` cannot be sent between threads safely** (`b02_rc_across_threads.rs`)

```text
error[E0277]: `Rc<RefCell<HashMap<String, String>>>` cannot be sent between threads safely
   = help: within `{closure@...}`, the trait `Send` is not implemented for `Rc<RefCell<HashMap<String, String>>>`
note: required by a bound in `spawn`
    |     F: Send + 'static,
```

Cause: `Rc`'s non-atomic refcount would race. Fix: `Arc<Mutex<HashMap<..>>>`. Better: ask whether
one thread should own the map (actor, §3.9).

**E0382, use of moved value: `rx`** (`b03_receiver_moved_into_workers.rs`)

```text
error[E0382]: use of moved value: `rx`
20 |         workers.push(thread::spawn(move || {
   |                                    ^^^^^^^ value moved into closure here, in previous iteration of loop
```

Cause: one `Receiver`, N workers; the first iteration moves it. Fix: `Arc<Mutex<Receiver<Job>>>`
and clone the `Arc` per worker (ex16).

**E0502, the "get or insert" borrow** (`b04_cache_get_or_insert.rs`)

```text
error[E0502]: cannot borrow `self.map` as mutable because it is also borrowed as immutable
19 |         if let Some(v) = self.map.get(key) {
   |                          -------- immutable borrow occurs here
20 |             return v;
   |                    - returning this value requires that `self.map` is borrowed for `'1`
23 |         self.map.insert(key.to_owned(), key.to_uppercase());
   |         ^^^^^ mutable borrow occurs here
```

Cause: a known limitation of the current borrow checker (NLL "problem case #3"; the future
Polonius checker accepts this code). Returning `v` makes the shared borrow last for the whole
function, even on the path that doesn't return. Fix: `self.map.entry(key.to_owned()).or_insert_with(..)`,
or check `contains_key` first and do the lookup again after the insert.

**E0038, the trait is not dyn compatible** (`b05_handler_not_dyn_compatible.rs`)

```text
error[E0038]: the trait `Handler` is not dyn compatible
11 |     fn handle<B: AsRef<[u8]>>(&self, body: B) -> String;
   |        ^^^^^^ ...because method `handle` has generic type parameters
```

Cause: a vtable has one function pointer per method, but a generic method is a family of
functions. Fix: take `&[u8]` instead of a generic parameter, or add `where Self: Sized` to exclude
that method from the vtable.

**E0004, non-exhaustive patterns** (`b06_non_exhaustive_command.rs`)

```text
error[E0004]: non-exhaustive patterns: `Command::Incr(_)` not covered
19 |     match cmd {
   |           ^^^ pattern `Command::Incr(_)` not covered
```

Cause: you added a variant. This error is the feature (§3.4). Fix: implement the arm. Do *not*
add `_ => unreachable!()`.

**E0515, cannot return value referencing local variable** (`b07_tokens_borrow_local.rs`)

```text
error[E0515]: cannot return value referencing local variable `normalized`
12 |     normalized.split_whitespace().collect()
   |     ----------^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |     |
   |     returns a value referencing data owned by the current function
```

Cause: the tokens borrow a `String` that dies when the function returns. Fix: return owned
`Vec<String>`, or have the *caller* own the normalized text and pass `&str` in (the zero-copy
design, like `Sample<'a>`).

**E0373, closure may outlive the current function** (`b08_spawn_borrows_routes.rs`)

```text
error[E0373]: closure may outlive the current function, but it borrows `routes`, which is owned by the current function
21 |         handles.push(thread::spawn(|| handle(conn, &routes)));
   |                                    ^^               ------ `routes` is borrowed here
help: to force the closure to take ownership of `routes` (and any other referenced variables), use the `move` keyword
```

Cause: `thread::spawn` needs `'static`. Beware the suggested fix: adding `move` inside the loop
moves `routes` into the *first* thread and gives you E0382 on the second iteration. Real fixes:
`Arc<Vec<..>>` cloned per thread, or `thread::scope`. Even with `thread::scope`, the `conn`
variable belongs to the iterator closure, so the spawned closure still needs `move`. The trick is
to rebind `let routes = &routes;` first so `move` copies the reference, not the vector.

---

## 8. Day-by-day plan (24 days, 1.5–3 h/day)

This module has two phases. **Phase A (days 1–14)**: the method, the 17 exercises, the broken
files and the drills. **Phase B (days 15–24)**: your first two capstones from `project.md`
(capstone 1, the KV store, and capstone 4, the interpreter, because the exercises already built
their cores). The other four capstones are the **capstone season** after this module: plan one to
two weeks each, at the same 1.5–3 h/day, while continuing drills.

"Review" means spaced repetition of earlier modules' drills (blank file, timed). Drills are
`D1`–`D14` in `drills.md`; "K" items are the 30 system-design katas listed there.

| Day | Read (30–45 min) | Exercises (45–60 min) | Drills (15–30 min) | Extra / review |
|---|---|---|---|---|
| 1 | §1–2, §3.1 | ex01 ring buffer | D1 | Review: M02 + M03 drill |
| 2 | §3.2 (do the 7 steps yourself first, then read) | ex02 token bucket | D2 | D14 (design write-up) on "URL shortener" |
| 3 | §3.5–3.6 | ex03 LRU, `broken/b04` | D3; redo D1 | Review: M05 drill |
| 4 | §3.4 | ex04 trie, ex05 regex | D4, D5 | |
| 5 | §4 (sizes, hashing) | ex06 consistent hash | D6; redo D2, D3 | Review: M06 drill |
| 6 | §3.3 | ex07 RESP, `broken/b07` | D7 | |
| 7 | §3.11, §7 (E0004) | ex08 commands, `broken/b06` | redo D1 (day 7), D4, D5 | Review: M07 drill |
| 8 | §3.9 (actor vs shared) | ex09 engine, `broken/b02` | D6 (day 3), D7 (day 3) | |
| 9 | §3.7 (recursive data, Pratt) | ex10 lexer, `broken/b01` | D8 | Review: M08 drill |
| 10 | §3.7 (VM) | ex11 Pratt parser | redo D8; redo D2, D3 (day 7) | |
| 11 | §3.12 | ex12 evaluator, `broken/b05` | D12, D13 | Review: M09 drill |
| 12 | §3.7 bytecode, §4 Op layout | ex13 VM | redo D4, D5 (day 7), D8 (day 3) | |
| 13 | §3.8 | ex14 record, ex15 store | D9 | Review: M10 drill |
| 14 | §3.9 shutdown, §3.10, §4 kernel notes | ex16 pool, ex17 HTTP, `broken/b03`, `b08` | D10, D11; redo D1, D2 (day 14) | Self-check §9 |
| 15 | `project.md` capstone 1 | Capstone 1: DESIGN.md (7 steps), M1 | redo D3 (day 14), D9 (day 3) | |
| 16 | | Capstone 1: M2–M3 | redo D6, D7 (day 7) | K: bloom filter |
| 17 | | Capstone 1: M4 (compaction) | redo D10, D11 (day 3) | Review: M11 drill |
| 18 | §6 again | Capstone 1: M5 (bench, crash tests) | redo D4, D5 (day 14), D12, D13 (day 7) | |
| 19 | `project.md` capstone 4 | Capstone 4: DESIGN.md, M1 lexer | redo D8 (day 7) | K: union-find |
| 20 | | Capstone 4: M2 Pratt parser with errors | redo D9 (day 7) | Review: M12 drill |
| 21 | | Capstone 4: M3 tree-walker with functions + closures | redo D6, D7 (day 14) | |
| 22 | | Capstone 4: M4 bytecode compiler | redo D10, D11 (day 7) | Review: M13 drill |
| 23 | | Capstone 4: M5 VM + differential tests | redo D8 (day 14), D12, D13 (day 14) | |
| 24 | §9 without peeking | Capstone 4: benchmarks; write a retrospective | redo D9, D10, D11 (day 14 cycle) | Review: M14 drill |

After day 24, the capstone season (capstones 2, 3, 5, 6 in any order) uses the same daily rhythm:
15–30 minutes of drills or one K kata every day, the rest on the capstone. You own this module
when you can take any of the 30 K katas, write a 5-minute design, and implement it from a blank
file within its time box.

Run commands:

```text
cargo test -p m15-exercises ex03            # one exercise
cargo test -p m15-exercises                 # everything (fails until solved)
cargo test -p m15-solutions                 # reference: all pass
rustc --edition 2024 --crate-type lib broken/b03_receiver_moved_into_workers.rs
```

---

## 9. Self-check questions

1. Why does every incremental parser in this module return `Result<Option<(T, usize)>, E>`
   instead of `Result<T, E>`?
   <details><summary>Answer</summary>

   TCP delivers a byte stream with no message boundaries, so a buffer can hold a partial message.
   "Incomplete" is not an error (`Ok(None)`, consume nothing, read more), "garbage" is (`Err`), and
   a complete message must report how many bytes it used (`usize`) so the caller can drop exactly
   those and keep parsing pipelined messages from the rest.
   </details>

2. You need a doubly linked list for an LRU. Give two safe designs and say which you'd choose.
   <details><summary>Answer</summary>

   `Rc<RefCell<Node>>` forward links plus `Weak` back links, or an arena (`Vec<Option<Node>>`)
   linked by indices with a free list. Choose the arena: one owner so plain `&mut self` works, no
   refcount traffic, no runtime borrow panics, no leak risk, contiguous memory. Its risk (stale
   indices) is contained because indices never leave the struct.
   </details>

3. Why should `Db::execute` take `now_ms` as a parameter?
   <details><summary>Answer</summary>

   Determinism and testability. TTL and expiry logic can be tested by passing any time, with no
   sleeping and no flakiness, and the core stays free of I/O so the same type works under threads
   or tokio. The shell reads a monotonic clock once per command and passes it in.
   </details>

4. In a thread pool, what is wrong with `while let Ok(job) = rx.lock().unwrap().recv() { job() }`?
   <details><summary>Answer</summary>

   The `MutexGuard` temporary in the `while let` scrutinee lives until the end of the loop body,
   so the lock is held while the job runs and the pool executes jobs one at a time. Bind
   `let job = rx.lock().unwrap().recv();` in its own statement so the guard drops at the `;`.
   </details>

5. Compaction writes a new file then renames it. Why not rewrite the log in place?
   <details><summary>Answer</summary>

   A crash during an in-place rewrite leaves a file that is neither the old nor the new state.
   Writing a separate file, fsyncing it, then `rename`-ing it over the old one (atomic within a
   filesystem on POSIX) guarantees that after a crash you have either the complete old log or the
   complete new one. Fsyncing the directory makes the rename itself durable.
   </details>

6. In a Pratt parser, how do the binding powers make `^` right-associative?
   <details><summary>Answer</summary>

   The infix pair for `^` is `(14, 13)`: the right bp is lower than the left. When parsing the
   right operand of `2 ^ 3 ^ 2` with `min_bp = 13`, the next `^` has left bp 14 ≥ 13, so it is
   absorbed into the right operand: `2 ^ (3 ^ 2)`. For left-associative `+` (9, 10), the next `+`
   has left bp 9 < 10 and stops the recursion, giving `(a + b) + c`.
   </details>

7. Why is a bytecode VM usually faster than a tree-walker for the same language?
   <details><summary>Answer</summary>

   The tree-walker chases a heap pointer per node (cache misses) and makes a recursive call plus a
   `match` per node. The VM runs a tight loop over a contiguous `Vec<Op>` (16 B per op here),
   resolves variable names to slots at compile time, and keeps values on a reusable `Vec` stack.
   Fewer cache misses, fewer branches, no allocation in the loop.
   </details>

8. When would you choose an actor (one thread owns the state) over `Arc<Mutex<State>>`?
   <details><summary>Answer</summary>

   When operations are complex or must be totally ordered, when the state must push events to
   other clients (pub/sub), or when lock scope is hard to reason about. Accept the costs: a channel
   round trip per operation and throughput capped at one core. Choose the mutex for short,
   independent operations with low contention.
   </details>

9. With `hash(key) % N`, what fraction of keys move when N goes from 4 to 5? With a consistent
   hash ring?
   <details><summary>Answer</summary>

   With modulo, a key stays only if `h % 4 == h % 5`, which holds for 4 of every 20 residues
   (h mod 20 in 0..4), so about 80% of keys move. With a consistent hash ring (with enough virtual
   nodes for balance), only the keys that now belong to the new node move: about 1/5 = 20%.
   </details>

10. Your HTTP server must shut down gracefully. List the steps and the Rust mechanism for each.
    <details><summary>Answer</summary>

    (1) Stop accepting: set an `AtomicBool` (Release) and wake the blocking `accept` with a
    self-connection (or use a non-blocking listener). (2) Let in-flight requests finish: drop the
    pool's `Sender` so workers drain the queue and their `recv()` then returns `Err`. (3) Join
    every worker's `JoinHandle`. (4) Close keep-alive connections at the next request boundary by
    checking the flag. (5) Flush logs and exit. In tokio: `select!` on a shutdown signal plus a
    `broadcast` channel or `CancellationToken`, then await the tasks.
    </details>

11. A user's `calc` program computes `9223372036854775807 + 1`. What should your interpreter do,
    and what would plain `+` do?
    <details><summary>Answer</summary>

    Return `EvalError::Overflow` using `checked_add`. Plain `+` panics in debug builds (overflow
    checks on) and silently wraps to `i64::MIN` in release builds. Both are wrong for an
    interpreter, because user input must never crash or silently corrupt the host.
    </details>

12. Why is `tokio::spawn(async move { .. guard = db.lock().unwrap(); x.await; .. })` a compile
    error with a `std::sync::Mutex`, and what's the fix?
    <details><summary>Answer</summary>

    `std::sync::MutexGuard` is `!Send`. If it is alive across an `.await`, it is stored in the
    future's state, so the future is `!Send` and `tokio::spawn` (which requires `Send`) rejects it.
    Holding a blocking lock across a suspension point could also deadlock the runtime. Fix: scope
    the guard in a block that ends before the `.await`, or use an actor or `tokio::sync::Mutex` if
    you truly must hold it across awaits.
    </details>

---

## 10. Further reading

- *The Rust Programming Language*, final chapter project "Building a Multithreaded Web Server"
  (thread pool and graceful shutdown; compare with ex16).
- Tokio tutorial (tokio.rs/tokio/tutorial), which builds `mini-redis`; the `tokio-rs/mini-redis`
  repository is an excellent reference for capstone 3.
- Redis serialization protocol specification (redis.io/docs, "RESP protocol spec").
- RFC 9112, *HTTP/1.1* (message syntax, framing, persistence), and RFC 9110 (*HTTP Semantics*).
- Justin Sheehy and David Smith, *Bitcask: A Log-Structured Hash Table for Fast Key/Value Data*
  (Basho, 2010). Six pages; read it before capstone 1.
- PingCAP *talent-plan*, "Practical Networked Applications in Rust" (builds a Bitcask-style KV
  store in Rust, step by step).
- Robert Nystrom, *Crafting Interpreters* (free online): tree-walker then bytecode VM, exactly
  capstone 4's arc.
- Aleksey Kladov (matklad), "Simple but Powerful Pratt Parsing" (blog post, 2020).
- Martin Kleppmann, *Designing Data-Intensive Applications* (chapter 3, storage and retrieval: log
  structured storage, hash indexes, compaction).
- Alex Petrov, *Database Internals*.
- Andrew Gallant (BurntSushi), "ripgrep is faster than {grep, ag, git grep, ucg, pt, sift}" (blog
  post, 2016), and the ripgrep source code.
- Russ Cox, "Regular Expression Matching Can Be Simple And Fast" (why backtracking, as in ex05, can
  be exponential, and Thompson NFAs aren't).
- Karger et al., "Consistent Hashing and Random Trees" (STOC 1997).
- Catherine West, RustConf 2018 closing keynote "Using Rust for Game Development" (why ECS fits
  Rust's ownership model).
- Mara Bos, *Rust Atomics and Locks*; Jon Gjengset, *Rust for Rustaceans* and the *Crust of Rust*
  videos (e.g. on channels).
