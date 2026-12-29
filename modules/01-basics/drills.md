# Module 01 — Drills (muscle memory)

These are **katas**: small programs you write **from a blank file, without looking at anything**. Don't use notes, autocomplete snippets or AI, and don't peek at the solution until you're done. The goal is not to solve a new problem. It's to make the basics *automatic*, so that in later modules your attention goes to ownership and design, not to "how do I write a labeled break again?".

## How to run a drill

1. Create a scratch crate once: `cargo new --lib ~/drills/m01 && cd ~/drills/m01`.
2. For each drill, empty `src/lib.rs` and start a timer.
3. Write the functions **and** the listed tests. Run `cargo test` and then `cargo clippy --all-targets -- -D warnings`.
4. Stop the timer when both are green. Write the time down, along with the number of compile errors you hit.
5. Compare with the reference solution. Note any idiom you missed.

**"Owned" criteria:** you hit the target time **twice in a row** with **zero compiler errors** and clippy clean.

## Repetition schedule

Do each drill on **day 1** (when introduced in the module plan), then **day 3, day 7, day 14 and day 30** after that. If you miss the target time, reset that drill's schedule to "day 1" (do it again tomorrow). Keep a log like this:

```text
drill | d1     | d3     | d7     | d14    | d30
D1    | 7:40/2 | 5:10/0 | 4:30/0 | 4:20/0 | ...      (time / compiler errors)
```

| # | Drill | Target | Introduced (module day) |
|---|---|---|---|
| D1 | GCD & LCM, three ways | 5 min | 1 |
| D2 | Digit toolkit with checked math | 8 min | 1 |
| D3 | Expressions: sign, FizzBuzz, grid search | 7 min | 2 |
| D4 | The four overflow families | 6 min | 2 |
| D5 | Sieve of Eratosthenes | 7 min | 3 |
| D6 | Casts table from memory | 8 min | 3 |
| D7 | Float hygiene | 8 min | 4 |
| D8 | Collatz with `loop`-break-value | 6 min | 4 |
| D9 | Binary by hand | 8 min | 5 |
| D10 | Base conversion 2..=36 | 10 min | 5 |
| D11 | Array katas | 10 min | 6 |
| D12 | Fast power and `pow_mod` | 10 min | 6 |

---

## D1 — GCD & LCM, three ways (target 5 min)

Write `gcd(a: u64, b: u64) -> u64` iteratively using destructuring assignment, `gcd_rec` recursively with an `if` expression as the tail, and `lcm(a, b) -> Option<u64>` that divides before multiplying and uses `checked_mul`.

**Tests to write:** `gcd(0,0)==0`, `gcd(12,18)==6`, `gcd_rec` equals `gcd` on a 0..30 × 0..30 grid, `lcm(4,6)==Some(12)`, `lcm(0,5)==Some(0)`, `lcm(u64::MAX,2)==None`.

**Check:** no `return` at the end of a function; no temp variable in the swap.

<details><summary>Reference solution</summary>

```rust
pub fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

pub fn gcd_rec(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd_rec(b, a % b) }
}

pub fn lcm(a: u64, b: u64) -> Option<u64> {
    if a == 0 || b == 0 {
        return Some(0);
    }
    (a / gcd(a, b)).checked_mul(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gcd_works() {
        assert_eq!(gcd(0, 0), 0);
        assert_eq!(gcd(12, 18), 6);
        for a in 0..30 {
            for b in 0..30 {
                assert_eq!(gcd_rec(a, b), gcd(a, b));
            }
        }
    }

    #[test]
    fn lcm_works() {
        assert_eq!(lcm(4, 6), Some(12));
        assert_eq!(lcm(0, 5), Some(0));
        assert_eq!(lcm(u64::MAX, 2), None);
    }
}
```

</details>

---

## D2 — Digit toolkit with checked math (target 8 min)

Write `digit_sum(n: u64) -> u64`, `digit_count(n: u64) -> u32` (`0` has 1 digit), and `reverse(n: u32) -> Option<u32>` (`None` if the reversed number overflows).

