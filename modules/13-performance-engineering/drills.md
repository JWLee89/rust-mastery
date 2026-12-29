# Module 13 — Drills: performance muscle memory

Rules (same as every module):

- Write each drill **from a blank file**, without looking at the README or the reference
  solution. Use a scratch crate: `cargo new --lib /tmp/drills13 && cd /tmp/drills13`, put the
  drill in `src/lib.rs` with a couple of `#[test]`s, and run `cargo test` (or `cargo test --release`
  for the timing drills).
- Start a timer. The target time is for a clean, compiling, test-passing version. Beat it
  comfortably before moving the drill to a longer interval.
- After finishing, compare with the reference solution and note *one* thing to do differently next
  time.
- Run `cargo clippy -- -W clippy::pedantic` on your drill once in a while: it catches
  `format_push_string`, `needless_pass_by_value` and similar performance-relevant habits.

## Repetition schedule

Each drill is repeated on day 1 (when introduced), day 3, day 7 and day 14 of its own timeline,
then monthly. Drills marked ★ are the ones you will type most often in Advent of Code: keep those
in a weekly rotation afterwards.

| Drill | Topic                                  | Target  | Introduced (module day) | Repeat on   |
|-------|----------------------------------------|---------|-------------------------|-------------|
| 1     | `bench` harness with `black_box`       | 6 min   | Day 1                   | 3, 7, 14    |
| 2     | Amdahl in your head + in code          | 3 min   | Day 1                   | 3, 7, 14    |
| 3 ★   | Reused line buffer + scratch Vec       | 5 min   | Day 2                   | 4, 8, 15    |
| 4     | `write!` into a reused `String`        | 3 min   | Day 2                   | 4, 8, 15    |
| 5     | SoA struct with `push` + update loop   | 8 min   | Day 3                   | 5, 9, 16    |
| 6     | `as_chunks` dot product, 8 accumulators | 5 min  | Day 3                   | 5, 9, 16    |
| 7 ★   | `ints()` iterator over bytes           | 8 min   | Day 4                   | 6, 10, 17   |
| 8     | Letter counts and anagram with `[_; 26]` | 4 min | Day 4                   | 6, 10, 17   |
| 9     | `BufWriter` + `stdout().lock()` main   | 3 min   | Day 5                   | 7, 11, 18   |
| 10 ★  | Memoized recursion with a `HashMap`    | 6 min   | Day 5                   | 7, 11, 18   |
| 11    | Bitset: insert/contains/len/iter       | 10 min  | Day 6                   | 8, 12, 19   |
| 12 ★  | FxHasher + `FxHashMap` alias           | 6 min   | Day 6                   | 8, 12, 19   |
| 13    | `thread::scope` parallel sum           | 5 min   | Day 7                   | 9, 13, 20   |
| 14 ★  | Flat grid: parse + neighbours          | 10 min  | Day 7                   | 9, 13, 20   |

---

## Drill 1 — A `bench` function (6 min)

Write `fn bench<R>(name: &str, samples: u32, f: impl FnMut() -> R) -> Duration` that warms up
(~10% of `samples`, at least 1), times each sample with `Instant`, uses `black_box` on the result,
prints median and min, and returns the median. Use it from an `#[ignore]` test on
`(0..n).sum()` with a `black_box`ed `n`.

**Check:** `black_box` on the result inside the loop; `Vec::with_capacity` for the samples;
`sort_unstable`; median at `len / 2`; release mode when you run it.

<details><summary>Reference solution</summary>

```rust
use std::hint::black_box;
use std::time::{Duration, Instant};

pub fn bench<R>(name: &str, samples: u32, mut f: impl FnMut() -> R) -> Duration {
    let samples = samples.max(1);
    for _ in 0..samples.div_ceil(10) {
        black_box(f());
    }
    let mut times = Vec::with_capacity(samples as usize);
    for _ in 0..samples {
        let t = Instant::now();
        black_box(f());
        times.push(t.elapsed());
    }
    times.sort_unstable();
    let median = times[times.len() / 2];
    println!("{name}: median {median:?}, min {:?}", times[0]);
    median
}

#[test]
#[ignore]
fn bench_sum() {
    let n = black_box(1_000_000u64);
    bench("sum", 50, || (0..n).sum::<u64>());
}
```
</details>

---

## Drill 2 — Amdahl (3 min)

Without a calculator, write down: (a) overall speedup when 40% of the runtime gets 4x faster;
(b) the ceiling for that 40%; (c) the speedup when 95% gets 2x faster. Then write
`fn amdahl(p: f64, s: f64) -> f64` and a test asserting your three answers within `1e-9`.

