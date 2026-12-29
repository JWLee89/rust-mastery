# Module 15 drills: system-component katas

**How to drill.** Open a blank file (`cargo new --lib drill15 && cd drill15`, then write in
`src/lib.rs`). Do not look at notes, earlier code, or these solutions. Start a timer. Write the
component *and* the listed tests, run `cargo test` and `cargo clippy`, then compare with the
reference solution. Log your time and every place you got stuck. If you overshoot the target by
more than 50%, repeat the drill tomorrow whatever the schedule says.

**Repetition schedule.** Each drill on day 1, 3, 7 and 14 after you first do it (the README's
day plan places these). After day 14, once a month, pick three at random. The 30 "K" katas at the
end are bigger: do one or two per week during and after the capstone season.

**What to check every time** (applies to all drills):

- Compiles without warnings; `cargo clippy` is quiet.
- No `unwrap()` on input data (lengths, UTF-8, numbers from outside). `unwrap` on an invariant
  you can state in one sentence is fine.
- Every index computation is wrap-safe (`%`, `saturating_*`, `checked_*`).
- The tests include the edge cases: empty, full, exactly at a limit, one past it, malformed input.
- Before typing, you spent 1–2 minutes on the data model (which struct owns what) and wrote the
  signatures. That *is* the drill as much as the code.

| # | Drill | Target time |
|---|---|---|
| D1 | Fixed-capacity ring buffer (`Vec<Option<T>>`, head + len) | 8 min |
| D2 | Token bucket with injected clock and integer milli-tokens | 8 min |
| D3 | LRU cache: `HashMap` + index-linked list in a `Vec` | 20 min |
| D4 | Arena trie with top-k autocomplete | 12 min |
| D5 | Regex matcher: `.`, `*`, `?` (full match, backtracking) | 10 min |
| D6 | Consistent-hash ring with virtual nodes (`BTreeMap::range`) | 10 min |
| D7 | Incremental RESP parser (`Result<Option<(Frame, usize)>, E>`) | 18 min |
| D8 | Lexer + Pratt parser + checked evaluator for arithmetic | 20 min |
| D9 | Append-only KV log with index, replay, and torn-tail truncation | 25 min |
| D10 | Thread pool with graceful shutdown | 12 min |
| D11 | Incremental HTTP/1.1 request-head parser with size limit | 15 min |
| D12 | Union-find (path halving + union by size) | 5 min |
| D13 | Bloom filter with optimal m and k | 10 min |
| D14 | Requirements-to-design write-up (paper, no code) | 20 min |

---

## D1 — ring buffer (8 min)

`Ring<T>::new(cap)`, `push(&mut self, v) -> Result<(), T>` (give the value back when full),
`pop() -> Option<T>`, `len`, `is_empty`. Test: fill, reject, pop, wrap around, drain.

Check: no `T: Clone` bound; `Option::take` to move out; tail = `(head + len) % cap`.

<details><summary>Reference solution</summary>

```rust
pub struct Ring<T> {
    buf: Vec<Option<T>>,
    head: usize, // index of the oldest element
    len: usize,
}

impl<T> Ring<T> {
    pub fn new(cap: usize) -> Self {
        assert!(cap > 0, "capacity must be > 0");
        // `vec![None; cap]` would need T: Clone; build with an iterator instead.
        Self { buf: (0..cap).map(|_| None).collect(), head: 0, len: 0 }
    }
    pub fn len(&self) -> usize { self.len }
    pub fn is_empty(&self) -> bool { self.len == 0 }
    pub fn push(&mut self, v: T) -> Result<(), T> {
        if self.len == self.buf.len() {
            return Err(v); // give the value back: the caller decides what to do
        }
        let tail = (self.head + self.len) % self.buf.len();
        self.buf[tail] = Some(v);
        self.len += 1;
        Ok(())
    }
    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let v = self.buf[self.head].take(); // move out without unsafe
        self.head = (self.head + 1) % self.buf.len();
        self.len -= 1;
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wraps_around() {
        let mut r = Ring::new(2);
        assert!(r.push(1).is_ok());
        assert!(r.push(2).is_ok());
        assert_eq!(r.push(3), Err(3));
        assert_eq!(r.pop(), Some(1));
        assert!(r.push(3).is_ok()); // wraps to slot 0
        assert_eq!((r.pop(), r.pop(), r.pop()), (Some(2), Some(3), None));
        assert!(r.is_empty());
    }
}
```

</details>

## D2 — token bucket (8 min)

`TokenBucket::new(capacity, rate_per_sec, now_ms)`, `try_acquire(n, now_ms) -> bool`. Lazy
refill on access (no background thread). Exact integer arithmetic. A clock that goes backwards
must not panic.

Check: units (tokens/s × ms = milli-tokens); capped at capacity; `saturating_sub` on time.

<details><summary>Reference solution</summary>

```rust
pub struct TokenBucket {
    capacity: u64,
    rate_per_sec: u64,
    // Stored in milli-tokens so refills of a fraction of a token are exact integers.
    milli_tokens: u64,
    last_ms: u64,
}

impl TokenBucket {
    pub fn new(capacity: u64, rate_per_sec: u64, now_ms: u64) -> Self {
        Self { capacity, rate_per_sec, milli_tokens: capacity * 1000, last_ms: now_ms }
    }

    fn refill(&mut self, now_ms: u64) {
        // saturating_sub: a clock that goes backwards must not underflow.
        let elapsed = now_ms.saturating_sub(self.last_ms);
        // tokens/s * ms = milli-tokens: the units line up exactly.
        let added = elapsed.saturating_mul(self.rate_per_sec);
        self.milli_tokens = (self.milli_tokens.saturating_add(added)).min(self.capacity * 1000);
        self.last_ms = self.last_ms.max(now_ms);
    }

    pub fn try_acquire(&mut self, n: u64, now_ms: u64) -> bool {
        self.refill(now_ms);
        let cost = n * 1000;
        if self.milli_tokens >= cost {
            self.milli_tokens -= cost;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refills_lazily() {
        let mut b = TokenBucket::new(2, 1, 0);
        assert!(b.try_acquire(2, 0));
        assert!(!b.try_acquire(1, 500)); // only half a token
        assert!(b.try_acquire(1, 1000));
        assert!(b.try_acquire(2, 60_000)); // capped at capacity
        assert!(!b.try_acquire(1, 60_000));
        assert!(!b.try_acquire(1, 10)); // clock went backwards: no panic, no refill
    }
}
```

