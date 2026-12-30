# 18 — Facade and layered architecture: a thin binary over a tested library

A program has a middle that is pure logic and an outside that is files, clocks, sockets and exit codes. Facade and layering mean drawing that line on purpose: the logic lives in a library with a small public surface, the outside is reached through traits (ports), and `main` only wires. Read this after [project 06](../projects/06-tomlite.md) (library plus CLI), [project 19](../projects/19-chatd.md) (loopback tests), [project 29](../projects/29-lsmlite.md) (a type that owns files) and [project 30](../projects/30-gitlet.md) (end-to-end CLI tests).

## The problem

You are writing `expiry`: read lines of `name,unix_timestamp`, print which items have expired, exit 1 if any have. It needs a file, the current time, stdout and an exit code, and you want to test "an item expires exactly at the boundary" without waiting, touching a disk, or spawning a process.

## The tempting-but-wrong version

Everything in `main`, because the program is small:

```rust
use std::{fs, process, time::{SystemTime, UNIX_EPOCH}};

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| process::exit(2));
    let text = fs::read_to_string(&path).unwrap();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let mut expired = 0;
    for line in text.lines() {
        let (name, ts) = line.split_once(',').unwrap();
        if ts.trim().parse::<u64>().unwrap() <= now {
            println!("EXPIRED {name}");
            expired += 1;
        }
    }
    process::exit(if expired > 0 { 1 } else { 0 });
}
```

It works, and it is untestable. The clock, the disk and the exit code are hard-wired, so the only test is a subprocess with a real file and a time-bomb fixture. `unwrap` turns bad input into a panic with no line number. `process::exit` skips destructors and cannot be caught by a test. When the logic grows, every change needs a real file and the real wall clock to check.

## The idiomatic Rust version

Four layers, each allowed to know only about the one below it:

```text
main (shell)  ->  adapters (SystemClock, FsSource)   the real world, a few lines each
      |
      v
facade `run`  ->  ports (Clock, Source, io::Write)   traits the core may ask through
      |
      v
core          ->  parse, classify                    pure functions, plain data
```

