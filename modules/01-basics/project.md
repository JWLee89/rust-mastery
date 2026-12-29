# Module 01 — Mini-project: `numkit`, a number-inspection CLI

You will build a small command-line tool, the kind of utility systems programmers keep in their `~/bin`. It answers questions like "what is `0xDEADBEEF` in binary, as an `i32`, and as an `f32` bit pattern?", "what are the prime factors of 600851475143?", and "how far does this Collatz chain climb?".

The point is to apply **every topic of module 01** in one program: integer widths and overflow families, `as` vs `From`/`TryFrom`, floats and their bits, `char` vs `u8`, arrays, `loop`-with-value, labeled breaks, `match` on ranges and tuples, and functions as expression-bodied units. This uses only the standard library.

> You build this yourself. There is no reference implementation in the repo. Expect 4–6 hours total, spread over days 3–7 of the module plan.

## Setup

```bash
cargo new numkit        # outside this repo, e.g. ~/rust-projects/numkit
cd numkit
```

Reading command-line arguments needs a few things from later modules (`Vec<String>`, `&str`). Use this skeleton and treat the parts you don't know yet as boilerplate:

```rust
use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: numkit <command> [args...]");
        return ExitCode::from(2);
    }
    let cmd = args[0].as_str();
    let rest = &args[1..];
    match cmd {
        "info" => cmd_info(rest),
        // "base" => cmd_base(rest),
        // ...
        _ => {
            eprintln!("unknown command: {cmd}");
            ExitCode::from(2)
        }
    }
}

fn cmd_info(rest: &[String]) -> ExitCode {
    let _ = rest; // TODO
    ExitCode::SUCCESS
}
```

Put the **logic** in plain functions that take and return numbers (`fn factorize(n: u64) -> ...`), and keep `main`/`cmd_*` thin. Every logic function gets unit tests in a `#[cfg(test)] mod tests`.

## Requirements

### R1 — Number parsing (`parse_int`)

Write `fn parse_int(s: &str) -> Option<i128>` by hand, **without** `str::parse` or `from_str_radix`. It must accept:

* an optional leading `-`,
* the prefixes `0x`/`0X` (hex), `0o` (octal) and `0b` (binary); no prefix means decimal,
* `_` separators anywhere after the prefix (`1_000_000`, `0xDEAD_BEEF`), but at least one digit.

It returns `None` for anything else, including overflow of `i128` (use `checked_*`). The rest of the tool works on this `i128` and converts down with `TryFrom` as needed.

### R2 — `numkit info <number>`

Print the number in decimal, hex, octal and binary. Then print **how it fits in each integer type**: for every type in `i8 u8 i16 u16 i32 u32 i64 u64`, either `fits` or the value you'd get from an `as` cast, marked `(as: truncated)`. Finish with the minimum number of bits needed (unsigned, or two's complement for negatives).

Example (format is up to you, content is not):

```text
$ numkit info 300
dec  300
hex  0x12c
oct  0o454
bin  0b1_0010_1100
i8   44      (as: truncated)
u8   44      (as: truncated)
i16  300     fits
u16  300     fits
...
bits 9
$ numkit info -1
...
u8   255     (as: truncated)
u64  18446744073709551615 (as: truncated)
bits 1 (two's complement)
```

Rules: decide `fits` with `T::try_from(value).is_ok()`. Compute the truncated value with `as`, and leave a comment explaining why `as` is the honest tool *here*. Group the binary output in nibbles (blocks of 4 bits) with `_`, implemented by hand.

### R3 — `numkit float <number>`

Parse a decimal float with `str::parse::<f64>()` (this one is allowed), then print:

* its `f64` bits in hex and as `sign | exponent | fraction` fields, the unbiased exponent, and a classification (zero, subnormal, normal, infinite, NaN) using a `match` on the raw exponent and fraction (no `f64::classify`),
* the same for the value converted to `f32`, and whether the conversion was exact (`f64::from(x as f32) == x`),
* the next representable `f64` above it (hint: bit-increment for positive finite values; `f64::next_up` exists, so implement it by hand and compare in tests).

`numkit float 0.1` should make it obvious why `0.1 + 0.2 != 0.3`.

### R4 — `numkit factor <n>`

Prime-factorize any `u64` (given in any R1 format), printing `600851475143 = 71 × 839 × 1471 × 6857`. Use trial division by 2, then odd numbers up to `isqrt`, while dividing `n` down as you go. It must finish in well under a second for any `u64` whose second-largest prime factor is below about 10⁷ (a 64-bit prime will take noticeably longer with trial division, which is fine; see stretch goal S2).

