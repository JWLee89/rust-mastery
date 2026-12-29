# Module 00 drills: write from a blank file

These are **katas**. Each one is small enough to finish in minutes, and you repeat it until your fingers know
it. The rules:

1. **Blank file, no references.** Use a scratch crate (`cargo new --lib ~/kata/m00` or a `kata/` member in your
   workspace). Don't look at these solutions, your old attempts, or the exercises. Turn off AI completion.
   rust-analyzer is allowed.
2. **Start a timer.** Write the code *and the tests* listed under "Must include".
3. **Done** means `cargo test` passes **and** `cargo clippy --all-targets -- -D warnings` is clean.
4. **Log the time** in `LOG.md`. Compare with the reference and note one improvement.
5. **Repeat on day 1, 3, 7, 14, 30** after first contact. A drill graduates once you beat the target twice in a
   row. After that, a monthly review is enough.

| # | Drill | Target | First contact (module day) | Repetitions |
|---|-------|--------|-----------------------------|-------------|
| D1 | Toolchain command sheet | 6 min | Day 1 | days 3, 7, 14, 30 |
| D2 | FizzBuzz with tests | 5 min | Day 1 | days 3, 7, 14, 30 |
| D3 | Temperature conversion + round-trip test | 5 min | Day 1 | days 3, 7, 14, 30 |
| D4 | `Debug`, `{:?}`, `{:#?}`, `dbg!` | 6 min | Day 2 | days 4, 8, 15, 31 |
| D5 | Aligned format row | 5 min | Day 2 | days 4, 8, 15, 31 |
| D6 | Leap year + every test shape | 8 min | Day 2 | days 4, 8, 15, 31 |
| D7 | Hex/binary formatting and parsing round-trip | 6 min | Day 3 | days 5, 9, 16, 32 |
| D8 | `Display` for a struct | 4 min | Day 4 | days 6, 10, 17, 33 |
| D9 | Collatz + `should_panic` + `#[ignore]` | 6 min | Day 4 | days 6, 10, 17, 33 |
| D10 | The compilation pipeline from memory | 5 min | Day 3 | days 5, 9, 16, 32 |
| D11 | Parse and convert `"100C"` / `"32F"` | 12 min | Day 5 | days 7, 11, 18, 34 |
| D12 | Write a table to any `io::Write` | 10 min | Day 5 | days 7, 11, 18, 34 |

"Module day" counts from the first day of this module. Day 7 is the second day of module 01, and so on. Later
modules' day plans remind you which drills from here are due.

---

## D1: Toolchain command sheet (target: 6 min)

On paper or in a blank text file, write the exact command for each task. Then check them in a terminal.

1. Create a new library crate called `kata`.
2. Type-check the current package without generating code.
3. Run only the tests whose names contain `leap` in package `m00-exercises`.
4. Run a test by its exact path `tests::zero_total_panics`.
5. Run all tests *including* ignored ones, showing `println!` output.
6. Run tests on one thread.
7. Lint all targets and fail on any warning.
8. Check formatting without changing files.
9. Build optimized and run.
10. Emit assembly for the current crate in release mode.
11. Emit MIR for a single file `add.rs` as a library.
12. Get the long explanation of error E0382.
13. Open the docs for your crate and its dependencies.
14. Re-run the tests for `ex05` on every save.
15. Show the active toolchain, and install the `rust-src` component.

Must include: all 15. Pay particular attention to which arguments go **before** `--` and which go **after** it.

<details><summary>Reference solution</summary>

```console
cargo new --lib kata
cargo check
cargo test -p m00-exercises leap
cargo test -- --exact tests::zero_total_panics
cargo test -- --include-ignored --nocapture
cargo test -- --test-threads=1
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo run --release
cargo rustc --release -- --emit=asm        # then: find target -name '*.s'
rustc --edition 2024 --crate-type lib --emit=mir add.rs
rustc --explain E0382
cargo doc --open
cargo watch -x 'test -p m00-exercises ex05'
rustup show && rustup component add rust-src
```

</details>

---

## D2: FizzBuzz with tests (target: 5 min)

