# Module 02 Drills: Ownership, Borrowing & Slices

These are katas for muscle memory. They aren't puzzles. The point is to write ownership-correct code *fluently*,
the way a pianist plays scales.

## Rules

1. Open a **blank file** (`cargo new --lib /tmp/drill && cd /tmp/drill`, or a scratch `src/lib.rs`). Don't look at
   this page's solutions, the exercises, or your old code.
2. Start a timer. Write the code **and** at least the listed tests. Run `cargo test` and `cargo clippy -- -D warnings`.
3. Stop the timer when tests and clippy are both green. Write down the time.
4. If you exceed the target by 2x, or had to peek, mark the drill **red** and repeat it the next day as well.
5. Compare with the reference solution *after* finishing. Note any idiom you missed.

## Repetition schedule

For each drill, repeat on **day 1, 3, 7, 14 and 30** after you first do it. The module day plan (README section 8)
schedules days 1, 3 and 7. Days 14 and 30 fall during later modules: put them in your calendar now.

| Drill | First done (module day) | Repeat on module days | Then |
|---|---|---|---|
| D1, D2 | 1 | 3, 7 | +14, +30 days |
| D3, D4 | 2 | 4, 8 | +14, +30 days |
| D5 | 3 | 5, (9) | +14, +30 days |
| D6, D7 | 4 | 6, (10) | +14, +30 days |
| D8 | 5 | 7, (11) | +14, +30 days |
| D9, D10 | 6 | 8, (12) | +14, +30 days |
| D11 | 7 | (9), (13) | +14, +30 days |
| D12 | 8 | (10), (14) | +14, +30 days |

Days in parentheses fall during module 03. Do them there as the 15-minute warm-up.

Target times assume you've solved the related exercise once. First attempts may take 2x.

---

## D1: Drop order demonstrator (target: 8 min)

Write a `Noisy(&'static str)` type whose `Drop` pushes its name into a shared log. Write
`fn scenario() -> Vec<&'static str>` that creates `a`, then shadows a binding, uses `let _ = Noisy(..)`, and
reassigns a `mut` variable. Return the log and assert the exact order.

**Check:** you predicted the order *before* running. Reverse declaration order, shadowing doesn't drop, `let _`
drops immediately, and reassignment drops the old value first.

<details><summary>Reference solution</summary>

```rust
use std::cell::RefCell;

thread_local! {
    static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

pub struct Noisy(pub &'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        LOG.with(|l| l.borrow_mut().push(self.0));
    }
}

pub fn scenario() -> Vec<&'static str> {
    LOG.with(|l| l.borrow_mut().clear());
    {
        let _a = Noisy("a");
        let x = Noisy("x1");
        let _x = x; // a move, not a copy: x1 now lives in `_x`
        let _x = Noisy("x2"); // shadowing: x1 is NOT dropped here
        let _ = Noisy("tmp"); // `_` never binds: dropped at the `;`
        let mut slot = Noisy("old");
        let _ = &slot; // read it, so the first value isn't "never read"
        slot = Noisy("new"); // "old" dropped right here
        let _ = &slot;
    } // reverse declaration order: new, x2, x1, a
    LOG.with(|l| l.borrow().clone())
}

#[test]
fn order() {
    assert_eq!(scenario(), ["tmp", "old", "new", "x2", "x1", "a"]);
}
```
</details>

---

## D2: The three parameter modes (target: 6 min)

Write `count_vowels(&str) -> usize`, `push_greeting(&mut String, &str)` (appends `"Hello, {name}!\n"`) and
`into_shouted(String) -> String` that ASCII-uppercases **reusing the same heap buffer** (assert the `as_ptr()` is
unchanged).

**Check:** no `&String` parameters (`clippy::ptr_arg`), no allocation in `into_shouted`, and `push_greeting` uses
`write!` or `push_str` (no temporary `format!`).

<details><summary>Reference solution</summary>