</details>

## D3 — LRU cache (20 min)

`Lru<K, V>::new(cap)`, `get(&mut self, &K) -> Option<&V>` (marks as most recent),
`put(K, V)` (updates or inserts; evicts the least recent when full). All O(1). No `Rc`, no
`unsafe`.

Check: four pointer updates in `unlink`, three in `push_front`; the evicted key is removed from
the map; the slot is reused (no allocation once full).

<details><summary>Reference solution</summary>

```rust
use std::collections::HashMap;
use std::hash::Hash;

const NIL: usize = usize::MAX;

struct Node<K, V> { key: K, val: V, prev: usize, next: usize }

pub struct Lru<K, V> {
    cap: usize,
    map: HashMap<K, usize>,
    nodes: Vec<Node<K, V>>, // slots are reused in place on eviction, so no free list needed
    head: usize,            // MRU
    tail: usize,            // LRU
}

impl<K: Hash + Eq + Clone, V> Lru<K, V> {
    pub fn new(cap: usize) -> Self {
        assert!(cap > 0);
        let (map, nodes) = (HashMap::with_capacity(cap), Vec::with_capacity(cap));
        Self { cap, map, nodes, head: NIL, tail: NIL }
    }

    fn unlink(&mut self, i: usize) {
        let (p, n) = (self.nodes[i].prev, self.nodes[i].next);
        if p == NIL { self.head = n } else { self.nodes[p].next = n }
        if n == NIL { self.tail = p } else { self.nodes[n].prev = p }
    }

    fn push_front(&mut self, i: usize) {
        self.nodes[i].prev = NIL;
        self.nodes[i].next = self.head;
        if self.head != NIL { self.nodes[self.head].prev = i }
        self.head = i;
        if self.tail == NIL { self.tail = i }
    }

    pub fn get(&mut self, k: &K) -> Option<&V> {
        let i = *self.map.get(k)?;
        self.unlink(i);
        self.push_front(i);
        Some(&self.nodes[i].val)
    }

    pub fn put(&mut self, k: K, v: V) {
        if let Some(&i) = self.map.get(&k) {
            self.nodes[i].val = v;
            self.unlink(i);
            self.push_front(i);
            return;
        }
        let i = if self.nodes.len() < self.cap {
            self.nodes.push(Node { key: k.clone(), val: v, prev: NIL, next: NIL });
            self.nodes.len() - 1
        } else {
            // Evict the LRU and reuse its slot: no allocation in steady state.
            let i = self.tail;
            self.unlink(i);
            let fresh = Node { key: k.clone(), val: v, prev: NIL, next: NIL };
            let old = std::mem::replace(&mut self.nodes[i], fresh);
            self.map.remove(&old.key);
            i
        };
        self.map.insert(k, i);
        self.push_front(i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn evicts_lru() {
        let mut c = Lru::new(2);
        c.put("a", 1);
        c.put("b", 2);
        assert_eq!(c.get(&"a"), Some(&1)); // a is now MRU
        c.put("c", 3);                      // evicts b
        assert_eq!(c.get(&"b"), None);
        c.put("a", 10);                     // update moves to front
        c.put("d", 4);                      // evicts c
        // `get` takes &mut self, so copy each result out before the next call.
        assert_eq!(c.get(&"a").copied(), Some(10));
        assert_eq!(c.get(&"c").copied(), None);
        assert_eq!(c.get(&"d").copied(), Some(4));
    }
}
```

Note the test: `(c.get(&a), c.get(&b))` in one expression is E0499, because each `get` borrows
the cache mutably and returns a reference that keeps that borrow alive. This is the API cost of
"reads mutate recency". Real LRU crates also offer a non-promoting `peek(&self)`.

</details>

## D4 — trie autocomplete (12 min)

`insert(word, weight)`, `autocomplete(prefix, k) -> Vec<String>`: highest weight first, ties
alphabetical. Store nodes in a `Vec` (arena), children as `BTreeMap<char, usize>`.

Check: an unknown prefix returns empty; the prefix itself counts if it is a word; no recursion
(or recursion you can justify).

<details><summary>Reference solution</summary>

```rust
use std::collections::BTreeMap;

#[derive(Default)]
struct Node { children: BTreeMap<char, usize>, weight: Option<u64> }

pub struct Trie { nodes: Vec<Node> } // arena: node 0 is the root

impl Default for Trie {
    fn default() -> Self { Self { nodes: vec![Node::default()] } }
}

impl Trie {
    pub fn insert(&mut self, word: &str, weight: u64) {
        let mut cur = 0;
        for c in word.chars() {
            cur = match self.nodes[cur].children.get(&c) {
                Some(&next) => next,
                None => {
                    self.nodes.push(Node::default());
                    let id = self.nodes.len() - 1;
                    self.nodes[cur].children.insert(c, id);
                    id
                }
            };
        }
        self.nodes[cur].weight = Some(weight);
    }

    fn find(&self, prefix: &str) -> Option<usize> {
        prefix.chars().try_fold(0, |cur, c| self.nodes[cur].children.get(&c).copied())
    }

    pub fn autocomplete(&self, prefix: &str, k: usize) -> Vec<String> {
        let Some(start) = self.find(prefix) else { return Vec::new() };
        let mut found: Vec<(u64, String)> = Vec::new();
        // Iterative DFS with an explicit stack: no recursion depth limit.
        let mut stack = vec![(start, prefix.to_string())];
        while let Some((id, word)) = stack.pop() {
            if let Some(w) = self.nodes[id].weight {
                found.push((w, word.clone()));
            }
            for (&c, &child) in &self.nodes[id].children {
                let mut next = word.clone();
                next.push(c);
                stack.push((child, next));
            }
        }
        // Highest weight first, ties alphabetical.
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        found.into_iter().take(k).map(|(_, w)| w).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn top_k() {
        let mut t = Trie::default();
        for (w, n) in [("car", 5), ("cat", 3), ("cart", 9), ("dog", 7), ("cab", 3)] {
            t.insert(w, n);
        }
        assert_eq!(t.autocomplete("ca", 3), ["cart", "car", "cab"]);
        assert_eq!(t.autocomplete("x", 3), Vec::<String>::new());
        assert_eq!(t.autocomplete("", 1), ["cart"]);
    }
}
```

