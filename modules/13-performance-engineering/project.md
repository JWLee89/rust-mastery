# Module 13 — Project: `logcrunch`, a log analyzer made 20x faster with measurements

You will build a command-line tool that reads a large web-server access log and prints summary
statistics. First you write a **deliberately naive** version that is obviously correct. Then you
make it fast **one measured step at a time**, writing down every result in a performance journal.
What you hand in is the journal plus a fast binary whose output is byte-for-byte identical to the
naive one.

This is the whole module in one program: a benchmark harness, profiling, allocation removal,
byte-level parsing, lookup tables instead of hashing, faster hashing, buffered output, data
layout, scoped-thread parallelism, and release-profile tuning. It is also exactly what makes a
slow parsing-and-aggregation program go from 2 s to 20 ms.

Std-only is the default (the generator, harness and analyzer all need nothing else). A stretch goal
lets you compare against crates (`rayon`, `memchr`, `rustc-hash`, `criterion`).

---

## 1. The input format

Each line is one request, with fields separated by a single space:

```text
<unix_ts> <ipv4> <method> <path> <status> <bytes> <latency_us>
1735430400 192.168.4.17 GET /api/users/42 200 5123 834
1735430400 10.0.0.3 POST /api/orders 201 88 12011
1735430401 172.16.9.250 GET /static/app.js 304 0 95
```

- `unix_ts`: u32 seconds, non-decreasing across the file.
- `ipv4`: dotted quad.
- `method`: one of `GET POST PUT DELETE PATCH HEAD OPTIONS`.
- `path`: ASCII, no spaces, at most 200 bytes.
- `status`: three-digit HTTP status in 100..=599.
- `bytes`: u64 response size.
- `latency_us`: u32 microseconds.
- Lines end in `\n`; the last line may or may not have one. Blank lines are ignored.
- A line that does not match the format is a **malformed line**: count it, skip it, and never panic.

## 2. Required output

The program is run as `logcrunch <file>` and prints exactly this report to stdout (the numbers here
are only an example):

```text
lines 10000000
malformed 12
bytes_total 51234567890
status 200 7012345
status 201 400123
status 304 1500000
status 404 1087520
methods GET=8000000 POST=1500000 PUT=300000 DELETE=100000 PATCH=50000 HEAD=40000 OPTIONS=9988
latency_p50_us 812
latency_p99_us 15873
latency_max_us 999871
unique_ips 65012
top_paths
  1834221 /api/users
  901223 /static/app.js
  ...                      (10 rows in total)
busiest_second 1735431234 812
```

Exact rules (these make the output deterministic, so you can `diff` naive against fast):

1. `status` rows: only statuses with a non-zero count, in ascending numeric order.
2. `methods`: always all 7, in the order listed above.
3. Percentiles use the **nearest-rank** method: sort the latencies of valid lines; `pN` is the
   element at index `ceil(N/100 * n) - 1` (and 0 if there are no valid lines).
4. `top_paths`: the path is normalized by **dropping every path segment that is all digits**
   (`/api/users/42` and `/api/users/7` both count as `/api/users`; `/` stays `/`). Print the 10
   most frequent, ordered by count descending, then by path ascending (byte order) to break ties.
   Print fewer rows if there are fewer distinct paths.
5. `busiest_second`: the timestamp with the most requests, smallest timestamp on ties, then its count.

## 3. Milestones

Each milestone ends with a **journal entry** (`JOURNAL.md` in your project): what you changed,
your hypothesis, the before/after median and spread, and what the profiler showed. A change that
did not help is still a journal entry, and you revert it.

### Milestone 0 — Generator and naive baseline (day 3-4, ~1.5 h)

- `gen` binary: `gen <lines> <seed> > access.log`. Use a tiny PRNG you write yourself (xorshift64* or
  a PCG; no `rand` crate) so the file is reproducible. Make the distribution realistic: a few hot
  paths (Zipf-like), mostly 200s, about 0.0001% malformed lines (truncated, bad numbers, unknown
  method), plus some `\r\n` line endings.
- Generate a 1 M line file for development and a 10 M line file (about 600 MB) for measurements.
- `logcrunch` naive version, written as plainly as you can: `read_to_string`, `lines()`,
  `split(' ').collect::<Vec<String>>()`, `str::parse`, `HashMap<String, u64>` everywhere,
  `format!` per output line, `println!`. **Don't optimize anything yet.**
