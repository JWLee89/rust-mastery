# Project 10 — `searchlite`: an in-memory full-text search engine with a hand-rolled index file

You will build a small search engine: a tokenizer, an inverted index, a boolean/phrase/prefix query language, TF-IDF ranking, and a
binary file format to save and reload the index. It is a tour of std's collections and of iterator thinking: every important operation
(intersect two sorted lists, find all terms with a prefix, take the top ten of a million scores) has several plausible implementations with
different complexity, and Rust's type system makes the trade-offs visible: `BTreeMap` versus `HashMap`, `Box<dyn Iterator>` versus a hand-written adapter,
`Vec<Box<dyn Fn>>` versus generics, `f64` that is not `Ord`, and a file format where *you* are responsible for every byte.

**Difficulty:** ★★★★ (4 of 5) **Estimated time:** 16–22 hours
**Prerequisites:** [Module 05 — Collections, iterators, closures](../modules/05-collections-iterators-closures/README.md) (primary),
[Module 04 — Errors, modules, testing](../modules/04-errors-modules-testing/README.md),
[Module 03 — Structs, enums, patterns](../modules/03-structs-enums-patterns/README.md),
[Module 02 — Ownership & borrowing](../modules/02-ownership-borrowing/README.md).
Doing [Project 08 (`mdlite`)](08-mdlite.md) first helps with the tokenizer.

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| Choosing a collection by its operations | Term dictionary, per-document counting, doc lookup | Which operations did you need from the term dictionary, and which two collections give them? Why is the answer `BTreeMap` here? |
| The entry API | Adding a token to the index without double lookups | What does `entry(k).or_default()` return, and why can the returned `&mut V` not outlive the next map call? |
| Iterator pipelines and custom adapters | Tokenizer, `And`/`Or`/`Not` over sorted `DocId` streams | What does a lazy `And` hold between calls to `next`, and what would an eager one cost? |
| `Peekable` merging of sorted iterators | Posting-list intersection and union | Why must the merge loop `peek` both sides rather than `next` both? |
| Recursive enums and `Box` | `Query::Not(Box<Query>)` | What is the size of `Query` and why does the compiler need to know it? |
| Trait objects vs generics | Evaluating a `Query` tree to iterators of different types | What does `Box<dyn Iterator<Item = DocId> + '_>` cost, and where could a generic version not work? |
| Closures stored in structs | `Analyzer` with a pipeline of token filters; pluggable scorer | Why is every closure its own type, and what does `Box<dyn Fn>` change? What is the `for<'a>` in the filter type for? |
| Floats and ordering | Sorting hits by score | Why does `sort()` on `Vec<f64>` not compile, and what are the three ways to sort floats? |
| `Cow<str>` | Lowercasing only when needed | In which fraction of tokens does the borrowed branch win? |
| `Read`/`Write`, `BufReader`/`BufWriter`, wrapper types | Index serialization, checksumming wrapper | Why is an unbuffered `File::write_all` of a `u32` a performance bug? How does a `Write` wrapper compose? |
| Defensive parsing of untrusted bytes | Loading a corrupted index file | What can a length field in a file make your program do, and how do you stop it? |

## Ground rules