**Check:** (a) `1 / (0.6 + 0.1) = 1.428...`; (b) `1 / 0.6 = 1.666...`; (c) `1 / (0.05 + 0.475) =
1.904...`. If you got these wrong, re-read README §2.1.

<details><summary>Reference solution</summary>

```rust
pub fn amdahl(p: f64, s: f64) -> f64 {
    1.0 / ((1.0 - p) + p / s)
}

#[test]
fn answers() {
    assert!((amdahl(0.4, 4.0) - 1.0 / 0.7).abs() < 1e-9);
    assert!((amdahl(0.4, f64::INFINITY) - 1.0 / 0.6).abs() < 1e-9); // p / inf = 0
    assert!((amdahl(0.95, 2.0) - 1.0 / 0.525).abs() < 1e-9);
}
```
</details>

---

## Drill 3 ★ — Reused buffers over a reader (5 min)

Write `fn row_maxes(r: impl BufRead) -> Vec<i64>`: for each line of whitespace-separated integers,
push the maximum (skip empty lines). Use **one** `String` for `read_line` and **one** `Vec<i64>`
scratch buffer for the whole input, both cleared each iteration.

**Check:** `line.clear()` *after* processing (read_line appends!); `nums.clear()` before
`extend`; no `Vec<&str>` kept across iterations (that's broken/b01's E0502).

<details><summary>Reference solution</summary>

```rust
use std::io::BufRead;

pub fn row_maxes(mut r: impl BufRead) -> Vec<i64> {
    let mut line = String::new();
    let mut nums: Vec<i64> = Vec::new();
    let mut out = Vec::new();
    while r.read_line(&mut line).expect("read failed") > 0 {
        nums.clear();
        nums.extend(line.split_ascii_whitespace().map(|t| t.parse::<i64>().unwrap()));
        if let Some(&m) = nums.iter().max() {
            out.push(m);
        }
        line.clear(); // read_line appends to the buffer
    }
    out
}

#[test]
fn works() {
    assert_eq!(row_maxes("1 5 3\n\n-2 -7\n".as_bytes()), vec![5, -2]);
}
```

(For max alone you don't need `nums` at all — `line.split_ascii_whitespace().map(..).max()` —
but the point of the drill is the reuse pattern for when you do.)
</details>

---

## Drill 4 — `write!` into a reused `String` (3 min)

Write `struct Fmt { buf: String }` with `fn point(&mut self, x: i32, y: i32) -> &str` returning
`"(x,y)"` built in `buf` without `format!`.

**Check:** `use std::fmt::Write as _;`; `self.buf.clear()` first; return `&self.buf`; handle the
`fmt::Result` (`.unwrap()` / `expect` is fine for a `String`).

<details><summary>Reference solution</summary>

```rust
use std::fmt::Write as _;

#[derive(Default)]
pub struct Fmt {
    buf: String,
}

impl Fmt {
    pub fn point(&mut self, x: i32, y: i32) -> &str {
        self.buf.clear();
        write!(self.buf, "({x},{y})").expect("writing to a String cannot fail");
        &self.buf
    }
}

#[test]
fn works() {
    let mut f = Fmt::default();
    assert_eq!(f.point(1, -2), "(1,-2)");
    assert_eq!(f.point(30, 4), "(30,4)");
}
```
</details>

---

## Drill 5 — SoA particles (8 min)

Write `struct Particles { x: Vec<f32>, vx: Vec<f32>, alive: Vec<bool> }` with `push(x, vx,
alive)`, `len()`, and `step(&mut self, dt: f32)` that moves alive particles. Write the loop so it
can vectorize.

**Check:** `push` is the only way to add (equal lengths invariant); `step` zips three iterators,
no indexing; the store is unconditional with a selected value.

<details><summary>Reference solution</summary>

```rust
#[derive(Default)]
pub struct Particles {
    x: Vec<f32>,
    vx: Vec<f32>,
    alive: Vec<bool>,
}

impl Particles {
    pub fn push(&mut self, x: f32, vx: f32, alive: bool) {
        self.x.push(x);
        self.vx.push(vx);
        self.alive.push(alive);
    }

    pub fn len(&self) -> usize {
        self.x.len()
    }

    pub fn step(&mut self, dt: f32) {
        for ((x, v), &a) in self.x.iter_mut().zip(&self.vx).zip(&self.alive) {
            let moved = *x + v * dt;
            *x = if a { moved } else { *x }; // select, not a conditional store
        }
    }
}

#[test]
fn works() {
    let mut p = Particles::default();
    p.push(0.0, 1.0, true);
    p.push(0.0, 1.0, false);
    p.step(0.5);
    assert_eq!(p.x, vec![0.5, 0.0]);
    assert_eq!(p.len(), 2);
}
```
</details>

