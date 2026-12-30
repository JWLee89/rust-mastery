# Project 06 — `tomlite`: a TOML-subset parser that explains its own mistakes

You will build a parser for a practical subset of TOML (tables, strings, integers, booleans, arrays, comments) whose
failures are reported the way `rustc` reports them: a message, a `file:line:col` location, the offending source line, and a
caret underline. The parser is the vehicle; the real subject is **how Rust programs model failure** and how a crate is
split into modules with deliberate visibility. A parser with good diagnostics forces you to carry *positions* through every
layer, to design error types that callers can match on, and to decide, at each boundary, who owns the text.

**Difficulty:** ★★★ (3 of 5) **Estimated time:** 10–14 hours
**Prerequisites:** [Module 02 — Ownership & borrowing](../modules/02-ownership-borrowing/README.md),
[Module 03 — Structs, enums, patterns](../modules/03-structs-enums-patterns/README.md),
[Module 04 — Errors, modules, testing](../modules/04-errors-modules-testing/README.md) (primary).

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must answer afterward |
|---|---|---|
| Error enums + `std::error::Error` + `source()` | `LoadError` wraps an `io::Error` or a `ParseError`; a caller walks the chain | Why does `source()` return `Option<&(dyn Error + 'static)>` and not `Option<Box<dyn Error>>`? |
| `From` + `?` | Converting `io::Error` and `ParseError` into `LoadError` without `map_err` noise | What exactly does `?` desugar to, and which trait bound does the compiler check? |
| Enums with data + exhaustive `match` | `Value`, `TokenKind`, `ErrorKind` | What do you lose if `ErrorKind` is a `String` instead of an enum? |
| Lifetimes in structs | `Token<'src>` borrows slices of the input; `Cow<'src, str>` for strings | Why can the lexer hand out `&'src str` that outlives the lexer itself? |
| Byte offsets vs chars | Spans are byte ranges; the renderer needs char columns | Why is `&s[a..b]` allowed to panic, and where is the proof it can't in your code? |
| Module tree, `pub`, `pub(crate)`, re-exports | Lexer is internal; `parse`, `Document`, errors are public | What is the smallest public surface that still lets users do their job? |
| `FromStr` | `"a = 1".parse::<Document>()` | Why is `FromStr::Err` an associated type rather than a generic parameter? |
| `BTreeMap` and the entry API | Ordered tables; duplicate detection | When does `entry` avoid a second lookup, and when does it fight the borrow checker? |
| Unit, integration and doc tests | `tests/` only sees the public API; doc tests are compiled examples | Why can an integration test not call a `pub(crate)` function? |

## Ground rules

1. **No `unwrap()`, `expect()`, `panic!`, `unreachable!`, or slice indexing (`s[a..b]`, `v[i]`) in `src/` outside `#[cfg(test)]`.**
   Use `get`, `?`, pattern matching. Reason: a parser's input is hostile by definition; the type system should
   make "this cannot panic" visible. (`grep -rnE 'unwrap\(|expect\(|panic!' src/` must print nothing.)
2. **No crates.** No `thiserror`, `anyhow`, `nom`, `toml`, `regex`. Writing `Display` and `Error` by hand is the exercise.
3. **No `clone()` on the source text or on tokens** until you can write, in a comment, why the borrow checker rejects the borrow.
   (Cloning a `Value` you are inserting into a table twice is a smell too; find the ownership bug instead.)
4. **No `Box<dyn Error>` or `String` as the error type of any public function.** Callers must be able to `match` on what went wrong.
5. **No `Rc<RefCell<_>>`.** The document is a tree owned top-down; if you want shared ownership you have misdesigned.
6. Every public item has a doc comment; every public function that can fail documents `# Errors`.

### Forbidden shortcuts (and why)