**Tests:** `digit_sum(1234)==10`, `digit_sum(0)==0`, `digit_count(0)==1`, `digit_count(u64::MAX)==20`, `reverse(1200)==Some(21)`, `reverse(1_999_999_999)==None`.

**Check:** `reverse` uses `?` on `checked_mul`/`checked_add`, not `as u64` tricks.

<details><summary>Reference solution</summary>

```rust
pub fn digit_sum(mut n: u64) -> u64 {
    let mut s = 0;
    while n > 0 {
        s += n % 10;
        n /= 10;
    }
    s
}

pub fn digit_count(n: u64) -> u32 {
    // ilog10 is None for 0, which needs 1 digit.
    n.checked_ilog10().map_or(1, |l| l + 1)
}

pub fn reverse(mut n: u32) -> Option<u32> {
    let mut r: u32 = 0;
    while n > 0 {
        r = r.checked_mul(10)?.checked_add(n % 10)?;
        n /= 10;
    }
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits() {
        assert_eq!(digit_sum(1234), 10);
        assert_eq!(digit_sum(0), 0);
        assert_eq!(digit_count(0), 1);
        assert_eq!(digit_count(u64::MAX), 20);
        assert_eq!(reverse(1200), Some(21));
        assert_eq!(reverse(1_999_999_999), None);
    }
}
```

</details>

---

## D3 — Expressions: sign, FizzBuzz, grid search (target 7 min)

Write `sign(x: i64) -> i64` as an `if`/`else if`/`else` expression, `fizzbuzz(n: u32) -> String` as a `match` on `(n % 3, n % 5)`, and `find(grid: &[[i32; 3]; 3], t: i32) -> Option<(usize, usize)>` using a **labeled block**.

**Tests:** `sign(-5)==-1`, `sign(0)==0`, `fizzbuzz(15)=="FizzBuzz"`, `fizzbuzz(7)=="7"`, `find` returns the first row-major match and `None` when absent.

**Check:** no `mut` variables in `sign`/`fizzbuzz`; no `found` flag in `find`.

<details><summary>Reference solution</summary>

```rust
pub fn sign(x: i64) -> i64 {
    if x < 0 {
        -1
    } else if x == 0 {
        0
    } else {
        1
    }
}

pub fn fizzbuzz(n: u32) -> String {
    match (n % 3, n % 5) {
        (0, 0) => "FizzBuzz".to_string(),
        (0, _) => "Fizz".to_string(),
        (_, 0) => "Buzz".to_string(),
        _ => n.to_string(),
    }
}

pub fn find(grid: &[[i32; 3]; 3], t: i32) -> Option<(usize, usize)> {
    'search: {
        for (r, row) in grid.iter().enumerate() {
            for (c, &v) in row.iter().enumerate() {
                if v == t {
                    break 'search Some((r, c));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exprs() {
        assert_eq!(sign(-5), -1);
        assert_eq!(sign(0), 0);
        assert_eq!(sign(9), 1);
        assert_eq!(fizzbuzz(15), "FizzBuzz");
        assert_eq!(fizzbuzz(9), "Fizz");
        assert_eq!(fizzbuzz(7), "7");
        let g = [[1, 2, 3], [4, 2, 6], [7, 8, 9]];
        assert_eq!(find(&g, 2), Some((0, 1)));
        assert_eq!(find(&g, 9), Some((2, 2)));
        assert_eq!(find(&g, 0), None);
    }
}
```

</details>

---

## D4 — The four overflow families (target 6 min)

In a single test, write one assertion per family for `u8` `250 + 10` and for `i32::MIN.abs()`. Then write `hp_after(hp: u16, dmg: u16, heal: u16, max: u16) -> u16` (saturating, clamped to `max`) and `fnv1a(bytes: &[u8]) -> u32` (offset `0x811c9dc5`, prime `0x01000193`, wrapping multiply).

**Tests:** `fnv1a(b"")==0x811c9dc5`, `fnv1a(b"a")==0xe40c292c`; `hp_after(10, 30, 5, 100)==5`.

**Check:** you can say *why* each family exists without looking.

<details><summary>Reference solution</summary>