---

## Drill 6 — Dot product with `as_chunks` and 8 accumulators (5 min)

`fn dot(a: &[f32], b: &[f32]) -> f32`, panicking on length mismatch, handling any length.

**Check:** `assert_eq!` on lengths first; `as_chunks::<8>()` on both; remainders handled;
accumulators summed at the end; test lengths 0, 7, 8, 9, 100 against a naive version with a
tolerance.

<details><summary>Reference solution</summary>

```rust
pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len(), "length mismatch");
    let (ca, ra) = a.as_chunks::<8>();
    let (cb, rb) = b.as_chunks::<8>();
    let mut acc = [0.0f32; 8];
    for (x, y) in ca.iter().zip(cb) {
        for i in 0..8 {
            acc[i] += x[i] * y[i];
        }
    }
    acc.iter().sum::<f32>() + ra.iter().zip(rb).map(|(x, y)| x * y).sum::<f32>()
}

#[test]
fn all_lengths() {
    for n in [0, 7, 8, 9, 100] {
        let a: Vec<f32> = (0..n).map(|i| i as f32 * 0.5).collect();
        let b: Vec<f32> = (0..n).map(|i| 1.0 - i as f32 * 0.1).collect();
        let naive: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
        assert!((dot(&a, &b) - naive).abs() < 1e-3 * (1.0 + naive.abs()), "n = {n}");
    }
}
```
</details>

---

## Drill 7 ★ — `ints()`: every integer in a byte slice (8 min)

`fn ints(s: &[u8]) -> impl Iterator<Item = i64> + '_` yielding every integer in the text; a `-`
directly before a digit makes it negative. `b"p=-3,4 v=10-2"` → `-3, 4, 10, -2`. No allocation.

**Check:** works at the very start and end of the input; a lone `-` yields nothing; uses
`is_ascii_digit` and `b - b'0'`; returns an iterator (not a `Vec`).

<details><summary>Reference solution</summary>

```rust
pub fn ints(s: &[u8]) -> impl Iterator<Item = i64> + '_ {
    let mut i = 0;
    std::iter::from_fn(move || {
        while i < s.len() && !s[i].is_ascii_digit() {
            i += 1;
        }
        if i == s.len() {
            return None;
        }
        let neg = i > 0 && s[i - 1] == b'-';
        let mut n: i64 = 0;
        while i < s.len() && s[i].is_ascii_digit() {
            n = n * 10 + i64::from(s[i] - b'0');
            i += 1;
        }
        Some(if neg { -n } else { n })
    })
}

#[test]
fn works() {
    assert_eq!(ints(b"p=-3,4 v=10-2").collect::<Vec<_>>(), vec![-3, 4, 10, -2]);
    assert_eq!(ints(b"-").count(), 0);
    assert_eq!(ints(b"42").collect::<Vec<_>>(), vec![42]);
}
```
</details>

---

## Drill 8 — Arrays instead of `HashMap` (4 min)

`fn letter_counts(s: &str) -> [u32; 26]` (case-insensitive, ASCII letters only) and
`fn is_anagram(a: &str, b: &str) -> bool` using one `[i32; 26]`.

**Check:** `bytes()` not `chars()`; `to_ascii_lowercase() - b'a'` as the index; `usize::from`;
no allocation at all.

<details><summary>Reference solution</summary>

```rust
pub fn letter_counts(s: &str) -> [u32; 26] {
    let mut c = [0u32; 26];
    for b in s.bytes().filter(u8::is_ascii_alphabetic) {
        c[usize::from(b.to_ascii_lowercase() - b'a')] += 1;
    }
    c
}

pub fn is_anagram(a: &str, b: &str) -> bool {
    let mut d = [0i32; 26];
    for x in a.bytes().filter(u8::is_ascii_alphabetic) {
        d[usize::from(x.to_ascii_lowercase() - b'a')] += 1;
    }
    for x in b.bytes().filter(u8::is_ascii_alphabetic) {
        d[usize::from(x.to_ascii_lowercase() - b'a')] -= 1;
    }
    d.iter().all(|&v| v == 0)
}

#[test]
fn works() {
    assert_eq!(letter_counts("aAb!")[0], 2);
    assert!(is_anagram("Listen", "silent"));
    assert!(!is_anagram("ab", "abb"));
}
```
</details>