```rust
use std::fmt::Write;

pub fn count_vowels(s: &str) -> usize {
    s.bytes()
        .filter(|b| matches!(b.to_ascii_lowercase(), b'a' | b'e' | b'i' | b'o' | b'u'))
        .count()
}

pub fn push_greeting(buf: &mut String, name: &str) {
    // write! into a String can't fail; formats directly into buf's existing capacity
    let _ = writeln!(buf, "Hello, {name}!");
}

pub fn into_shouted(mut s: String) -> String {
    s.make_ascii_uppercase(); // in place: same buffer
    s
}

#[test]
fn modes() {
    assert_eq!(count_vowels("Rust IS fun"), 3);
    let mut b = String::new();
    push_greeting(&mut b, "a");
    push_greeting(&mut b, "b");
    assert_eq!(b, "Hello, a!\nHello, b!\n");
    let s = String::from("hey");
    let p = s.as_ptr();
    let t = into_shouted(s);
    assert_eq!((t.as_str(), t.as_ptr()), ("HEY", p));
}
```
</details>

---

## D3: first_word two ways (target: 6 min)

`first_word(&str) -> &str`: once by scanning bytes by hand (skip leading ASCII whitespace), once with
`split_ascii_whitespace`. Test that the result **points into** the input (pointer range check).

**Check:** the output borrows from the input (elision). Byte-scanning at ASCII bytes is UTF-8 safe. Empty input
returns `""`.

<details><summary>Reference solution</summary>

```rust
pub fn first_word(s: &str) -> &str {
    let b = s.as_bytes();
    let start = b.iter().position(|c| !c.is_ascii_whitespace()).unwrap_or(b.len());
    let end = b[start..]
        .iter()
        .position(u8::is_ascii_whitespace)
        .map_or(b.len(), |i| start + i);
    &s[start..end] // ASCII boundaries are always char boundaries
}

pub fn first_word2(s: &str) -> &str {
    s.split_ascii_whitespace().next().unwrap_or("")
}

#[test]
fn fw() {
    let s = String::from("  héllo wörld");
    for f in [first_word, first_word2] {
        let w = f(&s);
        assert_eq!(w, "héllo");
        let r = s.as_bytes().as_ptr_range();
        assert!(r.contains(&w.as_ptr()));
        assert_eq!(f("   "), "");
    }
}
```
</details>

---

## D4: Word stats with zero allocation (target: 8 min)

Words are runs of ASCII alphanumerics. Write `word_count`, `longest_word -> Option<&str>` (first one on ties) and
`count_ci(s, target)` (ASCII case-insensitive), all without `String`, `Vec` or `to_lowercase`.

**Check:** you know why `max_by_key` is wrong for "first on ties" (it returns the *last* max), and you use
`eq_ignore_ascii_case`.

<details><summary>Reference solution</summary>

```rust
fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty())
}

pub fn word_count(s: &str) -> usize {
    words(s).count()
}

pub fn longest_word(s: &str) -> Option<&str> {
    words(s).reduce(|best, w| if w.len() > best.len() { w } else { best })
}

pub fn count_ci(s: &str, target: &str) -> usize {
    words(s).filter(|w| w.eq_ignore_ascii_case(target)).count()
}

#[test]
fn stats() {
    let t = "The cat, the hat; THE end!";
    assert_eq!(word_count(t), 6);
    assert_eq!(longest_word(t), Some("The"));
    assert_eq!(count_ci(t, "the"), 3);
    assert_eq!(longest_word(" ,; "), None);
}
```
</details>

---

## D5: Reverse words in place (target: 10 min)

`reverse_words_in_place(&mut [u8])` for ASCII, words separated by single spaces: `b"the sky is blue"` becomes
`b"blue is sky the"`. Use the two-reversal trick: O(1) extra space.

**Check:** you use `slice::reverse` on sub-slices `buf[start..i]` with a `split` loop or a manual index walk, and
there's no `Vec` allocation.

<details><summary>Reference solution</summary>

