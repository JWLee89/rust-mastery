# Project 08 — `mdlite`: a Markdown-subset to HTML converter built as a chain of iterators

You will build a streaming Markdown parser that yields *events* (start-of-heading, text, end-of-emphasis, ...) and a renderer that turns
those events into HTML with correct escaping. There is no tree: the parser is an `Iterator`, a small state machine that pulls lines
from another iterator and refills a queue of events. This is the shape of real-world Rust text tooling, and it is the best way to
learn how `Iterator`, `Peekable`, `char_indices`, `Cow<str>` and lifetimes cooperate to process text **without copying it**.
Your input string stays put; almost everything you emit is a borrowed slice of it.

**Difficulty:** ★★★ (3 of 5) **Estimated time:** 10–14 hours
**Prerequisites:** [Module 05 — Collections, iterators, closures](../modules/05-collections-iterators-closures/README.md) (primary),
[Module 04 — Errors, modules, testing](../modules/04-errors-modules-testing/README.md),
[Module 02 — Ownership & borrowing](../modules/02-ownership-borrowing/README.md),
[Module 03 — Structs, enums, patterns](../modules/03-structs-enums-patterns/README.md).

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| Implementing `Iterator` by hand | `LineIter`, `Parser`: both hold state between `next` calls | Why is `next(&mut self)`, not `next(self)`, and what does `Item` being a borrowed `&'a str` change? |
| `Peekable` and its borrow | One-line lookahead in the block parser and the inline scanner | Why does `peek()` need `&mut self`, and why can you not keep its result across `next()`? |
| `chars()` vs `char_indices()` vs bytes | Inline scanning must slice at exact byte offsets of multi-byte text | Which operations on `&str` can panic, and which of your loops make that impossible? |
| `Cow<'a, str>` | `escape_html`, backslash-escape handling: borrow when nothing changes | When is the `Owned` branch taken, and how would you *test* that a path is allocation-free? |
| Lifetimes on iterator items | `Event<'a>` borrows the source; `Parser<'a>` owns only indices and a queue | What would `Item = Event` (no lifetime) force you to do to every text slice? |
| Closures as parameters | Scanning helpers take predicates (`impl Fn(char) -> bool`) | Why is `impl Fn(char) -> bool` here better than `fn(char) -> bool` or `&dyn Fn`, and what does it cost? |
| `fmt::Write` and `write!` | Rendering to `String` or any sink with one code path | Why must a trait be *imported* to call its methods, and why is `write!` on a `String` returning a `Result`? |
| `impl Trait` in argument and return position | `push_html(out, events: impl Iterator<Item = Event<'a>>)` | What is the difference between `impl Trait` in argument position and a named generic parameter? |
| Adapter chains vs loops | Splitting lines, trimming markers, collecting items | When did a `for` loop with `peek` beat a `take_while` chain, and why? |
| Property-style testing without crates | LCG-generated hostile inputs | What *invariants* hold for every possible input, even garbage? |

## Ground rules

1. **No crates** (no `pulldown-cmark`, `regex`, `html-escape`, `rand`). std only.
2. **No `unwrap()`/`expect()`/indexing-by-range on `&str` in the library**, except where an adjacent `// invariant:` comment names the guarantee ("`i` came from `char_indices`"). Prefer `get(a..b)`; if you find yourself writing `.get(..)?` everywhere, ask why you do not already hold a valid slice.
3. **The parser must not allocate per character.** Borrow slices of the source. Every `String` you create must be justified by a comment that says *what changed* relative to the source.
4. **No `clone()` on `Event`s or `String`s** until you can explain the borrow-checker complaint it silences. (Cloning a `Tag<'a>` is cheap but suspicious: why are you holding it?)
5. **Output is always escaped.** Raw HTML in the input is *text*. There is no flag to turn this off. A document must never be able to produce `<script>` in the output.
6. **No global state, no `static mut`, no `lazy_static`-alikes.**

### Forbidden shortcuts (and why)

