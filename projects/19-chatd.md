# Project 19 — `chatd`: a multi-room TCP chat server, first with shared state, then with message passing

You will write a chat server using only `std::net` and threads. **v1** is the textbook design:
a thread per connection, all sharing `Arc<Mutex<State>>`. You will find, by building it, the exact
places where it deadlocks, stalls, leaks threads and is hard to shut down. **v2** is the other
school: one *hub* thread owns all room state outright (no lock at all), and every other thread talks
to it through `mpsc` channels, with bounded channels for backpressure and `Drop`-based cleanup. You
finish with a client, a loopback test-suite on port 0, and a write-up of when each design wins.

**Difficulty:** ★★★★☆ · **Estimated time:** 16–22 hours ·
**Prerequisites:** [Module 04 — errors](../modules/04-errors-modules-testing/README.md),
[Module 05 — iterators & closures](../modules/05-collections-iterators-closures/README.md),
[Module 06 — traits & generics](../modules/06-traits-generics/README.md),
[Module 08 — smart pointers](../modules/08-smart-pointers-interior-mutability/README.md) (`Rc`/`Arc` intuition),
[Module 09 — concurrency](../modules/09-concurrency/README.md) (read at least threads, channels, `Mutex`).

## What you will learn

| Rust concept | Where it bites in THIS project | The question you must be able to answer afterward |
|---|---|---|
| `Send` / `Sync` auto traits | Which values may cross into a connection thread | Why is `Rc` not `Send`, why is `Receiver<T>` not `Sync`, and why is `MutexGuard` not `Send`? |
| `thread::spawn` + `move` closures, `'static` | Handing a `TcpStream` and a `Sender` to a thread | Why must a spawned closure own its captures, and what does `move` actually move? |
| `thread::scope` | Test clients borrowing the server address | When is a scoped thread strictly better than `spawn` + `Arc`? |
| `Arc<Mutex<T>>` and guard lifetimes | v1 state shared by all connections | Where does a `MutexGuard` get dropped in your code, and what is held across I/O? |
| Lock ordering, deadlock, poisoning | M2 uses one `Mutex<State>`; in M3 you may split it into two locks (rooms, clients) to study ordering | How do you prove your code cannot deadlock? What does a panicking thread do to a `Mutex`, and what is your policy? |
| Channels: `mpsc::channel` vs `sync_channel` | v2 hub inbox and per-client outbox | What does a bounded channel give you that an unbounded one cannot? What happens to senders when the receiver is dropped, and vice versa? |
| `JoinHandle`, thread panics | Graceful shutdown must join everything | What does `join()` return when the thread panicked, and what do you do with it? |
| `TcpStream::try_clone`, `Read`/`Write`/`BufRead` | Independent reader and writer threads on one socket | What is shared between a stream and its clone, and which operations race? |
| Protocol framing | TCP is a byte stream, not messages | Why can one `read` return half a line or three lines? What is your max line length and what attacks does it stop? |
| `Drop` as cleanup | Deregistering a client when its thread dies *however* it dies | Which of your cleanup paths run on panic and which don't? |
| Error handling across threads | `io::Error` kinds (`WouldBlock`, `TimedOut`, `UnexpectedEof`, `BrokenPipe`) | Which errors are normal disconnects and which are bugs? |

## Ground rules