| Do not use | In | Because |
|---|---|---|
| `str::lines()` | the lexer | It discards byte offsets and silently eats `\r`. You need to know *where* each line starts. |
| `str::split_once('=')`, `split('=')`, `trim()` to find keys | milestone 2 | They hide the scanning state machine, and `=` can legally appear inside strings and comments. Hand-roll with `char_indices` + `Peekable`. |
| `char::is_alphanumeric()` for bare keys | lexer | It accepts Unicode letters; the spec says ASCII `A-Za-z0-9_-`. Use `is_ascii_alphanumeric`. |
| `.parse::<i64>()` on a *guessed* substring | M2 | Scan the digits yourself first (sign, `_` separators with rules), then convert. Otherwise `+_1` slips through. |
| `String::from_utf8_lossy` / `as_bytes()[i]` | everywhere | You are practicing `char` vs byte reasoning, not avoiding it. |
| `#[derive(Debug)]` output as the user-facing message | errors | `Debug` is for programmers; implement `Display` with a real sentence. |

## Concept labs (do these BEFORE the milestone that needs them)

Create `/tmp/tomlite-labs/` (outside the repo). Type each snippet from scratch; do not paste.

### Lab 1 — `?` needs a `From` impl (before M3)

```rust fail=E0277
#[derive(Debug)]
enum MyErr { Empty }

fn parse(s: &str) -> Result<i64, MyErr> {
    if s.is_empty() { return Err(MyErr::Empty); }
    let n = s.parse::<i64>()?;
    Ok(n)
}

fn main() { println!("{:?}", parse("12")); }
```

**Predict:** which error code, and what does the message say `?` could not convert? Write it down.
**Run it.** **Explain:** `?` on a `Result<T, E1>` inside a function returning `Result<_, E2>` requires `E2: From<E1>`.
**Fix it two ways:** (a) `.map_err(...)` at the call site; (b) add a `Num(ParseIntError)` variant and `impl From<ParseIntError>`.
Run `parse("")` and `parse("x1")` and print both with `{:?}`. Which fix scales to 10 call sites? Which one lets
you attach *context* (for example, which key was being parsed)?

### Lab 2 — an error chain you can walk (before M5)

```rust
use std::error::Error;
use std::fmt;

#[derive(Debug)]
struct Outer { inner: std::num::ParseIntError }

impl fmt::Display for Outer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "bad config value") }
}
impl Error for Outer {
    fn source(&self) -> Option<&(dyn Error + 'static)> { Some(&self.inner) }
}

fn main() {
    let e = Outer { inner: "abc".parse::<i32>().unwrap_err() };
    let mut cur: Option<&dyn Error> = Some(&e);
    let mut depth = 0;
    while let Some(err) = cur {
        println!("{depth}: {err}");
        cur = err.source();
        depth += 1;
    }
}
```

