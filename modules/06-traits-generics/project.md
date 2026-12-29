# Module 06 — Project: `tracelite`, a pluggable structured logger

**Estimated time:** 6–10 hours over the module's days 4–9 (milestones are listed in the README day plan).
**Where:** a new library crate outside this repo's workspace (`cargo new --lib tracelite`), std only.

## Why this project

A logging library is a small system that needs nearly every idea in this module, in the places a real
library uses them:

* **dynamic dispatch** for sinks chosen at runtime from config (stdout, memory, file, ...),
* **static dispatch** for filters and formatters on the hot path, where inlining matters,
* **standard traits** for the core types (`Level: Ord + FromStr + Display`, `Value: From<..>`),
* **extension traits** (`result.log_err(&logger)?`), **sealed traits**, **blanket impls** (closures as
  filters), the **orphan rule** and **`Borrow`** for field lookups.

When you're done you'll have designed, not just used, a trait-based API, and you'll have measured the
cost of `dyn` against generics yourself.

## Requirements

### Core types

1. `enum Level { Trace, Debug, Info, Warn, Error }` with:
   * `Ord` such that `Trace < Debug < ... < Error` (derive is correct here: explain why in a comment).
   * `Display` printing uppercase (`INFO`), honoring width (`{:<5}` must pad, so use `f.pad`).
   * `FromStr`, case-insensitive (`"warn"`, `"WARN"`), with an error type implementing `std::error::Error`.
2. `enum Value { Str(String), Int(i64), Float(f64), Bool(bool) }` with `From<&str>`, `From<String>`,
   `From<i64>`, `From<i32>`, `From<f64>`, `From<bool>`, and `Display`.
3. `struct Record { level: Level, target: String, message: String, fields: Vec<(String, Value)> }` with a builder:
   `Record::new(Level::Info, "db", "connected").field("ms", 12).field("host", "a1")`. `field` takes
   `impl Into<String>` and `impl Into<Value>`.
4. `Record::get(&self, key: &str) -> Option<&Value>`.

### Sinks (dynamic dispatch)

5. A dyn-compatible `trait Sink: Send { fn write(&mut self, rec: &Record, formatted: &str); fn flush(&mut self) {} fn name(&self) -> &str; }`.
6. Built-in sinks: `StdoutSink`, `MemorySink` (keeps lines in a `Vec<String>` behind a shared handle so tests can
   read it: `Arc<Mutex<Vec<String>>>` is fine. Module 09 covers it, so just use it here), `CountingSink` (counts per level).
7. A `Logger` that owns `Vec<Box<dyn Sink>>` and can add sinks by name from a config string such as
   `"stdout,memory"` through a `SinkRegistry` (`HashMap<String, Box<dyn Fn() -> Box<dyn Sink>>>`).
   Unknown names are an error, not a panic.

### Filters and formatters (static dispatch)

8. `trait Filter { fn allows(&self, rec: &Record) -> bool; }` with:
   * `MinLevel(Level)`, `TargetPrefix(String)`.
   * Combinators as **default methods** returning concrete generic types: `a.and(b) -> And<A, B>`,
     `a.or(b) -> Or<A, B>`, `a.not() -> Not<A>` (these need `where Self: Sized`).
   * A **blanket impl** so any `Fn(&Record) -> bool` is a `Filter`.
