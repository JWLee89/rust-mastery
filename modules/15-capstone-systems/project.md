# Module 15 project: six capstones

These are the projects that turn "I know Rust" into "I can build systems in Rust". Each one is a
real, recognizable system, specified the way a senior engineer would hand it to you: requirements,
a suggested architecture (which you may reject, with reasons), milestones that each end in
something runnable and tested, acceptance tests, stretch goals, and the Rust-specific design
decisions you must make and write down.

**Order.** Do capstone 1 (KV store) and capstone 4 (interpreter) during the module (README day
plan, days 15–24): exercises ex14–ex15 and ex10–ex13 already built their cores. Then do 2, 3, 5
and 6 in any order during the capstone season (one to two weeks each at 1.5–3 h/day).

**Rules for every capstone.**

1. **Write `DESIGN.md` first**, following README §3.1 (the seven steps), at most two pages. Revisit
   it at each milestone and record what changed and why. This document is half the value.
2. **Pure core, thin shell** (README §2.1). The core must be testable without sockets, threads,
   or the real clock.
3. **Std-only for the core.** Crates are allowed in the shell where noted (`tokio` for 3b; `clap`
   for CLIs if you want). Do *not* use a crate that implements the thing you are building (no
   `regex` in capstone 5's matcher, no `nom` for parsers, no `sled` for the store).
4. **Quality bar**: `cargo clippy --all-targets -- -D warnings -W clippy::pedantic` clean (allow
   individual pedantic lints with a written reason), `cargo test` green, no `unwrap()` on
   external input, every `unsafe` (ideally none) has a `// SAFETY:` comment.
5. **Measure.** Each capstone has a performance milestone. Record numbers in `DESIGN.md` against
   your step-7 budget, with the command used.
6. **Retrospective.** After the last milestone, write half a page: what you would design
   differently, which compiler errors you hit most, what you would test next.

Suggested layout for each capstone (a Cargo workspace or a single crate with a lib and a bin):

```text
capstone-N/
  DESIGN.md
  Cargo.toml
  src/
    lib.rs        # pub mod declarations, crate docs
    <core modules>  # pure: no I/O
    <shell module>  # sockets/files/threads
    main.rs       # arg parsing, wiring, exit codes
  tests/          # integration tests (real files, real sockets on port 0)
  benches/        # or a `--bench` mode in main.rs
```

---

## Capstone 1 — `bitkv`: a persistent key-value store (Bitcask-style)

### Requirements

- Library API: `KvStore::open(dir) -> Result<KvStore>`, `set(key: &[u8], value: &[u8])`,
  `get(key) -> Result<Option<Vec<u8>>>`, `remove(key) -> Result<bool>`, `compact()`, `sync()`,
  plus `stats() -> Stats` (live keys, file bytes, dead bytes).
- CLI: `bitkv --dir D set K V`, `get K` (prints the value or exits with code 1 if missing), `rm K`,
  `compact`, `stats`, `bench`.
- **Durability**: after `sync()` returns, data survives a crash or power loss. Default mode syncs
  every write. A `SyncPolicy::{Always, EveryMillis(u64), Never}` option trades safety for speed.
- **Crash safety**: a crash at *any* instant leaves a store that opens successfully and contains
  a prefix of the acknowledged writes (a torn last record is discarded, never misread).
- Keys up to 64 KiB, values up to 64 MiB (reject larger with an error).
- **Compaction**: rewrites live data only, never blocks readers for longer than the final file
  swap, and is crash-safe at every step.
- **Single process**: a second process opening the same directory must fail cleanly (lock file).

### Suggested architecture

```text
             ┌───────────── KvStore (owns everything) ─────────────────────┐
  set/get ──►│ index: HashMap<Vec<u8>, ValuePos{file_id, offset, len}>     │
             │ active: Writer  (append-only data file N, BufWriter + fsync)│
             │ readers: HashMap<FileId, File>   (immutable older files)    │
             │ dead_bytes, policy, lock: LockFile                          │
             └─────────────────────────────────────────────────────────────┘
  disk:  dir/LOCK   dir/000001.data  dir/000002.data  dir/000003.data(active)
         record = [crc32][key_len][val_len][key][value]   (ex14 format)
         optional: dir/000002.hint = [key_len][key][file_id][offset][len] per live key
```

Start with one file (ex15), then move to **multiple segment files**: roll the active file at a
size limit (e.g. 64 MiB). Compaction merges immutable segments into new ones, so it never touches
the active file and writers keep going.

### Milestones

1. **Record format and single-file store.** Port ex14/ex15 into the crate with the full API and
   the CLI. Tests: set/get/remove/overwrite, reopen, torn tail at *every* byte offset of the last
   record (truncate and reopen in a loop).
2. **Segments.** Roll the active file at a configurable size; reads go to the right segment by
   `file_id`. Tests: many keys across 5+ segments with a tiny segment size, reopen.
3. **Compaction.** Merge immutable segments into new segments holding only live records, write
   them under temporary names, fsync, rename, update the index, then delete the old files. Tests:
   dead bytes drop to ~0, all values intact, crash injection (see acceptance tests).
4. **Hint files and the sync policy.** Write a hint file beside each compacted segment so startup
   reads hints instead of whole data files. Implement `SyncPolicy`. Tests: startup with hints
   equals startup without; `EveryMillis` loses at most that window in a simulated crash.
5. **Lock and performance.** Lock file with clean error on double open. `bitkv bench` writes 1M
   random 16 B keys / 100 B values, then reads them all randomly. Record throughput for each sync
   policy, and startup time with and without hints.

### Acceptance tests

- `set a 1; set a 2; rm a; set b 3` then reopen: `get a` = missing, `get b` = `3`.
- **Crash matrix**: for each step of compaction (after writing the temp file, after fsync, after
  rename, before deleting old files), simulate a crash by returning early through a test-only
  hook, reopen, and check every key from a model `HashMap` you maintained in the test.
- **Torn tail**: append random bytes (0–40 bytes) to the active file 100 times; every reopen
  succeeds and contains exactly the acknowledged data.
- **Model-based test**: 10,000 random operations (set/remove/compact/reopen) applied both to the
  store and to a `HashMap`; they agree after every operation. Use a seeded PRNG you write yourself
  (xorshift is fine) so failures are reproducible.
- Second `open` on the same directory returns an error mentioning the lock.
- `bench` numbers recorded in `DESIGN.md` with `SyncPolicy::Never` should reach hundreds of
  thousands of writes/s; with `Always` they are bounded by fsync latency. Explain the difference.

### Stretch goals

- Concurrent readers: `KvStore` split into a `Writer` (one, `&mut`) and cloneable `Reader`s that
  share an `Arc` index (`RwLock`, or an epoch-swapped `Arc<HashMap>`) and use positioned reads
  (`std::os::unix::fs::FileExt::read_at`), so readers never contend on a seek position.
- Background compaction on its own thread, with the index swap as the only critical section.
- A network shell: serve the store over the RESP protocol (reuse capstone 3's codec).
- Range scans: swap the index for a `BTreeMap` and discuss the memory trade-off, or read up on LSM
  trees as the next design.

### Rust-specific design decisions to make (write them in DESIGN.md)

- **Key type in the index**: `Vec<u8>` (simple, one allocation per key) vs `Box<[u8]>` (8 bytes
  smaller per key: no capacity field) vs an arena of key bytes with offsets. Measure memory for
  1M keys with each.
- **`get(&self)` vs `get(&mut self)`**: reading needs a seek on a shared `File`. Either `&mut
  self`, interior mutability (`Mutex<File>` / `RefCell`), or `read_at` (no seek state). This
  choice decides whether readers can be concurrent.
- **Error type**: a `KvError` enum (`Io(io::Error)`, `Corrupt { file, offset }`, `KeyTooLarge`,
  `Locked`) with `From<io::Error>`. Where do you distinguish "corrupt in the middle" (fatal) from
  "torn tail" (recoverable)?
- **Buffering**: `BufWriter<File>` reduces syscalls, but `flush` + `sync_all` must happen in the
  right order. Where exactly does an acknowledged write become durable for each policy?
- **Test hooks for crash injection**: a `#[cfg(test)]` field holding a `fn(Step) -> bool`, a
  feature flag, or a trait object for the filesystem. Pick the least invasive one.
- **Lock file**: `create_new(true)` gives exclusive *creation*, but a crashed process leaves the
  file behind. Decide: PID in the file plus a staleness check, or OS advisory locks with
  `File::try_lock` (stable since Rust 1.89), which the OS releases automatically when the process dies.

---

## Capstone 2 — `minihttpd`: a multithreaded HTTP/1.1 server from `TcpListener`

### Requirements

- Built only on `std::net::TcpListener` / `TcpStream`, no HTTP crates.
- Parses HTTP/1.1 requests incrementally (ex17): request line, headers, `Content-Length` bodies.
  Responds `400` to malformed requests, `413` to bodies over the limit, `431` to oversized
  headers, `501` to `Transfer-Encoding: chunked` *requests* (unless you do the stretch goal).
- **Routing**: `router.get("/users/:id", handler)`, `post`, path parameters, `404` for unknown
  paths, `405` with an `Allow` header for a known path with the wrong method.
- **Handlers**: `Fn(&Request, &Params) -> Response + Send + Sync + 'static`.
- **Static files** under a root directory with correct `Content-Type` for common extensions,
  `..` traversal rejected (`403`), `HEAD` supported.
- **Keep-alive**: HTTP/1.1 connections persist by default and serve pipelined requests in order;
  `Connection: close` honored; idle connections closed after a timeout (`set_read_timeout`).
- **Thread pool** of fixed size (ex16); a bounded queue so that excess connections get a fast
  `503` instead of unbounded memory growth.
- **Graceful shutdown** on Ctrl-C or on a `/admin/shutdown` request in test mode: stop accepting,
  finish in-flight requests, close idle keep-alive connections, join all workers, exit 0.
- Access log line per request: method, path, status, bytes, duration in microseconds.

### Suggested architecture

```text
  main ─► Server::bind(addr, Config) ─► accept loop (own thread)
                                           │ TcpStream
                                           ▼
                                 ThreadPool (N workers, bounded queue) ──full──► 503 + close
                                           │ job = handle_connection(stream, Arc<App>)
                                           ▼
             ┌──────────────── per connection, in a worker ────────────────┐
             │ loop { read into buf; while let Some((req, n)) = parse(buf) │
             │          { resp = app.router.dispatch(&req); write resp;    │
             │            if !keep_alive || shutting_down { return } } }   │
             └─────────────────────────────────────────────────────────────┘
  Arc<App> { router: Router, static_root: PathBuf, shutdown: AtomicBool, config }
```

Note the classic trade-off: with keep-alive, one connection occupies one worker for its lifetime
(thread-per-connection in disguise). Make the pool size, idle timeout and queue bound
configurable, and discuss the trade-off in `DESIGN.md`. It is the motivation for async
(capstone 3b).

### Milestones

1. **Hello, socket.** Single-threaded accept loop, ex17 parser, fixed `200 OK` response,
   `Connection: close`. Test with `curl -v` and an integration test that binds port 0.
2. **Router.** Exact paths, then `:param` segments, `404`/`405`. Unit-test the router alone
   (no sockets): a table of `(method, path) -> expected handler/params`.
3. **Thread pool + keep-alive.** Use your pool, add keep-alive and pipelining, read timeouts.
   Test: one connection sends three pipelined requests in one `write`, receives three responses in
   order.
4. **Static files and limits.** `Content-Type`, `HEAD`, traversal protection, `413`/`431`/`503`.
   Fuzz-ish test: feed 10,000 random byte strings to the parser; none may panic.
5. **Graceful shutdown + load test.** Shutdown semantics as specified. Load test with `wrk`, `oha`
   or a load generator you write (threads + keep-alive connections); record requests/s and p99
   latency for pool sizes 1, 4, 16, 64, with and without keep-alive.

### Acceptance tests

- `curl -i http://127.0.0.1:PORT/users/42` → `200`, body contains `42`, correct `Content-Length`.
- `curl -X DELETE /users/42` when only `GET` is routed → `405` with `Allow: GET`.
- `GET /../../etc/passwd` and percent-encoded variants (`/%2e%2e/`) → `403` or `404`, never the file.
- A request whose header section is 9 KiB → `431` and the connection is closed.
- 1,000 sequential requests over one keep-alive connection all succeed; a second connection works
  concurrently.
- With a pool of 2 and a handler that sleeps 200 ms, 4 concurrent requests take ≈ 400 ms total
  (proves both parallelism and queueing).
- Start shutdown while 3 slow requests are in flight: all 3 complete with `200`, new connections
  are refused, the process exits within `slowest request + 100 ms`.
- A handler that panics returns `500` for that request; the worker survives and serves the next
  request.

### Stretch goals

- Chunked transfer encoding (decode request bodies, stream responses).
- Middleware: `fn(Request, Next) -> Response` chains for logging, timing, auth headers.
- Non-blocking I/O with `mio`, or an epoll/kqueue loop written yourself with `libc` (unsafe; a
  preview of what tokio does underneath).
- `sendfile`-style zero-copy for static files (platform-specific), `ETag` / `If-None-Match`.
- HTTP/1.0 compatibility and `Expect: 100-continue`.

### Rust-specific design decisions to make

- **Handler representation**: `Box<dyn Fn(..) + Send + Sync>` (heterogeneous routes) vs generics
  (one type per router: impossible with many different closures). Why must it be `Sync`? (Many
  workers call the same handler through `&`.) See `broken/b05` for the dyn-compatibility trap.
- **Sharing the app**: `Arc<App>` cloned into each job vs `&'static App` via `Box::leak` (fine for
  a process-lifetime server; argue it).
- **Request body ownership**: `Vec<u8>` copied out of the read buffer vs `Request<'buf>` borrowing
  it. The borrow version saves allocations but ties the request's lifetime to the buffer and blocks
  reading the next pipelined request while a handler holds it. Pick one and justify.
- **Panic strategy**: `catch_unwind` per request (requires `UnwindSafe` reasoning) vs letting the
  worker die and respawning it. What happens to a poisoned `Mutex` in your app state?
- **Shutdown signalling**: `AtomicBool` + self-connect (README §3.9) vs a non-blocking listener.
  How do keep-alive connections blocked in `read` learn about shutdown? (Read timeout plus
  checking the flag between requests.)
- **Ctrl-C without crates**: std has no signal API. Options: the `ctrlc` crate (allowed in the
  shell), or a `/admin/shutdown` route. Decide and document.

---

## Capstone 3 — `redlite`: a Redis-compatible server, threaded then async

### Requirements

- Speaks **RESP2** (ex07) so real clients work: `redis-cli -p 6380`, any Redis client library,
  and `redis-benchmark -p 6380 -t set,get`.
- Commands: `PING`, `ECHO`, `GET`, `SET` (with `EX`/`PX`/`NX`/`XX`), `DEL`, `EXISTS`, `EXPIRE`,
  `TTL`, `INCR`, `SUBSCRIBE`, `UNSUBSCRIBE`, `PUBLISH`, plus `COMMAND` / `CLIENT SETNAME` stubs
  that `redis-cli` sends (reply `+OK` or an empty array). Exact Redis semantics and error messages
  (ex08, ex09 encode them).
- **Expiry**: lazy (on access) *and* active: a periodic sweep samples keys with TTLs and deletes
  expired ones, so memory is reclaimed for keys never read again.
- **Pub/sub**: a subscribed connection only accepts `SUBSCRIBE`/`UNSUBSCRIBE`/`PING`; published
  messages are pushed to subscribers immediately, even while they are idle.
- **Pipelining**: clients may send many commands in one write; replies come back in order.
- **Two shells over one core**: (3a) `std::thread` per connection (or a pool), (3b) `tokio`.
  The `Db` core (ex09) is shared, unchanged, by both binaries.
- Graceful shutdown on Ctrl-C (tokio: `tokio::signal::ctrl_c`).

### Suggested architecture

```text
                       ┌───────────────── core (no I/O) ───────────────────┐
                       │ Decoder (ex07)  Command::from_frame (ex08)        │
                       │ Db::execute(client, cmd, now) -> Frame (ex09)     │
                       │ Db::take_messages(client) -> Vec<Frame>  (pubsub) │
                       └───────────────────────────────────────────────────┘
  3a threaded:  accept ─► thread per conn ─► Arc<Mutex<Db>>
                pub/sub push: a per-client mpsc::Sender<Frame> registered at SUBSCRIBE;
                each subscriber connection has a writer thread draining its receiver.

  3b tokio:     accept ─► task per conn ─► either Arc<std::Mutex<Db>> (short critical sections)
                                              or a Db actor task + mpsc + oneshot replies
                pub/sub push: per-client tokio::mpsc; the connection task select!s on
                socket reads and its message receiver.
                expiry sweeper: a task with tokio::time::interval.
```

### Milestones

1. **Core integration.** Bring ex07–ex09 into the crate. Add active expiry (`purge_expired`
   sampling) and the `redis-cli` handshake stubs. All core tests pass without a socket.
2. **3a: threaded server.** Thread per connection, `Arc<Mutex<Db>>`, pipelining via the read loop
   from README §3.3. Works with `redis-cli`.
3. **3a: pub/sub push.** Subscriber connections receive messages while idle (writer thread or a
   shared `TcpStream::try_clone`). Test: two `redis-cli` sessions, one `SUBSCRIBE news`, the other
   `PUBLISH news hi`.
4. **3b: tokio server.** Same features, tasks instead of threads, `select!` for pub/sub and
   shutdown. Keep the lock out of `.await` scope (clippy `await_holding_lock`).
5. **Benchmark both.** `redis-benchmark -p 6380 -t set,get -n 200000 -c 50` (and `-P 16` for
   pipelining) against 3a, 3b, and real Redis if installed. Then 2,000 idle connections plus the
   benchmark: compare memory and throughput of 3a vs 3b. Record and explain.

### Acceptance tests

- `redis-cli SET k v EX 1` → `OK`; `GET k` → `"v"`; after 1.1 s → `(nil)`; `TTL k` → `-2`.
- `SET k v NX` twice → `OK`, then `(nil)`. `INCR` on `"abc"` → the exact Redis error text.
- One `write` containing `PING\r\n`-style inline commands *or* 100 RESP `SET` commands receives
  100 replies in order.
- Pub/sub: a subscriber gets `["message", "news", "hi"]` within 10 ms of the publish while having
  sent nothing; `PUBLISH` returns the number of receivers; disconnecting a subscriber removes it
  (`PUBLISH` count drops).
- 100,000 keys set with `PX 50` and never read are reclaimed by the active sweep within a few
  seconds (`DBSIZE` if you implement it, or an internal stat).
- A client sending garbage (`*abc\r\n`) gets an `-ERR Protocol error` and is disconnected; other
  clients are unaffected.
- Both binaries pass the same integration test suite (parameterize the tests by server launcher).

### Stretch goals

- `RESP3` (`HELLO 3`), `MULTI`/`EXEC` transactions, `KEYS` glob matching, lists and hashes.
- Persistence: an append-only file (AOF) of write commands replayed at startup. Your capstone 1
  log works.
- Sharded `Db` (N mutexes by key hash) and a comparison with the actor design under 64 clients.
- Replication: a `REPLICAOF` that streams write commands to a follower.

### Rust-specific design decisions to make

- **Core ownership**: `Arc<Mutex<Db>>` vs an actor (README §3.9). Pub/sub pushes to *other*
  connections: which design makes that simpler, and why?
- **`std::sync::Mutex` vs `tokio::sync::Mutex`** in 3b: std is faster if the guard never crosses
  an `.await`. Prove it structurally with block scoping.
- **Byte strings**: `Vec<u8>` everywhere (Redis keys are binary-safe, not UTF-8), vs `bytes::Bytes`
  (cheap clone of a shared buffer: useful when one published message goes to 1,000 subscribers).
- **Backpressure**: a slow subscriber. Bounded channel and drop the client (what Redis does with
  `client-output-buffer-limit`) vs unbounded growth. Choose and test.
- **Time**: pass `now_ms` from the shell (`Instant` captured at startup), keeping the core pure.
- **Code sharing between 3a and 3b**: a library crate with the core and two binaries in one
  workspace. The core must not depend on tokio.

---

## Capstone 4 — `calc` → `lox`-like language: lexer → Pratt parser → tree-walker → bytecode VM

### Requirements

Grow the `calc` language from ex10–ex13 into a small, real scripting language:

- Values: integers (i64, checked), floats (f64), booleans, strings (immutable, shared), `nil`,
  functions (closures), and lists.
- Statements and expressions: `let`, assignment, blocks with lexical scope, `if`/`else`,
  `while`, `fn name(params) { .. }`, `return`, closures capturing variables, `print`, lists with
  indexing `xs[i]`, and a few built-ins (`len`, `push`, `str`, `clock` returning a
  *deterministic* injected time in tests).
- Error reporting with **line:column** and a caret under the offending token, for lex, parse and
  runtime errors. The parser recovers at statement boundaries and reports *several* syntax
  errors in one run.
- Two back ends with identical observable behavior: a **tree-walking interpreter** and a
  **bytecode compiler + stack VM**.
- A REPL (`calc` with no args) and a file runner (`calc file.calc`), exit codes 65 for syntax
  errors and 70 for runtime errors (the sysexits convention used by *Crafting Interpreters*).

### Suggested architecture

```text
  source ─► lexer ─► Vec<Token{kind, span}> ─► Pratt parser ─► AST (Box/arena)
                                                                   │
                     ┌─────────────────────────────────────────────┤
                     ▼                                             ▼
            resolver ─► tree-walker              compiler ─► Chunk{code, consts, lines} ─► VM
  shared: Span{start, end} → line:col rendering; Value enum; error types with spans
  tree-walker environments: Rc<RefCell<Env>> chain   (closures need shared, mutable scopes)
  VM: Vec<Value> stack, CallFrame{closure, ip, base}, upvalues for captured variables
```

### Milestones

1. **Lexer with spans and good errors.** Extend ex10: floats, strings with escapes, keywords,
   comments, `Span` on every token. Golden tests: source → token dump.
2. **Pratt parser for the full grammar.** Statements, functions, calls (`f(x)` is a postfix
   operator with the highest binding power), indexing, error recovery (synchronize at `;` or a
   keyword). Golden tests: source → S-expression dump (ex11's `Display` approach) and source →
   error list.
3. **Tree-walking interpreter with closures.** Environments as `Rc<RefCell<Env>>` chains; a
   resolver pass that computes the scope depth of each variable use. Test the classic closure
   counter (`fn make() { let n = 0; fn inc() { n = n + 1; return n; } return inc; }`).
4. **Bytecode compiler and VM.** Constants table, jumps with back-patching (ex13), call frames,
   then closures with upvalues (open upvalues point into the stack, closed ones move to the heap).
5. **Differential testing and performance.** A corpus of 50+ programs run through both back ends,
   comparing output and errors. Benchmarks: `fib(30)` recursive, a loop summing to 10⁷, string
   building. Profile the VM with `samply` and make one optimization that measurably helps
   (e.g. superinstructions, avoiding clones of `Value::Str`, caching globals in slots).

### Acceptance tests

- `print 1 + 2 * 3;` → `7`; `print -2 ^ 2;` → `-4` (if you keep `^`); `print "a" + "b";` → `ab`.
- `print 9223372036854775807 + 1;` → runtime error `integer overflow` at `1:31` (whatever the
  exact column of the `+` is in your format), exit code 70. Never a panic, never a wrap.
- Parse errors: a file with three independent syntax errors reports all three with positions,
  exit code 65.
- Closures: the counter test prints `1 2 3`; two counters from two `make()` calls are independent.
- Recursion: `fib(25)` prints `75025` on both back ends; the VM is at least 3x faster than the
  tree-walker on `fib(30)`. Record your numbers.
- Stack overflow in user code (infinite recursion) is a clean runtime error (`stack overflow` at a
  depth limit you choose), not a crash of the host.
- The differential corpus passes: identical stdout and identical error messages on both back ends.

### Stretch goals

- A mark-and-sweep garbage collector for the VM's heap objects (strings, closures, lists) instead
  of `Rc`, with a stress mode that collects on every allocation. This is the single best
  exercise for Module 11 (unsafe, raw pointers) if you choose an unsafe design.
- NaN-boxing `Value` into 8 bytes (measure the speedup; check with Miri).
- Classes and methods, or pattern matching, or a module system.
- Constant folding and dead-code elimination in the compiler.
- A Wasm back end, or a JIT for arithmetic loops (very stretch).

### Rust-specific design decisions to make

- **AST storage**: `Box<Expr>` trees (simple) vs an arena (`Vec<Expr>` + `ExprId(u32)`): smaller
  nodes, cheap IDs for the resolver's side tables (`HashMap<ExprId, Depth>`), better locality.
- **Environments in the tree-walker**: `Rc<RefCell<Env>>` is the honest model for closures
  capturing mutable variables (shared, mutated, outlives the frame). What does a reference cycle
  (a closure stored in the environment it captures) do to `Rc`? (Leaks; acceptable for this
  project, or solved by the GC stretch goal. Write it down.)
- **Strings**: `Rc<str>` (cheap clone, immutable) vs `String` (clone = allocation). Interning?
- **`Value` size**: keep it at 16 bytes (`size_of` test). Box large variants (`clippy::large_enum_variant`).
- **Error type and spans**: one `Diagnostic { span, message, kind }` used by all phases, rendered
  once. `From` conversions for `?` across phases.
- **VM dispatch**: one `match` over an enum `Op` (safe, fast enough) vs bytes plus decoding (denser).
  Measure before choosing.
- **Recursion limits**: the parser and the tree-walker recurse on the *host* stack. Deep input
  (`((((...))))` 100k deep) must be an error, not a stack overflow. Add a depth counter.

---

## Capstone 5 — `rgrep`: a parallel recursive file searcher (ripgrep-like)

### Requirements

- `rgrep [OPTIONS] PATTERN [PATH...]` searches files recursively (default: current directory) and
  prints `path:line:content` for matching lines, with the match highlighted when stdout is a
  terminal (`std::io::IsTerminal`).
- Options: `-i` (case-insensitive), `-F` (fixed string), `-w` (whole word), `-v` (invert), `-c`
  (count per file), `-l` (file names only), `-n` (line numbers, default on), `-C N`/`-A N`/`-B N`
  (context lines), `-j N` (threads, default = available parallelism), `--hidden`, `-g GLOB`
  (include/exclude by glob), `--max-filesize`.
- Pattern language: your own regex engine. At least ex05's syntax plus character classes
  (`[a-z]`, `[^0-9]`), `\d \w \s`, alternation `a|b` and groups `( )` for alternation. **Linear
  time** in the input (Thompson NFA or a lazily built DFA): no exponential blow-up.
- Respects `.gitignore` files (a reasonable subset: blank lines, comments, `*`, `**`, trailing
  `/` for directories, leading `/` anchoring, `!` negation).
- Skips binary files (a NUL byte in the first 8 KiB) and does not follow symlinks by default.
- Output from different files never interleaves within a file's block. Exit code: 0 if any match,
  1 if none, 2 on error (grep convention). Errors on unreadable files go to stderr and do not stop
  the search.

### Suggested architecture

```text
  main ─► Args ─► Matcher (compiled once; Sync; shared by &)
                  Walker: directory traversal with ignore rules
                  (parallel: shared work queue of directories)
                        │
                        ├─► worker 1 ─┐
                        ├─► worker 2 ─┼─► results channel ─► printer thread
                        └─► worker N ─┘                      (owns the stdout lock;
                                                              one buffered block per file)
  per worker: reusable read buffer Vec<u8>; search bytes, not Strings;
              split lines lazily around matches
```

### Milestones

1. **Single-threaded MVP.** Walk with `std::fs::read_dir` recursively, fixed-string search
   (`-F`) on byte slices, `path:line:content` output, binary skip, exit codes. Integration tests
   build a temp directory tree.
2. **Regex engine.** Parse the pattern into an AST, compile to an NFA, simulate with a set of
   states (Thompson) for linear time. Unit tests including the pathological `(a*)*b` on 30 `a`s
   (must be instant). Add `-i`, `-w`, `-v`.
3. **Parallelism.** N worker threads pulling files (or directories) from a shared queue, results
   to a printer thread through a channel; output grouped per file. Then make directory walking
   itself parallel. Benchmark against milestone 1.
4. **Ignore rules and context.** `.gitignore` subset with tests for each rule, `-g`, `--hidden`,
   context lines `-A/-B/-C` with `--` separators between non-adjacent groups.
5. **Performance.** Benchmark on a large tree (e.g. a checkout of the Rust compiler repository
   or the Linux kernel) with `hyperfine`, against `grep -r` and `rg` if installed. Profile with
   `samply`. Implement at least two optimizations, e.g. a literal prefilter (find a required
   literal with a fast substring search before running the NFA), `memchr`-style line splitting
   only around matches, avoiding per-line allocation, or a lazy DFA cache.

### Acceptance tests

- In a fixture tree, `rgrep foo` output equals a golden file (sorted, since parallel order varies
  across files).
- `rgrep -c foo` counts match `grep -rc foo` on the fixture (excluding ignored files).
- `.gitignore` containing `target/` and `*.log` excludes them; `!keep.log` re-includes one.
- A 1 GiB file of `a`s searched for `(a|aa)*b` finishes in time linear in the size (seconds, not
  forever). Write it as an ignored-by-default (`#[ignore]`) test and run it explicitly.
- A file with a NUL byte is reported as `binary file matches` (or skipped) and does not print garbage.
- `-j 1` and `-j 8` produce the same set of lines; `-j 8` is measurably faster on a large tree.
- Unreadable file (permissions) → message on stderr, search continues, exit code 2 only if there
  were no matches (document your exact rule).

### Stretch goals

- Memory-mapped files for large inputs (`memmap2` crate, or unsafe `mmap` via `libc` as a Module
  11 exercise) and a comparison with buffered reads.
- SIMD-accelerated substring search (`std::arch` intrinsics or portable SIMD on nightly) for the
  literal prefilter.
- `--json` output, `--replace`, multiline mode, Unicode-aware case folding.
- A lazy DFA with a bounded state cache, falling back to the NFA when the cache thrashes.

### Rust-specific design decisions to make

- **Bytes vs `str`**: files are not guaranteed UTF-8. Search `&[u8]` and decode only for output
  (lossily). How does that interact with `-i` and `\w`?
- **Sharing the matcher**: compiled once, shared by `&Matcher` across `thread::scope` workers
  (no `Arc` needed) or by `Arc` with `'static` threads. A lazy DFA with a mutable cache is *not*
  freely shareable: per-thread caches, or a `Mutex`?
- **Work distribution**: one channel of paths (simple; the walker becomes the bottleneck) vs a
  shared deque of directories that workers both consume and produce into (needs termination
  detection: count of outstanding work items with an atomic, or a `Condvar`).
- **Output**: `stdout().lock()` once in the printer thread plus a `BufWriter`; each worker sends
  a complete `Vec<u8>` block per file. Why does this both prevent interleaving and improve speed?
- **Errors**: per-file errors are values sent to the printer (counted, printed to stderr), not
  `?` that aborts the whole program. Only argument errors are fatal.
- **Regex representation**: NFA states in a `Vec<State>` with `usize` transitions (arena again),
  sparse sets for the current/next state lists.

---

## Capstone 6 — choose one: (A) ECS game loop or (B) in-memory SQL query engine

### 6A — `tinyecs`: an entity-component-system with a fixed-timestep game loop

#### Requirements

- `World` with `spawn() -> Entity`, `despawn(e)`, `insert<C: Component>(e, c)`, `remove<C>(e)`,
  `get<C>(e) -> Option<&C>`, `get_mut<C>`. `Entity` is a **generational index** (index +
  generation) so stale handles are detected, never aliased to a new entity.
- Queries: iterate all entities having a set of components, e.g. `query::<(&mut Position,
  &Velocity)>()`, at least for 1, 2 and 3 component tuples (a macro may generate the impls:
  Module 12).
- Systems: plain functions `fn(&mut World, dt: f64)` registered in a `Schedule` and run in order
  each tick. Resources: singleton values (`Time`, `Input`, `Rng`) stored by type.
- Events: a double-buffered event queue per event type (written this tick, readable next tick).
- Game loop: fixed timestep simulation (`dt = 1/60 s`) with an accumulator, decoupled from
  rendering; deterministic given the same seed and the same input log.
- A demo: a terminal "boids" or "asteroids" simulation rendered as ASCII at ~30 FPS with 1,000+
  entities, plus a headless mode for tests and benchmarks.

#### Suggested architecture

```text
  World
    entities: Vec<EntityMeta{generation, alive}>, free: Vec<u32>
    components: HashMap<TypeId, Box<dyn AnyStorage>>   // one storage per component type
       Storage<C> = sparse set: sparse: Vec<Option<u32>> (entity index → dense slot)
                                dense: Vec<C>, dense_entities: Vec<Entity>
    resources: HashMap<TypeId, Box<dyn Any>>
  Schedule: Vec<fn(&mut World, f64)>
  loop: accumulate real time;
        while acc >= dt { schedule.run(&mut world, dt); acc -= dt }
        render(&world)
```

#### Milestones

1. Generational entity allocator with tests for stale-handle detection.
2. Typed component storage (sparse sets), `insert/get/remove`, type-erased via `Any`.
3. Queries over 1–3 components (iterate the smallest storage, look up the others), including
   mutable access to one component while reading others. This is the borrow-checker boss fight.
4. Resources, events, schedule, fixed-timestep loop, deterministic headless runs.
5. Demo plus benchmark: 100k entities with `Position`+`Velocity`, ticks/s; compare against a
   naive `Vec<GameObject { Option<Position>, Option<Velocity>, .. }>` design.

#### Acceptance tests

- Despawning an entity and spawning a new one reusing its index: the old handle's `get` returns
  `None`.
- Query `(&mut Position, &Velocity)` visits exactly the entities that have both, once each.
- Two headless runs with the same seed and input log produce bit-identical world snapshots after
  10,000 ticks.
- The fixed-timestep loop runs exactly 60 simulation ticks for 1 simulated second whatever the
  render rate (inject the clock).
- Benchmark recorded: ticks/s at 100k entities, and the naive design's number for comparison.

#### Stretch goals

- Archetype storage (entities with the same component set stored together in columns), and a
  comparison with sparse sets for iteration vs insert/remove speed.
- Parallel system execution when systems access disjoint components (declare access sets; run
  non-conflicting systems with `thread::scope`).
- Change detection (`Changed<C>` queries via per-component tick stamps).

#### Rust-specific design decisions to make

- **Type erasure**: `Box<dyn AnyStorage>` with `as_any()`/`as_any_mut()` and `downcast_ref`.
  Where does `TypeId` come from and what bounds does it need (`'static`)?
- **Mutable query aliasing**: returning `&mut A` and `&B` from two different storages at once
  requires borrowing two map entries simultaneously. Options: temporarily remove storages from the
  map, `RefCell` per storage (runtime-checked, like Bevy's early designs), or carefully reviewed
  `unsafe` with a proof that the component types are distinct.
- **Why ECS fits Rust**: no object graph of `Rc<RefCell<GameObject>>`. Entities are indices and
  systems borrow storages. Explain this in your `DESIGN.md` with a diagram.

### 6B — `minisql`: an in-memory SQL-ish query engine

#### Requirements

- Statements: `CREATE TABLE t (id INT, name TEXT, score FLOAT)`, `INSERT INTO t VALUES (..),
  (..)`, `SELECT cols | * | aggregates FROM t [JOIN u ON t.a = u.b] [WHERE expr] [GROUP BY cols]
  [ORDER BY col [ASC|DESC], ..] [LIMIT n]`, `DELETE FROM t WHERE ..`, `UPDATE t SET c = expr
  WHERE ..`, `CREATE INDEX ON t (col)`.
- Types: `INT` (i64), `FLOAT` (f64), `TEXT`, `BOOL`, `NULL` with SQL three-valued logic in `WHERE`
  (`NULL = NULL` is unknown, rows with unknown are filtered out).
- Expressions in `WHERE`/`SELECT`: arithmetic, comparisons, `AND`/`OR`/`NOT`, `IS NULL`, `LIKE`
  with `%` and `_`. Aggregates: `COUNT(*)`, `COUNT(col)`, `SUM`, `AVG`, `MIN`, `MAX`.
- Type checking at plan time (`'a' + 1` is a plan error with a position, not a runtime surprise).
- A REPL that prints results as aligned ASCII tables, and an `EXPLAIN` that prints the plan tree.

#### Suggested architecture

```text
  SQL text ─► lexer ─► parser (recursive descent + Pratt for expressions) ─► AST
          ─► planner/binder (resolve names to column indexes, type-check) ─► LogicalPlan
          ─► optimizer (predicate pushdown, index selection) ─► PhysicalPlan
          ─► executor: Volcano iterators  Box<dyn Iterator<Item = Result<Row>>>
               Scan ─► Filter ─► HashJoin ─► HashAggregate ─► Sort ─► Limit ─► Project
  storage: Table { schema, rows: Vec<Row> or columns: Vec<Column> }
           indexes: BTreeMap<Value, Vec<RowId>>
```

#### Milestones

1. Lexer and parser for `CREATE`/`INSERT`/`SELECT * FROM t WHERE ..` with positioned errors.
2. Binder and type checker; executor with scan, filter, project; ASCII table output.
3. `ORDER BY`, `LIMIT`, aggregates and `GROUP BY` (hash aggregation), NULL semantics.
4. `JOIN` (nested loop first, then hash join), `UPDATE`/`DELETE`, `EXPLAIN`.
5. Indexes and an optimizer rule that uses them for `WHERE col = const` and ranges; benchmark a
   1M-row table: full scan vs index lookup, nested-loop vs hash join.

#### Acceptance tests

- `SELECT name, score FROM t WHERE score > 50 ORDER BY score DESC LIMIT 2` returns the expected
  rows on a fixture.
- `SELECT dept, COUNT(*), AVG(salary) FROM emp GROUP BY dept` matches a hand-computed result.
- `WHERE x = NULL` returns no rows; `WHERE x IS NULL` returns the NULL rows.
- `SELECT 'a' + 1` → plan-time type error pointing at the `+`.
- A join of 10k × 10k rows on a key finishes in milliseconds with the hash join and noticeably
  slower with nested loops; `EXPLAIN` shows which was chosen.
- Differential test: run 100 generated queries against SQLite (via its CLI in a test script) and
  compare results for the shared subset.

#### Stretch goals

- Columnar storage with vectorized execution (operators process batches of 1,024 values).
- Persistence: write-ahead log plus snapshots (reuse capstone 1).
- Subqueries, `HAVING`, `DISTINCT`, outer joins.
- Cost-based join ordering with simple statistics (row counts, distinct values).

#### Rust-specific design decisions to make

- **Value representation**: `enum Value { Null, Int(i64), Float(f64), Text(Rc<str>), Bool(bool) }`.
  `f64` is not `Eq`/`Hash`/`Ord`: how do you hash floats for `GROUP BY` and order them for
  `ORDER BY` and B-tree indexes (`total_cmp`, a newtype with a manual `Ord`)?
- **Operator model**: Volcano (`Box<dyn Iterator>`, pull, one row at a time, simple) vs push-based
  or vectorized (faster, more complex). Iterator adaptors make Volcano almost free to write. Where
  does the dynamic dispatch cost show up in a profile?
- **Row ownership**: operators yielding owned `Row`s (clones) vs borrowing from the table
  (`Row<'t>`): lifetimes through a tree of trait objects get hard fast. Decide and justify.
- **Errors**: separate `ParseError`, `PlanError` and `ExecError` with spans for the first two, all
  wrapped by a `SqlError` with `From`. Execution errors (division by zero) carry the row number.

---

## After the capstones

You are done with the curriculum when you can do this, without looking anything up: take a one
paragraph spec for a system you have never built (a job queue, a chat server, a time-series store,
a build tool), write the seven-step design in 30 minutes, and implement a tested first version in a
weekend. Keep doing one K kata a week from `drills.md`, read one well-known Rust codebase a month
(`ripgrep`, `tokio/mini-redis`, `sled`, `bevy_ecs`, `rustc`'s parser), and rebuild one capstone a
year from a blank directory to see how much faster and cleaner it comes out.
