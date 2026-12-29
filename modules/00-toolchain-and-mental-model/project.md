# Module 00 project: `tconv`, a unit-conversion CLI plus a compiler lab notebook

## Overview

You'll build a small but **production-shaped** command-line tool. It converts temperatures (and, in the
stretch goals, other units). It reads from arguments or stdin, prints aligned tables, reports errors precisely,
and exits with correct exit codes. Alongside it you'll keep a **lab notebook** (`LAB.md`), where you use the
toolchain to look inside your own program: MIR, assembly, debug vs release behavior, binary sizes, and build
timings.

The project applies the whole module: cargo workflow, formatting, `Display`/`Debug`, tests and test filters,
clippy-clean idioms, debug vs release, and reading compiler output. It's deliberately std-only. Every piece is
written by you, by hand.

Estimated time is 4-6 hours across days 4-5, with stretch goals as optional extra practice.

## Setup

```console
$ cargo new tconv          # outside the curriculum workspace (or add it as a workspace member)
$ cd tconv
$ git init                 # commit after every milestone
```

Suggested layout:

```text
tconv/
  Cargo.toml
  src/
    main.rs     # thin: parse args, call into lib, map errors to exit codes
    lib.rs      # all logic + unit tests (so it is testable without spawning a process)
  tests/
    cli.rs      # integration tests that run the real binary (milestone 4)
  LAB.md        # your compiler lab notebook
```

Rule: `main.rs` stays under about 40 lines. Logic goes in `lib.rs`, where `cargo test` can reach it.

## Requirements

### Functional

R1. **Single conversion from arguments.**

```console
$ tconv 100C
100.0°C = 212.0°F = 373.1K
$ tconv -40f
-40.0°F = -40.0°C = 233.1K
$ tconv 0K
0.0K = -273.1°C = -459.7°F
```

- Units: `C`, `F`, `K`, case-insensitive. Whitespace between number and unit is allowed (`"36.6 c"` as one
  argument).
- Output uses 1 decimal place. Note that `373.15` prints as `373.1`, not `373.2`. The f64 closest to 373.15
  is 373.149999..., and Rust's formatter rounds the *exact* binary value. Don't "fix" this. Explain it in
  `LAB.md`.
- Several arguments convert one per line: `tconv 0C 100C 451F`.

R2. **Table mode.**

```console
$ tconv --table -10 30 10
     °C |      °F |       K
--------+---------+--------
  -10.0 |    14.0 |   263.1
    0.0 |    32.0 |   273.1
   10.0 |    50.0 |   283.1
   20.0 |    68.0 |   293.1
   30.0 |    86.0 |   303.1
```

- `--table FROM TO STEP` in Celsius. The range is inclusive, and `STEP` must be > 0.
- Columns are right-aligned to a fixed width. The table is written through one locked, buffered stdout handle
  (not one `println!` per row).

R3. **Stdin mode.** With no arguments, read lines from stdin and convert each non-empty line. Lines starting
with `#` are comments.

```console
$ printf '100C\n# comment\n\n32F\n' | tconv
100.0°C = 212.0°F = 373.1K
32.0°F = 0.0°C = 273.1K
```

R4. **Errors.** Invalid input prints a message to **stderr** that names the problem and quotes the input,
including the 1-based line number in stdin mode. Processing continues with the next input.

```console
$ tconv 100X abcC
error: unknown unit 'X' in "100X" (expected C, F or K)
error: invalid number "abc" in "abcC"
```

- Temperatures below absolute zero are an error: `error: -300.0°C is below absolute zero`.

R5. **Exit codes.** `0` if every input converted, `1` if any input failed, `2` for usage errors (unknown flag,
wrong `--table` arguments). Return `std::process::ExitCode` from `main`. Don't call `std::process::exit` from
library code.

R6. **`--help`** prints usage to stdout and exits 0.

### Non-functional

N1. `cargo fmt --check` passes, and `cargo clippy --all-targets -- -D warnings` passes.
N2. No `unwrap()`/`expect()` outside tests, except where a comment proves it can't fail.
N3. Domain types: a `Unit` enum (with `Debug, Clone, Copy, PartialEq, Eq`) and a `Temperature { value: f64,
    unit: Unit }` struct with a hand-written `Display` (`100.0°C`) that respects the precision flag
    (`format!("{t:.3}")` gives 3 decimals). Hint: check `f.precision()` in your `fmt`.
N4. An error enum (`ParseError`) with a variant per failure mode and a `Display` impl. You'll learn the full
    error-handling story in module 04, so keep it simple here: an enum and a `Display`.
N5. At least **25 tests**, named as behavior sentences, including at least one `#[should_panic]` or `Result`-
    returning test, and at least one `#[ignore]`d slow test (for example, converting 10 million values and
    checking the round-trip error stays below 1e-9).

## Milestones