1. **std only.** No `tantivy`, `regex`, `serde`, `bincode`, `rand`, `unicode-segmentation`.
2. **No `unwrap()`/`expect()`/`panic!` in `src/`** except behind an `// invariant:` comment. A corrupt index file or hostile query string must produce an `Err`, never a panic.
3. **No `clone()` of posting lists or documents.** Searching borrows the index. (Tokens' `String` keys are owned once, when a term is first inserted; say in a comment why that one allocation is unavoidable.)
4. **No `HashMap` for the term dictionary** (see Decision 1), but you may use one *locally* (per-document counts) if you justify it.
5. **Float scores never reach `partial_cmp(..).unwrap()`.** Use `total_cmp`; assert in tests that every score is finite.
6. **File format is yours.** No `Debug`-print-and-parse, no JSON. Every integer is little-endian with explicit width.
7. Public structs keep private fields where an invariant exists (postings sorted by doc id, positions sorted).

### Forbidden shortcuts (and why)

| Do not use | In | Because |
|---|---|---|
| `Vec::contains` / `iter().any()` per candidate doc to intersect | `And` | O(n*m). The posting lists are *sorted*; exploiting that is the lesson. |
| Collecting both lists into `HashSet`s to intersect | `And`/`Or` | It throws away the order and allocates; also makes results unordered. |
| `sort_by(\|a, b\| b.partial_cmp(a).unwrap())` | ranking | A single `NaN` panics your search server. Use `total_cmp` and write down what it does with `-0.0` and `NaN`. |
| `to_lowercase()` on every token unconditionally | tokenizer | Allocates for every token. Return `Cow`. |
| `Box<dyn Error>` as the library error type | everything | The caller needs to match: truncated vs corrupt vs unsupported version. |
| `File::write_all(&n.to_le_bytes())` straight on a `File`, per integer | persistence | One syscall per integer. Wrap in `BufWriter`. |
| `Vec::with_capacity(len_from_file)` with an unchecked length | loader | A 4 GB length field in a 20-byte file would allocate 4 GB. |

## Concept labs (do these BEFORE the milestone that needs them)

Work in `/tmp/searchlite-labs/`. Type from scratch. Predict first.

### Lab 1 — floats have no total order (before M4)

```rust fail=E0277
fn main() {
    let mut scores = vec![0.5f64, 2.0, 1.25];
    scores.sort();
    println!("{scores:?}");
}
```

**Predict** the code and the missing trait. **Fix it** three ways and run each on `vec![0.5, NAN, 2.0, -0.0, 0.0, 1.25]`: (a) `sort_by(|a, b| b.total_cmp(a))`;
(b) `sort_by(|a, b| b.partial_cmp(a).unwrap_or(Ordering::Equal))`; (c) a wrapper type with `Ord`. Print `1.0f64.partial_cmp(&f64::NAN)`, `0.0f64.partial_cmp(&-0.0)`, and `(-0.0f64).total_cmp(&0.0)`.
**Predict** where `NaN` lands for descending `total_cmp`, and what (b) does with `NaN` (is `unwrap_or(Equal)` even a *consistent* ordering? what can `sort_by` do when it is not?). Read the `slice::sort_by` docs for what a non-total order may cause (panic, unspecified order, but never UB).

### Lab 2 — a recursive type needs an address (before M3)

```rust fail=E0072
#[derive(Debug)]
enum Query { Term(String), Not(Query), And(Vec<Query>) }

fn main() {}
```

**Predict** the code, and why `And(Vec<Query>)` is *not* complained about but `Not(Query)` is. **Fix it two ways:** `Box<Query>`, and restructure so `Not` holds a `Vec<Query>` of length one (what do you lose?).
Then run the fixed `Box` version and print `size_of::<Query>()`. **Predict** the number first: which variant determines it? Is it affected by how deep the query is nested?

### Lab 3 — every closure has its own type (before M2)

```rust fail=E0308
fn main() {
    let a = |x: f64| x * 2.0;
    let b = |x: f64| x + 1.0;
    let mut fs = vec![a];
    fs.push(b);
    println!("{}", fs.len());
}
```

**Predict, run, explain.** Make it work in three ways and compare: `Vec<Box<dyn Fn(f64) -> f64>>`, `Vec<fn(f64) -> f64>` (which closures may coerce to `fn`? what changes if one captures a variable?), and a generic `struct Scorer<F: Fn(f64) -> f64> { f: F }`.
Print `size_of` of the `Box<dyn Fn>` holder and of the generic one with a non-capturing closure. **Predict** them first (fat pointer, zero-sized closure).

Part B — the token-filter signature you will need. Run this:

```rust
use std::borrow::Cow;

type Filter = Box<dyn for<'a> Fn(Cow<'a, str>) -> Option<Cow<'a, str>>>;

fn main() {
    let filters: Vec<Filter> = vec![
        Box::new(|t| if t.len() < 2 { None } else { Some(t) }),
        Box::new(|t| if t.chars().any(char::is_uppercase) { Some(Cow::Owned(t.to_lowercase())) } else { Some(t) }),
    ];
    let word = String::from("Hello");
    let mut cur = Some(Cow::Borrowed(word.as_str()));
    for f in &filters { cur = cur.and_then(|c| f(c)); }
    println!("{cur:?}");
}
```

**Predict** the output. **Explain** the `for<'a>`: the filter must accept a `Cow` borrowed for *any* lifetime and return one with *that same* lifetime. Now break it on purpose:

```rust fail=E0308
use std::borrow::Cow;

fn main() {
    let f = |t: Cow<str>| -> Option<Cow<str>> { Some(t) };
    let b: Box<dyn for<'a> Fn(Cow<'a, str>) -> Option<Cow<'a, str>>> = Box::new(f);
    let _ = b;
}
```

**Predict:** the compiler complains about lifetimes (the first message has no code; the second is E0308). **Explain** why defining the closure in a `let` *first* infers it for one specific lifetime, whereas passing it directly where the `for<'a>` signature is expected lets the compiler infer the higher-ranked form. State the rule for your notes.

### Lab 4 — one lookup, and prefix ranges (before M2)

```rust fail=E0502
use std::collections::HashMap;

fn main() {
    let mut m: HashMap<String, Vec<u32>> = HashMap::new();
    m.insert("a".into(), vec![1]);
    let first = m.get("a").unwrap();
    m.insert("b".into(), vec![2]);
    println!("{first:?}");
}
```

**Predict** the code and name the two borrows. **Fix it two ways:** end the borrow early by copying what you need out (`.clone()` here is for the *lab*; why can't you do that for a 1M-entry posting list?), and `entry(..).or_default()` for the update. Explain what `entry` returns and why it makes the "get, else insert, then push" pattern a single lookup.

Part B, prefix queries:

```rust
use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Included};

fn main() {
    let m: BTreeMap<String, u32> = ["car", "cart", "carbon", "cat", "dog", "ca"]
        .iter().enumerate().map(|(i, w)| (w.to_string(), i as u32)).collect();
    let r: Vec<_> = m.range::<str, _>((Included("car"), Excluded("cas"))).collect();
    println!("{r:?}");
    println!("{:?}", m.keys().next_back());
}
```

**Predict** the output (order!). **Explain** why `"cas"` is the exclusive upper bound for the prefix `"car"`. Which character would you bump if the prefix ended in `char::MAX`? What does a `HashMap` need to answer the same question, and what does that cost?

### Lab 5 — bytes in, bytes out (before M5)

```rust
use std::io::{ErrorKind, Read};

fn main() {
    let n: u32 = 0x0102_0304;
    println!("{:?} {:?}", n.to_le_bytes(), n.to_be_bytes());
    let buf = [4u8, 3, 2, 1, 9];
    let back = u32::from_le_bytes(buf[..4].try_into().unwrap());
    println!("{back:#x}");
    println!("{}", <[u8; 4]>::try_from(&buf[3..]).is_err());
    let mut r: &[u8] = &buf;
    let mut four = [0u8; 4];
    r.read_exact(&mut four).unwrap();
    println!("{four:?} left={}", r.len());
    let e = r.read_exact(&mut four).unwrap_err();
    println!("{:?}", e.kind() == ErrorKind::UnexpectedEof);
}
```

**Predict** every line. **Explain:** `&[u8]` implements `Read` by advancing the slice; `try_into` turns a slice into an array only when the length matches. In a lab-only context the `unwrap`s are fine; list which of them your library must turn into `Err`. What does `read_exact` guarantee about *partial* reads compared with `read`?
Then compute `size_of::<Posting>()` for `struct Posting { doc: u32, positions: Vec<u32> }` by hand, and print it to check.

## Requirements

### Text analysis

**R1.** `Tokens<'a>: Iterator<Item = Token<'a>>` splits on any char that is not `char::is_alphanumeric`. `Token { raw: &'a str, term: Cow<'a, str>, pos: u32 }` where `raw` is the original slice, `term` its lowercase form (borrowed when already lowercase), and `pos` the 0-based index of the *word* (not byte).
**R2.** An `Analyzer` holds an ordered pipeline of filters (closures) applied to each token's term: `Fn(Cow<str>) -> Option<Cow<str>>`, where `None` drops the token. `Analyzer::standard()` = lowercase, drop terms shorter than 2 *chars* (`chars().count()`, not bytes), drop stopwords from a built-in sorted list of at least 30 English words (looked up with `binary_search`). Callers can append their own filter closure.
**R3.** **Positions are assigned before filtering**: a dropped stopword still consumes a position, so `"state of the art"` indexes `state` at 0 and `art` at 3. (Why? See phrase queries.)

### Index

**R4.** `#[derive(Debug, Clone, PartialEq, Eq)] Index { docs: Vec<DocMeta>, terms: BTreeMap<String, Vec<Posting>> }`, `DocMeta { name: String, len: u32 }` (`len` = number of indexed terms after filtering), `Posting { doc: DocId, positions: Vec<u32> }`, `DocId(u32)`.
**R5.** `add_document(&mut self, analyzer: &Analyzer, name: &str, text: &str) -> DocId`. Posting lists are always sorted by `DocId` with at most one posting per doc and sorted positions. Adding 100 000 documents must not be quadratic.
**R6.** `postings(term) -> Option<&[Posting]>`; `terms_with_prefix(prefix) -> impl Iterator<Item = (&str, &[Posting])>` in term order; `doc(id)`; `doc_count()`; `term_count()`; `df(term)`.

### Queries

**R7.** Grammar (operators are upper-case words; everything else is a term):

```text
query  := or
or     := and ( "OR" and )*
and    := unary ( ["AND"] unary )*       # juxtaposition means AND
unary  := "NOT" unary | atom
atom   := "(" or ")" | "\"" words "\"" | WORD "*" | WORD
```

Precedence: `NOT` > `AND` > `OR`. Examples: `rust async` = `rust AND async`; `rust OR go NOT unsafe` = `rust OR (go AND NOT unsafe)`; `"state of the art"`; `conc*`.
**R8.** `Query { Term(String), Prefix(String), Phrase(Vec<(u32, String)>), And(Vec<Query>), Or(Vec<Query>), Not(Box<Query>) }` where `Phrase` stores each word with its *relative position offset* (so dropped stopwords keep their gap). `parse_query(src, &Analyzer) -> Result<Query, QueryError>` runs the same analyzer on query terms. A term that analyzes to nothing (a stopword) is dropped (so `rust NOT the` is just `rust`); if the whole query is empty after analysis the error is `QueryError::NothingToSearch`. `EmptyQuery` is for a source with no tokens at all (`""`, whitespace). Decide and document the cases the grammar leaves open: empty parentheses `( )`, an empty phrase `""`, a `WORD` that analyzes to several terms (`rust-lang`: AND them, or treat as a phrase?). For `WORD*` run only the *lowercasing* step on the prefix, not the length/stopword filters (otherwise `th*` vanishes as a stopword and `c*` as too short). The first `Phrase` offset is always 0: offsets are relative to the first *kept* word (`"the state of the art"` gives `[(0,"state"),(3,"art")]`). Operators are only the exact upper-case words; note that lower-case `and`/`or`/`not` are stopwords.
`QueryError` variants carry a byte offset: `UnbalancedParen`, `UnterminatedPhrase`, `DanglingOperator`, `EmptyQuery`, `NothingToSearch`. It implements `Display` and `Error`.
**R9.** Evaluation yields a **sorted, duplicate-free stream of `DocId`s**. `And`/`Or` are *lazy adapters over `Peekable` iterators* (written by you, generic over the inner iterator types). `Not(q)` is the complement within all documents (a lazy difference of `0..doc_count()` and the inner stream). A phrase matches doc `d` iff there is a position `p` with each word `w_i` occurring at `p + offset_i`.

### Ranking

**R10.** Score for a document that matches a query, summed over the *positive* leaf terms `t` that actually occur in `d` (a doc matched through `OR` contributes nothing for a term with `freq = 0`; never compute `ln(0)`) (`Term`, each expanded term of a `Prefix`, and each `Phrase` as one pseudo-term whose frequency is its number of matches and whose `df` is the number of docs it matches):

```text
tf(t, d)  = 1 + ln(freq(t, d))
idf(t)    = ln((N + 1) / (df(t) + 1)) + 1
score(d)  = sum_t  tf(t, d) * idf(t)  /  sqrt(len(d))
```

with `N = doc_count()` and `len(d) = DocMeta.len` (docs with `len == 0` are skipped, as they can only match `NOT` queries and score 0). Terms under `Not` contribute nothing, so a pure-`NOT` query returns every non-empty matching doc with score `0.0`, ordered by ascending `DocId`. `search(&self, q: &Query, k: usize) -> Vec<Hit>` returns at most `k` hits, descending by score, ties by ascending `DocId`. `Hit { doc: DocId, score: f64 }`.
**R11.** Top-k selection uses a bounded `BinaryHeap` (O(n log k)), not a full sort. A second, plug-in entry point `search_with(&self, q, k, scorer: impl Fn(&ScoreInput) -> f64)` lets the caller supply their own formula, called once per (leaf term, doc) and summed like R10 (`ScoreInput { tf: u32, df: u32, n: u32, doc_len: u32 }`), used by your own tests to implement plain `tf` counting.

### Persistence

**R12.** `Index::write_to<W: Write>(&self, w: W) -> Result<(), IndexError>` and `Index::read_from<R: Read>(r: R) -> Result<Index, IndexError>`; `save(path)` and `load(path)` add buffering. Format (all integers little-endian):

```text
magic    4 bytes  "SLIT"
version  u32      = 1
ndocs    u32
  per doc:   name_len u32, name bytes (UTF-8), len u32
nterms   u32
  per term:  term_len u32, term bytes (UTF-8), nposts u32,
    per posting: doc u32, npos u32, npos x u32 positions
checksum u64      FNV-1a 64 over every preceding byte
```

FNV-1a-64: `h = 0xcbf29ce484222325; for each byte b { h ^= b; h = h.wrapping_mul(0x100000001b3) }`. Test vector: the hash of the ASCII bytes `abc` is `0xe71fa2190541574b`.
**R13.** `IndexError`: `Io(io::Error)`, `BadMagic`, `UnsupportedVersion(u32)`, `Truncated`, `Corrupt(&'static str)`, `Checksum { stored: u64, computed: u64 }`. Implements `Error` with `source()`, plus `From<io::Error>` (but an `UnexpectedEof` must become `Truncated`).
**R14.** Same index => identical bytes (deterministic). Loader validates: UTF-8, doc ids `< ndocs`, postings strictly increasing by doc, positions strictly increasing, term order strictly increasing, no trailing bytes.
**R15.** The hashing is done by a reusable `HashingWriter<W: Write>` / `HashingReader<R: Read>` wrapper; the format code does not know about checksums except for the final 8 bytes.

### CLI

**R16.** `searchlite index OUT.idx PATH...` (files, or directories searched recursively for `.txt`/`.md`; each file is one document named by its path); `searchlite search IDX "query" [-n 10]` prints `score  name`; `searchlite stats IDX`; `searchlite terms IDX PREFIX`. Errors go to stderr, exit codes `0` ok / `1` no hits or bad query / `2` I/O or corrupt index.

(Illustrative only: no `corpus/` ships with this spec, and the numbers are made up. With chapter-length documents `len(d)` is in the hundreds or thousands, so real scores are far below 1; `score = Σ tf·idf / sqrt(len)` only reaches 4 for tiny documents.)

```text
$ searchlite index books.idx corpus/ && searchlite search books.idx 'ownership "borrow checker" NOT unsafe' -n 3
 4.213  corpus/ch04.md
 3.870  corpus/ch10.md
 2.015  corpus/faq.txt
```

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `Tokens`, `Analyzer`, stopwords, position semantics | Token/position tests, including `"state of the art"`; `Cow` branch tests |
| M2 | `Index`, `add_document`, `postings`, prefix range, `df` | Sorted-posting invariants hold on 1000 LCG docs; build 50k docs in a few seconds (release) |
| M3 | Query parser + lazy `And`/`Or`/`Not` + phrase matching | Brute-force oracle agrees on 500 random (corpus, query) pairs |
| M4 | Ranking, top-k heap, `search_with` | Exact-score tests (1e-9); stable tie order; all scores finite |
| M5 | Binary format with checksum wrapper, loader hardening, CLI | Round trip, determinism, truncation and bit-flip tests never panic |

* **M1 Think first:** Which type does a token's `term` have, and when does it allocate? How do positions and stopwords interact, and which later feature breaks if you number positions *after* filtering? **Checkpoint:** why can `Token<'a>` outlive the `Tokens<'a>` iterator that produced it?
* **M2 Think first:** What does adding one document touch, and in what order are `DocId`s produced? Why does that make "sorted by `DocId`" free? What do you do when the same term occurs twice in a document, with the map borrowed mutably? **Checkpoint:** show the code path where you decide between *push a new posting* and *append a position*, and the borrow that makes the naive version not compile (if it does not, say why).
* **M3 Think first:** What is the type of `And<A, B>`, and what happens to the type of a *tree* of them whose shape is decided at runtime? Compare an enum of iterator kinds, `Box<dyn Iterator>`, and collecting to `Vec<DocId>` at each node. **Checkpoint:** where does your evaluator allocate, and how many times for `a AND b AND c`?
* **M4 Think first:** Write the formula for one document by hand with `N = 4`, `df = 2`, `freq = 3`, `len = 100`; which parts are per-term and which per-doc? **Checkpoint:** what do you do about ties, and where does `total_cmp` appear in the code?
* **M5 Think first:** What are the possible *lies* in a file (length bigger than the rest, doc id out of range, unsorted postings, bad UTF-8), and for each, where is the check? **Checkpoint:** why must `HashingWriter::write` hash only the first `n` bytes of `buf`, where `n` is what the inner `write` returned?

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs        re-exports
src/analyze.rs    Token, Tokens, Analyzer, STOPWORDS
src/index.rs      Index, Posting, DocMeta, DocId
src/query.rs      Query, QueryError, parse_query
src/eval.rs       And, Or, Not adapters, phrase matching, evaluation
src/rank.rs       Hit, ScoreInput, top-k
src/persist.rs    HashingWriter/Reader, IndexError, write_to/read_from
src/main.rs       CLI
tests/            oracle.rs (LCG corpora), persist.rs, rank.rs, cli.rs
```

```rust skeleton
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::iter::Peekable;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DocId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posting { pub doc: DocId, pub positions: Vec<u32> }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocMeta { pub name: String, pub len: u32 }

pub struct Token<'a> { pub raw: &'a str, pub term: Cow<'a, str>, pub pos: u32 }

pub struct Tokens<'a> { src: &'a str, chars: Peekable<std::str::CharIndices<'a>>, next_pos: u32 }
impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;
    fn next(&mut self) -> Option<Token<'a>> { todo!() }
}

pub type Filter = Box<dyn for<'a> Fn(Cow<'a, str>) -> Option<Cow<'a, str>>>;
pub struct Analyzer { filters: Vec<Filter> }
impl Analyzer {
    pub fn standard() -> Self { todo!() }
    pub fn with_filter(mut self, f: impl for<'a> Fn(Cow<'a, str>) -> Option<Cow<'a, str>> + 'static) -> Self { todo!() }
    pub fn analyze<'a>(&'a self, text: &'a str) -> impl Iterator<Item = Token<'a>> { std::iter::empty() }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index { docs: Vec<DocMeta>, terms: BTreeMap<String, Vec<Posting>> }