- Put an integration test on a hand-written 30-line fixture with the expected report checked in.
  This test guards every optimization that follows.

### Milestone 1 — Measure and profile (day 4, ~1 h)

- Add a `bench.sh` (or a small Rust bench binary) that runs the analyzer 10 times on the 10 M file
  after 2 warmup runs, and prints min / median / max wall time. The harness from ex01 is a good
  base. Watch out for the OS page cache: warm runs and cold runs differ hugely, so measure warm and
  say so in the journal.
- Profile with `samply record ./target/release/logcrunch access.log` (or `cargo flamegraph`).
  Name the top 3 functions by self time in your journal. You'll usually see `malloc`/`free`,
  `HashMap` hashing (SipHash), UTF-8 validation and the float or integer parsing.
- Estimate the floor: how long does `cat access.log > /dev/null` take, and how long does a loop
  that just counts `\n` bytes take? That's your "speed of light". Write down how far you are from it.

### Milestone 2 — Allocation and parsing (day 5, ~1.5 h)

- Read the file as bytes (`std::fs::read` into a `Vec<u8>`), with no `String` and no UTF-8
  validation of the whole file.
- Split lines and fields on bytes, without collecting into a `Vec`: walk the line once with an
  index or a `split(|&b| b == b' ')` iterator over `&[u8]` (ex08).
- Parse integers with a hand-written byte loop that returns `Option` (ex08). Parse the IPv4 into a
  `u32` (`a << 24 | b << 16 | c << 8 | d`). Don't keep the text.
- Turn the method into a `u8` index with a `match` on the byte slice.
- Normalize paths **without allocating** where possible: build the normalized key in one reused
  `Vec<u8>` buffer (cleared per line, ex03), and only allocate when a path is new.
- Use `BufWriter` around a locked stdout and `write!` for the report (ex11).
- Journal: the speedup per step, and the allocation count before and after (use the counting global
  allocator from `alloc_counter.rs` in the exercises, or Instruments' Allocations template).

### Milestone 3 — Data structures (day 6, ~1.5 h)

- `status`: a `[u64; 600]` array indexed by status (ex09), not a map.
- `methods`: a `[u64; 7]`.
- `busiest_second`: timestamps are non-decreasing, so you only need a running "current second /
  current count / best so far". No map is needed at all. (Ask yourself which other aggregates can
  be streamed like this.)
- `unique_ips`: compare (a) `HashSet<u32>` with SipHash, (b) the same with an FxHash-style hasher
  you write yourself (ex15), and (c) a 2^32-bit bitset (512 MiB, too big!) versus a bitset over only
  the observed /16 prefixes, or sort-and-dedup of a `Vec<u32>` at the end. Measure all of them and
  keep the winner. Explain in the journal *why* it won (cache misses? memory?).
- `top_paths`: `HashMap<Box<[u8]>, u64>` with the Fx hasher, keyed by the normalized path. Look
  things up by `&[u8]` (works through `Borrow`) so a hit never allocates. At the end, partial-sort
  the entries with `select_nth_unstable_by` before sorting only the top 10.
- Latencies: you need all of them for exact percentiles. Store them in a `Vec<u32>` (not `u64`:
  half the bandwidth, see README 3.6) reserved with a capacity estimate, and use
  `select_nth_unstable` for p50/p99 rather than a full sort. Bonus: latencies above about
  1,000,000 us are rare, so a counting histogram `[u32; 1_000_001]` with an overflow `Vec` gives
  exact percentiles in O(n) with no sort.

### Milestone 4 — Parallelism and build tuning (day 7, ~1.5 h)

- Split the byte buffer into `T` chunks (`T = std::thread::available_parallelism()`), moving each
  split point forward to the next `\n` so no line is cut in two. Process each chunk in a
  `std::thread::scope` thread (ex17) into a per-thread `Stats` struct, then **merge**. Design
  `Stats::merge(&mut self, other: Stats)` so that every aggregate is mergeable. `busiest_second` is
  the tricky one: a second can span a chunk boundary, so carry each chunk's first and last second
  separately.
- Measure the speedup for T = 1, 2, 4, 8 and compare it with Amdahl's law (ex01): what fraction is
  serial (reading the file, merging, the percentile selection, printing)?
- Release profile: try `lto = "fat"`, `codegen-units = 1`, `panic = "abort"` and
  `RUSTFLAGS="-C target-cpu=native"`, one at a time, and journal each.