| Do not use | In | Because |
|---|---|---|
| `str::replace` chains for HTML escaping | `escape_html` | They allocate on every call even when nothing changes, and escaping `&` after `<` double-escapes. You are here to practice `Cow`. |
| `split('*')`, `find("**")`, `trim_matches` to parse emphasis | inline parser (M3) | Emphasis depends on *neighbors* (what precedes the opener, what follows). Scan with `char_indices().peekable()` and keep the previous char. |
| `str::lines()` to split source into lines | block parser (M1) | It discards byte offsets; you need contiguous slices spanning several lines. Write `LineIter` yourself first. (After M1 you may compare results against `lines()` in a test.) |
| `Vec<String>` per paragraph + `join("\n")` | block parser | That copies every paragraph. A paragraph is a *contiguous slice of the source* from the first line's start to the last line's end. |
| `.chars().nth(i)` in loops | everywhere | O(n) per call; quadratic scanner. Keep an iterator. |
| `format!` inside the render loop | renderer | Use `write!` into the output buffer; `format!` allocates an intermediate `String` each time. |
| `unsafe` / `from_utf8_unchecked` | everywhere | Not needed. |

## Concept labs (do these BEFORE the milestone that needs them)

Use `/tmp/mdlite-labs/`. Type from scratch. Predict first.

### Lab 1 — `peek` holds the iterator hostage (before M1)

```rust fail=E0499
fn main() {
    let mut it = "abc".chars().peekable();
    let p = it.peek();
    let n = it.next();
    println!("{p:?} {n:?}");
}
```

**Predict:** the code, and which two calls conflict. **Run it. Explain:** `peek` returns `Option<&char>` borrowed from `&mut it`.
**Fix it two ways:** copy the char out (`.copied()`), or use `next_if`. Then run this and predict the two lines of output before you do:

```rust
fn main() {
    let mut it = "a1b".chars().peekable();
    let p = it.peek().copied();
    let n = it.next();
    println!("{p:?} {n:?}");
    let digit = it.next_if(|c| c.is_ascii_digit());
    let again = it.next_if(|c| c.is_ascii_digit());
    println!("{digit:?} {again:?} {:?}", it.next());
}
```

What does `next_if` do to the iterator when the predicate fails? Which of your future scanners (digits? run of backticks?) is naturally a `while let Some(..) = it.next_if(..)` loop?

### Lab 2 — `Cow` borrows until it must not (before M2)

```rust
use std::borrow::Cow;

fn drop_cr(s: &str) -> Cow<'_, str> {
    if s.contains('\r') { Cow::Owned(s.replace('\r', "")) } else { Cow::Borrowed(s) }
}

fn main() {
    for s in ["plain", "a\r\nb"] {
        let c = drop_cr(s);
        let kind = match &c { Cow::Borrowed(_) => "borrowed", Cow::Owned(_) => "owned" };
        println!("{kind} {:?} ptr_eq_input={}", c, c.as_ptr() == s.as_ptr());
    }
}
```

**Predict** both lines, including the `ptr_eq_input` values. **Run it. Explain:** `Borrowed` points into the caller's memory (same address); `Owned` is a fresh allocation.
Experiment: change the return type to `String` and note what the *caller* now pays for plain input. Experiment 2: remove `'_` from `Cow<'_, str>`; does it still compile, and which elision rule applies? Why can this function never return a `Cow<'static, str>` for a non-static input?
(This is a *different* transformation than HTML escaping on purpose. You will design that one yourself.)

### Lab 3 — slicing is a promise about bytes (before M3)

```rust
fn main() {
    let s = String::from("héllo");
    println!("{}", &s[0..1]);
    println!("{:?}", s.get(0..2));
    println!("{:?}", s.get(0..3));
    let end = std::hint::black_box(2);
    println!("{}", &s[0..end]);
}
```

**Predict** what each line prints and where the program stops. **Run it** and read the panic message. **Explain:** `&s[a..b]` panics unless both ends are char boundaries;
`get` returns `None` instead. Then write a loop with `char_indices()` that collects every `(start, end)` byte range of each char of `"a é 😀"` (print `len_utf8` for each)
and slice with those: why can that never panic? That is the invariant your inline scanner leans on.

### Lab 4 — your own iterator, and returning one that borrows (before M1)

```rust fail=E0515
fn tokens() -> std::str::Split<'static, char> {
    let s = String::from("a b c");
    s.split(' ')
}

fn main() { println!("{}", tokens().count()); }
```