```rust
pub fn reverse_words_in_place(buf: &mut [u8]) {
    buf.reverse(); // whole buffer: words in right order, letters backwards
    // `split_mut` yields disjoint &mut sub-slices between spaces
    for word in buf.split_mut(|&b| b == b' ') {
        word.reverse();
    }
}

#[test]
fn rw() {
    let mut b = *b"the sky is blue";
    reverse_words_in_place(&mut b);
    assert_eq!(&b, b"blue is sky the");
    let mut e: [u8; 0] = [];
    reverse_words_in_place(&mut e);
    let mut one = *b"solo";
    reverse_words_in_place(&mut one);
    assert_eq!(&one, b"solo");
}
```
</details>

---

## D6: Palindrome on chars (target: 6 min)

`is_palindrome(&str)`: ignore non-alphanumerics and case (Unicode `char` methods). No allocation: compare a
forward and a backward iterator.

**Check:** works for `"A man, a plan, a canal: Panama"`, for `"été"` (multi-byte), and for the empty string.

<details><summary>Reference solution</summary>

```rust
pub fn is_palindrome(s: &str) -> bool {
    let norm = |c: char| c.to_lowercase(); // yields chars; usually exactly one
    let fwd = s.chars().filter(|c| c.is_alphanumeric()).flat_map(norm);
    let back = s.chars().rev().filter(|c| c.is_alphanumeric()).flat_map(norm);
    // Comparing all n pairs is fine; stopping at the middle would need lengths.
    fwd.eq(back)
}

#[test]
fn pal() {
    assert!(is_palindrome("A man, a plan, a canal: Panama"));
    assert!(is_palindrome("été"));
    assert!(is_palindrome(""));
    assert!(!is_palindrome("rust"));
}
```
</details>

---

## D7: UTF-8-safe truncation (target: 6 min)

`truncate_chars(s, n) -> &str` (first n chars) and `truncate_bytes_safe(s, max) -> &str` (longest prefix of at most
`max` bytes that ends on a char boundary). Neither may panic.

**Check:** `char_indices().nth(n)` gives the byte offset, and you walk back with `is_char_boundary`.

<details><summary>Reference solution</summary>

```rust
pub fn truncate_chars(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i], // byte offset where char n starts
        None => s,               // fewer than n+1 chars: whole string
    }
}

pub fn truncate_bytes_safe(s: &str, max: usize) -> &str {
    if max >= s.len() {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1; // at most 3 steps: a UTF-8 char is at most 4 bytes
    }
    &s[..end]
}

#[test]
fn trunc() {
    assert_eq!(truncate_chars("héllo", 2), "hé");
    assert_eq!(truncate_chars("hi", 10), "hi");
    assert_eq!(truncate_bytes_safe("héllo", 2), "h");
    assert_eq!(truncate_bytes_safe("🦀", 3), "");
    assert_eq!(truncate_bytes_safe("abc", 99), "abc");
}
```
</details>

---

## D8: Rotate in place, three reversals (target: 6 min)

`rotate_left<T>(xs: &mut [T], k: usize)` without `slice::rotate_left`: reverse `[..k]`, reverse `[k..]`, reverse
all. Handle `k > len` and the empty slice.

**Check:** generic over `T` (no `Copy`/`Clone` bound needed, because `reverse` swaps), `k %= len` is guarded
against `len == 0`, and your tests compare against `rotate_left` from std.

<details><summary>Reference solution</summary>

```rust
pub fn rotate_left<T>(xs: &mut [T], k: usize) {
    if xs.is_empty() {
        return; // avoid % 0
    }
    let k = k % xs.len();
    xs[..k].reverse();
    xs[k..].reverse();
    xs.reverse();
}

#[test]
fn rot() {
    for k in 0..12 {
        let mut a: Vec<i32> = (0..5).collect();
        let mut b = a.clone();
        rotate_left(&mut a, k);
        b.rotate_left(k % 5);
        assert_eq!(a, b);
    }
    let mut s = vec![String::from("x"), String::from("y")];
    rotate_left(&mut s, 1);
    assert_eq!(s, ["y", "x"]);
    rotate_left::<u8>(&mut [], 3);
}
```
</details>

---

## D9: Dedup in place, non-Copy elements (target: 8 min)

`dedup<T: PartialEq>(v: &mut Vec<T>)` removes consecutive duplicates **without cloning** (it must work for
`String`). Use read and write indices, `swap`, then `truncate`.