Faster alternative: keep the best-k completions cached at each node (updated on insert) for O(len
of prefix) queries. That is the trade-off real search boxes make.

</details>

## D5 — regex matcher (10 min)

`is_match(text, pattern) -> bool`, full match, supporting literal chars, `.` (any one char),
`x*` (zero or more `x`) and `x?` (zero or one `x`).

Check: empty pattern only matches empty text; `a*` matches empty; slices, not index juggling.

<details><summary>Reference solution</summary>

```rust
/// Full match of `text` against `pat` supporting `.`, `*` (zero or more of the previous
/// char), and `?` (zero or one of the previous char). Classic recursive backtracking.
pub fn is_match(text: &str, pat: &str) -> bool {
    let t: Vec<char> = text.chars().collect();
    let p: Vec<char> = pat.chars().collect();
    matches(&t, &p)
}

fn matches(t: &[char], p: &[char]) -> bool {
    let Some(&pc) = p.first() else { return t.is_empty() };
    let first_ok = t.first().is_some_and(|&tc| pc == '.' || pc == tc);
    match p.get(1) {
        // x*: skip the pair (zero times) or consume one char and stay on the pair.
        Some('*') => matches(t, &p[2..]) || (first_ok && matches(&t[1..], p)),
        // x?: skip the pair or consume exactly one char.
        Some('?') => matches(t, &p[2..]) || (first_ok && matches(&t[1..], &p[2..])),
        _ => first_ok && matches(&t[1..], &p[1..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cases() {
        assert!(is_match("aab", "c*a*b"));
        assert!(is_match("ab", ".*"));
        assert!(is_match("color", "colou?r"));
        assert!(is_match("colour", "colou?r"));
        assert!(!is_match("colouur", "colou?r"));
        assert!(!is_match("mississippi", "mis*is*p*."));
        assert!(is_match("", "a*b?"));
        assert!(!is_match("a", ""));
    }
}
```

This is exponential in the worst case (`a*a*a*a*b` against `aaaa...`). Memoize on `(t.len(),
p.len())` for O(|t|·|p|), or compile to an NFA (Thompson) for guaranteed linear time, which is what
the `regex` crate and ripgrep do. Being able to say that in an interview is half the answer.

</details>

## D6 — consistent-hash ring (10 min)

`Ring::new(vnodes)`, `add(node)`, `remove(node)`, `node_for(key) -> Option<&str>`. A key maps to
the first point clockwise. Test: adding a 5th node moves roughly 1/5 of keys, all of them to the
new node; removing it restores the original mapping.

Check: wrap-around (`range(k..)` then the first entry); virtual nodes hashed from `(node, i)`.

<details><summary>Reference solution</summary>

```rust
use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

fn h<T: Hash + ?Sized>(x: &T) -> u64 {
    // DefaultHasher::new() uses fixed keys, so results are stable within one build.
    // (Not guaranteed stable across Rust versions: persist-worthy rings need their own hash.)
    let mut s = DefaultHasher::new();
    x.hash(&mut s);
    s.finish()
}

pub struct Ring { points: BTreeMap<u64, String>, vnodes: usize }

impl Ring {
    pub fn new(vnodes: usize) -> Self { Self { points: BTreeMap::new(), vnodes } }

    pub fn add(&mut self, node: &str) {
        for i in 0..self.vnodes {
            self.points.insert(h(&(node, i)), node.to_string());
        }
    }

    pub fn remove(&mut self, node: &str) {
        self.points.retain(|_, n| n != node);
    }

    pub fn node_for(&self, key: &str) -> Option<&str> {
        let k = h(key);
        // First point clockwise (>= k), wrapping to the smallest point.
        self.points
            .range(k..)
            .next()
            .or_else(|| self.points.iter().next())
            .map(|(_, n)| n.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn few_keys_move() {
        let mut r = Ring::new(100);
        for n in ["a", "b", "c", "d"] { r.add(n); }
        let keys: Vec<String> = (0..10_000).map(|i| format!("key{i}")).collect();
        let before: Vec<String> = keys.iter().map(|k| r.node_for(k).unwrap().to_string()).collect();
        r.add("e");
        let moved = keys
            .iter()
            .zip(&before)
            .filter(|(k, b)| r.node_for(k).unwrap() != b.as_str())
            .count();
        // Ideal is 1/5 = 2,000. Allow slack for imperfect balance.
        assert!((1_000..3_500).contains(&moved), "moved {moved}");
        // Every moved key moved TO the new node.
        assert!(keys.iter().zip(&before).all(|(k, b)| {
            let now = r.node_for(k).unwrap();
            now == b || now == "e"
        }));
        r.remove("e");
        assert!(keys.iter().zip(&before).all(|(k, b)| r.node_for(k).unwrap() == b));
    }
}
```

</details>

## D7 — incremental RESP parser (18 min)

Parse simple strings, integers, bulk strings (including `$-1` null) and arrays (recursively) from
a byte buffer. Return `Ok(None)` for every incomplete prefix, `Ok(Some((frame, consumed)))` for a
complete frame, `Err` for garbage. Test *every prefix* of a two-element array.

Check: length fields are parsed fallibly and never trusted for allocation; the bulk payload's
trailing `\r\n` is verified; nested incomplete arrays return `Ok(None)`.