**Predict:** the code and the noun the compiler uses for what is being returned. **Run it.** **Fix it two ways:** take a `&str` parameter and tie the return lifetime to it
(`Split<'_, char>`), or return an owned iterator (collect into a `Vec<String>` and return `vec::IntoIter`). Write down the cost of each. Now type this from scratch and predict its output:

```rust
struct Countdown(u32);

impl Iterator for Countdown {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.0 == 0 { None } else { self.0 -= 1; Some(self.0 + 1) }
    }
}

fn main() {
    let mut c = Countdown(5);
    let firsts: Vec<_> = c.by_ref().take(2).collect();
    let rest: Vec<_> = c.collect();
    println!("{firsts:?} {rest:?}");
}
```

**Explain** what `by_ref` does and why the first `take(2)` does not consume the counter. The same trick lets a block parser hand "the rest of the lines" to a sub-parser.

### Lab 5 — a trait method must be in scope (before M4)

```rust fail=E0599
fn main() {
    let mut out = String::new();
    write!(out, "{}-{}", 1, 2).unwrap();
    println!("{out}");
}
```

**Predict:** the code and what the compiler suggests. **Fix it** by importing the right trait (name it: `fmt::Write`, not `io::Write`), then add `writeln!(out, "!")`.
**Explain:** `write!` expands to `out.write_fmt(format_args!(...))`; `write_fmt` is a *trait method*. Why does `String` implement `fmt::Write` but not `io::Write`, and what does that tell you about
which one your renderer should be generic over?

## Requirements

### Block syntax