1. **Std only.** No `tokio`, `async-std`, `crossbeam`, `parking_lot`, `mio`. Threads and `std::sync` only. (The same server in async is [Module 10](../modules/10-async/README.md)'s business.)
2. **No `unwrap()`/`expect()` on I/O, channel or lock results in server code.** Decide your policy for each: propagate, log-and-disconnect, or (for poisoned locks) recover with `into_inner` and say why. Test code may unwrap.
3. **No global mutable state** (`static mut`, `lazy`-style globals). Everything hangs off a `Server` value.
4. **v1 may never hold a lock while doing socket I/O** once you reach M3. (You will break this rule on purpose in M2 and observe the consequence.)
5. **v2 contains no `Mutex` around room state.** Atomics only for the shutdown flag and counters.
6. **Every spawned thread is named** (`thread::Builder::new().name(..)`) and every `JoinHandle` is joined or deliberately detached with a comment explaining why that is safe.
7. **No `sleep` to "wait until the server is ready"** in tests. Use channels, `Barrier`, or blocking reads with timeouts.

**Forbidden shortcuts (and why):**

| Do not use | Why |
|---|---|
| `BufReader::lines()` for the server's read loop | It allocates unbounded `String`s: a client sending 1 GB without `\n` exhausts memory. Use `read_line` through `Read::take` (or hand-roll) and decide what an over-long line does. |
| `Arc<Mutex<Vec<TcpStream>>>` broadcast under the lock in v2 | That is v1. The lesson of v2 is that the hub owns state and the *writer threads* own sockets. |
| `unsafe impl Send for X` to silence a compiler error | The compiler is telling you about a real data race. Understand the error first (Lab A). |
| `thread::sleep` for synchronisation | Hides ordering bugs; use the right primitive. |
| `std::process::exit` for shutdown | Skips `Drop`; the exercise is *graceful* shutdown. |
| `AtomicBool` polled in a tight loop to wait for events | Burns CPU; use blocking `recv()`/`accept()` plus a wake-up (see Hint 4). |

## Concept labs

Do each lab BEFORE the milestone that needs it. Type snippets by hand in a scratch directory under `/tmp` (not your project) and write your **Predict** answer down before running.

### Lab A — Deliberately broken: an `Rc` in a thread (before M1)

```rust
use std::rc::Rc;
use std::thread;
fn main() {
    let shared = Rc::new(5);
    let s2 = Rc::clone(&shared);
    let h = thread::spawn(move || println!("{s2}"));
    h.join().unwrap();
}
```

**Predict:** the error code (**E0277**) and the exact trait that is missing. **Read** the "required because it's used within this closure" notes and say which bound on `thread::spawn` triggered it. **Fix two ways:** (1) `Arc` instead of `Rc`; (2) don't share: send an owned value through the closure. Then try `Arc<RefCell<i32>>` and predict the new error (still **E0277**, but about `Sync`) before running it. State the rule: `T: Sync` iff `&T: Send`; why does `RefCell` fail this and `Mutex` pass?

### Lab B — Deliberately broken: borrowing into a spawned thread (before M1)

```rust
use std::thread;
fn main() {
    let names = vec![String::from("ann"), String::from("bob")];
    let h = thread::spawn(|| println!("{}", names.len()));
    h.join().unwrap();
}
```

**Predict:** **E0373** ("closure may outlive the current function"). Why does the compiler not accept this *even though* you call `join()` right after? **Fix in two ways:** `move`, and `thread::scope(|s| { s.spawn(|| ...); })`. Which one still lets you use `names` afterwards, and why does `scope` make that legal while `spawn` cannot?

### Lab C — Deadlock on purpose (before M2)

```rust
use std::sync::{Arc, Barrier, Mutex};
use std::thread;
fn main() {
    let a = Arc::new(Mutex::new(0));
    let b = Arc::new(Mutex::new(0));
    let bar = Arc::new(Barrier::new(2));
    let (a1, b1, bar1) = (a.clone(), b.clone(), bar.clone());
    let t1 = thread::spawn(move || {
        let _ga = a1.lock().unwrap();
        bar1.wait();
        let _gb = b1.lock().unwrap();
    });
    let t2 = thread::spawn(move || {
        let _gb = b.lock().unwrap();
        bar.wait();
        let _ga = a.lock().unwrap();
    });
    t1.join().unwrap();
    t2.join().unwrap();
    println!("finished");
}
```

**Predict:** does it print `finished`? **Run it with `timeout 3 ./lab`** (it hangs; exit code 124; if your macOS has no `timeout`, install coreutils and use `gtimeout`). **Explain:** the `Barrier` forces both threads to hold their first lock before either asks for the second. Fix it two ways: (1) impose a global lock order (always `a` then `b`); (2) replace the two mutexes by one. Which of those would you choose for `chatd` v1's `rooms`/`clients` locks, and what does it cost in contention?

### Lab D — Poisoning (before M3)

```rust
use std::sync::{Arc, Mutex};
use std::thread;
fn main() {
    let m = Arc::new(Mutex::new(vec![1, 2, 3]));
    let m2 = Arc::clone(&m);
    let r = thread::spawn(move || {
        let mut g = m2.lock().unwrap();
        g.push(4);
        panic!("boom");
    })
    .join();
    println!("join is_err = {}", r.is_err());
    println!("poisoned = {}", m.is_poisoned());
    match m.lock() {
        Ok(g) => println!("ok {g:?}"),
        Err(e) => println!("recovered {:?}", e.into_inner()),
    }
}
```

**Predict** the three outputs (`true`, `true`, `recovered [1, 2, 3, 4]`). **Explain** what poisoning protects (data left half-updated), and why *not* all data structures need that protection. Write your server's policy: a poisoned `State` mutex means... what, exactly, for a chat room? Then use `Mutex::clear_poison` once and say when that is legitimate.

### Lab E — Bounded channels and disconnection (before M4)

```rust
use std::sync::mpsc::{sync_channel, TrySendError};
fn main() {
    let (tx, rx) = sync_channel::<i32>(1);
    println!("{:?}", tx.try_send(1));
    match tx.try_send(2) {
        Err(TrySendError::Full(v)) => println!("full, got {v} back"),
        other => println!("{other:?}"),
    }
    println!("{:?}", rx.recv());
    drop(tx);
    println!("{:?}", rx.recv());
}
```

**Predict** all four lines. **Run it.** `Ok(())`, `full, got 2 back`, `Ok(1)`, `Err(RecvError)`. **Explain:** the rejected value is *returned*, not lost (ownership!); `recv` fails only when the channel is empty **and** all senders are gone. What do `send` on a dropped `Receiver` and `sync_channel(0)` (rendezvous) do? Check in the docs. This is the foundation of your slow-client policy.

### Lab F — TCP is a byte stream (before M1)

```rust
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
fn main() -> std::io::Result<()> {
    let l = TcpListener::bind("127.0.0.1:0")?;
    let addr = l.local_addr()?;
    println!("port nonzero: {}", addr.port() != 0);
    let mut c = TcpStream::connect(addr)?;
    let (mut s, _) = l.accept()?;
    c.write_all(b"ab")?;
    c.write_all(b"cd")?;
    c.shutdown(std::net::Shutdown::Write)?;
    let mut buf = [0u8; 16];
    let n = s.read(&mut buf)?;
    println!("first read returned {n} bytes (could be 2 or 4)");
    Ok(())
}
```

**Predict:** is `n` 2, 4 or either? **Run it several times** (on macOS loopback you will mostly see 2, occasionally 4; put a short `thread::sleep` in this *scratch* program between the `shutdown` and the `read` and you will see 4 every time, because both writes have then been queued). **Explain:** two `write`s do not mean two `read`s. Port `0` asks the OS for a free port: your tests will use this, never a fixed port. Now write a test-only helper that sends `"he"`, flushes, waits for a barrier, then sends `"llo\n"`; your server must still see exactly one line `hello`.

## Requirements

### Protocol (line framing, UTF-8, `\n` terminated, `\r\n` tolerated)

* **R1.** A line is at most **512 bytes** including the terminator. A longer line makes the server send `ERR 413 line too long` and close the connection. A line that is not valid UTF-8 gets `ERR 400 bad encoding` and the connection stays open. The 512 counts every byte of the terminator (`\r\n` is 2), so 511 payload bytes + `\n` is accepted and 512 payload bytes + `\n` (513 total) is too long. Bytes before an EOF with no terminator are discarded (not a line). **Closing after `ERR 413` must be a lingering close:** if you `close` a socket that still has unread incoming bytes the OS sends RST, which can destroy your `ERR 413` before the client reads it (measured: 1-7% of runs on macOS loopback). Send the error, `shutdown(Write)`, and keep reading and discarding input (with a short read timeout) before dropping the socket. Do not `shutdown(Read)` first.
* **R2.** Client commands:

| Line | Behaviour |
|---|---|
| `/nick NAME` | `NAME` is 1–16 chars of `[A-Za-z0-9_]`, unique server-wide (case-insensitive). Success: `* you are NAME`. Failure: `ERR 409 nick taken` / `ERR 400 bad nick`. Required before anything else: any other command before a nick gets `ERR 401 nick required` (this includes unknown `/commands` and chat text; only `/nick` and `/quit` are allowed before a nick). A second `/nick` after one succeeded gets `ERR 400 nick already set`. |
| `/join ROOM` | Same charset as nick, up to 24 chars (else `ERR 400 bad room`). Leaves the current room, joins (creating it if needed). Everyone in the old room sees `* NAME left`, everyone in the new room (including you) sees `* NAME joined ROOM`. |
| `/leave` | Leave the current room (members remaining see `* NAME left`; the leaver sees nothing; no room: no-op). Empty rooms are deleted. |
| `/rooms` | `* rooms: a(3) b(1)` sorted by name. |
| `/who` | `* who ROOM: alice bob` sorted; `ROOM` is your current room (no room: `ERR 412 join a room first`). `/rooms` with no rooms prints `* rooms: `. |
| `/msg NAME TEXT` | Private message to one user (`[pm from NAME] TEXT` to the target; `* sent` to the sender). Unknown target (matched case-insensitively): `ERR 404 no such user`; missing target or text: `ERR 400 unknown command`. |
| `/quit` | `* bye` then close. |
| unknown `/command` | `ERR 400 unknown command` |
| anything else not starting with `/` | A chat line to the current room: `[ROOM] NAME: TEXT` to every member **including the sender**. No room: `ERR 412 join a room first`. |

* **Pinned down:** an empty line (after stripping `\r\n`) is ignored silently. `/join` to the room you are already in is a leave plus a join (both announcements). Do not assert in tests that the *first* line a client reads after `/join` is its own `* NAME joined ROOM`: with copy-out broadcasting in v1, another client's join announcement can overtake yours (only per-sender FIFO is promised, see R3), so read until you see your own line.
* **R3.** Messages from one client to one room are delivered to every recipient **in the order sent** (per-sender FIFO). No promise is made about interleaving across senders. (Test it. Then say in DESIGN.md which of your designs makes this true and why.)
* **R4.** Disconnect (clean or abrupt) removes the client from rooms and broadcasts `* NAME left`. No resources leak: after N connect/disconnect cycles, the thread count returns to baseline (assert via a counter, see Acceptance).

### Server API (library crate)

```rust
pub struct Config { pub addr: String, pub max_clients: usize, pub outbox_capacity: usize }
pub struct Server { /* handle */ }
impl Server {
    pub fn start_v1(cfg: Config) -> io::Result<Server>;   // shared-state design
    pub fn start_v2(cfg: Config) -> io::Result<Server>;   // hub design
    pub fn local_addr(&self) -> SocketAddr;                // for port 0
    pub fn client_count(&self) -> usize;
    pub fn shutdown(self) -> thread::Result<()>;           // graceful, joins everything
    pub fn live_threads(&self) -> Arc<AtomicUsize>;        // accounting counter; clone it out BEFORE shutdown(self) consumes the Server
}
```

* **R5 (v2 backpressure).** Each client has a bounded outbox of `outbox_capacity` messages. If a client's outbox is full when the hub tries to enqueue, the hub **disconnects that client** (the message is not delivered to it; log `slow client NAME dropped`). A single stalled client must never delay delivery to others. Test with a client that never reads.
* **R6 (shutdown).** `shutdown()` stops accepting, tells every client `* server shutting down`, closes all sockets, joins all threads, and returns. It completes within 1 s even with idle and stalled clients connected. A stalled client's writer is blocked inside `write_all`, so shutdown needs a *force* step (Hint 2) after a short grace period; closing every socket immediately would race the farewell line out of the queue, so healthy clients must still receive `* server shutting down` before EOF. Decide the grace period and defend it.
* **R7 (limits).** More than `max_clients` simultaneous connections: the (n+1)th gets `ERR 503 server full` and is closed.
* **R8 (client binary).** `chat-client ADDR` has a stdin->socket thread and a socket->stdout thread over `try_clone`. EOF on stdin half-closes the write side; the program exits when the server closes.

### Example session

```text
$ nc 127.0.0.1 PORT              $ nc 127.0.0.1 PORT
/nick alice                       /nick bob
* you are alice                   * you are bob
/join rust                        /join rust
* alice joined rust               * bob joined rust
hello                             [rust] alice: hello      <- bob also saw "* bob joined rust"
[rust] alice: hello               /msg alice psst
```

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | Line reader with framing + one-connection echo, thread-per-connection | Lab F test passes (split writes), R1 enforced, 1 client works |
| M2 | v1: `Arc<Mutex<State>>`, nick/join/leave/chat, broadcast **under the lock** (deliberately) | Multi-client tests pass; you can reproduce a stalled-client freeze |
| M3 | v1 fixed: copy-out-then-write **plus** a write timeout or per-client outbox (copy-out alone still freezes everyone behind the stalled client), optionally two locks with an order; poisoning policy; cleanup via `Drop` guard | Stalled-client test no longer freezes others; killing a connection thread leaves state consistent |
| M4 | v2: hub thread + per-client writer thread + `sync_channel` outboxes | Same test-suite passes on v2; R5 slow-client test passes |
| M5 | Graceful shutdown (both versions) + thread accounting | R6 test; thread counter returns to 0 |
| M6 | Client binary + loopback integration tests with `thread::scope` | Scripted multi-client scenario test, deterministic, no sleeps |
| M7 | Write-up: shared-state vs message passing, with measured throughput and latency | `COMPARISON.md` with 1/10/100 clients, 1 room, 10k messages each |

| # | Think first | Checkpoint question |
|---|---|---|
| M1 | What are the bytes on the wire for one message? Where does one message end? What do you do with bytes after the `\n` in the same `read`? | Why do you need a *buffered* reader that persists across messages and is owned by exactly one thread? |
| M2 | Draw `State`. Which field would two threads want at once? Who owns each `TcpStream`: the state, the connection thread, or both? | What exactly does a `MutexGuard` borrow, and why can the broadcast loop not simply `return` the guard to a caller? |
| M3 | For each operation (join, leave, chat, disconnect), list the locks taken **in order**. Is there a total order? | Show the interleaving that would deadlock if `join` locked `rooms` then `clients` while `disconnect` did the reverse. |
| M4 | Which thread owns which value? Draw an ownership diagram with thread boxes and channel arrows, labelled with the message enum. | In v2 who can ever see `State`? Which compiler rule makes a second accessor impossible rather than "forbidden by convention"? |
| M5 | What blocks in each thread (accept, read, recv)? For each, what wakes it up at shutdown? | Why is "set a flag" not enough to stop `accept()`? What did you use instead? |
| M6 | How do tests know the server has processed a command without sleeping? | Why does `thread::scope` let the test client closures borrow `addr` while `spawn` would require `move`/clone? |
| M7 | Predict: which design has higher throughput at 1, 10, 100 clients? Which has lower tail latency under a slow client? | Where was your prediction wrong? |

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs          pub mod proto; pub mod v1; pub mod v2; pub mod server; pub use server::{Config, Server};
src/proto.rs        pub enum Command<'a> { Nick(&'a str), Join(&'a str), Leave, Rooms, Who, Msg { to: &'a str, text: &'a str }, Quit, Say(&'a str) }
                    pub fn parse_line(line: &str) -> Result<Command<'_>, ProtoError>;   // zero-copy: borrows the line
                    pub struct LineReader<R> { inner: BufReader<R>, buf: String, max: usize }
                    impl<R: Read> LineReader<R> { pub fn next_line(&mut self) -> io::Result<Option<&str>>; }
                    // too-long and bad-UTF-8 must be distinguishable from each other and from real I/O errors: return e.g. Line { Text(&str), TooLong, BadEncoding },
                    // or a custom error type; an io::Error of kind InvalidData alone cannot tell them apart. buf is better as Vec<u8> (read_until) than String.
                    // The empty line has no Command variant: handle it before parse_line.