<details><summary>Reference solution</summary>

```rust
#[derive(Debug, PartialEq)]
pub enum Frame {
    Simple(String),
    Integer(i64),
    Bulk(Option<Vec<u8>>),
    Array(Vec<Frame>),
}

#[derive(Debug, PartialEq)]
pub struct Invalid;

/// Ok(None) = incomplete; Ok(Some((frame, consumed))) = one complete frame.
pub fn parse(buf: &[u8]) -> Result<Option<(Frame, usize)>, Invalid> {
    let Some((line, after)) = read_line(buf) else { return Ok(None) };
    let (&tag, rest) = line.split_first().ok_or(Invalid)?;
    match tag {
        b'+' => Ok(Some((Frame::Simple(utf8(rest)?.to_owned()), after))),
        b':' => Ok(Some((Frame::Integer(int(rest)?), after))),
        b'$' => {
            let n = int(rest)?;
            if n == -1 {
                return Ok(Some((Frame::Bulk(None), after)));
            }
            let n = usize::try_from(n).map_err(|_| Invalid)?;
            let end = after + n;
            if buf.len() < end + 2 {
                return Ok(None); // body (or its CRLF) not here yet
            }
            if &buf[end..end + 2] != b"\r\n" {
                return Err(Invalid);
            }
            Ok(Some((Frame::Bulk(Some(buf[after..end].to_vec())), end + 2)))
        }
        b'*' => {
            let n = usize::try_from(int(rest)?).map_err(|_| Invalid)?;
            let mut items = Vec::with_capacity(n.min(1024)); // don't trust n for allocation
            let mut pos = after;
            for _ in 0..n {
                match parse(&buf[pos..])? {
                    Some((f, used)) => { items.push(f); pos += used; }
                    None => return Ok(None),
                }
            }
            Ok(Some((Frame::Array(items), pos)))
        }
        _ => Err(Invalid),
    }
}

fn read_line(buf: &[u8]) -> Option<(&[u8], usize)> {
    let i = buf.windows(2).position(|w| w == b"\r\n")?;
    Some((&buf[..i], i + 2))
}
fn utf8(b: &[u8]) -> Result<&str, Invalid> { std::str::from_utf8(b).map_err(|_| Invalid) }
fn int(b: &[u8]) -> Result<i64, Invalid> { utf8(b)?.parse().map_err(|_| Invalid) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_prefix_is_incomplete() {
        let wire = b"*2\r\n$3\r\nGET\r\n$1\r\nk\r\n";
        for i in 0..wire.len() {
            assert_eq!(parse(&wire[..i]), Ok(None), "prefix {i}");
        }
        let expect = Frame::Array(vec![
            Frame::Bulk(Some(b"GET".to_vec())),
            Frame::Bulk(Some(b"k".to_vec())),
        ]);
        assert_eq!(parse(wire), Ok(Some((expect, wire.len()))));
        assert_eq!(parse(b"+OK\r\n:5\r\n"), Ok(Some((Frame::Simple("OK".into()), 5))));
        assert_eq!(parse(b"$-1\r\n"), Ok(Some((Frame::Bulk(None), 5))));
        assert_eq!(parse(b"?x\r\n"), Err(Invalid));
        assert_eq!(parse(b"$2\r\nabX\r\n"), Err(Invalid));
    }
}
```

</details>

## D8 — Pratt parser + evaluator (20 min)

Lex integers, `+ - * / ^`, parentheses. Parse to an AST with binding powers (`^`
right-associative and tighter than unary minus, so `-2^2 = -4`). Evaluate with checked
arithmetic: overflow and division by zero are errors, never panics.

Check: `10 - 4 - 3 == 3` (left assoc), `2^3^2 == 512` (right assoc), trailing tokens rejected,
missing `)` rejected.

<details><summary>Reference solution</summary>

```rust
#[derive(Debug, Clone, PartialEq)]
enum Tok { Num(i64), Op(char), LParen, RParen }

fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let mut chars = src.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            ' ' => { chars.next(); }
            '0'..='9' => {
                let mut n: i64 = 0;
                while let Some(d) = chars.peek().and_then(|c| c.to_digit(10)) {
                    n = n
                        .checked_mul(10)
                        .and_then(|n| n.checked_add(i64::from(d)))
                        .ok_or("literal too big")?;
                    chars.next();
                }
                out.push(Tok::Num(n));
            }
            '+' | '-' | '*' | '/' | '^' => { out.push(Tok::Op(c)); chars.next(); }
            '(' => { out.push(Tok::LParen); chars.next(); }
            ')' => { out.push(Tok::RParen); chars.next(); }
            _ => return Err(format!("unexpected {c:?}")),
        }
    }
    Ok(out)
}

#[derive(Debug, PartialEq)]
pub enum Expr { Num(i64), Neg(Box<Expr>), Bin(char, Box<Expr>, Box<Expr>) }

struct Parser { toks: Vec<Tok>, pos: usize }

impl Parser {
    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        self.pos += 1;
        t
    }
    fn expr(&mut self, min_bp: u8) -> Result<Expr, String> {
        let mut lhs = match self.next().ok_or("unexpected end")? {
            Tok::Num(n) => Expr::Num(n),
            Tok::Op('-') => Expr::Neg(Box::new(self.expr(5)?)),
            Tok::LParen => {
                let e = self.expr(0)?;
                if self.next() != Some(Tok::RParen) { return Err("expected ')'".into()); }
                e
            }
            t => return Err(format!("unexpected {t:?}")),
        };
        loop {
            let op = match self.toks.get(self.pos) {
                Some(Tok::Op(op)) => *op,
                Some(Tok::RParen) | None => break,
                Some(t) => return Err(format!("unexpected {t:?}")),
            };
            let (l_bp, r_bp) = match op { '+' | '-' => (1, 2), '*' | '/' => (3, 4), _ => (7, 6) };
            if l_bp < min_bp { break; }
            self.pos += 1;
            let rhs = self.expr(r_bp)?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }
}

pub fn parse(src: &str) -> Result<Expr, String> {
    let mut p = Parser { toks: lex(src)?, pos: 0 };
    let e = p.expr(0)?;
    if p.pos < p.toks.len() { return Err("trailing input".into()); }
    Ok(e)
}

pub fn eval(e: &Expr) -> Result<i64, String> {
    Ok(match e {
        Expr::Num(n) => *n,
        Expr::Neg(x) => eval(x)?.checked_neg().ok_or("overflow")?,
        Expr::Bin(op, a, b) => {
            let (a, b) = (eval(a)?, eval(b)?);
            match op {
                '+' => a.checked_add(b),
                '-' => a.checked_sub(b),
                '*' => a.checked_mul(b),
                '/' if b == 0 => return Err("division by zero".into()),
                '/' => a.checked_div(b),
                _ => u32::try_from(b).ok().and_then(|b| a.checked_pow(b)),
            }
            .ok_or("overflow")?
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(s: &str) -> Result<i64, String> { eval(&parse(s)?) }
    #[test]
    fn precedence_and_errors() {
        assert_eq!(run("1 + 2 * 3"), Ok(7));
        assert_eq!(run("2 ^ 3 ^ 2"), Ok(512));
        assert_eq!(run("-2 ^ 2"), Ok(-4));
        assert_eq!(run("(1 + 2) * -3"), Ok(-9));
        assert_eq!(run("10 - 4 - 3"), Ok(3));
        assert_eq!(run("1 / 0"), Err("division by zero".into()));
        assert!(run("(1 + 2").is_err());
        assert!(run("1 2").is_err());
        assert_eq!(run("9223372036854775807 + 1"), Err("overflow".into()));
    }
}
```