```rust
pub fn hp_after(hp: u16, dmg: u16, heal: u16, max: u16) -> u16 {
    hp.saturating_sub(dmg).saturating_add(heal).min(max)
}

pub fn fnv1a(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &b in bytes {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families() {
        assert_eq!(250u8.wrapping_add(10), 4);
        assert_eq!(250u8.checked_add(10), None);
        assert_eq!(250u8.saturating_add(10), 255);
        assert_eq!(250u8.overflowing_add(10), (4, true));
        assert_eq!(i32::MIN.checked_abs(), None);
        assert_eq!(i32::MIN.wrapping_abs(), i32::MIN);
        assert_eq!(i32::MIN.saturating_abs(), i32::MAX);
        assert_eq!(i32::MIN.unsigned_abs(), 2_147_483_648u32);
    }

    #[test]
    fn uses() {
        assert_eq!(hp_after(10, 30, 5, 100), 5);
        assert_eq!(hp_after(90, 0, 50, 100), 100);
        assert_eq!(fnv1a(b""), 0x811c_9dc5);
        assert_eq!(fnv1a(b"a"), 0xe40c_292c);
    }
}
```

</details>

---

## D5 — Sieve of Eratosthenes (target 7 min)

Write `sieve<const N: usize>() -> [bool; N]` and `primes_below<const N: usize>() -> Vec<usize>`.

**Tests:** `primes_below::<30>() == [2,3,5,7,11,13,17,19,23,29]`, `primes_below::<0>()` and `primes_below::<2>()` are empty, the count below 1000 is 168.

**Check:** you start crossing out at `p * p` and can explain why; `N < 2` doesn't panic.

<details><summary>Reference solution</summary>

```rust
pub fn sieve<const N: usize>() -> [bool; N] {
    let mut is_p = [true; N];
    for f in is_p.iter_mut().take(2) {
        *f = false;
    }
    let mut p = 2;
    while p * p < N {
        if is_p[p] {
            for m in (p * p..N).step_by(p) {
                is_p[m] = false;
            }
        }
        p += 1;
    }
    is_p
}

pub fn primes_below<const N: usize>() -> Vec<usize> {
    let flags = sieve::<N>();
    let mut out = Vec::new();
    for (i, &f) in flags.iter().enumerate() {
        if f {
            out.push(i);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sieve_works() {
        assert_eq!(primes_below::<30>(), [2, 3, 5, 7, 11, 13, 17, 19, 23, 29]);
        assert!(primes_below::<0>().is_empty());
        assert!(primes_below::<2>().is_empty());
        assert_eq!(primes_below::<1000>().len(), 168);
    }
}
```

</details>

---

## D6 — Casts table from memory (target 8 min)

Write **one test** containing at least 12 `assert_eq!`s, covering: int narrowing, signed↔unsigned reinterpretation, sign extension, float→int truncation, float→int saturation (both directions), NaN→int, int→float rounding, `u8 as char`, `char as u32`, `From` widening, and `TryFrom` failure.

**Check:** every value is predicted *before* running. Count your misses; each miss goes in your log.

<details><summary>Reference solution</summary>

```rust
#[cfg(test)]
mod tests {
    #[test]
    // These casts are deliberately "bad style": the point is to know what they do.
    #[allow(clippy::cast_lossless, clippy::cast_nan_to_int)]
    fn casts() {
        assert_eq!(300i32 as u8, 44);
        assert_eq!(-1i32 as u32, u32::MAX);
        assert_eq!(130u8 as i8, -126);
        assert_eq!(-1i8 as u64, u64::MAX);
        assert_eq!(-7.9f64 as i32, -7);
        assert_eq!(1e10f64 as u8, 255);
        assert_eq!(-1e10f64 as i8, -128);
        assert_eq!(-1.5f64 as u8, 0);
        assert_eq!(f64::NAN as i32, 0);
        assert_eq!(16_777_217i32 as f32, 16_777_216.0);
        assert_eq!(65u8 as char, 'A');
        assert_eq!('🦀' as u32, 0x1F980);
        assert_eq!(u64::from(u32::MAX), 4_294_967_295);
        assert!(u8::try_from(256i32).is_err());
        assert!(usize::try_from(-1i64).is_err());
    }
}
```