```rust
mod expiry {
    use std::fmt;
    use std::io::{self, Write};

    // Ports: the only things the core may ask the outside world for.
    pub trait Clock {
        fn now(&self) -> u64;
    }
    pub trait Source {
        fn read(&self, name: &str) -> io::Result<String>;
    }

    #[derive(Debug, PartialEq)]
    pub enum Error {
        Usage,
        Io { what: String, kind: io::ErrorKind },
        Parse { line: usize, reason: &'static str },
    }

    impl fmt::Display for Error {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Error::Usage => write!(f, "usage: expiry <file>"),
                Error::Io { what, kind } => write!(f, "{what}: {kind}"),
                Error::Parse { line, reason } => write!(f, "line {line}: {reason}"),
            }
        }
    }
    impl std::error::Error for Error {}

    // Functional core: plain data in, plain data out, no IO.
    struct Item {
        name: String,
        expires: u64,
    }

    fn parse(text: &str) -> Result<Vec<Item>, Error> {
        let mut items = Vec::new();
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let err = |reason| Error::Parse { line: i + 1, reason };
            let (name, ts) = line.split_once(',').ok_or(err("expected `name,timestamp`"))?;
            let expires = ts.trim().parse().map_err(|_| err("timestamp is not a number"))?;
            items.push(Item { name: name.trim().to_string(), expires });
        }
        Ok(items)
    }

    #[derive(Debug, PartialEq)]
    struct Report {
        expired: Vec<String>,
        fine: usize,
    }

    fn classify(items: &[Item], now: u64) -> Report {
        let (expired, fine): (Vec<_>, Vec<_>) = items.iter().partition(|it| it.expires <= now);
        Report { expired: expired.iter().map(|it| it.name.clone()).collect(), fine: fine.len() }
    }

    /// The facade: the one function a binary or an integration test calls.
    /// Returns `Ok(true)` when something has expired.
    pub fn run(
        args: &[String],
        src: &impl Source,
        clock: &impl Clock,
        out: &mut impl Write,
    ) -> Result<bool, Error> {
        let name = args.first().ok_or(Error::Usage)?;
        let io_err = |what: &str| {
            let what = what.to_string();
            move |e: io::Error| Error::Io { what, kind: e.kind() }
        };
        let text = src.read(name).map_err(io_err(name))?;
        let report = classify(&parse(&text)?, clock.now());
        for n in &report.expired {
            writeln!(out, "EXPIRED {n}").map_err(io_err("stdout"))?;
        }
        writeln!(out, "{} fine", report.fine).map_err(io_err("stdout"))?;
        Ok(!report.expired.is_empty())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        struct FixedClock(u64);
        impl Clock for FixedClock {
            fn now(&self) -> u64 { self.0 }
        }
        struct MemSource(Option<&'static str>);
        impl Source for MemSource {
            fn read(&self, _: &str) -> io::Result<String> {
                self.0.map(String::from).ok_or_else(|| io::ErrorKind::NotFound.into())
            }
        }

        fn run_with(data: Option<&'static str>) -> (Result<bool, Error>, String) {
            let mut out = Vec::new();
            let r = run(&["f".into()], &MemSource(data), &FixedClock(1000), &mut out);
            (r, String::from_utf8(out).unwrap())
        }

        #[test]
        fn end_to_end_without_a_disk() {
            let (r, out) = run_with(Some("# c\na, 500\nb,99999\n"));
            assert_eq!((r, out.as_str()), (Ok(true), "EXPIRED a\n1 fine\n"));
        }

        #[test]
        fn errors_carry_context() {
            let bad = Error::Parse { line: 1, reason: "expected `name,timestamp`" };
            assert_eq!(run_with(Some("a;1")).0, Err(bad));
            let gone = Error::Io { what: "f".into(), kind: io::ErrorKind::NotFound };
            assert_eq!(run_with(None).0, Err(gone));
        }
    }
}

// Adapters: the only code that touches the real world.
mod adapters {
    use super::expiry::{Clock, Source};
    use std::time::{SystemTime, UNIX_EPOCH};

    pub struct SystemClock;
    impl Clock for SystemClock {
        fn now(&self) -> u64 {
            SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
        }
    }

    pub struct FsSource;
    impl Source for FsSource {
        fn read(&self, name: &str) -> std::io::Result<String> {
            std::fs::read_to_string(name)
        }
    }
}

// The imperative shell: wire, run, translate the result to an exit code.
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut stdout = std::io::stdout().lock();
    match expiry::run(&args, &adapters::FsSource, &adapters::SystemClock, &mut stdout) {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::from(1),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}
```

Run `rustc --edition 2024 --test` on it and both tests pass with no file, no sleep and no process. Decisions worth noticing:

- The public surface is `Clock`, `Source`, `Error` and `run`. `Item`, `Report`, `parse` and `classify` are private, so you can rewrite them freely. That is the facade: one door, many rooms.
- `run` takes `&mut impl Write` for output, so stdout, a file and a `Vec<u8>` are all valid. The test asserts on the exact bytes.
- Errors are data (`Error` is `PartialEq` because it stores an `io::ErrorKind`, not the non-comparable `io::Error`), carry the line or file name, and are turned into text and an exit code only in `main`.
- Time is a parameter of the core (`classify(items, now)`), never read inside it. That is "functional core, imperative shell": the same input always gives the same `Report`.
- `main` is the only code with `ExitCode`, `eprintln!` and real adapters. It has no logic worth testing.

## Why this works in Rust

- **Privacy is per module, and the module is the layer.** Anything not `pub` cannot be reached from outside, and the compiler enforces it. Reaching past the facade is a hard error:

```rust,compile_fail E0603
mod expiry {
    mod parse {
        pub fn parse(_text: &str) {}
    }
    pub fn run() {}
}

fn main() {
    expiry::run();
    expiry::parse::parse("a,1"); // error[E0603]: module `parse` is private
}
```