</details>

## D9 — append-only KV log (25 min)

`Kv::open(path)` replays the log to rebuild a `HashMap<key, (offset, len)>`; `set`, `get`,
`remove` (tombstone). A torn tail (half-written last record) is truncated on open. Test with a
real file under `std::env::temp_dir()`, including a simulated crash.

Check: each record is written with one `write_all`; the file is opened in append mode and
`get` seeks independently; the torn tail is truncated *before* new appends.

<details><summary>Reference solution</summary>

```rust
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Record: [key_len u32 LE][val_len u32 LE][key][value]; val_len == u32::MAX is a tombstone.
pub struct Kv {
    file: File,
    index: HashMap<Vec<u8>, (u64, u32)>, // key -> (value offset, value len)
    end: u64,
}

const TOMB: u32 = u32::MAX;

impl Kv {
    pub fn open(path: &Path) -> io::Result<Kv> {
        let mut file = OpenOptions::new().read(true).append(true).create(true).open(path)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let mut index = HashMap::new();
        let mut pos = 0usize;
        // Replay; stop at the first incomplete record (torn tail).
        while pos + 8 <= bytes.len() {
            let klen = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
            let vlen = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap());
            let body = klen + if vlen == TOMB { 0 } else { vlen as usize };
            if pos + 8 + body > bytes.len() {
                break;
            }
            let key = bytes[pos + 8..pos + 8 + klen].to_vec();
            if vlen == TOMB {
                index.remove(&key);
            } else {
                index.insert(key, ((pos + 8 + klen) as u64, vlen));
            }
            pos += 8 + body;
        }
        if pos < bytes.len() {
            file.set_len(pos as u64)?; // drop the torn tail so new appends follow good data
        }
        Ok(Kv { file, index, end: pos as u64 })
    }

    fn append(&mut self, key: &[u8], val: Option<&[u8]>) -> io::Result<u64> {
        let klen = u32::try_from(key.len()).map_err(|_| io::Error::other("key too long"))?;
        let vlen = match val {
            Some(v) => u32::try_from(v.len())
                .ok()
                .filter(|&n| n != TOMB)
                .ok_or_else(|| io::Error::other("value too long"))?,
            None => TOMB,
        };
        // Build the whole record in memory: one write syscall, no half-written header.
        let mut rec = Vec::with_capacity(8 + key.len() + val.map_or(0, <[u8]>::len));
        rec.extend_from_slice(&klen.to_le_bytes());
        rec.extend_from_slice(&vlen.to_le_bytes());
        rec.extend_from_slice(key);
        rec.extend_from_slice(val.unwrap_or_default());
        self.file.write_all(&rec)?;
        let value_offset = self.end + 8 + u64::from(klen);
        self.end += rec.len() as u64;
        Ok(value_offset)
    }

    pub fn set(&mut self, key: &[u8], val: &[u8]) -> io::Result<()> {
        let off = self.append(key, Some(val))?;
        self.index.insert(key.to_vec(), (off, val.len() as u32));
        Ok(())
    }

    pub fn remove(&mut self, key: &[u8]) -> io::Result<bool> {
        if !self.index.contains_key(key) {
            return Ok(false);
        }
        self.append(key, None)?;
        self.index.remove(key);
        Ok(true)
    }

    pub fn get(&mut self, key: &[u8]) -> io::Result<Option<Vec<u8>>> {
        let Some(&(off, len)) = self.index.get(key) else { return Ok(None) };
        let mut buf = vec![0; len as usize];
        self.file.seek(SeekFrom::Start(off))?; // append mode ignores this for writes
        self.file.read_exact(&mut buf)?;
        Ok(Some(buf))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn survives_reopen_and_torn_tail() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("kv-drill-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("data.log");
        let _ = std::fs::remove_file(&path);
        {
            let mut kv = Kv::open(&path)?;
            kv.set(b"a", b"1")?;
            kv.set(b"b", b"hello")?;
            kv.set(b"a", b"2")?;
            assert!(kv.remove(b"b")?);
            assert_eq!(kv.get(b"a")?, Some(b"2".to_vec()));
        }
        // Simulate a crash mid-write: append half a record.
        OpenOptions::new().append(true).open(&path)?.write_all(&[5, 0, 0, 0, 9])?;
        let mut kv = Kv::open(&path)?;
        assert_eq!(kv.get(b"a")?, Some(b"2".to_vec()));
        assert_eq!(kv.get(b"b")?, None);
        kv.set(b"c", b"3")?; // appends after the truncated tail
        drop(kv);
        let mut kv = Kv::open(&path)?;
        assert_eq!(kv.get(b"c")?, Some(b"3".to_vec()));
        std::fs::remove_dir_all(&dir)
    }
}
```