Write `fizzbuzz(n: u32) -> String` and `fizzbuzz_seq(n: u32) -> Vec<String>` (covering 1..=n).

Must include: a `match` on the tuple `(n % 3, n % 5)`, no `if`/`else` chain, a test for 1/3/5/15, and a test
for `fizzbuzz_seq(0)` being empty.

<details><summary>Reference solution</summary>

```rust
pub fn fizzbuzz(n: u32) -> String {
    match (n % 3, n % 5) {
        (0, 0) => "FizzBuzz".to_string(),
        (0, _) => "Fizz".to_string(),
        (_, 0) => "Buzz".to_string(),
        _ => n.to_string(),
    }
}

pub fn fizzbuzz_seq(n: u32) -> Vec<String> {
    (1..=n).map(fizzbuzz).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_values() {
        assert_eq!(fizzbuzz(1), "1");
        assert_eq!(fizzbuzz(3), "Fizz");
        assert_eq!(fizzbuzz(5), "Buzz");
        assert_eq!(fizzbuzz(15), "FizzBuzz");
    }

    #[test]
    fn sequence_length_and_ends() {
        let v = fizzbuzz_seq(15);
        assert_eq!(v.len(), 15);
        assert_eq!(v[0], "1");
        assert_eq!(v[14], "FizzBuzz");
        assert!(fizzbuzz_seq(0).is_empty());
    }
}
```

</details>

What to check: you passed the function itself to `map` (`.map(fizzbuzz)`) without wrapping it in a closure
(`clippy::redundant_closure` flags `|n| fizzbuzz(n)`). The `(0, 0)` arm comes first.

---

## D3: Temperature conversion (target: 5 min)

Write `c_to_f` and `f_to_c` on `f64`.

Must include: tests for the fixed points 0→32, 100→212, and -40→-40, plus a round-trip test over several values
using an `approx` helper. Don't use `==` on floats (`clippy::float_cmp`).

<details><summary>Reference solution</summary>

```rust
pub fn c_to_f(c: f64) -> f64 {
    c * 9.0 / 5.0 + 32.0
}

pub fn f_to_c(f: f64) -> f64 {
    (f - 32.0) * 5.0 / 9.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn fixed_points() {
        assert!(approx(c_to_f(0.0), 32.0));
        assert!(approx(c_to_f(100.0), 212.0));
        assert!(approx(c_to_f(-40.0), -40.0));
    }

    #[test]
    fn round_trip() {
        for c in [-273.15, -40.0, 0.0, 37.0, 1000.5] {
            assert!(approx(f_to_c(c_to_f(c)), c), "failed for {c}");
        }
    }
}
```

</details>

---

## D4: Debug printing (target: 6 min)

Define `Reading { sensor: String, celsius: f64, tags: Vec<&'static str> }` with derived `Debug`. Write `compact`
(`{:?}`) and `pretty` (`{:#?}`).

Must include: tests asserting the **exact** output of both forms (write the expected pretty output from memory:
4-space indent and trailing commas). Also use `dbg!` once on an expression and once on a reference, and use
its return value.

<details><summary>Reference solution</summary>

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub sensor: String,
    pub celsius: f64,
    pub tags: Vec<&'static str>,
}

pub fn compact(r: &Reading) -> String {
    format!("{r:?}")
}