</details>

---

## D7 — Float hygiene (target 8 min)

Write `approx_eq(a, b, abs_tol, rel_tol) -> bool` (NaN never equal; exact equality short-circuits), `sort_total(v: &mut [f64])`, and `max_finite(v: &[f64]) -> Option<f64>` that skips NaN.

**Tests:** `0.1 + 0.2` is approx `0.3`; NaN is not approx-equal to NaN; sorting `[3.0, NaN, -0.0, 0.0, -inf]` gives `-inf, -0.0, 0.0, 3.0, NaN`; `max_finite(&[NaN]) == None`.

<details><summary>Reference solution</summary>

```rust
pub fn approx_eq(a: f64, b: f64, abs_tol: f64, rel_tol: f64) -> bool {
    if a == b {
        return true;
    }
    if !a.is_finite() || !b.is_finite() {
        return false;
    }
    (a - b).abs() <= abs_tol.max(rel_tol * a.abs().max(b.abs()))
}

pub fn sort_total(v: &mut [f64]) {
    v.sort_unstable_by(f64::total_cmp);
}

pub fn max_finite(v: &[f64]) -> Option<f64> {
    let mut best: Option<f64> = None;
    for &x in v {
        if x.is_nan() {
            continue;
        }
        best = Some(match best {
            Some(b) => b.max(x),
            None => x,
        });
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats() {
        assert!(approx_eq(0.1 + 0.2, 0.3, 1e-12, 1e-9));
        assert!(!approx_eq(f64::NAN, f64::NAN, 1.0, 1.0));
        let mut v = [3.0, f64::NAN, -0.0, 0.0, f64::NEG_INFINITY];
        sort_total(&mut v);
        assert_eq!(v[0], f64::NEG_INFINITY);
        assert!(v[1] == 0.0 && v[1].is_sign_negative());
        assert!(v[2] == 0.0 && v[2].is_sign_positive());
        assert_eq!(v[3], 3.0);
        assert!(v[4].is_nan());
        assert_eq!(max_finite(&[f64::NAN]), None);
        assert_eq!(max_finite(&[1.0, f64::NAN, 2.0]), Some(2.0));
    }
}
```

</details>

---

## D8 — Collatz with `loop`-break-value (target 6 min)

Write `steps(n: u64) -> Option<u32>` (`None` for 0 or overflow) and `peak(n: u64) -> Option<u64>`, using `loop { ... break value; }` in at least one of them.

**Tests:** `steps(1)==Some(0)`, `steps(27)==Some(111)`, `steps(u64::MAX)==None`, `peak(27)==Some(9232)`.

<details><summary>Reference solution</summary>

```rust
fn next(n: u64) -> Option<u64> {
    if n.is_multiple_of(2) {
        Some(n / 2)
    } else {
        n.checked_mul(3)?.checked_add(1)
    }
}

pub fn steps(n: u64) -> Option<u32> {
    if n == 0 {
        return None;
    }
    let (mut n, mut count) = (n, 0);
    let result = loop {
        if n == 1 {
            break count;
        }
        n = next(n)?;
        count += 1;
    };
    Some(result)
}

pub fn peak(mut n: u64) -> Option<u64> {
    if n == 0 {
        return None;
    }
    let mut hi = n;
    while n != 1 {
        n = next(n)?;
        hi = hi.max(n);
    }
    Some(hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collatz() {
        assert_eq!(steps(1), Some(0));
        assert_eq!(steps(27), Some(111));
        assert_eq!(steps(0), None);
        assert_eq!(steps(u64::MAX), None);
        assert_eq!(peak(27), Some(9232));
    }
}
```

</details>

---

## D9 — Binary by hand (target 8 min)

Write `to_binary(n: u32) -> String` (no `format!("{:b}")`), `from_binary(s: &str) -> Option<u32>` (rejects empty input, bad chars and overflow), `popcount(n: u64) -> u32` with Kernighan's trick, and `is_pow2(n: u64) -> bool` with a bit trick.