impl Index {
    pub fn add_document(&mut self, a: &Analyzer, name: &str, text: &str) -> DocId { todo!() }
    pub fn postings(&self, term: &str) -> Option<&[Posting]> { todo!() }
    pub fn terms_with_prefix<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = (&'a str, &'a [Posting])> { std::iter::empty() }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Query {
    Term(String), Prefix(String), Phrase(Vec<(u32, String)>),
    And(Vec<Query>), Or(Vec<Query>), Not(Box<Query>),
}

pub struct And<A: Iterator<Item = DocId>, B: Iterator<Item = DocId>> { a: Peekable<A>, b: Peekable<B> }
impl<A: Iterator<Item = DocId>, B: Iterator<Item = DocId>> Iterator for And<A, B> {
    type Item = DocId;
    fn next(&mut self) -> Option<DocId> { todo!() }
}

#[derive(Debug, Clone, Copy)]
pub struct Hit { pub doc: DocId, pub score: f64 }

pub struct HashingWriter<W: Write> { inner: W, hash: u64 }
impl<W: Write> Write for HashingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> { todo!() }
    fn flush(&mut self) -> io::Result<()> { self.inner.flush() }
}
```

### Decisions you must make and justify in `DESIGN.md`

1. **Term dictionary: `BTreeMap<String, _>` vs `HashMap<String, _>`.** List the operations (point lookup, prefix scan, ordered iteration for persistence, deterministic bytes, insertion). Give complexity for each in both. Which two requirements force your choice? Would you build with a `HashMap` and convert once at the end? Measure.
2. **Posting representation.** `Vec<Posting>` with `Vec<u32>` positions (simple; one heap allocation per posting) vs flat `Vec<u32>` arena with offsets (fast, awkward). `size_of::<Posting>()` is 32 on a 64-bit target: where does it go? What would delta encoding save?
3. **Building a document's postings.** (a) For every token, `entry(term).or_default()` then inspect `last_mut()`; (b) first count per-term positions in a local map for the doc, then merge. Cost in lookups and allocations? Which one needs the `Cow` term to become an owned `String` less often?
4. **Evaluating the query tree.** Enum-of-iterators, `Box<dyn Iterator<Item = DocId> + 'a>`, or materialize `Vec<DocId>` at each node. Allocation vs dispatch vs code size. (The `'a` is the index borrow: say which lifetime that is.)
5. **Intersecting two sorted lists:** linear merge O(a+b) vs probing the shorter list into the longer by binary search/galloping O(a log b). When is each better? Implement the linear one; benchmark `rare AND common`.
6. **Phrase matching:** positions as sorted `Vec<u32>`; for each candidate document, how do you test "w1 at p, w2 at p+1, ..." without O(n^2)? (Merge-walk with offsets, or `binary_search` on the later words.)
7. **Top-k:** a heap of the best `k` seen so far must evict the *worst*. Which ordering must `Hit` have inside the heap, and why does `BinaryHeap<Hit>` need a wrapper (hint: Lab 1, and `Reverse`)?
8. **Untrusted lengths.** Choose and justify a strategy: cap by remaining bytes (`Take`), by a format constant, or never pre-allocate from a length (`Vec::new()` + push while reading). Which one keeps `Vec::with_capacity` useful for honest files?

### Compiler errors you WILL hit

| Code | You wrote | Why the compiler is right | Shape of the fix |
|---|---|---|---|
| **E0072** | `Not(Query)` | Infinite size without indirection. | `Box`, `Vec`, or an arena index (Lab 2). |
| **E0277** | `scores.sort()` on `f64` | `f64: !Ord`. | `total_cmp`, wrapper type (Lab 1). |
| **E0308** | Pushing two different closures into one `Vec` | Each closure is a unique anonymous type. | `Box<dyn Fn>`, or `fn` pointers (Lab 3). |
| **E0502** | `let p = self.terms.get(t)?; self.terms.insert(..)` | Shared borrow still alive when you need exclusive access. | `entry`, or finish using `p` first (Lab 4). |
| **E0499** | Two `entry(..)` results alive at once | `entry` takes `&mut self`; the returned `Entry` keeps it borrowed. | Sequence the calls; use the `&mut V` immediately. |
| **E0382** | Using a `Cow`/`String` term after moving it into the map's key | `into_owned()`/insert consumes it. | Read what you need (e.g., `len`) before the move; or insert a clone only where it is the *first* occurrence. |
| **E0277** | `?` in `read_from` turning `io::Error` into your enum with no `From` | `?` needs `From<io::Error> for IndexError`. | Add the impl, and decide where `UnexpectedEof` becomes `Truncated`. |
| **E0599** | `.write_all(..)` on `HashingWriter` | `Write` not imported (it is a trait method). | `use std::io::Write;` |
| **E0282/E0283** | `.sum()` / `.collect()` / `parse()` without a target type | Inference has nothing to decide the type. | Annotate the binding or use turbofish. |

### Hints (one at a time, after real effort)

<details><summary>Hint 1: tokenizer shape (nudge)</summary>

Same skeleton as a hand-written lexer: peek at the next char; if it is a separator, consume and loop; otherwise note its byte index as `start`, consume while alphanumeric, and the end is the byte index of the first non-alphanumeric char you peeked (or `src.len()`). Position increments by one per *word*, whether or not a later filter drops it.
</details>

<details><summary>Hint 2: appending to the right posting (concept pointer)</summary>

Within one document, tokens arrive in position order, so a term's *current document* is always the last posting of its list. Ask: if `postings.last_mut()` has `doc == id`, what do you push to? Otherwise what do you push to *postings*? Which of the two branches borrows the list mutably for longer?
</details>

<details><summary>Hint 3: the merge loop (shape of solution)</summary>

For `And`, loop: peek both heads; if either side is exhausted, you are done; compare the heads; equal means yield (and advance both); the smaller side advances. `Or` yields the smaller head, advancing that side (both when equal, to avoid duplicates). `Not` is a difference between "all ids" and the inner stream; what is "all ids" as an iterator that needs no allocation?
</details>

<details><summary>Hint 4: building the tree evaluator with `dyn`</summary>

`fn eval<'a>(&'a self, q: &'a Query) -> Box<dyn Iterator<Item = DocId> + 'a>`. `And(children)` is a *fold* of the children's boxed streams into one (look at `Iterator::reduce`; each step must coerce to the same boxed type, so you may need an explicit `as Box<dyn ...>` somewhere). What bound makes `And<Box<dyn Iterator>, Box<dyn Iterator>>` itself an `Iterator`? (Look at the `impl<I: Iterator + ?Sized> Iterator for Box<I>` in std.) Does `q` need the `'a` too? Try without and read the error.
</details>