pub fn pretty(r: &Reading) -> String {
    format!("{r:#?}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_forms() {
        let r = Reading { sensor: "s1".into(), celsius: 21.5, tags: vec!["in"] };
        assert_eq!(compact(&r), r#"Reading { sensor: "s1", celsius: 21.5, tags: ["in"] }"#);
        let expected = concat!(
            "Reading {\n",
            "    sensor: \"s1\",\n",
            "    celsius: 21.5,\n",
            "    tags: [\n",
            "        \"in\",\n",
            "    ],\n",
            "}",
        );
        assert_eq!(pretty(&r), expected);
        // dbg! returns its argument: wrap a sub-expression without restructuring.
        let doubled = dbg!(r.celsius * 2.0);
        assert_eq!(doubled, 43.0);
        let same = dbg!(&r); // borrow so `r` is not moved
        assert_eq!(same, &r);
    }
}
```

</details>

What to check: you predicted the trailing commas in pretty mode and the quotes around strings, and you knew that
`dbg!(r)` would move `r`.

---

## D5: Aligned format row (target: 5 min)

Write `row(name, qty, price)` producing `|apple     |    3|     1.50|`: name left-aligned in 10 columns, qty
right-aligned in 5, and price right-aligned in 9 with 2 decimals. Also write `row_dyn(name, width)`, which
centers `name` in `[...]` using a **runtime** width.

Must include: a test with rounding (`1234.567` → `1234.57`), and a test showing that width is a minimum (long
strings aren't truncated).

<details><summary>Reference solution</summary>

```rust
pub fn row(name: &str, qty: u32, price: f64) -> String {
    format!("|{name:<10}|{qty:>5}|{price:>9.2}|")
}

pub fn row_dyn(name: &str, width: usize) -> String {
    format!("[{name:^width$}]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_widths() {
        assert_eq!(row("apple", 3, 1.5), "|apple     |    3|     1.50|");
        assert_eq!(row("kiwi", 120, 1234.567), "|kiwi      |  120|  1234.57|");
    }

    #[test]
    fn width_from_variable() {
        assert_eq!(row_dyn("ab", 6), "[  ab  ]");
        assert_eq!(row_dyn("toolong", 3), "[toolong]"); // width is a minimum
    }
}
```

</details>

---

## D6: Leap year and every test shape (target: 8 min)

Write `is_leap_year`, `days_in_february`, and `checked_percent(part, total)`. The last one panics with
`"total must be non-zero"` and must not overflow for large inputs.

Must include: a normal `#[test]`, a `#[should_panic(expected = ...)]` test, and a test that returns
`Result<(), String>` and uses `?`.

<details><summary>Reference solution</summary>

```rust
pub fn is_leap_year(year: u32) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

pub fn days_in_february(year: u32) -> u32 {
    if is_leap_year(year) { 29 } else { 28 }
}

pub fn checked_percent(part: u32, total: u32) -> u32 {
    assert!(total != 0, "total must be non-zero");
    (u64::from(part) * 100 / u64::from(total)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leap_rules() {
        assert!(is_leap_year(2024));
        assert!(!is_leap_year(2023));
        assert!(!is_leap_year(1900));
        assert!(is_leap_year(2000));
    }

    #[test]
    fn february() {
        assert_eq!(days_in_february(2000), 29);
        assert_eq!(days_in_february(2100), 28);
    }

    #[test]
    #[should_panic(expected = "total must be non-zero")]
    fn zero_total_panics() {
        checked_percent(1, 0);
    }

    #[test]
    fn returns_result() -> Result<(), String> {
        let n: u32 = "42".parse().map_err(|e| format!("{e}"))?;
        assert_eq!(checked_percent(n, 84), 50);
        Ok(())
    }
}
```

</details>

What to check: you widened to `u64` *before* multiplying, and you used `u64::from` rather than `as` for the
widening (`clippy::cast_lossless`).

---

## D7: Radix round-trip (target: 6 min)

Write `to_hex(u32)` producing `0x000000ff` (always 10 characters), `to_bin(u8)` producing `00000101`, and
`parse_hex(&str)`, which accepts an optional `0x` prefix.

Must include: a round-trip test that includes `0` and `u32::MAX`, and error tests for `"0xzz"` and `""`.

<details><summary>Reference solution</summary>

```rust
use std::num::ParseIntError;

pub fn to_hex(n: u32) -> String {
    format!("{n:#010x}")
}

pub fn to_bin(n: u8) -> String {
    format!("{n:08b}")
}

pub fn parse_hex(s: &str) -> Result<u32, ParseIntError> {
    let digits = s.strip_prefix("0x").unwrap_or(s);
    u32::from_str_radix(digits, 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting() {
        assert_eq!(to_hex(255), "0x000000ff");
        assert_eq!(to_bin(5), "00000101");
    }

    #[test]
    fn round_trip() {
        for n in [0, 1, 255, 0xdead_beef, u32::MAX] {
            assert_eq!(parse_hex(&to_hex(n)), Ok(n));
        }
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_hex("0xzz").is_err());
        assert!(parse_hex("").is_err());
    }
}
```

</details>

What to check: the width in `{:#010x}` **includes** the `0x` prefix, which is why it's 10 and not 8.

---

## D8: `Display` for a struct (target: 4 min)

`Point { x: i32, y: i32 }`. `Display` prints `(3, -4)`, and derived `Debug` prints `Point { x: 3, y: -4 }`.

Must include: a test using `.to_string()`, a test using `{}`, and a test using `{:?}`.

<details><summary>Reference solution</summary>

```rust
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_and_debug_differ() {
        let p = Point { x: 3, y: -4 };
        assert_eq!(p.to_string(), "(3, -4)");
        assert_eq!(format!("{p}"), "(3, -4)");
        assert_eq!(format!("{p:?}"), "Point { x: 3, y: -4 }");
    }
}
```

</details>

What to check: you wrote the `fmt` signature with `Formatter<'_>` from memory, and you know that `to_string()`
comes for free from `Display` through the blanket `ToString` impl.

---

## D9: Collatz with all the test attributes (target: 6 min)

`collatz_steps(n: u64) -> u32`: the number of steps to reach 1 (halve if even, otherwise 3n+1). It panics for
`n == 0`.

Must include: small known values (1→0, 6→8, 27→111), a `should_panic` test, and an `#[ignore = "reason"]` test
that finds the longest chain under 1,000,000 (837,799). Run that one with
`cargo test --release -- --ignored`, and compare its time against a debug build.

<details><summary>Reference solution</summary>

```rust
pub fn collatz_steps(mut n: u64) -> u32 {
    assert!(n > 0, "collatz is defined for n >= 1");
    let mut steps = 0;
    while n != 1 {
        n = if n.is_multiple_of(2) { n / 2 } else { 3 * n + 1 };
        steps += 1;
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_values() {
        assert_eq!(collatz_steps(1), 0);
        assert_eq!(collatz_steps(2), 1);
        assert_eq!(collatz_steps(6), 8);
        assert_eq!(collatz_steps(27), 111);
    }

    #[test]
    #[should_panic(expected = "n >= 1")]
    fn zero_panics() {
        collatz_steps(0);
    }

    #[test]
    #[ignore = "slow in debug; run with -- --ignored"]
    fn longest_under_one_million() {
        let best = (1..1_000_000).max_by_key(|&n| collatz_steps(n)).unwrap();
        assert_eq!(best, 837_799);
    }
}
```

</details>

---

## D10: The pipeline from memory (target: 5 min)

On paper, draw the compilation pipeline from source to executable. For **each** stage, write (a) the
representation's name, (b) one job done there, and (c) one error code or kind of error reported there. Then
answer: where does borrow checking run, and why there? Where are overflow checks inserted? Where does
`(1..=n).sum()` become a formula?

<details><summary>Reference solution</summary>

```text
source text
  → lex/parse → AST
       macro expansion (println!, format-string checks), name resolution
                                                                 → E0425, format-arg errors
  → lower → HIR
       type inference/checking, trait resolution                             E0308, E0277, E0599
  → THIR
       match exhaustiveness, unsafe checking                                 E0004, E0133
  → MIR (control-flow graph: basic blocks, explicit moves/drops)
       BORROW CHECK (E0382, E0499, E0502, E0384), const eval,
       overflow-check asserts are explicit here, MIR opts, monomorphization
  → LLVM IR → LLVM optimizations (inlining, closed-form sums, vectorization)
  → machine code (.o per codegen unit) → linker (+ std, deps, libc) → executable
```

Borrowck runs on MIR because it asks flow-sensitive questions ("on every path to here...") that are natural
on a CFG. That's also what makes non-lexical lifetimes possible. Overflow checks appear as
`AddWithOverflow` + `assert` in MIR in debug builds. The closed-form sum comes from LLVM's optimizations at
`opt-level=3`.

</details>

---

## D11: Parse and convert a temperature line (target: 12 min)

Write `parse_temp(&str) -> Result<(f64, Unit), String>`, where `Unit` is `C` or `F`, accepting forms like
`"100C"`, `" -40 f "`, and `"36.6c"`. Then write `convert(&str) -> Result<String, String>` returning
`"100.0°C = 212.0°F"`.

Must include: tests for both units, lowercase units, surrounding whitespace, a missing unit, and a bad number.
Error messages must say what went wrong and quote the input (`{s:?}`).

<details><summary>Reference solution</summary>

```rust
#[derive(Debug, PartialEq)]
pub enum Unit {
    C,
    F,
}

pub fn parse_temp(s: &str) -> Result<(f64, Unit), String> {
    let s = s.trim();
    let (num, unit) = if let Some(n) = s.strip_suffix(['C', 'c']) {
        (n, Unit::C)
    } else if let Some(n) = s.strip_suffix(['F', 'f']) {
        (n, Unit::F)
    } else {
        return Err(format!("missing unit (C or F) in {s:?}"));
    };
    let value: f64 = num
        .trim()
        .parse()
        .map_err(|e| format!("bad number {num:?}: {e}"))?;
    Ok((value, unit))
}

pub fn convert(s: &str) -> Result<String, String> {
    let (v, unit) = parse_temp(s)?;
    Ok(match unit {
        Unit::C => format!("{v:.1}°C = {:.1}°F", v * 9.0 / 5.0 + 32.0),
        Unit::F => format!("{v:.1}°F = {:.1}°C", (v - 32.0) * 5.0 / 9.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_both_units() {
        assert_eq!(parse_temp("100C"), Ok((100.0, Unit::C)));
        assert_eq!(parse_temp(" -40 f "), Ok((-40.0, Unit::F)));
    }

    #[test]
    fn converts() {
        assert_eq!(convert("100C").unwrap(), "100.0°C = 212.0°F");
        assert_eq!(convert("32F").unwrap(), "32.0°F = 0.0°C");
    }

    #[test]
    fn errors() {
        assert!(parse_temp("100").unwrap_err().contains("missing unit"));
        assert!(parse_temp("abcC").unwrap_err().contains("bad number"));
    }
}
```

</details>

What to check: `strip_suffix` accepts a `[char; N]` pattern, `map_err` + `?` replaces nested `match`es, and
there are no `unwrap`s outside tests.

---

## D12: Write a table to any writer (target: 10 min)

Write `write_table<W: Write>(out: &mut W, from: i32, to: i32, step: usize) -> io::Result<()>` that renders a
Celsius → Fahrenheit table with a header and a `-+-` separator. Test it by writing into a `Vec<u8>`. In
`main` you'd pass `&mut io::stdout().lock()`.

Must include: an exact-output test (the header is right-aligned too), `writeln!` + `?` on every line, and
`f64::from` for the conversion.

<details><summary>Reference solution</summary>

```rust
use std::io::{self, Write};

pub fn write_table<W: Write>(out: &mut W, from: i32, to: i32, step: usize) -> io::Result<()> {
    writeln!(out, "{:>6} | {:>7}", "C", "F")?;
    writeln!(out, "{:-<6}-+-{:-<7}", "", "")?;
    for c in (from..=to).step_by(step) {
        let f = f64::from(c) * 9.0 / 5.0 + 32.0;
        writeln!(out, "{c:>6} | {f:>7.1}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_into_a_buffer() {
        let mut buf = Vec::new();
        write_table(&mut buf, 0, 100, 50).unwrap();
        let text = String::from_utf8(buf).unwrap();
        let expected = concat!(
            "     C |       F\n",
            "-------+--------\n",
            "     0 |    32.0\n",
            "    50 |   122.0\n",
            "   100 |   212.0\n",
        );
        assert_eq!(text, expected);
    }
}
```

</details>

What to check: generic over `Write` means the same code writes to stdout, a file, or a test buffer. Locking
stdout once and writing many lines avoids re-locking on every `println!` (README section 6).
