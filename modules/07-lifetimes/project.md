# Module 07 Project — `logq`: a zero-copy log query engine

You will build, by hand, a small command-line tool that loads a structured log file **once**,
parses it **without copying any text**, indexes it, and answers queries written in a tiny query
language. Every piece of the module shows up: structs holding references, iterators that yield
borrowed slices, borrowed error types, two independent lifetimes (the log text and the query
text), `'static` at thread and `Box<dyn Error>` boundaries, the entry API, split borrows, indices
instead of references, and an owner-plus-view design to work around self-reference.

Std only. Put it in its own crate outside the curriculum workspace
(`cargo new --bin /path/to/logq`) or in a scratch directory.

## Input format

One record per line, `key=value` pairs separated by spaces. Values may be double-quoted (no
escapes in the base version). Blank lines and lines starting with `#` are ignored.

```text
ts=2026-01-03T10:00:01Z level=info svc=api msg="request ok" status=200 ms=12
ts=2026-01-03T10:00:02Z level=warn svc=db msg="slow query" ms=870
ts=2026-01-03T10:00:02Z level=error svc=api msg="upstream timeout" status=504 ms=3000
```

## Query language

```text
query  := clause ( "and" clause )* ( "|" "count" | "|" "top" field NUMBER )?
clause := field op value
op     := "=" | "!=" | ">" | "<"        (">" and "<" compare as integers)
value  := bare-word | "quoted string" | NUMBER
```

Examples: `level=error and svc=api`, `ms>500 | count`, `status!=200 | top svc 3`.

## Requirements

1. **Zero-copy records.** `Record<'a>` stores `Vec<(&'a str, &'a str)>` (or a fixed set of
   well-known fields plus extras). No `String` per field. `Record::get(&self, key: &str) ->
   Option<&'a str>`: the key is unrelated to the output lifetime.
2. **Line parser as an iterator.** `Fields<'a>` implements `Iterator<Item = Result<(&'a str,
   &'a str), ParseError<'a>>>` over one line, handling quoted values.
3. **Borrowed errors.** `ParseError<'a> { line_no: usize, line: &'a str, kind: ErrorKind }`, which
   implements `Display` and `std::error::Error`. `main` converts it to an owned error at the
   boundary (it must end up in `Box<dyn Error + Send + Sync + 'static>`). Explain in a comment
   why the borrowed error cannot be boxed directly.
4. **Query lexer and parser with their own lifetime.** `Lexer<'q>` yields `Token<'q>`; `Query<'q>`
   holds borrowed field names and values from the query string. Evaluating a query against
   `Records<'a>` returns results borrowing **only** `'a` (records), never `'q`, so the query string
   can be dropped before results are printed. Prove it with a test.
5. **Index.** `Index<'a>` maps `field -> value -> Vec<RecordId>` using
   `HashMap<&'a str, HashMap<&'a str, Vec<RecordId>>>`, built with the entry API. Equality
   clauses on indexed fields use the index; other clauses scan.
6. **Indices, not references, between structures.** `RecordId(u32)` handles everywhere; no
   `&Record` stored inside another long-lived structure.
7. **Owner plus view.** `LogFile` owns the `String` loaded from disk. `LogFile::view(&self) ->
   LogView<'_>` parses on demand and returns the borrowing structures. Do not try to store
   `Record<'a>` inside `LogFile` (write a comment explaining why that would be self-referential).
8. **Result cache.** `QueryCache` keyed by the *normalized query text* (`String`) and storing
   `Vec<RecordId>`; `get_or_run(&mut self, q: &str, view: &LogView<'_>) -> &[RecordId]`. Hit/miss
   counters are updated inside the entry match (split borrow).
9. **Parallel parse.** Parse chunks of lines on several threads with `std::thread::scope`,
   borrowing the text, and merge the results in order. No `'static`, no `Arc`, no cloning of text.
10. **CLI.** `logq <file> '<query>'` prints matching lines (or the count / top-N table) and exits
    non-zero with a readable message on parse errors (including the offending line).

## Milestones (aligned with the README day plan)

| Milestone | Day | Deliverable |
|---|---|---|
| M1 | 2 | `Fields<'a>` iterator and `Record<'a>` with tests: quoting, empty values, `get` lifetimes |
| M2 | 3–4 | `ParseError<'a>`, whole-file parser returning `Result<Vec<Record<'a>>, ParseError<'a>>`, owned conversion in `main`; `LogFile` / `LogView<'_>` |
| M3 | 5–6 | `Lexer<'q>`, `Query<'q>`, evaluation returning `impl Iterator<Item = RecordId> + use<'a, ...>` or a named iterator; test that results outlive the query string |
| M4 | 7 | `Index<'a>` via entry API, `QueryCache` with hit/miss counters, `count` and `top` |
| M5 | 8 | scoped-thread parallel parse, CLI polish, benchmark against a version that uses `String` fields |

## Acceptance criteria

- `cargo clippy --all-targets -- -D warnings` is clean; `cargo test` passes with at least 30 tests,
  including:
  - a test where the query `String` is dropped before results are used;
  - a test that every field slice points inside the original buffer (compare `as_ptr()` ranges);
  - a test that a parse error reports the right `line_no` and the trimmed offending line;
  - cache tests: the second identical query is a hit and does not re-run evaluation.
- **No per-field allocation**: wrap the global allocator in a counting allocator (a
  `#[global_allocator]` struct that forwards to `std::alloc::System` and increments an
  `AtomicUsize`). Parsing a 10,000-line file must allocate O(number of records) times (the
  per-record `Vec`), not O(number of fields). Print the count in a test or debug command.
- No `unsafe`, no `Rc`/`RefCell`, no `.clone()` of text data (cloning `RecordId`s is fine).
- Every explicit lifetime annotation in the code is necessary (`clippy::needless_lifetimes` clean),
  and every struct that borrows says so in its docs ("borrows the log text for `'a`").
- A `DESIGN.md` of at most one page that answers: which types have lifetimes and why; where the
  `'static` boundary is; which borrow-checker errors you hit, and which playbook move fixed each.

## Stretch goals

1. **`Cow<'a, str>` values** to support escape sequences in quoted values (`\"`, `\\`): borrow
   when there are no escapes, allocate only when there are. Measure how often each path happens.
2. **Interned field names**: an `Interner` that maps `&'a str -> FieldId(u16)` and stores field ids
   in records instead of `&str` keys (cuts `Record` size). Compare `size_of::<Record>()` before
   and after.
3. **Streaming mode**: read stdin line by line with a reusable `String` buffer. You will find that
   `Iterator` cannot lend (as in `broken/b15`). Design a `next_record(&mut self) -> Option<Record<'_>>`
   API and drive it with `while let`.
4. **Generic predicate pipeline**: compile the query into `Vec<Box<dyn for<'r> Fn(&Record<'r>) ->
   bool>>` and benchmark it against an `enum Clause` interpreter.
5. **Polonius experiment**: write the natural "return cached result or compute" code that NLL
   rejects, confirm that `rustc +nightly -Zpolonius` accepts it, and document the stable
   workaround you shipped.
6. **`self_cell` comparison** (outside the std-only rule): rewrite `LogFile` + `LogView` as a single
   self-referential type using the `self_cell` crate, and list the trade-offs.