**R1.** Input is split into lines at `\n` or `\r\n`. A line is *blank* if it has only spaces/tabs. A lone `\r` not followed by `\n` is an ordinary character. (`LineIter` yields each line's text without its terminator; `Line::end` is `start + text.len()`, so it excludes the `\n`/`\r\n`. Invalid UTF-8 never reaches the library: the CLI reports it as an I/O error.)
**R2.** ATX headings: 1–6 `#` followed by a space (or end of line); text is the rest of the line, with trailing `#`s and spaces removed (literally: `# C#` is `<h1>C</h1>`). Up to 3 leading spaces are allowed. `#hashtag` and `####### x` are paragraphs.
**R3.** Paragraph: consecutive non-blank lines that do not start another block. Lines are joined by a soft break (rendered as `\n`). Leading spaces/tabs of *every* line (including the first) are dropped, and trailing spaces/tabs at the end of the paragraph are dropped; a trailing `\` is literal. A line that starts a fence, heading, rule or list marker (R4–R6, including `2. x`) ends the paragraph; there are no setext headings, so `a\n---` is a paragraph then `<hr />`.
**R4.** Fenced code block: a line starting with three or more backticks (up to 3 leading spaces), optional info string. Content is verbatim (no indentation stripping) until a closing fence (up to 3 leading spaces, at least as many backticks as the opener, then only spaces/tabs), or end of input (unclosed fences run to EOF). Every content line renders followed by `\n`, even a last line with no terminator, and a CRLF terminator renders as `\n` (never `\r`). A fence with no content renders `<pre><code></code></pre>`. `Tag::CodeBlock` carries the whole trimmed info string; the renderer takes its first whitespace-separated word as `class="language-<word>"`.
**R5.** Lists: unordered (`-`, `*`, `+` followed by a space) and ordered (`1.`..`999999999.` followed by a space). "Kind" means unordered vs ordered (`-` then `*` stays one `<ul>`). Markers must start at column 0, after which any number of spaces precede the item text; the ordered list's `start` is the first number (`0.` gives `start="0"`). Items render without `<p>`. Indented (>= 2 spaces) non-blank lines continue the previous item (so `  - b` is continuation text, not a nested list; item text excludes the marker, continuation lines lose leading spaces, and the item's trailing spaces are dropped). A non-indented line that is not a list marker of the same kind (including plain text: there are no lazy continuations) ends the list. Blank lines between items are skipped and the list continues if the next non-blank line is a same-kind item; if anything else follows (including indented text) the list ends. A line that is a thematic break (`- - -`) is checked before list markers. Nested lists are a stretch goal.
**R6.** Thematic break: a line of three or more of the *same* character `-`, `*`, or `_` (alone; spaces anywhere, up to 3 leading) renders `<hr />`. (`---` is not a list: a list marker needs a following space.)

### Inline syntax (inside headings, paragraphs, list items)

**R7.** Code span: a run of N backticks opens; the next run of exactly N backticks closes. Content is literal (no inline parsing), `&<>"` escaped. An unmatched opener is literal text. Content may span a soft break and is the raw source slice (a CRLF inside it stays as is; document it).
**R8.** Emphasis `*x*` and `_x_`, strong `**x**` and `__x__`, nestable (`**a *b* c**`). `*` opens only if the next char is not whitespace and closes only if the previous char is not whitespace. `_` additionally requires a *non-alphanumeric* char (or boundary) on the outside: it opens only if the previous char is not alphanumeric, and closes only if the next char is not alphanumeric, so `snake_case_name` is plain text. Unmatched delimiters are literal. Emphasis may span a soft break. Content must be non-empty (`****` is literal). Runs of three or more delimiters (`***a***`) are deliberately unspecified: pick a behaviour, but keep it out of the golden table; it must still never panic and always produce balanced tags. All literal text between two non-text events, including literal delimiters and characters produced by backslash escapes, is emitted as **one** `Text` event (so `2 * 3 * 4` is one `Text`, `a\*b` is one `Text("a*b")`); it is `Borrowed` when it is a single source slice and `Owned` only when escapes forced a copy. `SoftBreak` always separates two `Text`s.
**R9.** Link `[text](url)`: text is parsed inline (links do not nest); url has no whitespace and no parentheses. The text ends at the first unescaped `]` that is not inside a code span, and `(` must follow it immediately; empty text or an empty url is malformed. A malformed link is literal text. `Tag::Link` carries the raw url slice (no unescaping) in both `Start` and `End`, so the renderer can decide per link whether to emit an anchor.
**R10.** Backslash escapes: `\` before any of the 14 characters listed below yields that character literally; otherwise (including before a space, a newline or end of text) the backslash is literal. The set is exactly: backslash, backtick, `*`, `_`, `[`, `]`, `(`, `)`, `#`, `>`, `-`, `+`, `.`, `!`. Escapes do not apply inside code spans.
**R11.** **Safe URLs.** If the url has a scheme (the part before the first `:`, if everything before it is `[A-Za-z0-9+.-]`), it must be one of `http`, `https`, `mailto` (case-insensitive). Relative urls (`/a`, `#x`, `../y`, `a/b`) are fine. Otherwise render only the link text, without an anchor. A url containing any ASCII control character (U+0000-U+001F, U+007F) is also rejected the same way, because browsers strip leading control characters before reading the scheme (`\x01javascript:alert(1)` would otherwise look relative).

### Output (golden)

**R12.** Every block ends with `\n`. Exact forms (left: input, right: output):

```text
# Hi *there*      ->  <h1>Hi <em>there</em></h1>
two\nlines         ->  <p>two\nlines</p>            (the soft break is the \n)
- a\n- b           ->  <ul>\n<li>a</li>\n<li>b</li>\n</ul>
3. x              ->  <ol start="3">\n<li>x</li>\n</ol>   (no start attribute when the number is 1)
---               ->  <hr />
```

A fenced block with info string `rust` and the single content line `let x = 1 < 2;` renders as
`<pre><code class="language-rust">let x = 1 &lt; 2;\n</code></pre>`. Without an info string the `class` attribute is omitted.

Attribute values are escaped (`&quot;`). `[a](/x?y=1&z=2)` renders `<a href="/x?y=1&amp;z=2">a</a>`.

### API and CLI

**R13.** `pub fn escape_html(s: &str) -> Cow<'_, str>` — returns `Borrowed` iff no escaping was needed. Escapes `& < > "` (and `'` as `&#39;`).
**R14.** `pub struct Parser<'a>: Iterator<Item = Event<'a>>`; `pub fn push_html<'a, W: fmt::Write>(out: &mut W, events: impl Iterator<Item = Event<'a>>) -> fmt::Result`; `pub fn to_html(src: &str) -> String`.
**R15.** `mdlite [FILE]` reads FILE or stdin and writes HTML to stdout; `mdlite --events [FILE]` prints one `{:?}` event per line (this doubles as your debugging tool). Exit 2 on I/O errors, with a message on stderr.

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `LineIter` (custom iterator yielding `(start, end, text)`), block classification | `LineIter` agrees with `str::lines()` on all test inputs (as slices) and reports correct byte offsets; block unit tests |
| M2 | `Parser` state machine emitting block-level events with raw inline text; `escape_html` with `Cow` | Headings, paragraphs, fences, lists, rules produce correct events; `escape_html` allocation test passes |
| M3 | Inline parser (code, emphasis, links, escapes) feeding the same queue | All inline requirements; unmatched delimiters stay literal; no panics on multi-byte input |
| M4 | `push_html`, `to_html`, CLI, safe URLs | Golden table passes; hostile-input tests pass |
| M5 | LCG property tests + allocation accounting + DESIGN.md | 10 000 random documents hold all invariants |

* **M1 Think first:** What does `LineIter` own and what does it borrow? What is its `Item`, and does the item's lifetime relate to `&mut self` or to the source? **Checkpoint:** why can a `Vec<Line<'a>>` collected from `LineIter` outlive the iterator itself?
* **M2 Think first:** Draw the state machine: what are its states (between blocks / inside fence / inside list), and where is each state stored, in an enum or implied by the queue and the `Peekable`? How do you emit *several* events per `next()` call? **Checkpoint:** which field makes `Parser` a state machine and what would you lose by storing the states as booleans?
* **M3 Think first:** For `**a *b* c**`, trace what a left-to-right scanner with one char of lookahead knows at each step. Where does it need to look *ahead beyond* the next char to decide whether an opener is real, and what are your options (backtrack, two-pass, stack of open delimiters)? **Checkpoint:** show the input where your approach is quadratic and say whether you accept it.
* **M4 Think first:** Is the renderer a `match` on events with a stack of open tags, or does each `End(Tag)` carry enough to print its closing tag? What does each choice make impossible? **Checkpoint:** why is `W: fmt::Write` better than `&mut String`, and when is it worse?
* **M5 Think first:** List five invariants true for *every* input (not just valid Markdown). **Checkpoint:** which invariant caught your first bug, and what was the minimal failing input?

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs      re-exports: Parser, Event, Tag, escape_html, push_html, to_html
src/lines.rs    LineIter (pub(crate))
src/block.rs    block classification helpers (pub(crate))
src/inline.rs   inline scanner (pub(crate))
src/html.rs     escape_html, push_html
src/main.rs     CLI
tests/          golden.rs, hostile.rs, props.rs (LCG)
```

```rust skeleton
use std::borrow::Cow;
use std::collections::VecDeque;
use std::fmt;
use std::iter::Peekable;

#[derive(Debug, Clone, PartialEq)]
pub enum Tag<'a> {
    Paragraph,
    Heading(u8),
    CodeBlock(&'a str),
    List { start: Option<u64> },
    Item,
    Emphasis,
    Strong,
    Link { href: &'a str },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event<'a> {
    Start(Tag<'a>),
    End(Tag<'a>),
    Text(Cow<'a, str>),
    Code(&'a str),
    SoftBreak,
    Rule,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Line<'a> { pub text: &'a str, pub start: usize, pub end: usize }

pub(crate) struct LineIter<'a> { src: &'a str, pos: usize }
impl<'a> Iterator for LineIter<'a> {
    type Item = Line<'a>;
    fn next(&mut self) -> Option<Line<'a>> { todo!() }
}

pub struct Parser<'a> {
    src: &'a str,
    lines: Peekable<LineIter<'a>>,
    pending: VecDeque<Event<'a>>,
}
impl<'a> Parser<'a> {
    pub fn new(src: &'a str) -> Self { todo!() }
    fn fill(&mut self) -> bool { todo!() }
}
impl<'a> Iterator for Parser<'a> {
    type Item = Event<'a>;
    fn next(&mut self) -> Option<Event<'a>> { todo!() }
}

pub(crate) fn parse_inline<'a>(text: &'a str, out: &mut VecDeque<Event<'a>>) { todo!() }
pub(crate) fn take_run<'a>(chars: &mut Peekable<std::str::CharIndices<'a>>, pred: impl Fn(char) -> bool) -> usize { todo!() }

pub fn escape_html(s: &str) -> Cow<'_, str> { todo!() }
pub fn push_html<'a, W: fmt::Write>(out: &mut W, events: impl Iterator<Item = Event<'a>>) -> fmt::Result { todo!() }
pub fn to_html(src: &str) -> String { todo!() }
```

### Decisions you must make and justify in `DESIGN.md`

1. **Events vs tree.** A tree (`enum Node { Heading(Vec<Node>), .. }`) is easy to build and print, but allocates a `Vec` per node and requires the whole document in memory.
   An event iterator is lazy and composes with adapters (`.filter`, `.map`) but makes *you* manage nesting. Which makes M3 harder? Which would make a table-of-contents generator a three-line adapter?
2. **Paragraph text as one contiguous slice vs `Vec<&str>` lines.** With a slice, the inline parser sees `\n` itself and emits `SoftBreak`; with a `Vec`, the parser sees no newlines but you must stitch events across lines (a `*` can open on line 1 and close on line 3). Which one makes emphasis across lines trivial?
3. **How the inline parser finds closers.** (a) Scan forward for a matching closer at every opener: simple, quadratic in the worst case (`*a *a *a ...`). (b) Maintain a stack of open delimiters and resolve at the end. (c) Two passes: classify delimiter runs, then pair. Choose and prove your worst case.
4. **`Peekable<CharIndices>` vs manual index into `as_bytes()`.** Bytes are fast and safe for ASCII markers (`*`, `` ` ``, `[`: all single-byte in UTF-8 and can never appear inside a multi-byte char), but you must slice only at those positions. Is it sound to treat the markers bytewise? State precisely why (UTF-8 continuation bytes are `10xxxxxx`).
5. **Where escaping happens.** Parser emits raw text; renderer escapes. Or parser escapes. Who must be responsible so that *no future renderer* can forget? (Hint: consider a renderer that emits terminal text.) Defend your choice.
6. **`Event::Code(&'a str)` vs `Text(Cow)`.** Why can inline code always be borrowed but a coalesced text run containing backslash escapes cannot? (What would you have to give up to make `Text` a plain `&'a str`? R8 forbids it.)
7. **`fn fill(&mut self) -> bool` vs making each block its own sub-iterator.** The latter needs `Box<dyn Iterator>` or an enum of states. Which compiles more easily, and why?

### Compiler errors you WILL hit

| Code | You wrote | Why the compiler is right | Shape of the fix |
|---|---|---|---|
| **E0499** | Holding `it.peek()`'s result across `it.next()` | `peek` borrows the iterator mutably for as long as the returned reference lives. | `copied()`, `next_if`, or match on `peek()` and end the borrow in the arm (Lab 1). |
| **E0515** | Returning an `Event` built from a `String` made inside `next` | The `String` dies at the end of the call; the event points into it. | Make the data live in the *source* (borrow a slice), or make the event own it (`Cow::Owned`). |
| **E0597** | Pushing `Event::Text(Cow::Borrowed(&local))` into `self.pending` | `local` is dropped at the end of the block; the queue outlives it. | Same two options. Ask which one the event's `'a` permits. |
| **E0599** | `write!(out, ..)` on `String` | `fmt::Write` not imported (Lab 5). | `use std::fmt::Write;` |
| **E0308** | `let t = if cond { owned_string } else { "lit" };` | Two arms, two types; Rust does not coerce between `String` and `&str`. | Use `Cow` (`.into()` on each arm), or convert one side. |
| **E0382** | Moving a `String` into `Cow::Owned(s)` then reading `s.len()` | Moved. | Read what you need first. |
| **E0499** (or **E0502**) | Holding the `&Line` from `self.lines.peek()`, then calling a helper `self.emit_heading(..)` that takes `&mut self` (`&self` gives E0502) | `peek` borrows the field `self.lines` mutably, and a whole-`self` method call needs all of `self`. (Touching a *different field* directly, such as `self.pending.push_back(..)`, is fine: the compiler tracks fields separately.) | Copy the `Line` out (it is `Copy`), release the borrow, then call the helper. |
| **E0106** | `fn take_run(it: &mut Peekable<CharIndices>) -> &str` | The signature has *two* elided input lifetimes (the `&mut` and the one hidden inside `CharIndices`), so elision cannot pick one for the output. | Name the lifetime on the iterator type and on the return. |

### Hints (one at a time, after real effort)

<details><summary>Hint 1: LineIter (nudge)</summary>

Keep one `pos`. To find the end of a line you need the index of the next `\n` in `src[pos..]`; to get the *text* you must drop a preceding `\r`. Which `str` method gives you the byte index and not an iterator?
Remember the final line may have no newline, and an empty trailing "line" must not be yielded.
</details>

<details><summary>Hint 2: the shape of Parser::next (concept pointer)</summary>

`next` is: "if the queue has an event, pop and return it; otherwise try to parse one more block into the queue; if no block remains, return `None`." Make the *refill* a separate method so `next` stays four lines.
Write down why `while self.pending.is_empty()` is a safer loop condition than `if`.
</details>

<details><summary>Hint 3: block classification order matters</summary>

Test in this order and say why: fence, heading, rule, list marker, blank, paragraph. Which two of them can both match `- - -`? Which line must **not** end a paragraph in the real spec but does in v1, and what is the simplest rule you chose?
</details>

<details><summary>Hint 4: inline scanner skeleton (shape of solution)</summary>

Hold `text`, a `Peekable<CharIndices>`, and `text_start: usize` marking the beginning of the current pending plain run. On a special char: first flush `text[text_start..i]` as a `Text(Borrowed)` event if non-empty, then handle the delimiter and set `text_start` to the byte after it.
The flush is where you can accidentally slice at a non-boundary if you computed `i` yourself rather than from `char_indices`.
</details>

<details><summary>Hint 5: emphasis closers (shape of solution)</summary>

A closing `*` for an opener at byte `o`: scan forward with the same iterator machinery over `&text[o+1..]` looking for a `*` whose *previous char* is not whitespace. If found, recurse on the span between them. If not, the opener is literal. Where do `**` and `*` conflict?
Resolve by checking for the doubled delimiter *first*.
</details>

<details><summary>Hint 6: escape_html with Cow (shape of solution)</summary>

Find the first byte needing an escape with a scan. If there is none, return `Cow::Borrowed(s)` and you are done. If there is one, allocate once with `String::with_capacity(s.len() + 8)`, push the clean prefix, then continue char by char.
</details>

<details><summary>Hint 7: an LCG for property tests</summary>

`state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407)` and take the **high** bits (`(state >> 33) as usize % n`). Why are the high bits better than the low bits for an LCG? Build documents by picking pieces from a table such as `["*", "**", "_", "`", "[", "](", ")", "\n", "\n\n", "# ", "- ", "1. ", "```", "<", "&", "\\", "é", "😀", "a", " "]`.
</details>

## Acceptance criteria

* `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` clean; `RUSTDOCFLAGS="-D warnings" cargo doc` clean; `escape_html` and `to_html` have doc tests.
* A golden table with at least 30 cases covering every requirement R2–R12, including: `snake_case_name`, `2 * 3 * 4`, `**a *b* c**`, `` ``a`b`` ``, unclosed fence, CRLF input, list continuation lines, `1. / 2. / 3.` and `3. / 4.`, empty input (empty output), only blank lines.
* Hostile inputs (each as a named test): `<script>alert(1)</script>` appears escaped in a paragraph, in a heading, in a link text, in a code span and in a fenced block; `[x](javascript:alert(1))`, `[x](JaVaScRiPt:alert(1))`, `[x](data:text/html;base64,AAAA)` render no anchor; `[x](http://a"onmouseover="y)` cannot break out of the attribute; `[x](\u{1}javascript:alert(1))` renders no anchor; an info string such as `` ```"><script> `` cannot break out of the `class` attribute.
* `escape_html("plain")` is `Cow::Borrowed` with the same pointer as the input; `escape_html("a<b")` is `Owned` and equals `"a&lt;b"`; a test unescapes output and recovers the original for 1000 LCG strings.
* Property tests (10 000 LCG documents, deterministic seed printed on failure): never panics; every `<` in the output starts a tag from the allowed set (`p h1..h6 em strong code pre ul ol li a hr`) and is matched by a `>`, with *no bare `>`, no unescaped `"` inside attribute values*; tags are balanced when checked with a stack; output ends with `\n` unless empty; parsing the same document twice gives identical events; `Parser` never yields `Text("")`.
* Multi-byte: documents containing `é`, `日本語`, `😀` right before, inside and right after every delimiter kind never panic.
* Allocation accounting (counting `#[global_allocator]`, an `AtomicUsize`, in its own `tests/alloc.rs` containing a single `#[test]`; in a shared test binary parallel tests would inflate the counter. Ground rule 6 applies to `src/`, not to this test harness): a 1 MiB document of plain paragraphs with no escapes makes O(number of blocks) allocations in `Parser` (the queue), not O(characters). `Event::Text` is `Cow::Borrowed` for it.
* `grep -rnE 'unwrap\(|expect\(' src/` prints nothing (or only `// invariant:`-commented lines).

## Reflection (write in DESIGN.md)

1. Why can `Parser<'a>` yield `Event<'a>` that outlive the parser itself? What in the signature of `Iterator::next` makes that possible, and what would a `LendingIterator` (item borrowed from `&mut self`) have done to it?
2. What would break if you changed `Event::Text(Cow<'a, str>)` to `Text(&'a str)`? Give the exact input that becomes unrepresentable.
3. What would break if `escape_html` returned `String`? Quantify with your allocation test.
4. How would you have written this converter in your first language (regexes over the whole document? a tree of node objects?), and what does the Rust version make you decide that the other one let you ignore (ownership of text slices; who frees what)?
5. Why is `Peekable::peek` `&mut self`? Think about what a lazy underlying iterator has to do to answer a peek.
6. Your `take_run` takes `impl Fn(char) -> bool`. What changes if it took `&mut impl FnMut(char) -> bool`, and when would that be necessary (give a realistic scanner that needs it)?
7. In which place did an iterator chain make the code *worse* than a `for`/`while let` loop, and what property of that code (state? early exit? lookahead?) made it so?
8. The renderer is generic over `fmt::Write`. Why can you not pass a `File` to it, and how would you adapt one without allocating a `String` of the whole output?

## Stretch goals

1. **Nested lists and block quotes.** Quotes require parsing *stripped* lines recursively; the stripped text is not a slice of the source. What happens to `Event<'a>`? (Preview: owned events, `Cow` all the way, or an arena: Module 07 — lifetimes.)
2. **Reference links** `[text][id]` with definitions anywhere in the document: requires two passes or deferred resolution. What does it do to the streaming design?
3. **Code-block highlighter hook.** `to_html_with(src, highlight: impl Fn(&str, &str) -> Option<String>)`, then store a `Box<dyn Fn(..)>` in a `Renderer` struct. (Module 06 — traits & generics: `dyn` vs generics.)
4. **Streaming to `io::Write`** through an adapter struct implementing `fmt::Write` that forwards to an `io::Write` and stashes the first `io::Error`. Why can't `fmt::Error` carry it?
5. **Table of contents** as a pure iterator adapter over events: `fn toc<'a>(events: impl Iterator<Item = Event<'a>>) -> impl Iterator<Item = (u8, String)>`. Then slugify with `Cow`.
6. **Fuzz by mutation.** Take each golden input, delete/duplicate/transpose one char (at every char boundary) and re-run the property suite. Report the bugs.

## Further reading

* The Rust Book: ch. 8.2 (strings and UTF-8), ch. 13.2 (iterators), ch. 13.1 (closures), ch. 10.3 (lifetimes), the state-pattern example in the book's object-oriented chapter (to contrast with your enum-based machine).
* std docs: `Iterator` (read every method name once), `std::iter::Peekable`, `str::char_indices`, `str::is_char_boundary`, `std::borrow::Cow`, `std::fmt::Write`.
* Rust by Example: "Iterator", "Closures".
* The CommonMark specification (spec.commonmark.org): the "Preliminaries" and "Leaf blocks" chapters for what you are deliberately *not* implementing, and why real Markdown is hard.
* *Crafting Interpreters* (Nystrom), ch. 4, for scanner design.