**Predict:** how many lines, and what text on each? **Run it.** **Explain:** a *display* message should describe only
*this* layer; the cause lives in `source()`. If `Outer::fmt` also printed the inner message, what would the loop print?
Then delete `use std::error::Error;`, spell every remaining use as `std::error::Error` (the `impl`, the `dyn` in `source`'s return type), and call `e.source()`
directly on `e` (an `Outer`) in `main`: you get **E0599**. (The loop's `err.source()` on a `&dyn Error` still works; find out why that is allowed.) Why does a trait method need the trait *in scope* even though the type implements it?

### Lab 3 — privacy is checked per module (before M1)

```rust fail=E0603
mod lexer {
    fn helper() -> u8 { 7 }
    pub fn run() -> u8 { helper() }
}

fn main() {
    println!("{}", lexer::run());
    println!("{}", lexer::helper());
}
```

**Predict:** which line errors and what does the compiler offer? **Run it.** **Explain:** items are private to the module
where they are defined (and its children). **Fix it two ways:** `pub` versus `pub(crate)`. Now move `mod lexer` into a
*library* crate and `main` into `tests/x.rs`; which fix still compiles there, and why? That answer is the whole reason
your lexer will be `pub(crate)`.

### Lab 4 — bytes are not columns (before M1)

```rust
fn main() {
    let s = "k = \"héllo\"";
    let q = s.find('"').unwrap();
    println!("byte of first quote: {q}");
    for (i, c) in s.char_indices().filter(|(_, c)| *c == 'é' || *c == 'o') {
        println!("{i} {c} len_utf8={}", c.len_utf8());
    }
    println!("bytes={} chars={}", s.len(), s.chars().count());
    println!("{}", s.is_char_boundary(7));
    println!("{}", s.is_char_boundary(8));
}
```

**Predict** every line before running (draw the bytes on paper: `é` is two bytes). **Run it.** **Explain:** `char_indices`
yields *byte* offsets of each char start; slicing at a non-boundary panics. Decision for your notes: spans are byte
offsets (cheap to slice with), columns shown to the user are char counts. Where is the conversion done, and only once?

### Lab 5 — order is part of the type's contract (before M4)

```rust
use std::collections::{BTreeMap, HashMap};

fn main() {
    let words = ["pear", "apple", "fig", "banana"];
    let b: BTreeMap<_, _> = words.iter().map(|w| (*w, w.len())).collect();
    println!("{:?}", b);
    let h: HashMap<_, _> = words.iter().map(|w| (*w, w.len())).collect();
    let mut keys: Vec<_> = h.keys().collect();
    keys.sort();
    println!("{:?}", keys);
    println!("{:?}", b.first_key_value());
}
```

**Predict:** the exact order of line 1, and whether running the program twice can change the order of `h`'s iteration
(*without* the `sort`). **Explain:** `HashMap` uses a randomly seeded hasher; `BTreeMap` iterates in key order. Which
one makes golden-file tests of your serialized output trivial?

## Requirements

### Data model

**R1.** `pub enum Value { Str(String), Int(i64), Bool(bool), Array(Vec<Value>), Table(BTreeMap<String, Value>) }` with
`Debug, Clone, PartialEq`. `pub struct Document { root: BTreeMap<String, Value> }` (field private).

**R2.** `Document: FromStr<Err = ParseError>`, plus `pub fn parse(src: &str) -> Result<Document, ParseError>`.

**R3.** Lookup by dotted path: `doc.get("server.port") -> Option<&Value>`, and typed helpers
`get_str`, `get_int`, `get_bool` returning `Option<&str> / Option<i64> / Option<bool>`.
Path segments are bare keys only (no quoted segments in v1).

### Syntax to support

**R4.** Comments: `#` to end of line, anywhere a newline could start (including after a value). `#` inside a string is *not* a comment.
**R5.** Bare keys `[A-Za-z0-9_-]+`; basic-string keys `"like this"`. Dotted keys (`a.b = 1`) are **out of scope**; they must
produce the *unsupported* diagnostic (R9), not a generic one (the lexer needs a `Dot` token for `[a.b]` headers anyway; the skeleton's `TokenKind` is not exhaustive). The lexer is context-free: a bare word made only of digits and `_` (optionally signed) is an `Int` token, so an all-digit key such as `2024 = 1` or `[2024]` is outside v1; reject it with an ordinary expected-key error, and say so in `DESIGN.md`. A word shaped like `1979-05-27` or `07:32` is a *date* (unsupported); `1.5` is a *float*.
**R6.** Strings: `"..."` with escapes `\"`, `\\`, `\n`, `\t`, `\r`, `\uXXXX` (exactly 4 hex digits, must be a valid `char`). A raw newline inside a string is an `unterminated string` error (span: opening quote up to, not including, the newline).
**R7.** Integers: optional `+`/`-`, decimal digits, single `_` between digits (`1_000`). Overflow of `i64` is an error with the
span of the whole literal. Leading zeros other than `0` itself are an error. A misplaced underscore (`_1`, `1_`, `1__0`, `+_1`) is its own error kind (for example `BadInteger`), reported on the whole literal. `i64::MIN` (`-9223372036854775808`) must parse, so accumulate negatively or widen before checking.
**R8.** Booleans `true`/`false`; arrays `[1, 2, 3]` may span lines, allow comments between elements and a trailing comma, and may nest.
Mixed element types are allowed in v1 (stretch goal removes this). Nesting deeper than a limit you choose (64 is fine) is a `nesting too deep` error, not a stack overflow: `x = ` followed by 100 000 `[` is hostile input and must return `Err`.
**R9.** Tables: `[name]` and `[a.b.c]` headers. A header opens a table (creating intermediate tables). Unsupported
constructs must be *recognized* and rejected with a specific message: floats (`1.5`), dates, inline tables `{}`, array-of-tables `[[x]]`,
literal strings `'..'`, multi-line strings `"""`.

### Errors

**R10.** `ParseError { kind: ErrorKind, span: Span }` plus optional secondary labels. `ErrorKind` is an enum with at least:
unexpected character, unterminated string, bad escape, integer overflow, leading zero, expected-X-found-Y, duplicate key,
table redefinition, key/table type clash (`a = 1` then `[a]`), unsupported feature (with its name), nesting too deep. A malformed underscore needs its own kind too (R7). The kind payload carries the first-definition `Span` for duplicate/redefinition/clash errors; that payload is where the secondary label comes from.
**R11.** `Span { start: usize, end: usize }` — byte offsets, half-open, `start <= end <= src.len()`.
**R12.** `ParseError` implements `Display` (one sentence, no position) and `Error`. `LoadError` has variants
`Io { path: PathBuf, source: io::Error }` and `Parse { path: PathBuf, source: ParseError }`, implements `Error::source()`
returning the inner error, and `From` is **not** used for `Io` (why? see Think-first M5).
**R13.** The parser reports the **first** error only (multi-error recovery is a stretch goal).

### Rendering (golden-tested)

**R14.** `ParseError::render(&self, src: &str, file: &str) -> String` produces exactly this layout (gutter width = number
of digits of the largest line number printed; columns count `char`s, tabs count as one column; caret count = chars in the span, minimum 1,
clipped to the line; the source line is printed without its `\r`/`\n`; an empty source line prints as `N |` with no trailing space):

```text
error: duplicate key `port`
 --> app.toml:4:1
  |
4 | port = 9000
  | ^^^^ `port` is already defined
  |
 ::: app.toml:2:1
  |
2 | port = 8080
  | ---- first defined here
```

Rules: the primary label uses `^`, secondary labels `-`, secondary snippets are introduced by ` ::: file:line:col`. The
`  |` separator line appears only between snippets (after the primary caret line when a secondary snippet follows, and between the ` :::` header and its source line), never before `= help`. A
suggestion renders as a trailing `  = help: ...` line (indent = gutter width + 1 spaces); it needs the key text and the offending token's text, so either store a `help: Option<String>` in the kind or rebuild it in `render` from `src`. Errors at end-of-input have the empty span at `src.len()`; the caret sits one column past the last character of the last line (if the file ends in `\n`, that is column 1 of the final empty line). Only the label texts shown above are pinned; choose your own for other kinds.

### CLI

**R15.** `tomlite check FILE...` prints diagnostics to stderr, exit code `0` (all ok), `1` (a parse error), `2` (I/O or usage error).
`tomlite get FILE a.b.c` prints the value (strings unquoted, arrays as `[1, 2]`, strings inside arrays quoted; a table value is an exit-`1` error), exit `1` if the path is missing or the file has a parse error (diagnostic on stderr). With several files, `check` exits `2` if any file had an I/O error, else `1` if any had a parse error. `LoadError` does not carry the source text, so the CLI reads the file itself (`fs::read_to_string`), calls `parse`, and renders from that text; give the library a `Document::load(path) -> Result<Document, LoadError>` for the chain tests.
Example session:

```text
$ tomlite get app.toml server.port
8080
$ tomlite check app.toml bad.toml; echo $?
error: expected `=` after key
 --> bad.toml:3:6
  |
3 | name "x"
  |      ^^^ expected `=`, found a string
  = help: write `name = "x"`
1
```

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `Span`, `LineIndex`, and `render` for a hand-built error | Golden render tests pass for line 1, last line, multi-byte chars, CRLF files, empty file |
| M2 | Lexer: `Iterator<Item = Result<Token<'src>, ParseError>>` | Tokenizes every supported construct; every unsupported one yields its specific error; no allocation for strings without escapes |
| M3 | Parser for `key = value` and arrays into `Value` | Values round-trip in tests; ints/escapes edge cases covered |
| M4 | Tables, dotted headers, duplicates and clashes with secondary labels | Duplicate/redefinition tests render with a `-` label pointing at the first definition |
| M5 | `LoadError`, `FromStr`, public API trimming, CLI, docs | `cargo doc` clean, doc tests pass, integration tests in `tests/` use only the public API |

For each milestone, answer in `DESIGN.md` *before* coding ("Think first") and again out loud afterward ("Checkpoint"):

* **M1 Think first:** Which type owns the source text, and who may borrow it? Is `Span` `Copy`? What invariant does a `Span` carry, and where is it enforced? **Checkpoint:** why does `LineIndex::locate` take `src: &str` as a parameter instead of storing it?
* **M2 Think first:** What is the type of `Token::text`, and for how long is it valid? When must a string token allocate, and how will the type express "sometimes"? **Checkpoint:** what happens to the tokens if the caller drops the `String` that `src` borrowed from? Show the compile error.
* **M3 Think first:** Does the parser own the lexer, borrow it, or take `impl Iterator`? How do you express one token of lookahead without cloning tokens? **Checkpoint:** where in the parser do you allocate, and could any allocation be avoided?
* **M4 Think first:** Draw the `Document` after `[a.b]` then `[a.c]` then `x = 1`: what is the "current table" and how do you hold a `&mut` to a table nested three levels down? **Checkpoint:** which of your lines would stop compiling if you stored the "current table" as a field of the parser struct next to the root, and why?
* **M5 Think first:** Who should add the file name to an error: the parser, the loader, or the renderer? Why can a blanket `From<io::Error> for LoadError` not supply the `path` field (R12)? **Checkpoint:** show me `LoadError`'s `source()` chain printed by a loop like Lab 2 for a missing file and for a syntax error.

## Implementation guidance

### Suggested layout (signatures only; choose your own names where you can justify them)

```text
src/lib.rs      pub use of the public surface only
src/span.rs     Span, LineIndex
src/error.rs    ErrorKind, ParseError, LoadError, render
src/lexer.rs    pub(crate) Lexer, Token, TokenKind
src/parser.rs   pub(crate) Parser
src/value.rs    Value, Document
src/main.rs     CLI (uses only the library's public API)
tests/          golden_render.rs, parse_ok.rs, parse_err.rs, truncation.rs
```

```rust skeleton
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span { pub start: usize, pub end: usize }

pub struct LineIndex { starts: Vec<usize> }
impl LineIndex {
    pub fn new(src: &str) -> Self { todo!() }
    /// 1-based (line, column); column counted in chars.
    pub fn locate(&self, src: &str, byte: usize) -> (usize, usize) { todo!() }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String), Int(i64), Bool(bool), Array(Vec<Value>), Table(BTreeMap<String, Value>),
}

#[derive(Debug, PartialEq)]
pub enum ErrorKind {
    UnexpectedChar(char),
    UnterminatedString,
    DuplicateKey { key: String, first: Span },
    Unsupported(&'static str),
    // ...more variants are your job
}

#[derive(Debug, PartialEq)]
pub struct ParseError { pub kind: ErrorKind, pub span: Span }
impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { todo!() }
}
impl std::error::Error for ParseError {}
impl ParseError { pub fn render(&self, src: &str, file: &str) -> String { todo!() } }

#[derive(Debug)]
pub enum LoadError {
    Io { path: PathBuf, source: std::io::Error },
    Parse { path: PathBuf, source: ParseError },
}

pub struct Document { root: BTreeMap<String, Value> }
impl Document {
    pub fn get(&self, path: &str) -> Option<&Value> { todo!() }
    pub fn get_str(&self, path: &str) -> Option<&str> { todo!() }
}
impl FromStr for Document {
    type Err = ParseError;
    fn from_str(s: &str) -> Result<Self, ParseError> { todo!() }
}

pub(crate) enum TokenKind<'src> {
    BareKey(&'src str),
    Str(Cow<'src, str>),
    Int(i64),
    Equals, Newline, LBracket, RBracket, Comma, Eof,
}
pub(crate) struct Token<'src> { pub kind: TokenKind<'src>, pub span: Span }

pub(crate) struct Lexer<'src> {
    src: &'src str,
    chars: std::iter::Peekable<std::str::CharIndices<'src>>,
}
impl<'src> Iterator for Lexer<'src> {
    type Item = Result<Token<'src>, ParseError>;
    fn next(&mut self) -> Option<Self::Item> { todo!() }
}
```

### Decisions you must make and justify in `DESIGN.md`

1. **Spans as byte ranges vs `(line, col)` pairs.** Byte ranges are 16 bytes, trivially sliced, and composable (`Span::to`); line/col
   is what humans want but costs a lookup and is wrong under tabs/Unicode unless defined. *Choose, then explain which layer converts.*
2. **`LineIndex` as `Vec<usize>` of line starts + binary search (`partition_point`) vs rescanning the source per error.** Errors are rare,
   so rescanning is fine for one error, but golden-testing a thousand? *Decide on measurement or argument.*
3. **Does the lexer produce the whole `Vec<Token>` first, or lazily via `Iterator`?** The lazy version needs the parser to hold a lookahead
   slot; the eager one is simpler but allocates and cannot stop at the first error cheaply. Which makes the lifetime story easier?
4. **`Cow<'src, str>` vs always `String` for string tokens.** Think about what the "sometimes borrowed, sometimes owned" type
   buys you and what it costs in the parser (`into_owned`).
5. **`ErrorKind` payloads: owned `String` vs borrowed `&'src str`.** A borrowed payload makes `ParseError<'src>` and infects every
   signature, including `FromStr` (which cannot name `'src`: why not?). That constraint decides your answer.
6. **Navigating to the current table.** Keep a `Vec<String>` path and re-walk from the root for each key (simple, always valid), versus holding a
   `&mut BTreeMap` into the root (fast, but the parser struct may not store it next to the root: self-referential).

### Compiler errors you WILL hit

| Code | You wrote | Why the compiler is right | Shape of the fix |
|---|---|---|---|
| **E0106** | `struct Token { text: &str }` | A reference stored in a struct needs a name for "how long", because the struct can outlive any one function. | Add `<'src>` to the struct and to every `impl`/fn that mentions it. |
| **E0277** | `?` on `io::Error` in a fn returning `ParseError` | `?` calls `From::from`; no impl exists. | Add the variant + `From`, or `map_err` with context (Lab 1). |
| **E0277** | `println!("{}", err)` on a type with only `Debug` | `{}` requires `Display`. | Implement `Display` by hand. |
| **E0599** | `err.source()` without `use std::error::Error` | Trait methods exist only when the trait is in scope. | Import the trait (Lab 2). |
| **E0603 / E0433 / E0432** | Using `lexer::Lexer` from `main.rs`; forgetting `mod lexer;` in `lib.rs` | Privacy is per module; a file is not part of the crate until a `mod` declares it. | `pub(crate)`, `mod` declarations, `use crate::...` paths. |
| **E0502** | `let e = map.get(k); map.insert(..); use(e)` | `get` hands out a shared borrow that lives while `e` does; `insert` needs exclusive access. | Narrow the borrow (copy the `Span` out, which is `Copy`) or use `entry`. |
| **E0382** | Moving `value` into the map and then reading it for the error message | The move ended your access. | Build the error data *before* the move, or restructure so the move is the last use. |

### Hints (open one at a time, only after 20 minutes of honest effort)

<details><summary>Hint 1: the lexer main loop (nudge)</summary>

Ask: "what is the *state* when `next` is called?" It is "between tokens". Peek one char. A `match` on
`(index, char)` with guards sends you to a small helper per token class. Which helper needs to *consume more than it peeked*?
</details>

<details><summary>Hint 2: where do spans come from (concept pointer)</summary>

`CharIndices` gives you the start of each char. The *end* of a token is the start of the next char you did **not** consume, or `src.len()` at EOF.
Write a tiny helper `fn pos(&mut self) -> usize` that peeks and returns that value. Use it for every span; never compute `start + text.len()` by hand
(why does it break for escaped strings?).
</details>

<details><summary>Hint 3: borrowed vs owned string tokens (shape of solution)</summary>

Scan to the closing quote remembering a single boolean, "did I see a backslash?". If not, the token is `Cow::Borrowed(..)` of the slice `src.get(a..b)` where `a`,`b` are
the offsets *you* observed as char boundaries (ground rule 1 forbids `src[a..b]`; decide what the `None` arm of `get` means and why it cannot happen). If yes, build a `String` as you go and return `Cow::Owned`. The decision is made once, at the first backslash.
</details>

<details><summary>Hint 4: the "current table" without self-reference (shape of solution)</summary>

Keep `current: Vec<String>` in the parser. A private function `fn table_at<'a>(root: &'a mut BTreeMap<String, Value>, path: &[String]) -> Result<&'a mut BTreeMap<String, Value>, ErrorKind>`
walks down with a loop that **reassigns** a cursor variable each iteration. The lifetime `'a` ties the returned reference to `root`, not to `path`.
Note what the signature says about how long the borrow of `root` lasts, and why the parser struct itself is not borrowed during the walk.
</details>

<details><summary>Hint 5: duplicate detection with a secondary label (shape of solution)</summary>

You need the *span of the first definition*. A `BTreeMap<String, Value>` does not remember it. Keep a side table keyed by the full path to `Span`
(`BTreeMap<Vec<String>, Span>` or similar) owned by the parser, not by `Document`. Why should spans not live in the public `Value`?
</details>

<details><summary>Hint 6: truncation test (shape of solution)</summary>

For a known-good document `d`, loop `for end in 0..=d.len()`; if `d.is_char_boundary(end)`, call `parse(&d[..end])` and assert it returns
(Ok or Err, never a panic). It systematically probes every "input ended here" state, which hand-written cases rarely do.
</details>

## Acceptance criteria

* `cargo test` green, including: golden renders (single label, two labels, CRLF input, `é` before the caret, error at EOF, empty file); at least 12 `parse_err` cases (one per `ErrorKind`); at least 8 `parse_ok` cases including nested arrays with comments and trailing comma; `1_000`, `-0`, `+5`, `i64::MAX`, and `9223372036854775808` (overflow).
* `tests/truncation.rs` runs the truncation loop from Hint 6 on a 40+ line document containing multi-byte characters.
* Doc tests: `Document::get`, `parse`, and the crate-level example compile and pass (`cargo test --doc`).
* `cargo clippy --all-targets -- -D warnings` clean. `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` clean.
* `grep -rnE 'unwrap\(|expect\(|panic!|unreachable!' src/` prints nothing.
* `tests/` uses only `tomlite::...` public paths. A test or comment demonstrates that `Lexer` is **not** reachable from outside (a `compile_fail,E0603` doc test is a good tool; note that on stable rustdoc the error code is *not* checked, so a doc test claiming `E0599` also passes. Run it once without the `use` line to see it fail, or keep the real code in a comment).
* A plain-string document of 1 MiB parses without more than a handful of allocations per *table entry* (count with a counting `#[global_allocator]` wrapper in a test, or reason about it in DESIGN.md). The counter is process-global, so put this test alone in its own `tests/alloc.rs` file with a single `#[test]`, or parallel tests will pollute the count. A straightforward implementation measures about 4 allocations per `key = "value"` entry.
* `LoadError` chain test: for a missing file the chain is `[LoadError, io::Error]`; for bad syntax `[LoadError, ParseError]`.

## Reflection (write in DESIGN.md)

1. Why is the `Display` text of an error layer supposed to exclude its `source()`'s text? What would a user see if both printed it?
2. What would break if you changed `Token<'src>`'s `Cow<'src, str>` to `&'src str`? Which inputs become impossible to represent?
3. What would break if `Span` were not `Copy`? Point at a concrete line in your parser that would need a `clone()` or a restructure.
4. Explain, without using the word "because the compiler says so", why `FromStr::from_str(s: &str)` returns `Self::Err` that cannot borrow from `s`.
5. In your first language, how would you have attached the filename and line to an exception? What does the Rust version give a caller that exceptions don't (think: exhaustiveness, `?` visibility in signatures), and what does it cost?
6. Why is `pub(crate)` the right visibility for `Lexer` and the wrong visibility for `ParseError`?
7. Where did you decide between `BTreeMap::get` + `insert` and `entry`? Which one did the borrow checker force on you, and what does that say about when the "current table" borrow ends?
8. What is the difference between a `source()` chain and wrapping the inner error's message in a `String`? Name one tool that works with the first and not the second.

## Stretch goals

1. **Multi-error recovery.** Return `Vec<ParseError>`; resynchronize at the next newline. (Preview of *Module 06 — traits & generics*: make the sink a generic `impl FnMut(ParseError)`.)
2. **Floats and inline tables** with correct `i64`-vs-`f64` lexing (`1e3`, `inf`, `-0.0`); then discuss why `Value` can no longer derive `Eq`.
3. **Typed extraction.** Define `trait FromValue: Sized { fn from_value(v: &Value) -> Result<Self, ConvertError>; }` implemented for `i64`, `String`, `Vec<T: FromValue>`, `Option<T>`. (Module 06.)
4. **Zero-copy keys.** Make `Document<'src>` store `Cow<'src, str>` keys; observe how the lifetime spreads and what `FromStr` can no longer do. (Module 07 — lifetimes.)
5. **Serializer.** `impl fmt::Display for Document` printing canonical TOML; prove `parse(display(parse(x))) == parse(x)` with a hand-written LCG generator (no crates).
6. **`#[derive]`-like macro.** Write a `macro_rules!` that generates `struct Config` + `FromValue`. (Module 12 — macros.)

## Further reading

* The Rust Book: ch. 7 (packages, crates, modules), ch. 9 (error handling), ch. 10.3 (lifetimes in structs), ch. 11 (testing), ch. 14.2 (publishing: doc comments).
* Rust Reference: "Visibility and privacy"; "Lifetime elision".
* `std::error::Error`, `std::str::FromStr`, `std::borrow::Cow`, `std::str::CharIndices` in the standard library docs.
* Rust API Guidelines, "Error types are meaningful and well-behaved" (C-GOOD-ERR).
* TOML v1.0.0 specification at toml.io (read the grammar, then deliberately implement less of it).
* *Crafting Interpreters* (Nystrom), chapter 4 "Scanning": the structure of a hand-written lexer in any language.