<details><summary>Hint 5: phrase check without nested loops</summary>

For a document, take the position list of the first word; for each candidate `p` in it, every other word `w_i` must have `p + offset_i` in *its* sorted list. Because both lists are sorted and `p` only increases, a moving cursor per later word is O(total). What if you just use `binary_search`: complexity and simplicity trade?
</details>

<details><summary>Hint 6: top-k with a min-heap</summary>

Keep a `BinaryHeap<Reverse<Scored>>` where `Scored` implements `Ord` using `total_cmp` on the score and then *reverse* doc id for tie-breaking. If the heap has `k` entries and the new hit is better than `heap.peek()` (the *worst* kept), pop and push. At the end `into_sorted_vec()` and reverse as needed. Verify the tie order with a test that has equal scores.
</details>

<details><summary>Hint 7: a hardened reader</summary>

Write `fn read_u32(r: &mut impl Read) -> Result<u32, IndexError>`, `fn read_bytes(r: &mut impl Read, len: usize) -> ...`. For strings: read via `r.by_ref().take(len as u64).read_to_end(&mut buf)` and compare `buf.len()` to `len`: the buffer grows with what was *actually present*, not with what the header claims. Then `String::from_utf8(buf)` maps to `Corrupt`.
</details>

## Acceptance criteria

