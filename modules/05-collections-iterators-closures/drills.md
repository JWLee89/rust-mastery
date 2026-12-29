# Module 05 Drills: Collections, Iterators & Closures

Muscle memory comes from writing the same small programs from an empty file over and over, until your fingers know the API before you've consciously thought about it.

## Rules

1. **Blank file, no peeking.** Create a scratch crate once (`cargo new --lib /tmp/drills05`), and for each drill delete `src/lib.rs` and start again. No docs, no autocomplete-by-AI, no looking at previous attempts. rust-analyzer's type hints are allowed.
2. **Timer on.** Stop at the target time even if you're not done, and note how far you got.
3. **Check:** `cargo test` passes using the tests in the reference solution (copy only the `#[cfg(test)]` module in *after* you finish), and `cargo clippy -- -D warnings` is clean.
4. **Log it:** date, drill, time, what you got stuck on. Anything you got stuck on goes into the next repetition's "watch for" list.
5. **Schedule (spaced repetition):** do each drill on day **1, 3, 7, 14, 30** after first meeting it (the module's day plan in `README.md` slots these in). If you blow the target time by >50%, reset that drill's schedule to day 1.

| # | Drill | Target | Core skills |
|---|---|---|---|
| D1 | Vec growth logger | 5 min | `capacity`, `with_capacity`, amortized growth |
| D2 | Word count + top-k | 8 min | `entry`, `sort_unstable_by`, tuple keys |
| D3 | Two-sum | 5 min | `HashMap` seen-map, single pass |
| D4 | Group anagrams | 8 min | array keys, `or_default().push()`, deterministic output |
| D5 | Fibonacci iterator | 6 min | `impl Iterator`, `checked_add`, `FusedIterator` |
| D6 | Double-ended Countdown | 10 min | `DoubleEndedIterator`, `ExactSizeIterator`, `size_hint` |
| D7 | Parse-all with `collect` into `Result` | 4 min | `FromIterator for Result`, turbofish, `?` |
| D8 | Closure factories | 6 min | `impl FnMut`, `move`, `compose` |
| D9 | Memoizing closure | 8 min | generic closure bound, `HashMap` cache, `Clone` bounds |
| D10 | Merge intervals | 8 min | `sort_unstable_by_key`, `last_mut` |
| D11 | Sliding window max | 10 min | `VecDeque` monotonic queue of indices |
| D12 | Dijkstra | 15 min | `BinaryHeap<Reverse<..>>`, lazy deletion |
| D13 | `IntoIterator` for your type + desugared `for` | 8 min | three `IntoIterator` impls, the `for` loop desugaring |
| D14 | Desugar a closure by hand | 8 min | capture modes as struct fields |

---

## D1: Vec growth logger (5 min)

**Task:** `fn growth_log(n: usize) -> Vec<usize>` pushes `0..n` into an empty `Vec<u64>` and returns every *distinct* capacity it observed, starting from the initial 0. Then `fn presized_reallocs(n) -> usize` does the same with `with_capacity(n)` and returns how many times the capacity changed (should be 0).

**Check:** `growth_log(20) == [0, 4, 8, 16, 32]`. You can explain why each step doubles, and where the 4 comes from.

<details><summary>Reference solution</summary>

```rust
pub fn growth_log(n: usize) -> Vec<usize> {
    let mut v: Vec<u64> = Vec::new();
    let mut caps = vec![v.capacity()];
    for i in 0..n as u64 {
        v.push(i);
        // last() is always Some: we seeded `caps` with the initial capacity.
        if caps.last() != Some(&v.capacity()) {
            caps.push(v.capacity());
        }
    }
    caps
}

pub fn presized_reallocs(n: usize) -> usize {
    let mut v: Vec<u64> = Vec::with_capacity(n);
    let mut prev = v.capacity();
    let mut changes = 0;
    for i in 0..n as u64 {
        v.push(i);
        if v.capacity() != prev {
            changes += 1;
            prev = v.capacity();
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn doubles() {
        assert_eq!(growth_log(20), [0, 4, 8, 16, 32]);
        assert_eq!(growth_log(0), [0]);
    }
    #[test]
    fn presized_never_reallocates() {
        assert_eq!(presized_reallocs(1000), 0);
    }
}
```
</details>

---

## D2: Word count + top-k (8 min)

**Task:** `fn top_k(text: &str, k: usize) -> Vec<(String, usize)>`. Lowercase, split on anything that isn't ASCII alphanumeric, count with the entry API, and return the `k` most frequent, ordered by count descending and then word ascending.

**Check:** ties are broken alphabetically; `k` larger than the number of distinct words is fine; empty text gives an empty Vec.

<details><summary>Reference solution</summary>

```rust
use std::collections::HashMap;

pub fn top_k(text: &str, k: usize) -> Vec<(String, usize)> {
    let mut freq: HashMap<String, usize> = HashMap::new();
    for w in text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        *freq.entry(w.to_ascii_lowercase()).or_insert(0) += 1;
    }
    let mut v: Vec<(String, usize)> = freq.into_iter().collect();
    // Count descending, then word ascending: compare b-to-a on count, a-to-b on word.
    v.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.truncate(k);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_and_ties() {
        let got = top_k("The cat; the DOG. the cat! bird", 3);
        assert_eq!(
            got,
            [("the".to_string(), 3), ("cat".to_string(), 2), ("bird".to_string(), 1)]
        );
    }
    #[test]
    fn edge_cases() {
        assert!(top_k("", 5).is_empty());
        assert_eq!(top_k("a a", 10), [("a".to_string(), 2)]);
    }
}
```
</details>

---

## D3: Two-sum (5 min)

**Task:** `fn two_sum(nums: &[i32], target: i32) -> Option<(usize, usize)>` returns indices `i < j` with `nums[i] + nums[j] == target`, in one pass and O(n).

**Check:** it handles duplicates (`[3, 3]`, target 6) and doesn't pair an element with itself.

<details><summary>Reference solution</summary>

```rust
use std::collections::HashMap;

pub fn two_sum(nums: &[i32], target: i32) -> Option<(usize, usize)> {
    let mut seen: HashMap<i32, usize> = HashMap::with_capacity(nums.len());
    for (j, &x) in nums.iter().enumerate() {
        // Look up BEFORE inserting so x can't pair with itself.
        if let Some(&i) = seen.get(&(target - x)) {
            return Some((i, j));
        }
        seen.insert(x, j);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_pairs() {
        assert_eq!(two_sum(&[2, 7, 11, 15], 9), Some((0, 1)));
        assert_eq!(two_sum(&[3, 3], 6), Some((0, 1)));
        assert_eq!(two_sum(&[3], 6), None);
        assert_eq!(two_sum(&[], 0), None);
    }
}
```
</details>

---

## D4: Group anagrams (8 min)

**Task:** `fn group_anagrams<'a>(words: &[&'a str]) -> Vec<Vec<&'a str>>` for lowercase ASCII words. Use a `[u8; 26]` letter-count key. Output: each group sorted, groups sorted by their first word.

**Check:** no `String` allocations for keys; output is deterministic.

<details><summary>Reference solution</summary>

```rust
use std::collections::HashMap;

pub fn group_anagrams<'a>(words: &[&'a str]) -> Vec<Vec<&'a str>> {
    // [u8; 26] is Copy + Hash + Eq: a stack-allocated key, no sorting per word.
    let mut groups: HashMap<[u8; 26], Vec<&'a str>> = HashMap::new();
    for &w in words {
        let mut key = [0u8; 26];
        for b in w.bytes() {
            key[(b - b'a') as usize] += 1;
        }
        groups.entry(key).or_default().push(w);
    }
    let mut out: Vec<Vec<&str>> = groups
        .into_values()
        .map(|mut g| {
            g.sort_unstable();
            g
        })
        .collect();
    out.sort_unstable_by(|a, b| a[0].cmp(b[0])); // groups are never empty
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groups() {
        let got = group_anagrams(&["eat", "tea", "tan", "ate", "nat", "bat"]);
        assert_eq!(got, vec![vec!["ate", "eat", "tea"], vec!["bat"], vec!["nat", "tan"]]);
        assert!(group_anagrams(&[]).is_empty());
    }
}
```
</details>

---

## D5: Fibonacci iterator (6 min)

**Task:** `struct Fib` implementing `Iterator<Item = u64>` that yields 0, 1, 1, 2, 3, ... and **ends** (returns `None` forever) instead of overflowing. Also implement `FusedIterator`. Bonus: the same thing as a one-liner with `std::iter::successors`.

**Check:** `Fib::new().count() == 94` (F(0) through F(93) fit in a `u64`).

<details><summary>Reference solution</summary>

```rust
use std::iter::FusedIterator;

pub struct Fib {
    // `None` in `curr` marks exhaustion; using Option avoids a separate `done` flag.
    curr: Option<u64>,
    next: Option<u64>,
}

impl Fib {
    pub fn new() -> Self {
        Fib { curr: Some(0), next: Some(1) }
    }
}

impl Default for Fib {
    fn default() -> Self {
        Self::new()
    }
}

impl Iterator for Fib {
    type Item = u64;
    fn next(&mut self) -> Option<u64> {
        let out = self.curr?;
        // Shift the window; checked_add turns overflow into None (end of sequence).
        self.curr = self.next;
        self.next = match self.next {
            Some(n) => out.checked_add(n),
            None => None,
        };
        Some(out)
    }
}

impl FusedIterator for Fib {}

pub fn fib_successors() -> impl Iterator<Item = u64> {
    std::iter::successors(Some((0u64, 1u64)), |&(a, b)| Some((b, a.checked_add(b)?)))
        .map(|(a, _)| a)
        .chain(std::iter::once(12_200_160_415_121_876_738)) // F(93): its successor pair overflows
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sequence() {
        let first: Vec<u64> = Fib::new().take(8).collect();
        assert_eq!(first, [0, 1, 1, 2, 3, 5, 8, 13]);
        assert_eq!(Fib::new().count(), 94);
        assert_eq!(Fib::new().last(), Some(12_200_160_415_121_876_738));
    }
    #[test]
    fn fused() {
        let mut f = Fib::new().skip(94);
        assert_eq!(f.next(), None);
        assert_eq!(f.next(), None);
    }
    #[test]
    fn successors_matches() {
        assert!(Fib::new().eq(fib_successors()));
    }
}
```

Note how awkward the `successors` version gets at the boundary: the pair `(F(93), F(94))` can't exist. That's a good lesson in when a struct is clearer than a combinator.
</details>

---

## D6: Double-ended Countdown (10 min)

**Task:** `Countdown::new(n)` yields `n, n-1, ..., 1`. Implement `Iterator` (with exact `size_hint`), `DoubleEndedIterator`, `ExactSizeIterator`, and `FusedIterator`. Mixing `next` and `next_back` must never yield an element twice.

**Check:** `.rev()` gives `1..=n`, `.len()` is right after mixed consumption, `Countdown::new(0)` is empty.

<details><summary>Reference solution</summary>

```rust
use std::iter::FusedIterator;

#[derive(Debug, Clone)]
pub struct Countdown {
    lo: u32, // smallest remaining value (yielded by next_back)
    hi: u32, // largest remaining value (yielded by next); empty when lo > hi
}

impl Countdown {
    pub fn new(n: u32) -> Self {
        Countdown { lo: 1, hi: n }
    }
}

impl Iterator for Countdown {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        (self.lo <= self.hi).then(|| {
            let out = self.hi;
            self.hi -= 1; // hi >= lo >= 1, so no underflow
            out
        })
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = (self.hi + 1).saturating_sub(self.lo) as usize;
        (n, Some(n))
    }
}

impl DoubleEndedIterator for Countdown {
    fn next_back(&mut self) -> Option<u32> {
        (self.lo <= self.hi).then(|| {
            let out = self.lo;
            self.lo += 1;
            out
        })
    }
}

impl ExactSizeIterator for Countdown {}
impl FusedIterator for Countdown {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_ends() {
        assert_eq!(Countdown::new(3).collect::<Vec<_>>(), [3, 2, 1]);
        assert_eq!(Countdown::new(3).rev().collect::<Vec<_>>(), [1, 2, 3]);
        let mut c = Countdown::new(4);
        assert_eq!((c.next(), c.next_back(), c.len()), (Some(4), Some(1), 2));
        assert_eq!((c.next_back(), c.next(), c.next()), (Some(2), Some(3), None));
        assert_eq!(c.next_back(), None);
        assert_eq!(Countdown::new(0).len(), 0);
    }
}
```

Caveat: `hi + 1` overflows for `n == u32::MAX`. Discuss how you'd fix it (store a `remaining: u32` count instead, like ex10 does).
</details>

---

## D7: Parse-all with `collect` into `Result` (4 min)

**Task:** `fn parse_csv_ints(s: &str) -> Result<Vec<i64>, String>`: comma-separated, whitespace-tolerant, empty input gives `Ok(vec![])`, and the error message names the bad token: `bad token "x"`. Then `fn sum_csv(s) -> Result<i64, String>` uses `?` on it.

<details><summary>Reference solution</summary>

```rust
pub fn parse_csv_ints(s: &str) -> Result<Vec<i64>, String> {
    if s.trim().is_empty() {
        return Ok(Vec::new()); // "".split(',') yields one empty token
    }
    s.split(',')
        .map(str::trim)
        .map(|t| t.parse::<i64>().map_err(|_| format!("bad token {t:?}")))
        .collect() // Result<Vec<_>, _>: stops at the first Err
}

pub fn sum_csv(s: &str) -> Result<i64, String> {
    Ok(parse_csv_ints(s)?.iter().sum())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses() {
        assert_eq!(parse_csv_ints("1, 2 ,3"), Ok(vec![1, 2, 3]));
        assert_eq!(parse_csv_ints("  "), Ok(vec![]));
        assert_eq!(parse_csv_ints("1,x,3"), Err("bad token \"x\"".to_string()));
        assert_eq!(sum_csv("4,5"), Ok(9));
    }
}
```
</details>

---

## D8: Closure factories (6 min)

**Task:** write `make_counter() -> impl FnMut() -> u32` (returns 1, 2, 3...), `make_adder(n) -> impl Fn(i32) -> i32`, `compose(f, g) -> impl Fn(A) -> C` (apply `f` then `g`), and `make_op(c: char) -> Option<Box<dyn Fn(i32, i32) -> i32>>` for `+ - *`.

**Check:** two counters are independent; you can say why `make_op` needs `Box<dyn>` and the others don't.

<details><summary>Reference solution</summary>

```rust
pub fn make_counter() -> impl FnMut() -> u32 {
    let mut n = 0;
    move || {
        n += 1; // `n` lives inside the closure struct; `move` is required to own it
        n
    }
}

pub fn make_adder(n: i32) -> impl Fn(i32) -> i32 {
    move |x| x + n
}

pub fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |x| g(f(x))
}

// Different arms produce different closure types, so they need a common type: Box<dyn Fn>.
pub fn make_op(c: char) -> Option<Box<dyn Fn(i32, i32) -> i32>> {
    match c {
        '+' => Some(Box::new(|a, b| a + b)),
        '-' => Some(Box::new(|a, b| a - b)),
        '*' => Some(Box::new(|a, b| a * b)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn factories() {
        let mut a = make_counter();
        let mut b = make_counter();
        assert_eq!((a(), a(), b()), (1, 2, 1));
        let add5_then_double = compose(make_adder(5), |x| x * 2);
        assert_eq!(add5_then_double(1), 12);
        assert_eq!(make_op('-').map(|f| f(9, 4)), Some(5));
        assert!(make_op('/').is_none());
    }
}
```
</details>

---

## D9: Memoizing closure (8 min)

**Task:** `fn memoize<A, R>(f: impl Fn(A) -> R) -> impl FnMut(A) -> R` caches results in a `HashMap`. Prove with a call counter (a `Cell<u32>`, so the inner closure stays `Fn`) that repeated arguments don't call `f` again.

<details><summary>Reference solution</summary>

```rust
use std::collections::HashMap;
use std::hash::Hash;

pub fn memoize<A, R>(f: impl Fn(A) -> R) -> impl FnMut(A) -> R
where
    A: Eq + Hash + Clone, // cloned: one copy is the key, the other is f's argument
    R: Clone,             // cloned: the cache keeps its copy, the caller gets one
{
    let mut cache: HashMap<A, R> = HashMap::new();
    move |a: A| {
        if let Some(r) = cache.get(&a) {
            return r.clone();
        }
        let r = f(a.clone());
        cache.insert(a, r.clone());
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[test]
    fn caches() {
        let calls = Cell::new(0u32);
        let mut sq = memoize(|x: u64| {
            calls.set(calls.get() + 1);
            x * x
        });
        assert_eq!((sq(4), sq(4), sq(5), sq(4)), (16, 16, 25, 16));
        assert_eq!(calls.get(), 2);
    }
}
```

Why not `cache.entry(a).or_insert_with(|| f(a))`? `entry` takes the key by value, so `a` is moved before the closure could use it. You'd need `a.clone()` either way. Also, this shape only works for non-recursive `f`: a recursive function can't call its own memoized wrapper. ex13 covers that.
</details>

---

## D10: Merge intervals (8 min)

**Task:** `fn merge(v: Vec<(i32, i32)>) -> Vec<(i32, i32)>` for closed intervals. Touching intervals (`(1,3)`, `(3,5)`) merge. The output is sorted.

<details><summary>Reference solution</summary>

```rust
pub fn merge(mut v: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
    v.sort_unstable_by_key(|&(s, _)| s);
    let mut out: Vec<(i32, i32)> = Vec::with_capacity(v.len());
    for (s, e) in v {
        match out.last_mut() {
            // Overlaps or touches the previous one: extend it in place.
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => out.push((s, e)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merges() {
        assert_eq!(merge(vec![(8, 10), (1, 3), (2, 6), (15, 18)]), [(1, 6), (8, 10), (15, 18)]);
        assert_eq!(merge(vec![(1, 3), (3, 5)]), [(1, 5)]);
        assert_eq!(merge(vec![(1, 10), (2, 3)]), [(1, 10)]);
        assert!(merge(vec![]).is_empty());
    }
}
```
</details>

---

## D11: Sliding window max (10 min)

**Task:** `fn window_max(v: &[i32], k: usize) -> Vec<i32>` in O(n) with a `VecDeque<usize>` of indices whose values are decreasing. `k == 0` or `k > len` gives an empty Vec.

<details><summary>Reference solution</summary>

```rust
use std::collections::VecDeque;

pub fn window_max(v: &[i32], k: usize) -> Vec<i32> {
    if k == 0 || k > v.len() {
        return Vec::new();
    }
    let mut dq: VecDeque<usize> = VecDeque::with_capacity(k);
    let mut out = Vec::with_capacity(v.len() - k + 1);
    for (i, &x) in v.iter().enumerate() {
        // 1. Evict the front index if it slid out of the window.
        if dq.front().is_some_and(|&f| f + k <= i) {
            dq.pop_front();
        }
        // 2. Smaller values behind x can never be a max again: drop them.
        while dq.back().is_some_and(|&b| v[b] <= x) {
            dq.pop_back();
        }
        dq.push_back(i);
        // 3. Once the first full window is formed, the front is the max.
        if i + 1 >= k {
            out.push(v[dq[0]]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maxes() {
        assert_eq!(window_max(&[1, 3, -1, -3, 5, 3, 6, 7], 3), [3, 3, 5, 5, 6, 7]);
        assert_eq!(window_max(&[4, 2], 1), [4, 2]);
        assert_eq!(window_max(&[9, 8, 7], 3), [9]);
        assert!(window_max(&[1], 2).is_empty());
        assert!(window_max(&[1], 0).is_empty());
    }
}
```
</details>

---

## D12: Dijkstra (15 min)

**Task:** `fn dijkstra(adj: &[Vec<(usize, u64)>], src: usize) -> Vec<Option<u64>>`. Use a `BinaryHeap<Reverse<(u64, usize)>>` and skip stale entries.

<details><summary>Reference solution</summary>

```rust
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub fn dijkstra(adj: &[Vec<(usize, u64)>], src: usize) -> Vec<Option<u64>> {
    let mut dist: Vec<Option<u64>> = vec![None; adj.len()];
    let mut heap = BinaryHeap::new();
    dist[src] = Some(0);
    heap.push(Reverse((0u64, src))); // Reverse: BinaryHeap is a max-heap, we want min distance
    while let Some(Reverse((d, u))) = heap.pop() {
        if dist[u].is_some_and(|best| d > best) {
            continue; // stale entry: a shorter path to u was already processed
        }
        for &(v, w) in &adj[u] {
            let nd = d + w;
            if dist[v].is_none_or(|old| nd < old) {
                dist[v] = Some(nd);
                heap.push(Reverse((nd, v))); // no decrease-key: push a duplicate instead
            }
        }
    }
    dist
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortest() {
        // 0 -1-> 1 -1-> 2, and 0 -5-> 2 ; 3 unreachable
        let adj = vec![vec![(1, 1), (2, 5)], vec![(2, 1)], vec![], vec![]];
        assert_eq!(dijkstra(&adj, 0), [Some(0), Some(1), Some(2), None]);
        assert_eq!(dijkstra(&adj, 2), [None, None, Some(0), None]);
    }
}
```
</details>

---

## D13: `IntoIterator` for your type, and a hand-desugared `for` (8 min)

**Task:** a `struct Bag(Vec<i32>)`. Implement `IntoIterator` for `Bag` (yields `i32`), for `&Bag` (yields `&i32`), and for `&mut Bag` (yields `&mut i32`), reusing `std::vec::IntoIter` / `std::slice::Iter` / `std::slice::IterMut`. Then write `fn total(b: &Bag) -> i32` **without** a `for` keyword, using the exact desugaring (`IntoIterator::into_iter`, `loop`, `match next()`).

<details><summary>Reference solution</summary>

```rust
pub struct Bag(pub Vec<i32>);

impl IntoIterator for Bag {
    type Item = i32;
    type IntoIter = std::vec::IntoIter<i32>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a Bag {
    type Item = &'a i32;
    type IntoIter = std::slice::Iter<'a, i32>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut Bag {
    type Item = &'a mut i32;
    type IntoIter = std::slice::IterMut<'a, i32>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}

/// What `for x in b { t += *x }` becomes.
#[allow(clippy::while_let_loop)] // deliberately spelled out; see the note below
pub fn total(b: &Bag) -> i32 {
    let mut t = 0;
    let mut iter = IntoIterator::into_iter(b);
    loop {
        match iter.next() {
            Some(x) => t += *x,
            None => break,
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_three_forms() {
        let mut b = Bag(vec![1, 2, 3]);
        for x in &mut b {
            *x *= 10;
        }
        assert_eq!(total(&b), 60);
        let mut n = 0;
        for x in &b {
            n += x;
        }
        assert_eq!(n, 60);
        let owned: Vec<i32> = b.into_iter().collect();
        assert_eq!(owned, [10, 20, 30]);
    }
}
```

(Clippy would suggest `while let Some(x) = iter.next()` here, hence the `allow`. The point of the drill is to see the exact machinery the compiler generates.)
</details>

---

## D14: Desugar a closure by hand (8 min)

**Task:** given

```rust
let prefix = String::from("> ");
let mut lines: Vec<String> = Vec::new();
let mut emit = |s: &str| lines.push(format!("{prefix}{s}"));
emit("a");
emit("b");
```

write a struct `Emit<'a>` with the fields the compiler would generate (choose `&` vs `&mut` vs owned for each capture), plus a `call_mut` method, and use it to produce the same `lines`. Then answer: which `Fn` traits does the real closure implement, and what changes if you add `move`?

<details><summary>Reference solution</summary>

```rust
pub struct Emit<'a> {
    prefix: &'a String,          // only read -> shared borrow
    lines: &'a mut Vec<String>,  // mutated   -> unique borrow
}

impl Emit<'_> {
    pub fn call_mut(&mut self, s: &str) {
        self.lines.push(format!("{}{s}", self.prefix));
    }
}

pub fn demo() -> Vec<String> {
    let prefix = String::from("> ");
    let mut lines: Vec<String> = Vec::new();
    {
        let mut emit = Emit { prefix: &prefix, lines: &mut lines };
        emit.call_mut("a");
        emit.call_mut("b");
    } // `emit` (and its &mut borrow of `lines`) ends here
    lines
}

#[cfg(test)]
mod tests {
    #[test]
    fn same_output() {
        assert_eq!(super::demo(), ["> a", "> b"]);
    }
}
```

Answer: `FnMut` and `FnOnce` but **not** `Fn`, because it mutates `lines`. With `move`, both `prefix` and `lines` are moved into the closure as owned fields (`String`, `Vec<String>`). It is *still* `FnMut`, not `Fn`, since the body still mutates. And you can no longer use `lines` after the closure unless the closure gives it back.
</details>
