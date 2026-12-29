# Module 05 Project: `logq`, an in-memory access-log query engine

Build a small command-line tool that ingests web-server access logs and answers analytical queries: top endpoints, status breakdowns, latency percentiles, traffic over time windows, and suspicious clients. It's the kind of tool you would otherwise write in Python with pandas. Here you build it with std collections, iterator pipelines, and closures, and it should run fast enough to chew through a million lines in about a second in release mode.

You build this yourself, from an empty crate. **Std only** (no crates.io dependencies). Suggested location, outside the course workspace: `cargo new logq` (or put it under `modules/05-collections-iterators-closures/project/` if you want it versioned alongside the course; it is not a workspace member).

Expected effort: about 2 days at 1.5–3 h/day (days 8–9 of the module plan), plus stretch goals if you want them.

---

## Input format

One record per line, space-separated:

```text
<unix_ts_secs> <client_ip> <method> <path> <status> <latency_ms> <bytes>
1735300000 10.0.0.7 GET /api/users 200 12 512
1735300001 10.0.0.9 POST /api/login 401 30 128
1735300001 10.0.0.7 GET /api/users?id=3 200 9 498
```

- `path` may contain a query string. Group endpoints by the part before `?`.
- Lines may be malformed (wrong field count, non-numeric status, ...). Malformed lines must **not** abort the run. They are counted and reported with their line numbers.
- Lines are *mostly* in timestamp order, but not strictly: occasional out-of-order lines happen.

Write a tiny generator too (`logq gen <n> <seed>`), using your own xorshift PRNG from module 01/02 style code, so you can produce 1,000,000-line test files without any dependencies.

---

## Requirements

### R1: Parsing (iterators + `Result`)
- `fn parse_line(line: &str) -> Result<Record, ParseError>`, where `ParseError` is an enum naming the field that failed (module 04 style, implements `Display` and `Error`).
- `struct Record { ts: u64, ip: Ipv4Addr (std::net), method: Method (enum), path: String, status: u16, latency_ms: u32, bytes: u64 }`.
- A `Records<R: BufRead>` **custom iterator** that yields `(line_no, Result<Record, ParseError>)`, reusing one `String` buffer across lines via `read_line` + `clear()` (no per-line allocation for the line itself).
- A strict mode (`--strict`) that collects into `Result<Vec<Record>, (usize, ParseError)>` and fails on the first bad line, using `collect`, not a manual loop.

### R2: Queries (collections)
Each query is a function over `&[Record]` (or an iterator), with tests:

| Command | Output | Required structure |
|---|---|---|
| `top-paths -k N` | N most-hit endpoints, count desc then path asc | `HashMap` + entry API; **bounded `BinaryHeap<Reverse<..>>`** of size N (O(n log k)) |
| `status` | count per status code, ascending code; plus a 2xx/3xx/4xx/5xx summary | `BTreeMap<u16, usize>` |
| `latency [--path P]` | p50 / p95 / p99 / max latency | `Vec` + `select_nth_unstable` (explain in a comment why that beats a full sort) |
| `range FROM TO` | number of requests and bytes in `[FROM, TO]` | a `BTreeMap<u64, Vec<usize>>` time index built once, queried with `range(..)` |
| `rpm` | peak requests-per-minute over a **sliding** 60 s window, and when it happened | `VecDeque<u64>` of timestamps (push back, pop front while older than `t - 60`) |
| `suspects -t T` | IPs with > T failed logins (401 on `/api/login`) within any 5-minute window | `HashMap<Ipv4Addr, VecDeque<u64>>` |
| `uniq-ips` | number of distinct client IPs | `HashSet` (and print the time it took vs `sort_unstable + dedup` on a `Vec<u32>`) |

### R3: Filters as closures
- `--where` clauses build a pipeline of predicates: `status>=500`, `method=GET`, `path^=/api` (prefix), `latency>100`, `ip=10.0.0.7`.
- Parse each clause into a `Box<dyn Fn(&Record) -> bool>`, store them in a `Vec`, and apply with `records.iter().filter(|r| preds.iter().all(|p| p(r)))`.
- Write a `fn and(a: impl Fn(&Record) -> bool, b: impl Fn(&Record) -> bool) -> impl Fn(&Record) -> bool` combinator, and explain in a comment when you'd use it instead of the `Vec<Box<dyn Fn>>`.