This drill omits the CRC (ex14 has it): without a checksum, a torn tail is detectable only when
it is *short*, not when garbage bytes landed in the right length. Say so in your design notes.

</details>

## D10 — thread pool (12 min)

`Pool::new(n)`, `execute(f)`. `Drop` lets queued jobs finish, then joins every worker. Test that
100 jobs all run, and that 4 jobs blocking on one `Barrier` complete on a 4-thread pool (proving
real parallelism).

Check: the `MutexGuard` is dropped before the job runs; `Option<Sender>` taken in `Drop`; no panic
inside `Drop`.

<details><summary>Reference solution</summary>

```rust
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

type Job = Box<dyn FnOnce() + Send + 'static>;

pub struct Pool {
    tx: Option<Sender<Job>>, // Option: Drop must close the channel BEFORE joining
    workers: Vec<JoinHandle<()>>,
}

impl Pool {
    pub fn new(n: usize) -> Pool {
        assert!(n > 0);
        let (tx, rx) = mpsc::channel::<Job>();
        // Receiver is Send but not Sync: share it through a Mutex.
        let rx: Arc<Mutex<Receiver<Job>>> = Arc::new(Mutex::new(rx));
        let workers = (0..n)
            .map(|_| {
                let rx = Arc::clone(&rx);
                thread::spawn(move || loop {
                    // Own statement: the guard drops at `;`, so jobs run in parallel.
                    let job = rx.lock().unwrap().recv();
                    match job {
                        Ok(job) => job(),
                        Err(_) => break, // channel closed and drained: shut down
                    }
                })
            })
            .collect();
        Pool { tx: Some(tx), workers }
    }

    pub fn execute(&self, f: impl FnOnce() + Send + 'static) {
        self.tx.as_ref().expect("pool alive").send(Box::new(f)).expect("workers alive");
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        drop(self.tx.take()); // close the channel: workers exit after the queue drains
        for w in self.workers.drain(..) {
            let _ = w.join(); // a panicked worker reports Err here; don't double-panic in Drop
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Barrier;
    #[test]
    fn runs_all_jobs_then_shuts_down() {
        let count = Arc::new(AtomicUsize::new(0));
        {
            let pool = Pool::new(4);
            for _ in 0..100 {
                let c = Arc::clone(&count);
                pool.execute(move || { c.fetch_add(1, Ordering::Relaxed); });
            }
        } // Drop: waits for every queued job
        assert_eq!(count.load(Ordering::Relaxed), 100);
    }
    #[test]
    fn jobs_run_in_parallel() {
        // 4 jobs that all wait on one barrier only finish if 4 run at the same time.
        let pool = Pool::new(4);
        let barrier = Arc::new(Barrier::new(5));
        for _ in 0..4 {
            let b = Arc::clone(&barrier);
            pool.execute(move || { b.wait(); });
        }
        barrier.wait();
    }
}
```

</details>

## D11 — HTTP request-head parser (15 min)

Parse `METHOD SP PATH SP HTTP/1.x CRLF (Name: value CRLF)* CRLF` from a buffer, incrementally.
Lowercase header names, trim values. Reject: wrong part count, whitespace before the colon, a head
larger than 8 KiB (even if incomplete).

Check: every prefix returns `Ok(None)`; `consumed` points at the first body byte; the size limit
applies before the terminator arrives.

<details><summary>Reference solution</summary>

```rust
#[derive(Debug, PartialEq)]
pub struct Head {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
}

#[derive(Debug, PartialEq)]
pub enum HeadError { TooLarge, Malformed }

const MAX_HEAD: usize = 8 * 1024;

/// Ok(None): need more bytes. Ok(Some((head, consumed))): head parsed, body starts at `consumed`.
pub fn parse_head(buf: &[u8]) -> Result<Option<(Head, usize)>, HeadError> {
    let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") else {
        return if buf.len() > MAX_HEAD { Err(HeadError::TooLarge) } else { Ok(None) };
    };
    if end > MAX_HEAD {
        return Err(HeadError::TooLarge);
    }
    let text = std::str::from_utf8(&buf[..end]).map_err(|_| HeadError::Malformed)?;
    let mut lines = text.split("\r\n");
    let request_line = lines.next().ok_or(HeadError::Malformed)?;
    let mut parts = request_line.split(' ');
    let (Some(method), Some(path), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(HeadError::Malformed);
    };
    if !version.starts_with("HTTP/1.") || method.is_empty() || !path.starts_with('/') {
        return Err(HeadError::Malformed);
    }
    let headers = lines
        .map(|l| {
            let (name, value) = l.split_once(':').ok_or(HeadError::Malformed)?;
            if name.is_empty() || name.contains(' ') {
                return Err(HeadError::Malformed); // no whitespace before the colon (RFC 9112)
            }
            // Header names are case-insensitive: normalize once here.
            Ok((name.to_ascii_lowercase(), value.trim().to_string()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some((Head { method: method.into(), path: path.into(), headers }, end + 4)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_incrementally() {
        let raw = b"GET /hi HTTP/1.1\r\nHost: x\r\nContent-Length:  3 \r\n\r\nabc";
        let head_len = raw.len() - 3;
        for i in 0..head_len {
            assert_eq!(parse_head(&raw[..i]), Ok(None), "prefix {i}");
        }
        let (h, used) = parse_head(raw).unwrap().unwrap();
        assert_eq!(used, head_len);
        assert_eq!(h.method, "GET");
        assert_eq!(h.headers[1], ("content-length".to_string(), "3".to_string()));
        assert_eq!(parse_head(b"GET /hi\r\n\r\n"), Err(HeadError::Malformed));
        let bad = b"GET / HTTP/1.1\r\nBad Header: x\r\n\r\n";
        assert_eq!(parse_head(bad), Err(HeadError::Malformed));
        assert_eq!(parse_head(&vec![b'a'; MAX_HEAD + 1]), Err(HeadError::TooLarge));
    }
}
```