**Check:** no `Clone` bound; you can explain why `v[w] = v[r]` doesn't compile for `String` (E0507) and why `swap`
does.

<details><summary>Reference solution</summary>

```rust
pub fn dedup<T: PartialEq>(v: &mut Vec<T>) {
    if v.is_empty() {
        return;
    }
    let mut w = 1; // v[..w] is the deduplicated prefix
    for r in 1..v.len() {
        if v[r] != v[w - 1] {
            v.swap(w, r); // move by swapping: nothing cloned, nothing dropped twice
            w += 1;
        }
    }
    v.truncate(w); // drops the leftovers exactly once
}

#[test]
fn dd() {
    let mut v = vec![1, 1, 2, 2, 2, 3, 1, 1];
    dedup(&mut v);
    assert_eq!(v, [1, 2, 3, 1]);
    let mut s: Vec<String> = ["a", "a", "b"].map(String::from).to_vec();
    dedup(&mut s);
    assert_eq!(s, ["a", "b"]);
    let mut e: Vec<i32> = vec![];
    dedup(&mut e);
    assert!(e.is_empty());
}
```
</details>

---

## D10: get_two_mut via split_at_mut (target: 6 min)

`get_two_mut<T>(xs: &mut [T], i, j) -> Option<(&mut T, &mut T)>` returns `(xs[i], xs[j])` in that order, or `None`
if `i == j` or either index is out of bounds. Then write `transfer(accounts: &mut [u64], from, to, amount) -> bool`
on top of it.

**Check:** works for `i > j` (order preserved), and there's no `unsafe`. Bonus: a second version using
`get_disjoint_mut`.

<details><summary>Reference solution</summary>

```rust
pub fn get_two_mut<T>(xs: &mut [T], i: usize, j: usize) -> Option<(&mut T, &mut T)> {
    if i == j || i >= xs.len() || j >= xs.len() {
        return None;
    }
    if i < j {
        let (left, right) = xs.split_at_mut(j); // left = [..j], right = [j..]
        Some((&mut left[i], &mut right[0]))
    } else {
        let (left, right) = xs.split_at_mut(i);
        Some((&mut right[0], &mut left[j]))
    }
}

pub fn get_two_mut2<T>(xs: &mut [T], i: usize, j: usize) -> Option<(&mut T, &mut T)> {
    // std (1.86+): checks bounds and overlap for us
    let [a, b] = xs.get_disjoint_mut([i, j]).ok()?;
    Some((a, b))
}

pub fn transfer(acc: &mut [u64], from: usize, to: usize, amount: u64) -> bool {
    match get_two_mut(acc, from, to) {
        Some((f, t)) if *f >= amount => {
            *f -= amount;
            *t += amount;
            true
        }
        _ => false,
    }
}

#[test]
fn two() {
    let mut v = [1, 2, 3];
    let (a, b) = get_two_mut(&mut v, 2, 0).unwrap();
    std::mem::swap(a, b);
    assert_eq!(v, [3, 2, 1]);
    assert!(get_two_mut(&mut v, 1, 1).is_none());
    assert!(get_two_mut2(&mut v, 0, 9).is_none());
    let mut acc = [10, 0];
    assert!(transfer(&mut acc, 0, 1, 7));
    assert!(!transfer(&mut acc, 0, 1, 7));
    assert_eq!(acc, [3, 7]);
}
```
</details>

---

## D11: mem::take / replace state machine (target: 12 min)

Write `enum State { Idle, Connecting { host: String }, Connected { host: String, bytes: usize }, Closed }` and
`fn step(&mut self, ev: Event)` on a `Conn { state: State }` with events `Dial(String)`, `Established`,
`Data(usize)`, `Hangup`. Invalid transitions leave the state unchanged. **Never clone `host`** (assert its pointer
survives `Connecting -> Connected`). Also write `fn flush(&mut self) -> Vec<String>` on a `struct Lines { done:
Vec<String> }` with `mem::take`.