src/v1.rs           struct State { rooms: HashMap<String, Vec<ClientId>>, clients: HashMap<ClientId, ClientInfo> }
                    type Shared = Arc<Mutex<State>>;     fn connection(shared: Shared, stream: TcpStream, id: ClientId) -> io::Result<()>;
src/v2.rs           enum Event { Connected { id, outbox: SyncSender<Arc<str>>, stream: TcpStream /* hub-side clone for forced close */ }, Line { id, text: String },
                           BadLine { id, too_long: bool } /* reader cannot write, so it reports ERR 400/413 via the hub */, Disconnected { id }, Shutdown }
                    fn hub(rx: Receiver<Event>, cfg: &Config);                         // owns State
                    fn reader(id: ClientId, stream: TcpStream, hub: Sender<Event>);    // parses, forwards
                    fn writer(stream: TcpStream, outbox: Receiver<Arc<str>>);          // owns the write half
src/server.rs       accept loop, thread accounting, shutdown handle
src/bin/chat-client.rs   src/bin/chatd.rs
tests/loopback.rs
```

### Design decisions you must make and justify

1. **Message payload type in v2:** `String` cloned per recipient, `Arc<str>` shared by all recipients, or `Arc<Message>`. What does each cost per broadcast to 100 members? Why can `Arc<str>` cross threads when `Rc<str>` cannot?
2. **Who closes a socket on slow-client drop:** the hub (it needs the stream), or the writer thread (it owns it)? What is the minimum the hub must keep per client to force a disconnect? (Consider `TcpStream::shutdown` on a clone.)
3. **Hub inbox bound:** unbounded `channel` (readers never block, hub can fall behind unboundedly) vs `sync_channel(N)` (backpressure all the way to the sockets, but the hub must never block on a *client's* outbox: why not?). Pick one and say what it does under a flood of 1M lines.
4. **Per-connection threads:** reader + writer (2 per client) vs one thread with non-blocking I/O. This project forbids async, so why is reader+writer the natural design given blocking sockets? What does the writer thread buy for backpressure?
5. **ID allocation:** `AtomicU64::fetch_add(1, Relaxed)` vs hub-assigned. Is `Relaxed` enough? Justify it in one sentence, then compare to what [project 20](20-lockfree.md) will make you reason about.
6. **Cleanup ownership:** `struct Registration { id, hub: Sender<Event> }` whose `Drop` sends `Disconnected`. What if the hub is already gone (send fails)? What does that say about `drop` and errors?
7. **v1 broadcast safely:** (a) lock, copy out `(ClientId, TcpStream clone)` list, unlock, then write; or (b) give every client an outbox channel even in v1. Compare their failure modes; this is the bridge to v2.

### Compiler errors you WILL hit

| Error | Where | Why the compiler is right | Shape of the fix |
|---|---|---|---|
| **E0277** `Rc<..>`/`RefCell<..>` cannot be sent/shared between threads | any state shared across connection threads | The auto-trait check on `thread::spawn`'s closure (Labs A) | `Arc<Mutex<_>>`, or (v2) move ownership into one thread. |
| **E0277** `Receiver<T>` cannot be shared between threads safely | `let rx = Arc::new(rx)` to let several threads `recv` | `Receiver` is `Send` but not `Sync`: concurrent `recv` is not supported (single consumer). | Give one thread the receiver by value; for fan-out build one channel per consumer. |
| **E0277** `MutexGuard<'_, _>` cannot be sent between threads safely | moving a held guard into a spawned closure | Some OS mutexes must be unlocked by the thread that locked them. | Lock *inside* the thread; send data, not guards. |
| **E0382** use of moved value `tx` | `for _ in 0..n { thread::spawn(move \|\| tx.send(..)) }` | The first iteration moved `tx` into the closure. | `let tx = tx.clone();` at the top of each iteration. Drop the original so the channel can close. |
| **E0373** closure may outlive the current function | spawning without `move` | Lab B. | `move`, or `thread::scope`. |
| **E0507** cannot move out of `self.stream` behind `&mut` | writer helper taking `&mut self` but wanting `stream` by value | Owned `TcpStream` required by a spawn. | Restructure: give the thread its own clone from `try_clone()` *before* the move. |
| **E0502/E0499** while iterating `state.clients` and calling `state.remove(..)` | disconnecting a failed writer during broadcast | Iterator borrows the map for the loop. | Collect the failed ids, then remove after the loop. |
| **Deadlock / hang (runtime, no error)** | two locks, or a lock held across `write_all` to a stalled client | Lab C and Hint 3. | Lock order, copy-out-then-write, or channels. |