**Tests:** round-trip for `[0, 1, 10, u32::MAX]`; `from_binary("")`, `from_binary("102")` and 33 ones are `None`; `popcount(u64::MAX)==64`; `is_pow2(0)==false`, `is_pow2(1<<40)==true`.

<details><summary>Reference solution</summary>

```rust
pub fn to_binary(n: u32) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let width = u32::BITS - n.leading_zeros();
    let mut s = String::with_capacity(width as usize);
    for i in (0..width).rev() {
        s.push(if (n >> i) & 1 == 1 { '1' } else { '0' });
    }
    s
}

pub fn from_binary(s: &str) -> Option<u32> {
    if s.is_empty() {
        return None;
    }
    let mut v: u32 = 0;
    for b in s.bytes() {
        let bit = match b {
            b'0' => 0,
            b'1' => 1,
            _ => return None,
        };
        v = v.checked_mul(2)?.checked_add(bit)?;
    }
    Some(v)
}

pub fn popcount(mut n: u64) -> u32 {
    let mut c = 0;
    while n != 0 {
        n &= n - 1;
        c += 1;
    }
    c
}

pub fn is_pow2(n: u64) -> bool {
    n != 0 && n & (n - 1) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary() {
        for n in [0, 1, 10, u32::MAX] {
            assert_eq!(from_binary(&to_binary(n)), Some(n));
            assert_eq!(to_binary(n), format!("{n:b}"));
        }
        assert_eq!(from_binary(""), None);
        assert_eq!(from_binary("102"), None);
        assert_eq!(from_binary(&"1".repeat(33)), None);
        assert_eq!(popcount(u64::MAX), 64);
        assert!(!is_pow2(0));
        assert!(is_pow2(1 << 40));
        assert!(!is_pow2(6));
    }
}
```

</details>

---

## D10 — Base conversion 2..=36 (target 10 min)

Write `to_base(n: u64, base: u32) -> Option<String>` (lowercase, `None` for an invalid base) and `from_base(s: &str, base: u32) -> Option<u64>` (case-insensitive, `None` on empty input, a bad digit or overflow).

**Tests:** `to_base(255,16)==Some("ff")`, `to_base(0,2)==Some("0")`, `to_base(5,1)==None`, `from_base("FF",16)==Some(255)`, `from_base("z",36)==Some(35)`, round-trip `u64::MAX` in every base 2..=36, overflow returns `None`.

**Check:** `(2..=36).contains(&base)`, not two comparisons.

<details><summary>Reference solution</summary>

```rust
pub fn to_base(mut n: u64, base: u32) -> Option<String> {
    if !(2..=36).contains(&base) {
        return None;
    }
    let mut digits = Vec::new();
    loop {
        // n % base < 36, so the narrowing is exact.
        let d = (n % u64::from(base)) as u32;
        digits.push(char::from_digit(d, base)?);
        n /= u64::from(base);
        if n == 0 {
            break;
        }
    }
    let mut s = String::with_capacity(digits.len());
    for &c in digits.iter().rev() {
        s.push(c);
    }
    Some(s)
}

pub fn from_base(s: &str, base: u32) -> Option<u64> {
    if !(2..=36).contains(&base) || s.is_empty() {
        return None;
    }
    let mut v: u64 = 0;
    for c in s.chars() {
        let d = c.to_digit(base)?;
        v = v.checked_mul(u64::from(base))?.checked_add(u64::from(d))?;
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bases() {
        assert_eq!(to_base(255, 16).as_deref(), Some("ff"));
        assert_eq!(to_base(0, 2).as_deref(), Some("0"));
        assert_eq!(to_base(5, 1), None);
        assert_eq!(from_base("FF", 16), Some(255));
        assert_eq!(from_base("z", 36), Some(35));
        assert_eq!(from_base("", 10), None);
        assert_eq!(from_base("18446744073709551616", 10), None);
        for b in 2..=36 {
            assert_eq!(from_base(&to_base(u64::MAX, b).unwrap(), b), Some(u64::MAX));
        }
    }
}
```

</details>

---

## D11 — Array katas (target 10 min)