</details>

## D12 — union-find (5 min)

`Dsu::new(n)`, `find`, `union -> bool`, `sets()`. Path compression (or halving) plus union by
size or rank, for near-constant amortized operations.

<details><summary>Reference solution</summary>

```rust
pub struct Dsu { parent: Vec<usize>, size: Vec<usize>, sets: usize }

impl Dsu {
    pub fn new(n: usize) -> Self { Self { parent: (0..n).collect(), size: vec![1; n], sets: n } }

    pub fn find(&mut self, mut x: usize) -> usize {
        // Path halving: iterative (no recursion limit) and nearly as good as full compression.
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }

    /// Returns false if already in the same set.
    pub fn union(&mut self, a: usize, b: usize) -> bool {
        let (mut a, mut b) = (self.find(a), self.find(b));
        if a == b { return false; }
        if self.size[a] < self.size[b] { std::mem::swap(&mut a, &mut b); } // union by size
        self.parent[b] = a;
        self.size[a] += self.size[b];
        self.sets -= 1;
        true
    }

    pub fn sets(&self) -> usize { self.sets }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn connectivity() {
        let mut d = Dsu::new(6);
        assert!(d.union(0, 1));
        assert!(d.union(2, 3));
        assert!(d.union(1, 3));
        assert!(!d.union(0, 2));
        assert_eq!(d.find(0), d.find(3));
        assert_ne!(d.find(0), d.find(4));
        assert_eq!(d.sets(), 3);
    }
}
```

</details>

## D13 — Bloom filter (10 min)

`Bloom::new(n, p)` sizes itself: m = −n·ln p / (ln 2)², k = (m/n)·ln 2. `insert`, `contains`.
Test: no false negatives; the false-positive rate is near `p`.

Check: double hashing instead of k independent hashers; bit math on `u64` words; `contains` takes
`&self`.

<details><summary>Reference solution</summary>

```rust
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

pub struct Bloom { bits: Vec<u64>, m: u64, k: u32 }

impl Bloom {
    /// `n` expected items, `p` target false-positive rate.
    pub fn new(n: usize, p: f64) -> Self {
        let ln2 = std::f64::consts::LN_2;
        let m = (-(n as f64) * p.ln() / (ln2 * ln2)).ceil().max(64.0) as u64; // optimal bits
        let k = ((m as f64 / n as f64) * ln2).round().max(1.0) as u32;      // optimal hashes
        Self { bits: vec![0; m.div_ceil(64) as usize], m, k }
    }

    fn hashes<T: Hash>(&self, item: &T) -> impl Iterator<Item = u64> + use<T> {
        // Kirsch–Mitzenmacher: two hashes simulate k: h_i = h1 + i*h2.
        let mut s = DefaultHasher::new();
        item.hash(&mut s);
        let h1 = s.finish();
        let h2 = h1.rotate_left(32) | 1; // odd, so it cycles through all positions
        let (m, k) = (self.m, self.k);
        (0..u64::from(k)).map(move |i| h1.wrapping_add(i.wrapping_mul(h2)) % m)
    }

    pub fn insert<T: Hash>(&mut self, item: &T) {
        for b in self.hashes(item) {
            self.bits[(b / 64) as usize] |= 1 << (b % 64);
        }
    }

    /// false = definitely absent; true = probably present.
    pub fn contains<T: Hash>(&self, item: &T) -> bool {
        self.hashes(item).all(|b| self.bits[(b / 64) as usize] & (1 << (b % 64)) != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_false_negatives_few_false_positives() {
        let mut b = Bloom::new(10_000, 0.01);
        for i in 0..10_000 { b.insert(&i); }
        assert!((0..10_000).all(|i| b.contains(&i)));
        let fp = (10_000..110_000).filter(|i| b.contains(i)).count();
        assert!(fp < 2_000, "false positive rate too high: {fp}/100000");
    }
}
```

`+ use<T>` is edition-2024 precise-capturing syntax: the returned iterator captures the type `T`
but not the `&self` lifetime (it copied `m` and `k` out), so callers may keep using `self`.
</details>

## D14 — requirements-to-design write-up (20 min, paper)

Pick a prompt (rotate through them): *URL shortener core*, *job scheduler with retries and
delays*, *chat server with rooms*, *leaderboard with top-k and rank lookup*, *config hot-reload
service*. In 20 minutes, write the seven steps of README §3.1 in at most one page: clarified
requirements with numbers, data model (types in pseudo-Rust), ownership drawing, concurrency
model with justification, module list and traits, error classification, five test cases, perf
budget.

Check: every requirement is a number or a signature; at least one non-goal; no trait without a
second implementation or a test fake; time is injected.

<details><summary>Reference design: URL shortener core</summary>

1. **Requirements.** `shorten(url) -> Code`, `resolve(code) -> Option<Url>`, `stats(code) ->
   hits`. Codes are 7 chars base62 (62⁷ ≈ 3.5·10¹²). 1k writes/s, 50k reads/s, p99 < 1 ms in
   process. The same URL may get different codes (non-goal: dedup). Expiry after an optional TTL.
   Non-goals: custom aliases, auth, the HTTP layer (a thin shell later).
2. **Data model.** `struct Code([u8; 7])` (Copy, no allocation); `struct Url(String)` validated
   on construction; `struct Entry { url: Url, created_ms: u64, expires_ms: Option<u64>, hits:
   AtomicU64 }`; `struct Shortener { next_id: AtomicU64, map: RwLock<HashMap<Code, Entry>> }`.
   Codes come from a counter mixed by a bijective permutation (so they are not guessable
   sequences) and then base62-encoded, so there are no collisions to retry.