- **Traits are ports with no runtime cost by default.** `run<S: Source, C: Clock>` is monomorphized: in production it is compiled against `FsSource` and `SystemClock` with calls that can be inlined; in tests against the fakes. There is no mocking framework because a fake is a ten-line struct, and the compiler checks that it fulfills the whole contract.
- **Coherence and orphan rules keep ports honest.** Your trait, your fake: a test module can implement `Clock` for a local type with no global registry or macro.
- **Ownership makes the core pure by construction.** The core takes `&str` and returns owned data. It holds no handle to anything, so it cannot perform IO even by accident.
- **`std::io` is already a port system.** `Read`, `BufRead`, `Write` and `Seek` are traits, and `Vec<u8>`, `&[u8]` and `Cursor` implement them.
- **`main` can return `ExitCode`** (or a `Result`), so the shell translates outcomes without `process::exit`, and destructors still run.

## Variants and trade-offs

| Port style | Dispatch | Use when |
|---|---|---|
| `fn f(x: &impl Port)` | static | one implementation per binary, hot path, default choice |
| `fn f(x: &dyn Port)` | dynamic | chosen from config at run time, or to avoid code bloat |
| `impl Fn(..)` | static | the port has one method |
| `Box<dyn Port>` in a struct | dynamic, owned | long-lived app object, plugins ([project 14](../projects/14-plugin-bus.md)) |

**Effects as data.** When the shell must do many things, let the core return a description and have the shell run it. The planner is a pure function you can assert against, and running it twice must be a no-op:

```rust
use std::collections::BTreeMap;

#[derive(Debug, PartialEq)]
enum Effect {
    Write(String, String),
    Remove(String),
}

/// Pure: describe the difference between what exists and what we want.
fn plan(disk: &BTreeMap<String, String>, wanted: &BTreeMap<String, String>) -> Vec<Effect> {
    let writes = wanted.iter().filter(|(k, v)| disk.get(*k) != Some(v));
    let removes = disk.keys().filter(|k| !wanted.contains_key(*k));
    writes.map(|(k, v)| Effect::Write(k.clone(), v.clone()))
        .chain(removes.map(|k| Effect::Remove(k.clone())))
        .collect()
}

/// Shell: the only place effects happen (a real one calls `std::fs`).
fn apply(effects: Vec<Effect>, disk: &mut BTreeMap<String, String>) {
    for e in effects {
        match e {
            Effect::Write(k, v) => disk.insert(k, v),
            Effect::Remove(k) => disk.remove(&k),
        };
    }
}

fn main() {
    let map = |kv: &[(&str, &str)]| kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let mut disk = map(&[("a", "1"), ("old", "x")]);
    let wanted = map(&[("a", "1"), ("b", "2")]);
    let effects = plan(&disk, &wanted);
    assert_eq!(effects, [Effect::Write("b".into(), "2".into()), Effect::Remove("old".into())]);
    apply(effects, &mut disk);
    assert!(plan(&disk, &wanted).is_empty());
}
```

**Hand-written spies instead of mock libraries.** To check *interactions* (who was notified), write a recorder with `RefCell`. One generic function with `?Sized` serves a concrete type and a `&dyn`, and a one-method port can be a closure:

```rust
use std::cell::RefCell;

trait Notifier {
    fn send(&self, to: &str);
}

/// A hand-written spy: records calls so a test can assert on them.
#[derive(Default)]
struct Spy(RefCell<Vec<String>>);
impl Notifier for Spy {
    fn send(&self, to: &str) {
        self.0.borrow_mut().push(to.to_string());
    }
}

// `?Sized` lets one function take a concrete type or a `&dyn Notifier`.
fn alert<N: Notifier + ?Sized>(n: &N, names: &[&str]) {
    names.iter().for_each(|name| n.send(name));
}

// A single-method port needs no trait at all.
fn alert_fn(mut send: impl FnMut(&str), names: &[&str]) {
    names.iter().for_each(|name| send(name));
}

fn main() {
    let spy = Spy::default();
    alert(&spy, &["a", "b"]);
    let dynamic: &dyn Notifier = &spy;
    alert(dynamic, &["c"]);
    let mut seen = Vec::new();
    alert_fn(|to| seen.push(to.to_string()), &["d"]);
    assert_eq!(*spy.0.borrow(), ["a", "b", "c"]);
    assert_eq!(seen, ["d"]);
}
```

Trade-offs and when not to do this:

- Do not introduce a port for something with one implementation and no test that needs a second. `std::fs::read_to_string` inside a thin adapter is fine; a `FileSystem` trait wrapping all of `std::fs` is not.
- Do not make a port wider than the core needs. `Source::read` is one method. A trait of twelve methods makes every fake a chore and leaks the adapter's shape.
- Generic ports spread type parameters through every signature. If three ports appear everywhere, group them in one `struct Env<'a> { clock: &'a dyn Clock, .. }` and pass that.
- Separate crates (a workspace with a `lib` and a thin `bin`) enforce the layers at the dependency level. For most projects a library target (`src/lib.rs`) plus `src/main.rs` in one package is enough, and integration tests in `tests/` can only see the public facade, which is exactly what you want them to exercise.
- Keep the library's error type free of `Box<dyn Error>` so callers can `match`. Convert to a trait object only in `main` ([design 03](03-error-design-layers.md)).

## Seen in the standard library

```rust
use std::io::{self, BufRead, Cursor, Write};

// The ports are std traits; the caller picks the real file or a fake.
fn count_nonblank(input: impl BufRead) -> io::Result<usize> {
    input.lines().try_fold(0, |n, l| Ok(n + usize::from(!l?.trim().is_empty())))
}

fn greet(out: &mut impl Write, name: &str) -> io::Result<()> {
    writeln!(out, "hello, {name}")
}

fn main() -> io::Result<()> {
    assert_eq!(count_nonblank(Cursor::new("a\n\n b \n"))?, 2);
    assert_eq!(count_nonblank(&b"x\ny\n"[..])?, 2);
    let mut buf = Vec::new();
    greet(&mut buf, "ada")?;
    assert_eq!(buf, b"hello, ada\n");
    greet(&mut io::stdout().lock(), "world") // the same code at the real edge
}
```

- `std::io::{Read, BufRead, Write}` are ports: `BufReader<File>`, `&[u8]`, `Cursor`, `Stdout` and `Vec<u8>` are interchangeable adapters, so I/O code is written once and tested in memory.
- `std::process::ExitCode` and `Termination` exist so that `fn main() -> ExitCode` (or `Result`) is the shell and `process::exit` is rarely needed.
- `std::env::args` and `std::fs` are the raw edge. Library code should receive their results as arguments, not call them.
- `HashMap<K, V, S: BuildHasher>` and `Iterator` are the same idea inside the core: the algorithm is written against a trait and the caller supplies the capability.

## Apply it

1. In [project 06](../projects/06-tomlite.md), move all `std::fs`, `std::env` and `process::exit` into `main.rs`, and make `lib.rs` expose one `fn check(source: &str, name: &str) -> Result<Doc, Diagnostic>`. *Self-check*: can a test assert the exact rendered caret diagnostic as a `String` with no file?
2. In [project 19](../projects/19-chatd.md), the hub owns all state and talks through channels. Treat the TCP stream as a port (`Read + Write`) and drive a full chat session from a pair of in-memory buffers. *Self-check*: which part of the hub cannot be tested this way, and which layer should own it?
3. In [project 29](../projects/29-lsmlite.md), put the WAL and SSTable writers behind generic `W: Write + Seek`. Run crash-recovery tests with a fake that fails after N bytes. *Self-check*: why is a failing `Write` easier to build than a failing disk, and what does the test prove that a real-file test cannot?
4. In [project 30](../projects/30-gitlet.md), split `gitlet` into a library and a thin CLI, then write `plan`-style functions for `checkout` that return a `Vec<Effect>`. *Self-check*: what does `checkout` look like if the pure planner is wrong but the shell is right, and which one fails the idempotence assertion?

## Checklist

- Can I run the whole program's logic in a test with no files, no network, no clock and no subprocess?
- Is `main` only wiring, argument parsing and exit codes?
- Is the public surface of the library the smallest set of items a caller needs, with everything else private?
- Does each port have the fewest methods the core really needs?
- Do the core functions take time, randomness and configuration as parameters instead of reading them?
- Do errors carry context as data and become text and exit codes only at the edge?
- Is a fake or a spy enough, or am I adding a port or mocking library out of habit?