Also print `prime` / `composite`, and the count of divisors computed from the exponents (`∏ (e_i + 1)`). Store the factors in a fixed array `[(u64, u32); 15]` plus a length counter, because a `u64` has at most 15 distinct prime factors. Explain in a comment why 15 is enough.

### R5 — `numkit primes <limit>`

Print the count of primes below `limit` and the last 10 of them, using a sieve. `limit ≤ 10_000_000`. For the sieve storage, use `vec![true; limit]` rather than an array, because `limit` is a runtime value and 10 MB would blow a thread's stack. Write a comment explaining both reasons.

### R6 — `numkit collatz <n>`

Print the step count, the peak value, and the first 20 values of the sequence. All arithmetic is checked: if the chain overflows `u64`, report `overflow after k steps` instead of panicking. Use `loop` with `break value` for the main computation.

### R7 — `numkit base <number> <to-base>`

Convert any R1-format number to any base 2..=36, with negatives shown as `-digits`. Reject invalid bases with a helpful message and exit code 2.

### R8 — Robustness

* **No panics on any input.** Every bad argument gives a message on stderr and exit code 2. Test this by feeding garbage: `numkit info 0x`, `numkit factor -5`, `numkit base 10 37`, `numkit info 999999999999999999999999999999999999999999`.
* Build and run once with `cargo run --release` and once in debug. Both must behave identically. If they don't, you have an unchecked overflow somewhere.
* `cargo clippy --all-targets -- -D warnings` is clean. Also run `cargo clippy -- -W clippy::pedantic` once and fix or consciously `#[allow]` (with a comment) every cast lint.

## Milestones

| # | When (module day) | Deliverable |
|---|---|---|
| M1 | Day 3 | `parse_int` with ≥ 15 unit tests (prefixes, separators, negatives, `i128::MIN`, overflow, empty, `"-"`, `"0x"`, `"_"`). `info` prints dec/hex/oct/bin. |
| M2 | Day 4 | `info` complete (fits/truncated table, bits). `base` command. |
| M3 | Day 5 | `factor` and `primes`. Time them in release with `std::time::Instant`. |
| M4 | Day 6 | `collatz` and `float`. |
| M5 | Day 7 | R8 robustness pass, clippy pedantic pass, README with usage examples. |

## Acceptance criteria

* [ ] `numkit factor 600851475143` prints the factors `71 839 1471 6857` and finishes in < 50 ms in release.
* [ ] `numkit factor 18446744073709551615` prints `3 × 5 × 17 × 257 × 641 × 65537 × 6700417`.
* [ ] `numkit primes 10000000` reports `664579` primes.
* [ ] `numkit collatz 27` reports 111 steps and peak 9232.
* [ ] `numkit info -128` says it fits in `i8` but not in `u8` (`as` gives `128`).
* [ ] `numkit info 0xFFFF_FFFF` shows `i32 -1 (as: truncated)` and `u32 4294967295 fits`.
* [ ] `numkit float 0.1` shows exponent `-4` and that the `f32` conversion is not exact. `numkit float 0.5` shows that it is exact.
* [ ] `numkit base -255 16` prints `-ff`. `numkit base 0b1010 10` prints `10`.
* [ ] No input you can think of makes it panic (try at least 20 hostile inputs, and keep them as tests of the pure functions).
* [ ] At least 40 unit tests total, all passing in both debug and release (`cargo test --release`).
* [ ] No `as` cast without a one-line comment justifying it.

## Stretch goals

* **S1 — `numkit ops <a> <b> <type>`:** print `a + b`, `a - b`, `a * b` and `a / b` in all four overflow families (`wrapping`, `checked`, `saturating`, `overflowing`) for the chosen integer type (`u8`…`i64`). Doing this without generics means a `match` on the type name that calls a per-type function. Notice the repetition: module 06 (generics) and module 12 (macros) exist to remove it.
* **S2 — Miller–Rabin + Pollard's rho:** make `factor` fast for *every* `u64`, including products of two 32-bit primes. Reuse your exercise 18 code for primality.
* **S3 — `numkit utf8 <char-or-U+XXXX>`:** print the code point, `size_of::<char>()` (always 4), and the UTF-8 bytes computed **by hand** from the code point with shifts and masks. Verify against `char::encode_utf8` in tests.
* **S4 — Fixed-point money:** `numkit money 19.99 x 3 + 0.01` using `i64` cents with checked arithmetic and banker's rounding for a `/` operator. Show why `f64` is the wrong type for money with an example that goes wrong.
* **S5 — Benchmark** the sieve with `[bool]` vs a hand-rolled bitset in `Vec<u64>` (8× less memory). Measure with `Instant` in release and explain the result in terms of cache size (preview of module 13).
