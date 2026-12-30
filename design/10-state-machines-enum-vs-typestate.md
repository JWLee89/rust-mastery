# 10 — State machines: enum, typestate, or `Box<dyn State>`?

Many programs are really state machines: a VM that is running, halted or faulted; a connection that is connecting, authenticated or closed; a shell job that is running or done. Rust gives you two good encodings (an enum with an exhaustive `match`, and typestate, where each state is its own type) and one popular-but-awkward one (the OOP State pattern with `Box<dyn State>`). Read this after [project 02](../projects/02-minivm.md) (the VM run loop), [project 26](../projects/26-unitsafe.md) (typestate), [project 19](../projects/19-chatd.md) (connection lifecycle) and [project 33](../projects/33-sshell.md) (job states).

## The problem

A login session has three states: `Connected`, `LoggedIn { user }`, `Closed`. `send` is only legal when logged in. Where do you check that?

```text
session.send("hi")      // legal only after login(); what happens when it is not?
```

Possible answers are: a runtime error (`Err(NotLoggedIn)`), a panic, a silently ignored message, or a compile error. The encodings below sit at different points on that line.

## The tempting-but-wrong version

The Gang of Four State pattern: a context holds `Box<dyn State>`, and each state object decides the next state by *mutating the context it lives in*.

```rust,compile_fail E0499
trait State {
    fn on_event(&mut self, ctx: &mut Machine, ev: &str);
}
struct Connected;
struct Closed;
impl State for Connected {
    fn on_event(&mut self, ctx: &mut Machine, ev: &str) {
        if ev == "close" { ctx.state = Box::new(Closed); }   // replaces `self` while `self` is running
    }
}
impl State for Closed {
    fn on_event(&mut self, _: &mut Machine, _: &str) {}
}

struct Machine { state: Box<dyn State>, log: Vec<String> }
impl Machine {
    fn handle(&mut self, ev: &str) {
        // `self.state` is borrowed mutably for the call, and `self` again as an argument.
        self.state.on_event(self, ev);   // error[E0499]: cannot borrow `*self` as mutable more than once
    }
}

fn main() {
    let mut m = Machine { state: Box::new(Connected), log: Vec::new() };
    m.handle("close");
}
```

The compiler rejects `handle` with E0499. The fixes people reach for, and what each costs:

- `Option<Box<dyn State>>` with `.take()` before the call and a put-back after (this is what the Rust book does). It works, but `state` is now `None` for the duration of the call, so a re-entrant call or a panic leaves a hole, and every access needs `.as_ref().unwrap()`.
- `Rc<RefCell<..>>` everywhere. This turns a compile error into a runtime `BorrowMutError`.
- `fn on_event(self: Box<Self>, ev) -> Box<dyn State>`, consuming the old state and returning the new one. This is the version that actually composes, and it is already the enum design in disguise, paid for with one heap allocation per transition and no exhaustiveness checking.

The honest summary: the OOP encoding *scatters* the transition table across one `impl` per state and cannot be checked as a whole. The compiler can check an enum's table, or the type system can encode it.

## The idiomatic Rust version

### A. Enum state machine: transitions are a pure function `(State, Event) -> State`

```rust
#[derive(Debug, PartialEq)]
enum Session {
    Connected,
    LoggedIn { user: String, sent: u32 },
    Closed { sent: u32 },
}

#[derive(Debug)]
enum Event<'a> {
    Login(&'a str),
    Send(&'a str),
    Close,
}

#[derive(Debug, PartialEq)]
enum Error {
    NotLoggedIn,
    AlreadyClosed,
}

impl Session {
    // Takes `self` by value: the old state is consumed, so you cannot keep using a stale one.
    fn handle(self, ev: Event) -> Result<Session, (Session, Error)> {
        use Session::*;
        match (self, ev) {
            (Connected, Event::Login(u)) => Ok(LoggedIn { user: u.to_string(), sent: 0 }),
            (LoggedIn { user, sent }, Event::Send(_)) => Ok(LoggedIn { user, sent: sent + 1 }),
            (LoggedIn { sent, .. }, Event::Close) => Ok(Closed { sent }),
            (Connected, Event::Close) => Ok(Closed { sent: 0 }),
            // Illegal transitions hand the state back with a reason; no state is lost.
            (s @ Connected, Event::Send(_)) => Err((s, Error::NotLoggedIn)),
            (s @ Closed { .. }, _) => Err((s, Error::AlreadyClosed)),
            (s @ LoggedIn { .. }, Event::Login(_)) => Ok(s), // idempotent
        }
    }
}

fn main() {
    let mut s = Session::Connected;
    for ev in [Event::Send("early"), Event::Login("ann"), Event::Send("hi"), Event::Close, Event::Send("late")] {
        s = match s.handle(ev) {
            Ok(next) => next,
            Err((same, e)) => { println!("rejected: {e:?}"); same }
        };
        println!("{s:?}");
    }
}
```