* `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` clean; doc tests for `Tokens`, `parse_query`, and `Index::search`.
* **Oracle test:** a brute-force evaluator (re-tokenizes every document into a `Vec<String>` and checks the boolean/phrase/prefix semantics directly) agrees with the index on 500+ LCG-generated (corpus, query) pairs; corpora drawn from a 20-word vocabulary so queries hit.
* **Exact scoring tests** against hand-computed values (tolerance 1e-9), including a phrase, a prefix with two expansions, and a `NOT` that contributes nothing. Every score is finite; ties are ordered by ascending `DocId`; `search(q, k)` equals the first `k` of `search(q, usize::MAX)`.
* **Parser tests:** every `QueryError` with correct byte offsets; precedence cases from R7; stopword-only query; nested parentheses 1000 deep either parse or return an error **without overflowing the stack** (decide, document, and test; this is where recursion depth is a design decision). Warning: a plain recursive-descent parser with `Result<Option<Query>, _>` frames overflowed the 2 MiB stack of a *debug-build test thread* somewhere between 400 and 700 levels in the reference spike, and dropping, evaluating or `Debug`-printing a 1000-deep `Box` tree recurses too. Add an explicit depth counter and return an error past a limit you choose.
* **Persistence:** `read_from(write_to(index)) == index` on 100 LCG indexes; two writes of the same index produce identical bytes; truncating a valid file at *every* length returns an `Err` (never panics); flipping every single bit of a valid file of a few hundred bytes returns an `Err` (checksum or validation); a header claiming `u32::MAX` terms in a 40-byte file returns `Err` quickly with no large allocation (assert with a counting allocator or a deadline); checksum test vector `abc` from R12.
* **Wrapper tests:** `HashingWriter` over a writer that accepts at most 3 bytes per call produces the same hash as hashing the whole buffer at once.
* **Performance** (release; record numbers in DESIGN.md): index 50 000 synthetic documents of 200 tokens, then run 1000 mixed queries; report build time, size on disk, load time with and without `BufReader` (the difference is the lesson), and median/p99 query latency. Show one measurement that backs your Decision 1 and one that backs Decision 5.
* `grep -rnE 'unwrap\(|expect\(|panic!' src/` prints nothing outside `// invariant:` lines; no `partial_cmp(..).unwrap()` anywhere.