**Check:** a single `match mem::replace(&mut self.state, State::Idle)` with an `other => other` fallback, and
`mem::take` rather than `mem::replace(.., Vec::new())`.

<details><summary>Reference solution</summary>

```rust
use std::mem;

#[derive(Debug, PartialEq)]
pub enum State {
    Idle,
    Connecting { host: String },
    Connected { host: String, bytes: usize },
    Closed,
}

pub enum Event {
    Dial(String),
    Established,
    Data(usize),
    Hangup,
}

pub struct Conn {
    pub state: State,
}

impl Conn {
    pub fn step(&mut self, ev: Event) {
        // Move the old state out (leaving a cheap placeholder), build the new one
        // from its owned parts, write it back. No clones, no Option wrapper.
        let old = mem::replace(&mut self.state, State::Idle);
        self.state = match (old, ev) {
            (_, Event::Hangup) => State::Closed,
            (State::Idle, Event::Dial(host)) => State::Connecting { host },
            (State::Connecting { host }, Event::Established) => State::Connected { host, bytes: 0 },
            (State::Connected { host, bytes }, Event::Data(n)) => {
                State::Connected { host, bytes: bytes + n }
            }
            (other, _) => other, // invalid: put it back unchanged
        };
    }
}

pub struct Lines {
    pub done: Vec<String>,
}

impl Lines {
    pub fn flush(&mut self) -> Vec<String> {
        mem::take(&mut self.done) // leaves Vec::new(): no allocation
    }
}

#[test]
fn sm() {
    let mut c = Conn { state: State::Idle };
    let host = String::from("db");
    let p = host.as_ptr();
    c.step(Event::Dial(host));
    c.step(Event::Data(5)); // invalid: ignored
    c.step(Event::Established);
    c.step(Event::Data(5));
    match &c.state {
        State::Connected { host, bytes } => assert_eq!((host.as_ptr(), *bytes), (p, 5)),
        s => panic!("{s:?}"),
    }
    c.step(Event::Hangup);
    assert_eq!(c.state, State::Closed);
    let mut l = Lines { done: vec!["a".into()] };
    assert_eq!(l.flush(), ["a"]);
    assert!(l.done.is_empty());
}
```
</details>

---

## D12: Binary search returning a slice (target: 10 min)

On a sorted `&[T]` with `T: Ord`, write `lower_bound` (first index `>= key`), `upper_bound` (first index `> key`)
and `equal_range<'a>(xs: &'a [T], key: &T) -> &'a [T]`, using a hand-written half-open `[lo, hi)` loop. No
`partition_point`.

**Check:** `lo + (hi - lo) / 2` (no overflow), the loop invariant written as a comment, and the returned slice
borrows `xs`, not `key` (explicit `'a`, because there are two reference inputs, so elision can't decide).

<details><summary>Reference solution</summary>

```rust
fn bound<T: Ord>(xs: &[T], key: &T, strict: bool) -> usize {
    // Invariant: every index < lo is "before" key; every index >= hi is not.
    let (mut lo, mut hi) = (0, xs.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let before = if strict { xs[mid] <= *key } else { xs[mid] < *key };
        if before { lo = mid + 1 } else { hi = mid }
    }
    lo
}

pub fn lower_bound<T: Ord>(xs: &[T], key: &T) -> usize {
    bound(xs, key, false)
}

pub fn upper_bound<T: Ord>(xs: &[T], key: &T) -> usize {
    bound(xs, key, true)
}

pub fn equal_range<'a, T: Ord>(xs: &'a [T], key: &T) -> &'a [T] {
    &xs[lower_bound(xs, key)..upper_bound(xs, key)]
}

#[test]
fn bs() {
    let v = [1, 2, 2, 2, 5, 8];
    assert_eq!(lower_bound(&v, &2), 1);
    assert_eq!(upper_bound(&v, &2), 4);
    assert_eq!(equal_range(&v, &2), [2, 2, 2]);
    assert!(equal_range(&v, &3).is_empty());
    assert_eq!(lower_bound(&v, &9), 6);
    assert_eq!(lower_bound::<i32>(&[], &1), 0);
}
```
</details>