The `match` has no wildcard arm, so adding a state or an event makes every missing pair a compile error (E0004). That is the property the `Box<dyn State>` version cannot give you.

### B. Typestate: illegal transitions do not compile

When the *caller* drives the machine (not a network or a file), you can encode the state in the type. Each method consumes `self` and returns the next type, so the old state cannot be used again.

```rust
use std::marker::PhantomData;

struct Connected;
struct LoggedIn;
struct Closed;

struct Session<S> {
    log: Vec<String>,
    _state: PhantomData<S>, // zero-sized: the state exists only in the type
}

impl Session<Connected> {
    fn new() -> Self { Session { log: vec![], _state: PhantomData } }
    fn login(mut self, user: &str) -> Session<LoggedIn> {
        self.log.push(format!("login {user}"));
        Session { log: self.log, _state: PhantomData }
    }
}
impl Session<LoggedIn> {
    fn send(&mut self, msg: &str) { self.log.push(format!("send {msg}")); }
    fn close(self) -> Session<Closed> { Session { log: self.log, _state: PhantomData } }
}
impl Session<Closed> {
    fn into_log(self) -> Vec<String> { self.log }
}

fn main() {
    let s = Session::new();
    let mut s = s.login("ann");
    s.send("hi");
    let log = s.close().into_log();
    println!("{log:?} size_of Session<Closed> = {}", size_of::<Session<Closed>>());
    assert_eq!(size_of::<Session<Closed>>(), size_of::<Vec<String>>());
}
```

Calling `send` before `login` is a compile error, shown here:

```rust,compile_fail E0599
use std::marker::PhantomData;
struct Connected;
struct LoggedIn;
struct Session<S> { _s: PhantomData<S> }
impl Session<LoggedIn> { fn send(&self, _m: &str) {} }

fn main() {
    let s: Session<Connected> = Session { _s: PhantomData };
    s.send("early"); // error[E0599]: no method named `send` found for struct `Session<Connected>`
}
```

### C. The bridge: a `DynSession` wrapper when the state is only known at runtime

Typestate needs the state to be known statically. Input from a socket is not. The standard bridge is an enum that holds *each typed state*, with one method that routes a dynamic event to the typed API and returns the new enum value. You get typed internals and a dynamic edge.

```rust
use std::marker::PhantomData;

struct Connected;
struct LoggedIn;
struct Session<S> { sent: u32, _s: PhantomData<S> }
impl Session<Connected> {
    fn new() -> Self { Session { sent: 0, _s: PhantomData } }
    fn login(self) -> Session<LoggedIn> { Session { sent: self.sent, _s: PhantomData } }
}
impl Session<LoggedIn> {
    fn send(mut self) -> Self { self.sent += 1; self }
}

// The dynamic wrapper: exactly one variant per typestate.
enum DynSession {
    Connected(Session<Connected>),
    LoggedIn(Session<LoggedIn>),
}

enum Cmd { Login, Send }

impl DynSession {
    fn apply(self, cmd: Cmd) -> Result<DynSession, (DynSession, &'static str)> {
        match (self, cmd) {
            (DynSession::Connected(s), Cmd::Login) => Ok(DynSession::LoggedIn(s.login())),
            (DynSession::LoggedIn(s), Cmd::Send) => Ok(DynSession::LoggedIn(s.send())),
            (s @ DynSession::Connected(_), Cmd::Send) => Err((s, "login first")),
            (s @ DynSession::LoggedIn(_), Cmd::Login) => Err((s, "already logged in")),
        }
    }
}

fn main() {
    let mut s = DynSession::Connected(Session::new());
    for c in [Cmd::Send, Cmd::Login, Cmd::Send, Cmd::Login] {
        s = match s.apply(c) {
            Ok(n) => n,
            Err((same, why)) => { println!("rejected: {why}"); same }
        };
    }
    if let DynSession::LoggedIn(inner) = &s { println!("sent {}", inner.sent); }
}
```

## Why this works in Rust

- **Move semantics make "consume the old state" free.** `fn login(self) -> Session<LoggedIn>` moves the old value; the compiler rejects any later use (E0382). No other mainstream language gives you "this value is gone" as a type-level fact.
- **`PhantomData<S>` is zero-sized.** `Session<Closed>` is exactly as big as its real fields (the `assert_eq!` above verifies it). Typestate costs nothing at run time.
- **Exhaustive `match` on a tuple** `(state, event)` is a transition-table check. Wildcard arms (`_ =>`) defeat it; use them only deliberately.
- **Inherent `impl` blocks per type argument** (`impl Session<LoggedIn> { .. }`) put methods only on the states where they make sense.
- **Why `Box<dyn State>` fights the borrow checker**: a state that mutates its owner needs `&mut self` (inside the box) and `&mut Machine` (which owns the box) at once. That is two exclusive paths to overlapping memory, exactly what the aliasing rules forbid.