- Look at the assembly of your hot field parser (`cargo asm` or godbolt) and confirm that the
  inner loop has no bounds-check panics left (search for `panic_bounds_check`).

## 4. Acceptance criteria

- [ ] `diff <(naive access.log) <(logcrunch access.log)` is empty on the 1 M and 10 M files and
      on the fixture. The fixture test passes in `cargo test`.
- [ ] Malformed lines (including a 0-byte file, a file with only `\n`, a last line with no `\n`,
      `\r\n` endings, a status of `999`, a 30-digit byte count) are counted and never panic. Write
      one test per case.
- [ ] The optimized single-threaded version is **at least 10x faster** than the naive version on
      the 10 M file (warm cache, release build). The parallel version is **at least 20x faster**
      on a machine with 8 or more cores. (Typical results: naive about 6-10 s; tuned single
      thread under 0.6 s; parallel under 0.2 s. Your hardware will differ: the ratio is what counts.)
- [ ] Peak heap usage is no more than about 1.5x the file size plus the per-path table (check
      with `/usr/bin/time -l` on macOS: "maximum resident set size").
- [ ] `cargo clippy --all-targets -- -D warnings` is clean, with no `unsafe` in the analyzer.
- [ ] `JOURNAL.md` has an entry for every milestone, with numbers (median and spread) for every
      change, including at least one change that made things **slower** and was reverted.

## 5. Stretch goals

1. **Streaming instead of slurping.** Process the file in 1 MiB blocks from a `BufReader` (or
   `Read::read` into a reused buffer), carrying the partial last line into the next block. Memory
   use should become flat regardless of file size. Is it faster or slower than `fs::read`, and why?
2. **Memory map.** Compare with the `memmap2` crate (this needs `unsafe` and a crate: put it behind
   a cargo feature).
3. **Crates vs hand-rolled.** Swap in `memchr` for newline search, `rustc-hash` for your Fx hasher,
   and `rayon`'s `par_chunks` plus `reduce` for your threads. Measure each. Which hand-rolled piece
   was already as good as the crate?
4. **SWAR newline search.** Find `\n` 8 bytes at a time in a `u64` with the "has zero byte" trick
   (`(x - 0x0101..01) & !x & 0x8080..80`) and compare it with the byte loop and with `memchr`.
5. **criterion.** Move the field parser and the path normalizer into a library crate and benchmark
   them with criterion, so you get statistically sound comparisons of small changes.
6. **PGO.** Build with profile-guided optimization (`cargo pgo` or the manual
   `-Cprofile-generate` / `-Cprofile-use` flow from the rustc book) and journal the gain.
7. **Transfer.** Take the slowest program you have written (a puzzle solver, a kata, a past project) and apply the same loop: baseline,
   profile, journal, optimize. Aim for under 10 ms per part.

## 6. Hints (read only when stuck)

<details><summary>Splitting the buffer into line-aligned chunks</summary>

```rust
fn split_points(buf: &[u8], parts: usize) -> Vec<usize> {
    let mut points = vec![0];
    for i in 1..parts {
        let mut p = (buf.len() * i / parts).max(*points.last().unwrap());
        // Advance to just after the next newline (or the end of the buffer).
        match buf[p..].iter().position(|&b| b == b'\n') {
            Some(off) => p += off + 1,
            None => p = buf.len(),
        }
        points.push(p);
    }
    points.push(buf.len());
    points
}
```

Chunk `k` is `&buf[points[k]..points[k + 1]]`. Some chunks may be empty, and that's fine.
</details>

<details><summary>Looking up a `HashMap<Box<[u8]>, u64>` by `&[u8]`</summary>

`Box<[u8]>: Borrow<[u8]>`, so `map.get_mut(key_bytes)` works with no allocation. Only on a miss do
you call `map.insert(key_bytes.into(), 1)`. The `entry` API always needs an owned key, which
would allocate on every line, so here it's the slower choice.
</details>

<details><summary>Why is my parallel version not faster?</summary>

Check, in order: (1) are you timing the `fs::read` too? It's serial and may dominate; (2) are
threads sharing a `Mutex<HashMap>`? Use per-thread state and merge it; (3) do per-thread counters
sit next to each other in one array (false sharing)? (4) is the merge of the big path maps
quadratic or allocating heavily?
</details>