<details><summary>Hint 1: nudge — reading one line safely</summary>

`BufRead::read_line` reads until `\n` with no limit. Look at `Read::take`: if you wrap the underlying reader in `take(max + 1)` for each call, what does `read_line` return when the line is too long? Convince yourself you can tell "line too long" apart from "EOF without newline". (Careful with the off-by-one: with `take(max + 1)` a 513-byte line that *does* end in `\n` is read whole, so "no trailing newline" is not enough to detect it; check the length too, or use `take(max)`. `take` consumes its reader: look at `Read::by_ref`. Also check what `read_line` does with invalid UTF-8 versus `read_until` into a `Vec<u8>`.)
</details>

<details><summary>Hint 2: concept pointer — one `TcpStream`, two threads</summary>

`try_clone` gives a second handle to the *same* socket. One thread reads, the other writes, and each thread owns exactly one handle (so no `Mutex` is needed). `shutdown(Shutdown::Both)` on either handle unblocks a reader that is stuck in `read`, and a writer stuck in `write_all` to a stalled peer. Which of your shutdown steps uses that? (R6 needs it: a stalled client's writer thread cannot be joined otherwise.)
</details>

<details><summary>Hint 3: concept pointer — how to avoid writing while locked</summary>

A guard is a borrow of the mutex. If you collect what you need into a `Vec` *owned by you* and `drop(guard)` (or end its block) before calling `write_all`, the lock is released during I/O. What state may change between your unlock and your write, and why is that acceptable for chat but would not be for a bank balance?

**Warning, found by building it:** copy-out alone does *not* satisfy the slow-client criterion. The broadcasting thread writes to recipients one after another, so a stalled client early in the list (rooms keep join order) blocks that write and everyone behind it stops receiving (measured: the observer stalls forever). You need one of: a per-socket `set_write_timeout` after which you drop the client, or a per-client outbox (Design decision 7b). Also two connection threads can now write to the same socket concurrently and may interleave bytes mid-line once buffers fill; a per-socket write lock fixes that but is a lock held across I/O, so reconcile it with ground rule 4 explicitly.
</details>

<details><summary>Hint 4: shape — waking a blocked `accept`</summary>

A blocked `accept` ignores your flag. Two shapes work: (a) set the listener non-blocking and poll with a short sleep (simple, wasteful); (b) set the flag, then make the server connect to its **own** `local_addr()` so `accept` returns, and check the flag first thing. Choose (b) and write down why it needs `local_addr()` (port 0 again). If you bound to an unspecified address such as `0.0.0.0`, connect to loopback on that port instead.
</details>

<details><summary>Hint 5: shape — the v2 event loop</summary>

The hub is `for ev in rx { match ev { ... } }`. When every `Sender<Event>` is gone the loop ends by itself: use that as part of shutdown. Inside the match each arm mutates `State` through `&mut` with no lock. Make `State`'s methods return *what to send to whom* as a `Vec<(ClientId, Arc<str>)>` and have one function deliver them with `try_send`: that function is where slow clients get dropped.
</details>

## Acceptance criteria

* `cargo test` green; `cargo clippy --all-targets -- -D warnings`; `cargo fmt --check`. All tests run over loopback with port `0`; no fixed ports; whole suite < 10 s and passes 50 times in a row (`for i in $(seq 50); do cargo test -q || break; done`).
* **Protocol tests:** split writes (Lab F), two lines in one write, a 513-byte line, invalid UTF-8 bytes, `\r\n`, empty line (ignored), nick collisions differing in case.
* **Concurrency tests:** 50 clients join one room and each sends 100 numbered messages; every client receives all 5,000 lines, and per-sender order is preserved (R3).
* **Slow client:** a client that never reads while others chat: v1-fixed and v2 continue delivering to others within 200 ms; in v2 the slow client is dropped once its socket buffers and then its outbox (`outbox_capacity`) fill. Socket buffers on loopback can hold hundreds of KB to megabytes (about 0.55 MB per connection on macOS aarch64, roughly 1,300 lines of 400 bytes), so the stalling test must send enough data to fill them (calibrate, do not guess). **Pace the healthy chatter** (send a line, wait for your own echo, repeat) and make observers read on their own thread: a flood from a sender that does not wait lets a *healthy* client's small outbox (e.g. 16) overflow and get dropped, which fails the test on a correct server (measured: 19 of 30 runs). Detect "slow client was dropped" by waiting for `* slow left` on an observer, never by sleeping.
* **Cleanup/accounting:** a `Arc<AtomicUsize>` live-thread counter (incremented at thread start, decremented by a `Drop` guard at thread end, so it also fires on panic) is 0 after `shutdown()`; 200 connect/disconnect cycles leave `client_count() == 0` (wait for deregistration with a channel or `Condvar` plus a deadline, never a fixed sleep).
* **Poison test:** a panic injected while holding the v1 lock (`#[cfg(test)]` code in `src/` is invisible to `tests/loopback.rs`, which links the library built *without* `cfg(test)`; so either write this test as a unit test inside `src/`, or put the hook behind a cargo feature such as `fault`, run with `cargo test --features fault`, and say so in DESIGN.md) must not take the whole server down (your policy applies, and is asserted).
* **Shutdown test:** completes in < 1 s with 20 clients connected, one of them stalled.
* **Join results:** `shutdown()` surfaces a panicked thread as `Err` (test by injecting a panic in a connection thread, same injection caveat as above). This needs the accept loop to keep, and periodically reap via `JoinHandle::is_finished`, the connection `JoinHandle`s while remembering any panic payload; keeping every handle forever would itself leak across 200 connect/disconnect cycles.
* No `unwrap()`/`expect()` in `src/` outside of one documented infallible spot; `grep -n "unwrap()\|expect(" src | wc -l` is reported in DESIGN.md.
* Optional: run the suite with `RUST_TEST_THREADS=1` and again with `--release`, and explain any difference.

## Reflection

Answer in `DESIGN.md`, in your own words, with evidence from your own tests and measurements.

1. Why is `Rc<T>` not `Send` while `Arc<T>` is? Write the exact interleaving of two refcount updates that would corrupt an `Rc`.
2. "Do not communicate by sharing memory; share memory by communicating." Where does v2 actually still share memory? (Hint: `Arc<str>` payloads; what makes that sharing safe?)
3. What would break if you changed `sync_channel(cap)` to `channel()` for the per-client outbox? Describe the failure under a stalled client in terms of memory and latency.
4. What does a `MutexGuard` being `!Send` protect you from, and why is the compiler's refusal here a good example of the type system encoding an OS contract?
5. In your first language, how would you have written the broadcast loop (threads/locks, goroutines/channels, async)? What did Rust force you to decide explicitly (ownership of sockets, who closes, `'static`) that the other language let you postpone?
6. List every place where a thread can panic in your server. For each: what state is left behind, which `Drop` runs, and what does the rest of the server observe?
7. Is your delivery order guarantee (R3) a property of the channel, of TCP, or of your code? What breaks it if you add a second hub thread?
8. v1 vs v2: under what workload would you still choose shared state? Back it with something you measured.

## Stretch goals

1. **Sharded hub:** shard rooms across N hub threads by `hash(room) % N`; what new cross-shard ordering and `/msg` problems appear? (Preview of [project 21](21-mapreduce.md)'s partitioning.)
2. **Binary framing:** replace lines by 4-byte big-endian length-prefixed frames with a version byte; fuzz the decoder with a hand-written generator and prove it never panics.
3. **Idle timeouts and heartbeats** with `set_read_timeout` and `Condvar::wait_timeout`; compare to a timer thread.
4. **Message history:** `/history N` served from a ring buffer owned by the hub; discuss memory vs `Arc<str>` sharing.
5. **Same server on async** after [Module 10](../modules/10-async/README.md): one task per connection, `mpsc` hub task; compare thread counts and memory at 10,000 idle clients.
6. **Lock-free ID/stat counters** and a read-mostly `RwLock` room directory; verify with a contention benchmark and relate to [project 20](20-lockfree.md).

## Further reading

* The Rust Book: ch. 16 (threads, channels, `Mutex`, `Send`/`Sync`) and the book's final project chapter (a multithreaded web server) for style, not for the answers.
* std docs: `std::sync::mpsc`, `std::net::{TcpListener, TcpStream}`, `std::thread::{scope, Builder}`, `std::io::{BufRead, Read::take}`, `Mutex` poisoning section.
* *Rust Atomics and Locks* (Mara Bos), ch. 1 (basics), ch. 5 (channels), ch. 9 (locks).
* Rustonomicon: "Send and Sync".
* IETF RFC 1459 (the original IRC protocol), read for what a *real* line protocol had to handle.