## Reflection (write in DESIGN.md)

1. Why does `Vec<f64>::sort` not compile, and why is that a *feature*? What would a silent `NaN` do to a binary heap's invariants?
2. What would break if you changed `BTreeMap<String, Vec<Posting>>` to `HashMap<String, Vec<Posting>>`? Give at least three concrete requirements/tests that change behaviour or become harder, and one that gets faster.
3. What would break if positions were assigned *after* stopword removal? Show the exact phrase query that returns a wrong document.
4. How would you have written the query evaluator in your first language (probably returning lists, or generators/streams), and what extra thing did you have to *decide* in Rust (who owns the intermediate results; what is the type of an iterator tree; where `'a` comes from)?
5. `And<A, B>` is generic and `eval` returns `Box<dyn Iterator>`. What is the exact cost of the `dyn` in terms of a per-`next` indirect call, and could you have avoided boxing for a *fixed-shape* query like `a AND b`? Why not for `Query` in general?
6. Explain what `for<'a>` means in `Filter` in plain words, and what goes wrong with `Box<dyn Fn(Cow<str>) -> Option<Cow<str>>>` if the closure was bound to a variable first (Lab 3 B).
7. `HashingWriter::write` returns the inner writer's `n`. What would break if it returned `buf.len()`, and what does `write_all` do with a short write?
8. Which parts of a file's contents can you *not* validate (a plausible-but-wrong posting list with a valid checksum written by a buggy writer)? What would you add to the format to detect more?