---

## Drill 9 — Fast output `main` (3 min)

Write a `main` that prints the squares of `0..1_000_000`, one per line, fast. Then time it with
`time cargo run --release > /dev/null` against a `println!` version.

**Check:** `stdout().lock()` once; `BufWriter`; `writeln!` with `?`; explicit `flush()`; `main`
returns `io::Result<()>`.

<details><summary>Reference solution</summary>

```rust
use std::io::{self, BufWriter, Write};

fn main() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for i in 0u64..1_000_000 {
        writeln!(out, "{}", i * i)?;
    }
    out.flush() // surface write errors instead of losing them in Drop
}
```
</details>

---

## Drill 10 ★ — Memoized recursion (6 min)

Count the ways to climb `n` stairs taking 1, 2 or 3 steps at a time, for `n` up to 70, with
`fn ways(n: u64, memo: &mut HashMap<u64, u64>) -> u64`. Then do it again bottom-up with three
rolling variables (no memo at all).

**Check:** base cases (`ways(0) = 1`, negatives impossible: guard before subtracting); memo
lookup *before* recursing; insert after; `ways(4) == 7`, `ways(10) == 274`; bottom-up agrees.

<details><summary>Reference solution</summary>

```rust
use std::collections::HashMap;

pub fn ways(n: u64, memo: &mut HashMap<u64, u64>) -> u64 {
    if n == 0 {
        return 1;
    }
    if let Some(&w) = memo.get(&n) {
        return w;
    }
    let w = (1..=3).filter(|&s| s <= n).map(|s| ways(n - s, memo)).sum();
    memo.insert(n, w);
    w
}

pub fn ways_bottom_up(n: u64) -> u64 {
    // (ways(i-3), ways(i-2), ways(i-1)) rolling window; ways(-2) = ways(-1) = 0, ways(0) = 1
    let (mut a, mut b, mut c) = (0u64, 0u64, 1u64);
    for _ in 0..n {
        (a, b, c) = (b, c, a + b + c);
    }
    c
}

#[test]
fn works() {
    let mut m = HashMap::new();
    assert_eq!(ways(4, &mut m), 7);
    assert_eq!(ways(10, &mut m), 274);
    for n in 0..=70 {
        assert_eq!(ways(n, &mut m), ways_bottom_up(n));
    }
}
```
</details>

---

## Drill 11 — Bitset (10 min)

`struct BitSet { words: Vec<u64> }` with `insert(i) -> bool` (grows), `contains(i)`, `len()`, and
`iter()` yielding members in increasing order.

**Check:** `i / 64`, `i % 64`; `resize` on insert past the end; `get` (no panic) in `contains`;
`count_ones`; iteration with `trailing_zeros` and `w &= w - 1`.

<details><summary>Reference solution</summary>

```rust
#[derive(Default)]
pub struct BitSet {
    words: Vec<u64>,
}

impl BitSet {
    pub fn insert(&mut self, i: usize) -> bool {
        let w = i / 64;
        if w >= self.words.len() {
            self.words.resize(w + 1, 0);
        }
        let mask = 1u64 << (i % 64);
        let new = self.words[w] & mask == 0;
        self.words[w] |= mask;
        new
    }

    pub fn contains(&self, i: usize) -> bool {
        self.words.get(i / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
    }

    pub fn len(&self) -> usize {
        self.words.iter().map(|w| w.count_ones() as usize).sum()
    }

    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.words.iter().enumerate().flat_map(|(wi, &w)| {
            let mut w = w;
            std::iter::from_fn(move || {
                (w != 0).then(|| {
                    let tz = w.trailing_zeros() as usize;
                    w &= w - 1;
                    wi * 64 + tz
                })
            })
        })
    }
}

#[test]
fn works() {
    let mut s = BitSet::default();
    assert!(s.insert(130));
    assert!(s.insert(1));
    assert!(!s.insert(1));
    assert!(s.contains(130) && !s.contains(2) && !s.contains(10_000));
    assert_eq!(s.len(), 2);
    assert_eq!(s.iter().collect::<Vec<_>>(), vec![1, 130]);
}
```
</details>

---

## Drill 12 ★ — FxHasher (6 min)

Implement `FxHasher` (`hash = (hash.rotl(5) ^ word) * 0x517cc1b727220a95`, wrapping), with
`write` (8-byte little-endian words, then leftover bytes one by one), `write_u64`, `finish`; then
`type FxHashMap<K, V> = HashMap<K, V, BuildHasherDefault<FxHasher>>` and use it.