For `[i32; N]` with const generics: `reverse_in_place(&mut [i32; N])` with two indices and `swap`, `rotate_left([i32; N], k) -> [i32; N]` (handles `N == 0` and `k > N`), and `kadane([i32; N]) -> Option<i64>`.

**Tests:** reversing `[1,2,3,4]` and `[]`; `rotate_left([1,2,3,4,5], 7) == [3,4,5,1,2]`; `kadane([-2,1,-3,4,-1,2,1,-5,4]) == Some(6)`, `kadane([]) == None`, `kadane([-3,-1]) == Some(-1)`.

<details><summary>Reference solution</summary>

```rust
pub fn reverse_in_place<const N: usize>(a: &mut [i32; N]) {
    if N < 2 {
        return;
    }
    let (mut i, mut j) = (0, N - 1);
    while i < j {
        a.swap(i, j);
        i += 1;
        j -= 1;
    }
}

pub fn rotate_left<const N: usize>(a: [i32; N], k: usize) -> [i32; N] {
    if N == 0 {
        return a;
    }
    let mut out = [0; N];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = a[(i + k % N) % N];
    }
    out
}

pub fn kadane<const N: usize>(a: [i32; N]) -> Option<i64> {
    let (&first, rest) = a.split_first()?;
    let mut best = i64::from(first);
    let mut here = best;
    for &x in rest {
        let x = i64::from(x);
        here = x.max(here + x);
        best = best.max(here);
    }
    Some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrays() {
        let mut a = [1, 2, 3, 4];
        reverse_in_place(&mut a);
        assert_eq!(a, [4, 3, 2, 1]);
        let mut e: [i32; 0] = [];
        reverse_in_place(&mut e);
        assert_eq!(rotate_left([1, 2, 3, 4, 5], 7), [3, 4, 5, 1, 2]);
        assert_eq!(rotate_left([], 3), []);
        assert_eq!(kadane([-2, 1, -3, 4, -1, 2, 1, -5, 4]), Some(6));
        assert_eq!(kadane([]), None);
        assert_eq!(kadane([-3, -1]), Some(-1));
    }
}
```

</details>

---

## D12 — Fast power and `pow_mod` (target 10 min)

Write `pow(base: u64, exp: u32) -> Option<u64>` by squaring (don't square on the last iteration), `mul_mod(a, b, m) -> u64` via `u128`, and `pow_mod(base, exp, m) -> u64` (handle `m == 1`).

**Tests:** `pow` matches `checked_pow` for bases 0..20 and exps 0..70; `pow(1<<32, 1) == Some(1<<32)`; `pow_mod(2, 10, 1000) == 24`; `pow_mod(5, 0, 1) == 0`; Fermat's little theorem as a sanity check: for the prime `p = 1_000_000_007`, `pow_mod(3, p - 1, p) == 1`.

<details><summary>Reference solution</summary>

```rust
pub fn pow(mut base: u64, mut exp: u32) -> Option<u64> {
    let mut acc: u64 = 1;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = acc.checked_mul(base)?;
        }
        exp >>= 1;
        if exp > 0 {
            base = base.checked_mul(base)?;
        }
    }
    Some(acc)
}

pub fn mul_mod(a: u64, b: u64, m: u64) -> u64 {
    // The remainder is < m <= u64::MAX, so narrowing is exact.
    (u128::from(a) * u128::from(b) % u128::from(m)) as u64
}

pub fn pow_mod(base: u64, mut exp: u64, m: u64) -> u64 {
    let mut result = 1 % m;
    let mut base = base % m;
    while exp > 0 {
        if exp & 1 == 1 {
            result = mul_mod(result, base, m);
        }
        base = mul_mod(base, base, m);
        exp >>= 1;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powers() {
        for b in 0..20u64 {
            for e in 0..70u32 {
                assert_eq!(pow(b, e), b.checked_pow(e), "{b}^{e}");
            }
        }
        assert_eq!(pow(1 << 32, 1), Some(1 << 32));
        assert_eq!(pow_mod(2, 10, 1000), 24);
        assert_eq!(pow_mod(5, 0, 1), 0);
        let p = 1_000_000_007;
        assert_eq!(pow_mod(3, p - 1, p), 1);
    }
}
```

</details>
