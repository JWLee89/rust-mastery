# Module 02 Project: `logslice`, a zero-copy log analyzer

## Why this project

Real systems spend a huge share of their time reading text: logs, configs, protocols, CSV. The naive Rust version
allocates a `String` for every field of every line and clones whenever the borrow checker complains. The elite
version reads the file **once** into a single buffer and hands out `&str` slices into it, and it allocates only when
it has to produce owned output. In this project you'll build that elite version by hand. Every concept in the module
shows up: ownership of the buffer, borrowed records, slices, UTF-8 boundaries, in-place mutation, `mem::take`
for ownership transfer, and refactoring away clones.

Build it in a new binary crate **outside** the workspace (`cargo new logslice`), using std only.

## Input format

One record per line:

```text
2026-03-14T09:26:53Z INFO  http::server  request handled path=/api/users status=200 ms=12
2026-03-14T09:26:54Z WARN  db::pool      slow query table=orders ms=845
2026-03-14T09:26:55Z ERROR http::server  upstream failed path=/api/pay status=502 ms=3001 user="Zoë Ångström"
```

Fields are separated by runs of ASCII spaces: timestamp, level (`TRACE|DEBUG|INFO|WARN|ERROR`), target, then the
message to the end of the line. Inside the message, `key=value` pairs may appear. A value is either a bare token
(up to the next space) or a double-quoted string, which can contain spaces and any UTF-8 but no escapes. Lines that
don't parse are counted and reported, never panicked on.

## Requirements

### R1: Ownership of the input
- Read the entire file into **one** `String` (`std::fs::read_to_string`), or from stdin when no path is given.
- All parsed data borrows from that buffer. The core type is:

  ```rust
  pub struct Record<'a> {
      pub line_no: usize,
      pub ts: &'a str,
      pub level: Level,       // a small Copy enum
      pub target: &'a str,
      pub msg: &'a str,
  }
  ```
- `fn parse_line(line: &str, line_no: usize) -> Result<Record<'_>, ParseError>`, where `ParseError` holds the line
  number and a byte column.

### R2: Zero-copy field access
- `fn fields(msg: &str) -> impl Iterator<Item = (&str, &str)>` yields `key=value` pairs with no allocation. Quoted
  values are returned **without** quotes.
- `fn get<'a>(rec: &Record<'a>, key: &str) -> Option<&'a str>`. Note the explicit lifetime: the result borrows
  from the log buffer, not from `rec` or `key`.

### R3: Queries (CLI subcommands)
- `logslice count FILE` prints totals per level and the number of malformed lines.
- `logslice filter FILE --level WARN --target http:: --key status=502` prints the matching original lines verbatim.
  Collect matches as `Vec<&str>` (slices of the buffer), not `Vec<String>`.
- `logslice top FILE --key path -n 5` prints the most frequent values of a key. You may use `HashMap<&str, usize>`
  (a preview of module 05). The keys must be **borrowed** slices.
- `logslice slowest FILE -n 3` prints the n records with the largest `ms=`, using `&mut [Record]` sorting or a
  hand-written partial selection.

### R4: Safe truncation for display
- `--width N` truncates each printed message to at most N **chars**, with no panics on multi-byte text (test with
  the `Zoë Ångström` line). Use `char_indices`. Never slice at an arbitrary byte offset.

### R5: In-place redaction
- `logslice redact FILE --key user` writes the log to stdout with every value of the given key replaced by `*`
  characters of the same **byte** length. Implement it as `fn redact_in_place(buf: &mut [u8], ranges: &[(usize, usize)])`
  over the file's bytes (convert back with `String::from_utf8`, which can't fail because `*` is ASCII and you replace
  whole UTF-8 sequences). Compute the ranges in a first phase (shared borrows), then mutate in a second phase. This
  is the "restructure into phases" fix in action.

### R6: Ownership-transfer API
- A `Report` type accumulates output lines in a `Vec<String>`, with
  `fn drain(&mut self) -> Vec<String>` (using `mem::take`), `fn push_line(&mut self, line: impl Into<String>)` and
  `fn into_text(self) -> String` (joins without extra clones).

### R7: Quality bar
- `cargo clippy --all-targets -- -D warnings -W clippy::redundant_clone -W clippy::needless_pass_by_value` passes.
- The source contains **no** `.clone()`, `.to_string()` or `.to_owned()` on log data, except where you produce final
  owned output (add a comment justifying each one).
- Unit tests for `parse_line`, `fields`, `get`, truncation and redaction, plus at least one test proving zero-copy:
  a returned `&str`'s pointer lies inside the input buffer (`buf.as_bytes().as_ptr_range().contains(&s.as_ptr())`).

## Milestones

| # | When (module day) | Deliverable |
|---|---|---|
| 1 | Day 4 | `Level`, `Record<'a>`, `parse_line` with tests. `count` works on a sample file |
| 2 | Day 5 | `fields` / `get` (quoted values, UTF-8), `filter` subcommand returning `Vec<&str>` |
| 3 | Day 7 | `top`, `slowest`, `--width` truncation, `Report` with `drain` / `into_text` |
| 4 | Day 8 | `redact` (two-phase), the clone audit, clippy with the extra lints, README for your crate |

Write a sample log of ~30 lines by hand (include malformed lines, empty lines, quoted values with spaces, and
non-ASCII text), and generate a big one for performance testing (a tiny Rust or shell loop that writes 1,000,000
lines).

## Acceptance criteria

- [ ] All subcommands work on the sample file and produce the expected output (write the expected output first, then
      assert it in an integration test).
- [ ] Malformed lines are reported as `line N, col C: <reason>` and never cause a panic. Fuzz it a little by feeding
      it random bytes as lossy UTF-8.
- [ ] `--width` never panics on any input. A property-style test loops over every `width` from 0 to 40 against the
      multi-byte line.
- [ ] Zero-copy test passes for `parse_line`, `fields` and `filter`.
- [ ] `redact` output has the same byte length as the input, and only the targeted values changed.
- [ ] `grep -nE '\.clone\(\)|\.to_string\(\)|\.to_owned\(\)' src/` hits are each justified by a comment.
- [ ] `cargo build --release` then `time ./target/release/logslice count big.log` on 1M lines runs in well under
      a second on a laptop. Write down your number.

## Stretch goals

1. **Allocation counting.** Wrap the system allocator in a `#[global_allocator]` that counts allocations (simple
   `AtomicUsize` counter; this previews modules 09 and 13). Assert that `parse_line` plus `fields` over 10,000 lines
   performs **zero** allocations.
2. **Streaming mode.** Process stdin line by line with a single reused `String` buffer (`read_line` into a buffer
   you `clear()`). Explain in a comment why `Record<'a>` can't outlive one loop iteration now, and what that
   implies for `top` (you'll have to own the keys: when is that clone justified?).
3. **`split_at_mut` merge.** Implement `slowest` as an in-place partial selection (quickselect) on `&mut [Record]`.
4. **Owned escape hatch.** Add `Record::to_owned_record(&self) -> OwnedRecord` (with `String` fields) for results
   that must outlive the buffer, and explain where in the code the borrowed-to-owned boundary is.
5. **Benchmark the naive version.** Write a version that allocates `String` for every field, compare wall time and
   allocation counts, and write up the results in a short section of your crate README.