**Check:** `wrapping_mul`; `#[derive(Default)]` on the hasher; `FxHashMap::default()` (not
`new()`, which is E0599); `as_chunks::<8>()` + `u64::from_le_bytes`.

<details><summary>Reference solution</summary>

```rust
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

#[derive(Default)]
pub struct FxHasher {
    hash: u64,
}

impl FxHasher {
    fn add(&mut self, w: u64) {
        self.hash = (self.hash.rotate_left(5) ^ w).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl Hasher for FxHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for w in words {
            self.add(u64::from_le_bytes(*w));
        }
        for &b in rest {
            self.add(u64::from(b));
        }
    }

    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }

    fn finish(&self) -> u64 {
        self.hash
    }
}

pub type FxHashMap<K, V> = HashMap<K, V, BuildHasherDefault<FxHasher>>;

#[test]
fn works() {
    let mut m: FxHashMap<&str, u32> = FxHashMap::default();
    *m.entry("a").or_insert(0) += 1;
    *m.entry("a").or_insert(0) += 1;
    assert_eq!(m["a"], 2);
}
```
</details>

---

## Drill 13 — Scoped-thread parallel sum (5 min)

`fn par_sum(data: &[u64], threads: usize) -> u64` with `std::thread::scope`, one chunk per
thread, local sums combined at the end. Must handle `threads == 0` and an empty slice.

**Check:** `threads.max(1)`; chunk size `div_ceil(threads).max(1)` (`chunks(0)` panics);
handles collected into a `Vec` *before* joining (otherwise you spawn and join one at a time).

<details><summary>Reference solution</summary>

```rust
pub fn par_sum(data: &[u64], threads: usize) -> u64 {
    let chunk = data.len().div_ceil(threads.max(1)).max(1);
    std::thread::scope(|s| {
        let hs: Vec<_> = data
            .chunks(chunk)
            .map(|c| s.spawn(move || c.iter().sum::<u64>()))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).sum()
    })
}

#[test]
fn works() {
    let v: Vec<u64> = (1..=1000).collect();
    for t in 0..=9 {
        assert_eq!(par_sum(&v, t), 500_500);
    }
    assert_eq!(par_sum(&[], 4), 0);
}
```
</details>

---

## Drill 14 ★ — Flat AoC grid (10 min)

`struct Grid { w: usize, h: usize, cells: Vec<u8> }` with `parse(&[u8]) -> Grid` (lines of equal
length, ignore empty lines and a trailing `\r`), `get(x, y) -> Option<u8>`, and
`neighbors(i) -> impl Iterator<Item = usize>` (4-neighbourhood, flat indices).

**Check:** one allocation for `cells` (`extend_from_slice` per row); `checked_add_signed` or
explicit comparisons for edges; `i % w`, `i / w`; no `Vec<Vec<_>>` anywhere.

<details><summary>Reference solution</summary>

```rust
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub cells: Vec<u8>,
}

impl Grid {
    pub fn parse(input: &[u8]) -> Grid {
        let mut cells = Vec::with_capacity(input.len());
        let (mut w, mut h) = (0, 0);
        for line in input.split(|&b| b == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.is_empty() {
                continue;
            }
            w = line.len();
            h += 1;
            cells.extend_from_slice(line);
        }
        Grid { w, h, cells }
    }

    pub fn get(&self, x: usize, y: usize) -> Option<u8> {
        (x < self.w && y < self.h).then(|| self.cells[y * self.w + x])
    }

    pub fn neighbors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = (i % self.w, i / self.w);
        [(0isize, -1isize), (0, 1), (-1, 0), (1, 0)]
            .into_iter()
            .filter_map(move |(dx, dy)| {
                let nx = x.checked_add_signed(dx).filter(|&v| v < self.w)?;
                let ny = y.checked_add_signed(dy).filter(|&v| v < self.h)?;
                Some(ny * self.w + nx)
            })
    }
}

#[test]
fn works() {
    let g = Grid::parse(b"abc\r\ndef\n\n");
    assert_eq!((g.w, g.h), (3, 2));
    assert_eq!(g.get(2, 1), Some(b'f'));
    assert_eq!(g.get(3, 0), None);
    assert_eq!(g.neighbors(0).collect::<Vec<_>>(), vec![3, 1]);
    assert_eq!(g.neighbors(4).collect::<Vec<_>>(), vec![1, 3, 5]);
}
```
</details>