## Stretch goals

1. **Delta + varint encoding** of doc ids and positions; measure file size and load time. Round-trip tests with LCG data. (Concept: bit manipulation and `u8` arithmetic.)
2. **Incremental updates and deletion.** `remove_document` with tombstones and a periodic compaction that rewrites posting lists. What invariants does this break? (Module 09: think of the index behind `Arc<RwLock<_>>` for concurrent readers.)
3. **Parallel indexing**: tokenize documents in `std::thread::scope` workers, then merge per-thread partial indexes. What must be `Send`? Where is the merge sequential? (Module 09 — concurrency.)
4. **BM25** scoring through `search_with`, and a test showing rank differences from TF-IDF on a short-vs-long document pair.
5. **Snippets**: store the original text (compressed? no — plain) and produce a highlighted excerpt around the first match, returning `Cow<str>` slices of the stored text.
6. **Generic analyzer**: make `Index<A: Analyze>` with a trait `Analyze { fn analyze<'a>(&'a self, text: &'a str) -> impl Iterator<Item = Token<'a>>; }` and compare static vs dynamic dispatch. (Module 06 — traits & generics.)

## Further reading

* The Rust Book: ch. 8 (collections), ch. 13 (closures, iterators), ch. 15.1 (`Box`, recursive types), the trait-objects section of the book's object-oriented chapter, ch. 9 (errors).
* std docs: `std::collections::{BTreeMap, BinaryHeap}`, `BTreeMap::range`, `std::collections::btree_map::Entry`, `f64::total_cmp`, `slice::sort_by`, `std::io::{Read, Write, BufReader, BufWriter}`, `Read::take`, `u32::to_le_bytes`, `std::iter::Peekable`, `std::borrow::Cow`.
* Rust Reference: "Closure types", "Trait objects", "Higher-ranked trait bounds" (`for<'a>`).
* *Introduction to Information Retrieval* (Manning, Raghavan, Schutze; free online), chapters 1 (boolean retrieval, merging postings), 2 (tokenization), 6 (TF-IDF); positional postings are in ch. 2.
* *Rust Atomics and Locks* (Bos), ch. 1, only if you pursue the concurrent stretch goals.