3. **Concurrency.** Read-heavy: `RwLock<HashMap>`, with hits as atomics so `resolve` needs only
   the read lock. If profiling shows contention: 16 shards by code hash.
4. **Modules.** `code` (base62 + permutation, pure), `store` (the map), `service` (the API,
   takes `now_ms`). Trait only for persistence (`trait Snapshotter`) because tests use memory.
5. **Errors.** `ShortenError::{InvalidUrl, TooLong}` for clients; resolve returns `Option`
   (expired = `None`). Poisoned lock = bug: `expect` with a message.
6. **Tests.** base62 round-trip for 0, 61, 62, `u64::MAX`; permutation is a bijection on a sample;
   resolve after expiry (fake time) is `None`; 8 threads × 10k shortens produce 80k distinct codes;
   invalid URL rejected.
7. **Budget.** Resolve = 1 hash lookup (~50 ns) + atomic increment (~5 ns uncontended, more when
   many threads hit one entry). Memory ≈ 100 B/entry + URL; 10M entries ≈ 1–2 GB, so persistence
   and eviction would be the next requirements question.

</details>

---

## The 30 system-design katas (K1–K30)

Each one: 5 minutes of design on paper (D14 style, abbreviated), then implement from a blank file
in the time box, with tests. No reference solutions on purpose: by now, your tests are the
reference. Tick them off; repeat any that overran after two weeks.

| # | Kata | Time box | Core requirements | The Rust decision to make |
|---|---|---|---|---|
| K1 | LRU cache with TTL | 60 min | O(1) get/put, per-entry expiry, injected clock | arena + indices; lazy vs active expiry |
| K2 | Ring buffer, overwrite + iterator | 60 min | `push_overwrite`, `iter()` oldest-first, `Index` impl | `impl Iterator + '_` return type |
| K3 | Thread pool with `JobHandle<T>` | 90 min | results via oneshot, panic isolation, graceful drop | `catch_unwind` + `AssertUnwindSafe` |
| K4 | Sliding-window rate limiter | 60 min | N requests per window per key, memory bounded | `VecDeque<u64>` vs two-bucket approximation |
| K5 | In-process pub/sub broker | 90 min | subscribe(topic) → receiver, publish fan-out, unsubscribe on drop | `mpsc` per subscriber; drop-based cleanup |
| K6 | Typed event bus | 90 min | `subscribe::<E>(handler)`, `emit(e)` dispatches by type | `TypeId` + `Box<dyn Any>` downcasting |
| K7 | URL shortener core | 60 min | D14's design, implemented | base62, `RwLock` + atomics |
| K8 | Tokenizer for a C-like language | 90 min | idents, numbers, strings with escapes, operators, positions | `Peekable<CharIndices>`, borrowed `&str` tokens |
| K9 | JSON parser | 120 min | full JSON spec incl. escapes and `\u`, error positions | recursive enum `Value`, recursion depth limit |
| K10 | JSON serializer + pretty printer | 60 min | escaping, indentation, stable key order | `fmt::Write` / `Display` vs building `String` |
| K11 | Bloom filter + counting variant | 60 min | optimal m/k, delete in counting version | bit-packing, `u8` counters with saturation |
| K12 | Skip list | 120 min | ordered insert/get/remove, expected O(log n) | arena of nodes with `Vec<usize>` forward links |
| K13 | Union-find + Kruskal MST | 60 min | DSU with path compression; MST weight | sort edges, iterator chains |
| K14 | Timer wheel / delayed scheduler | 90 min | `schedule(at, task)`, `advance(now)` fires due tasks | `BinaryHeap<Reverse<(u64, Id)>>` vs wheel buckets |
| K15 | Cron-expression parser + next-fire | 120 min | `*/5 0-6 * * 1-5`, compute next time | parse into bitsets, iterate forward |
| K16 | Bounded blocking queue | 60 min | `push` blocks when full, `pop` blocks when empty, close | `Mutex` + two `Condvar`s, `wait_while` |
| K17 | Connection pool | 90 min | max N, checkout with timeout, return on guard drop | RAII guard returning to the pool in `Drop` |
| K18 | Interval merging + calendar booking | 60 min | book(start, end) rejects overlaps, free slots | `BTreeMap::range` neighbors |
| K19 | Leaderboard | 60 min | update score, top-k, rank of player | `BTreeSet<(Reverse<score>, id)>` + `HashMap` |
| K20 | Autocomplete with cached top-k | 90 min | O(prefix) queries, weight updates | per-node top-k vectors, update propagation |
| K21 | Matching engine (order book) | 120 min | limit orders, price-time priority, partial fills | `BTreeMap<Price, VecDeque<Order>>` per side |
| K22 | Inverted index search | 90 min | index docs, AND/OR queries, ranked by term frequency | `HashMap<String, Vec<(DocId, u32)>>`, sorted merges |
| K23 | Diff (LCS line diff) | 90 min | unified-ish diff of two texts | DP table vs Myers; borrowed `&str` lines |
| K24 | Huffman encoder/decoder | 120 min | build tree, encode to bits, decode | `BinaryHeap` of arena nodes; bit writer |
| K25 | Base64 encode/decode | 45 min | RFC 4648 with padding, reject invalid | lookup tables as `const` arrays |
| K26 | INI/TOML-subset config parser | 90 min | sections, typed values, line-numbered errors | error enum with positions; `FromStr` |
| K27 | Undo/redo text buffer | 60 min | insert/delete, undo, redo, command grouping | command pattern as an enum, two stacks |
| K28 | Topological sort + cycle report | 45 min | Kahn's algorithm; report one cycle | adjacency `Vec<Vec<usize>>`, interning names |
| K29 | Memoizing dependency cache | 90 min | `get(key)` computes via closure, invalidation cascades | `HashMap` + reverse-dependency graph |
| K30 | Mini actor framework | 120 min | `spawn(actor) -> Addr<M>`, `send`, `ask` with reply | generic `Addr<M>` over `mpsc`, oneshot replies |