**M1: Core conversions (lib only).**
`Unit`, `Temperature`, `to_celsius`, `from_celsius`, `convert(t, target)`. Write the tests first: the fixed
points (0°C=32°F=273.15K, -40°C=-40°F, 0K=-273.15°C) and round trips for all 6 unit pairs.
*Acceptance:* `cargo test` is green, with no `main` logic yet.

**M2: Parsing and `Display`.**
`parse_temperature(&str) -> Result<Temperature, ParseError>`, `impl Display for Temperature` (respecting
precision), and `impl Display for ParseError`.
*Acceptance:* tests cover lowercase units, whitespace, negative numbers, decimals, empty input, a missing unit,
an unknown unit, a bad number, and below-absolute-zero. `cargo test parse` runs only the parsing tests,
because you named them well.

**M3: The CLI.**
Argument handling (`std::env::args().skip(1)`), the three modes (args, `--table`, stdin), and exit codes.
Render the table through a function generic over `std::io::Write`, so a unit test can render into a `Vec<u8>`.
*Acceptance:* every example in R1-R6 reproduces exactly.

**M4: Integration tests.**
In `tests/cli.rs`, run the built binary with `std::process::Command::new(env!("CARGO_BIN_EXE_tconv"))`.
Assert on stdout, stderr, and the exit code for one success case, one failure case, one usage error, and
stdin mode (write to the child's stdin pipe).
*Acceptance:* `cargo test --test cli` passes. `cargo test -- --list` shows the unit and integration tests
separately.

**M5: Compiler lab (`LAB.md`).** Do each item and paste the actual output or numbers into `LAB.md`, with 1-3
sentences of interpretation:

1. **Debug vs release behavior.** Add a deliberately overflow-prone helper, for example summing `u8`
   readings into a `u8`. Show the panic in debug and the wrapped result in release. Then fix it with
   `checked_add` or a wider accumulator, and say which one you chose and why.
2. **MIR.** Emit MIR for your `to_celsius` (`cargo rustc -- --emit=mir`, then find the `.mir` file under
   `target/`). Find the basic blocks. Are there any `assert` terminators? Why or why not, for floating-point
   arithmetic?
3. **Assembly.** Emit release assembly for `from_celsius` (use `#[inline(never)]` temporarily if it doesn't
   show up, and explain why). Identify the floating-point multiply and add instructions (`fmul`/`fadd`, or a
   fused `fmadd`, on AArch64). Do the same on godbolt.org and compare.
4. **Sizes.** Print `size_of` for `Unit`, `Temperature`, `Option<Temperature>`, `ParseError`, and
   `Result<Temperature, ParseError>`. Explain each number, especially any surprises.
5. **Build profile.** Compare `ls -l` binary sizes for debug and release, and wall time for
   `cargo build` vs `cargo build --release` from clean (`cargo clean` first). Open `cargo build --timings`
   and note the slowest step.
6. **Performance.** Time converting 10 million lines from a generated file in debug and release
   (`time ./target/release/tconv < big.txt > /dev/null`). Then compare one `println!` per line against a
   locked `BufWriter` around stdout. Record both numbers.

*Acceptance:* all six sections are filled in with real output and an interpretation that matches the README's
explanations (or explains why it doesn't).

## Acceptance criteria (final)

- [ ] R1-R6 reproduce exactly as specified, including stderr vs stdout and the exit codes.
- [ ] N1-N5 hold: fmt clean, clippy `-D warnings` clean, no stray `unwrap`, domain types and `Display` impls,
      25+ descriptively named tests including `should_panic`/`Result`/`#[ignore]` shapes.
- [ ] `cargo test` is green. `cargo test -- --ignored` passes in release (`cargo test --release -- --ignored`).
- [ ] `LAB.md` has all six lab sections with real output.
- [ ] Git history has at least one commit per milestone.
- [ ] Self-review: you can explain every line of `main.rs` and every number in `LAB.md` out loud.

## Stretch goals

1. **More units.** Add length (`m`, `km`, `ft`, `mi`) with a dimension check: `tconv 3km` works, and
   converting `km` to `°C` is a clear error. Design the types so that mixing dimensions is hard to do by
   accident. You'll formalize this with the newtype pattern in module 03.
2. **`--precision N` flag**, threaded through your `Display` impl via `{:.N$}` runtime precision.
3. **`--json` output**, written by hand with no crates: escape strings correctly, and test it.
4. **Watch-mode workflow.** Use `cargo watch -x 'test parse'` (or bacon) while doing M2, and note in
   `LAB.md` how the loop felt compared to running commands by hand.
5. **Doc-tests.** Add `///` examples to every public function in `lib.rs` and make `cargo test --doc` pass.
   Run `cargo doc --open` and read your own API as a user would.
6. **Kata-ize it.** After finishing, delete `lib.rs` and rewrite M1 + M2 from a blank file in under 30
   minutes, with the tests from M1/M2 kept as the spec. Repeat a week later.