### R4: Output
- Deterministic output, always. No result may depend on `HashMap` iteration order (sort, or use `BTreeMap`).
- Build output text with `String::with_capacity` + `write!`. No `+= &format!`.

### R5: Quality
- `cargo clippy --all-targets -- -D warnings` is clean, and also try `-W clippy::pedantic` and fix whatever is reasonable.
- At least 25 unit tests, including malformed-input tests and window-boundary tests (exactly 60 s apart: in or out? Decide, document, test).
- No `unwrap()` on user input paths. `unwrap` is only allowed where an invariant guarantees success, and needs a comment saying why.

---

## Milestones

1. **Parse and count.** `Record`, `ParseError`, `parse_line` with tests; the `Records` iterator; `logq stats file.log` prints total, ok, and malformed counts plus the first 5 malformed line numbers.
2. **Point queries.** `top-paths`, `status`, `uniq-ips`. Unit tests use small inline logs (`&str` literals through `Cursor`/`as_bytes()`, since `&[u8]` implements `BufRead`).
3. **Ordered and windowed queries.** `latency`, `range`, `rpm`, `suspects`. Property-style tests: compare `rpm`'s sliding window against an O(n²) brute-force implementation on random generated data.
4. **Filters.** The `--where` parser producing `Box<dyn Fn>` predicates; combine with every query (`logq top-paths -k 5 --where status>=500`).
5. **Performance pass.** Generate 1,000,000 lines; time each command with `std::time::Instant` in `--release`. Then:
   - pre-size collections where you can,
   - try `sort_unstable_by_key` vs `sort_by_key`, and `HashSet<u32>` (IP as `u32`) vs `HashSet<Ipv4Addr>` vs sort+dedup,
   - profile one command with `samply record ./target/release/logq ...` and write down the top 3 hot functions.

   Record the numbers in a `PERF.md` table (before/after).

---

## Acceptance criteria

- [ ] `logq gen 1000000 42 > big.log` then `logq top-paths -k 10 big.log` completes in **< 1.5 s** in release on a modern laptop (parsing included).
- [ ] Malformed lines are reported with correct 1-based line numbers, and the run continues; `--strict` exits non-zero on the first one, naming line and field.
- [ ] `top-paths` with the heap gives **exactly** the same output as the sort-everything version (tested).
- [ ] `rpm` matches the brute-force oracle on 100 random inputs (tested).
- [ ] `range` uses `BTreeMap::range` (no linear scan), and the boundaries are inclusive and tested.
- [ ] Output is byte-for-byte identical across runs (run twice and `diff`).
- [ ] Clippy-clean with `-D warnings`; at least 25 tests; no `unwrap` on input-dependent paths.
- [ ] Every query function takes `&[Record]` or `impl IntoIterator`, never `&Vec<Record>`.

---

## Stretch goals

1. **Streaming mode:** compute `status`, `uniq-ips`, and `rpm` in one pass over `Records` without ever building a `Vec<Record>` (constant memory except for the sets). Compare memory use (`/usr/bin/time -l` on macOS).
2. **Interning:** paths repeat a lot, so intern them into a `HashMap<String, u32>` + `Vec<String>` and store `path_id: u32` in `Record`. Measure the speedup and memory saving.
3. **Hasher experiment:** write a simple FxHash-style `Hasher` + `BuildHasherDefault` yourself (std-only, about 20 lines) and compare `top-paths` and `uniq-ips` timings with SipHash. Write a paragraph on why you would *not* use it for an internet-facing service.
4. **Out-of-order tolerance:** make `rpm` correct even when lines arrive up to 5 s late, using a small `BinaryHeap<Reverse<u64>>` reorder buffer.
5. **Generic query trait preview:** define `trait Query { type Output; fn feed(&mut self, r: &Record); fn finish(self) -> Self::Output; }` and run several queries in one pass (this previews module 06).
6. **Top-k with ties:** return *all* paths tied with the k-th count, still in O(n log k).

---

## Self-review checklist (before calling it done)

- Did I pick each collection for a reason I can say in one sentence?
- Is there any `v.remove(0)`, `contains_key` + `insert`, or `.collect()` immediately followed by `.into_iter()`?
- Did any closure end up as `Box<dyn Fn>` where `impl Fn` would do?
- Is any `HashMap` order leaking into output?
- Which loop did I keep as a `for` loop on purpose, and why?