9. `trait Format { fn format(&self, rec: &Record, out: &mut String); }` with `TextFormat`
   (`INFO  db: connected ms=12 host=a1`) and `JsonFormat` (escape `"` and `\` correctly, at least).
10. `Logger<F: Filter, M: Format>` is generic over its filter and formatter. Logging a record that fails the
    filter must not format anything (check this with a formatter that counts calls).

### Extension and sealed traits

11. `trait ResultExt<T, E> { fn log_err(self, logger: &mut Logger<..>, target: &str) -> Result<T, E>; }` implemented for
    `Result<T, E> where E: Display`. It logs at `Error` level and passes the result through unchanged, so
    `do_thing().log_err(&mut log, "db")?` works.
12. `Level` conversions to `u8` happen only through a sealed trait `AsSeverity` that downstream users can call
    but not implement.

### Quality

13. `cargo clippy --all-targets -- -D warnings` is clean. Public items have doc comments. `Debug` is
    implemented for all public types (for types holding `Box<dyn Sink>`, implement it manually, e.g. by listing
    sink names).

## Milestones

| # | Day | Deliverable |
|---|---|---|
| 1 | 4 | Core types (1–4) with full tests: `Level` ordering, `FromStr`/`Display` round trip for all levels, `Value` conversions, the builder |
| 2 | 6 | Sinks (5–7) + a `Logger` with a hardcoded filter/format. Integration test: config `"memory,counting"` → log 5 records → assert the memory contents and counts |
| 3 | 8 | Generic filters/formatters (8–10), closure filters, `ResultExt` (11), sealed trait (12) |
| 4 | 9 | Benchmark + write-up (below), clippy clean, docs |

## Acceptance criteria

* `Logger::new(MinLevel(Level::Warn).and(TargetPrefix("db".into())), TextFormat)` logs only
  `Warn`/`Error` records whose target starts with `db`.
* A closure works as a filter: `Logger::new(|r: &Record| r.get("user").is_some(), JsonFormat)`.
* `"Warn".parse::<Level>()? == Level::Warn`, `format!("{:<5}|", Level::Info) == "INFO |"`.
* `Record::new(..).field("n", 3).field("ok", true).get("ok")` is `Some(&Value::Bool(true))` and the lookup does
  not allocate.
* Adding a sink by an unknown name returns `Err` with a message naming the sink.
* Filtered-out records cause **zero** formatter calls (test with a counting formatter).
* A `compile_fail` doc test shows that implementing `AsSeverity` outside the crate fails.
* A short `DESIGN.md` (half a page) answers: why sinks are `dyn` but filters are generic; what would change if
  sinks were generic (`Logger<S: Sink>`); which traits are dyn compatible and why `Filter::and` needs
  `where Self: Sized`.

## Benchmark task (milestone 4)

Write a `#[test] #[ignore]` (or a small `main` in `examples/`) that logs 1,000,000 records through
(a) `Logger<MinLevel, TextFormat>` (generic) and (b) the same logger with filter and formatter erased as
`Box<dyn Filter>` / `Box<dyn Format>` (you'll need `impl Filter for Box<dyn Filter>` forwarding impls).
Use a `MemorySink` that just counts bytes. Time both in `--release` with `std::time::Instant`, and use
`std::hint::black_box` on the records. Report the numbers and explain them in `DESIGN.md`. Expect the
difference to be small when formatting dominates and larger for filter-only workloads where most records
are rejected. Show it.

## Stretch goals

1. **Enum dispatch for sinks:** `enum AnySink { Stdout(StdoutSink), Memory(MemorySink), Custom(Box<dyn Sink>) }`.
   Keep extensibility through the `Custom` variant and benchmark it.
2. **Spans:** `logger.span("request", [("id", 7.into())])` returns a guard that implements `Drop` and logs
   `"request closed"` with elapsed time when dropped (RAII via `Drop`).
3. **Zero-allocation formatting:** format into a reusable `String` buffer owned by the logger (`clear()` per
   record) and prove with a counting global allocator (preview of module 13) that steady-state logging
   doesn't allocate.
4. **`Borrow`-based field interning:** store field keys as `Box<str>` and look up with `&str`. Then try
   `Cow<'static, str>` so static keys (`"user"`) never allocate.
5. **Trait upcasting:** make `trait Sink: Any` and add `Logger::sink::<MemorySink>() -> Option<&MemorySink>`
   via `&dyn Sink → &dyn Any → downcast_ref` (needs Rust 1.86+).