## Variants and trade-offs

| Encoding | Illegal transition is | State known at | Cost per transition | Best for |
|---|---|---|---|---|
| enum + `match (state, event)` | runtime `Err` (or unreachable, by design) | run time | a move, no allocation | protocols, VMs, parsers, input from outside |
| typestate (`S` type parameter) | compile error | compile time | zero | builders, resource lifecycles, APIs driven by your own code |
| typestate + `DynSession` enum | compile error inside, runtime `Err` at the edge | both | a move | typed core, dynamic input |
| `Box<dyn State>` consuming `self: Box<Self>` | runtime | run time | one allocation | open sets of states (plugins) only |
| `Option<Box<dyn State>>` + `take()` | runtime | run time | allocation + hole | avoid |

When NOT to use typestate: when states multiply combinatorially (three independent flags become 8 types; use an enum or builder fields), when the machine is driven by external input and every call would have to be wrapped in `DynSession` anyway, or when users need to store "a session in any state" in a collection (you will end up writing the enum). When NOT to use an enum: when a mistake like "send before login" is a programmer bug that you want caught at build time, and the caller controls the order.

Practical tips:

- Put data that only exists in a state *in that state's variant* (`LoggedIn { user }`), so "user but not logged in" cannot be represented.
- Return the old state in the `Err` of a fallible transition, as above, so a rejected event does not destroy the machine.
- For a VM's run loop ([project 02](../projects/02-minivm.md)), keep the state as a `Halted | Running | Faulted(Trap)` enum *outside* the hot loop, and use plain fields and `match` on the opcode inside it. Do not allocate per instruction.

## Seen in the standard library

```rust
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::task::Poll;

fn main() {
    // Enum state: a task is Pending or Ready; the closed set is the API.
    let p: Poll<u8> = Poll::Ready(3);
    println!("{:?} {}", p, p.is_ready());

    // Enum state: try_recv has three distinct outcomes.
    let (tx, rx) = mpsc::channel::<u8>();
    println!("{:?}", rx.try_recv());
    drop(tx);
    println!("{:?}", rx.try_recv());

    // Consume-self transitions: `wait_with_output` takes `Child` by value,
    // so you cannot touch the child after it was reaped.
    // (Unix: assumes a `true` executable on PATH.)
    let child: Child = Command::new("true").stdout(Stdio::piped()).spawn().unwrap();
    let out = child.wait_with_output().unwrap();
    println!("{}", out.status.success());
}
```

`std::task::Poll`, `mpsc::TryRecvError`, and `Child::wait_with_output(self)` show the enum and consume-self ideas. Another consume-self idiom is `thread::Builder`, whose `spawn(self, ..)` uses up the builder (note that `Command::spawn` takes `&mut self`, so it is *not* an example).

## Apply it

1. In [project 02](../projects/02-minivm.md), model `Vm` status as `enum Status { Running, Halted, Trapped(Trap) }` and make `step(&mut self) -> Status`. *Self-check*: which `match` in your driver had a `_ =>` arm, and which states did it silently swallow?
2. In [project 26](../projects/26-unitsafe.md), take the login `Session<S>` and add `Session<Authenticated>` with a `rekey(self)` step. *Self-check*: does your `DynSession` need a new variant, and does the compiler tell you where?
3. In [project 19](../projects/19-chatd.md), a connection is `Handshake -> InRoom -> Closing`. Write it as an enum `handle(self, Frame) -> (State, Vec<Reply>)`. *Self-check*: why can this be unit-tested without opening a socket?
4. In [project 33](../projects/33-sshell.md), a job is `Running -> Stopped -> Done(status)`. Use an enum with data in the variant (`Done(i32)`). *Self-check*: what bug becomes unrepresentable once the exit status exists only in `Done`?

## Checklist

- Who drives the transitions, my code (typestate fits) or outside input (enum fits)?
- Is data stored in the state that owns it, so illegal combinations cannot exist?
- Does my transition `match` have a wildcard arm hiding unhandled pairs?
- Does a rejected event give the state back, or lose it?
- Am I using `Option<Box<dyn State>>` + `take()` only because I copied the OOP pattern?
- If I use typestate, do I need a `DynSession` wrapper for storage and network input, and is it a plain enum?
- Is `size_of` of my typestate wrapper what I expect (`PhantomData` adds nothing)?
