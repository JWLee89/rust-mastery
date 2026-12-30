# Project 03 — `jsonlite`: a hand-written JSON parser, printer, and query tool

You will write a strict JSON parser from raw `&str` (no `serde`, no `split`-based shortcuts), a compact and pretty printer, a small
query language (`.users[0].name`, `length(.users)`), and a CLI around them, with errors that say *line and column*. Then
you will build a second, **zero-copy** parser whose values borrow string data directly from the input using `Cow<'a, str>`. JSON
is the ideal vehicle for the central tension in Rust text processing: UTF-8 bytes versus characters, borrowed slices versus owned
`String`s, and recursion versus an explicit stack.

**Difficulty:** ★★★. **Time:** 12-16 hours (v1 about 8, v2 and the iterative parser about 6).
**Prerequisites:** [Module 01](../modules/01-basics/README.md), [Module 02 — ownership and borrowing](../modules/02-ownership-borrowing/README.md),
[Module 03 — structs, enums, patterns](../modules/03-structs-enums-patterns/README.md). For v2 you need the first half of
[Module 07 — lifetimes](../modules/07-lifetimes/README.md); this project is allowed to *drag you into* that reading, which is the plan.

## What you will learn

| Rust concept | Where it bites in this project | The question you must be able to answer afterward |
|---|---|---|
| Recursive enums | `Value::Array(Vec<Value>)` versus `Query::Length(Box<Query>)` | Why does `Value` not need a `Box` but `Query` does? What is `size_of::<Value>()`? |
| `str` is UTF-8 | `char_indices`, byte offsets, slicing at non-boundaries | Why is `&s[0..2]` a *runtime panic* for `"héllo"`, and what is the type-level reason there is no `s[i]`? |
| `&str` slice versus `String` | Token text can borrow from the input; unescaped text must be owned | When is allocation unavoidable in a JSON string? |
| Lifetimes on structs and functions | `Parser<'a>`, `fn parse<'a>(&'a str) -> Value<'a>` | What does the `'a` on `Value<'a>` promise a caller, and what does it forbid? |
| `Cow<'a, str>` | Zero-copy strings that become owned only after an escape | What does `Cow::to_mut` do, and why is `Cow` an enum and not a trait object? |
| Error enums with context | `ParseError { kind, offset, line, column }` | Where is the line/column computed, and why not on every character? |
| `impl Display`, formatter flags | Compact versus `{:#}` pretty output | How does `f.alternate()` reach your impl, and what does recursion into children pass along? |
| Recursion versus explicit stack | Depth limit, stack overflow, `Drop` recursion | Why does deep input crash the *destructor* even when the parser is iterative? |
| Pattern matching on nested data | Path evaluation, `match (segment, value)` | How do you match on `&Value` without moving out of it (E0507)? |
| `Result`, `?`, `From` | Parser methods chain with `?`; CLI unifies errors | What type does `?` convert into, and where did you write that conversion? |

## Ground rules

1. **No crates**, no `unsafe` (`#![forbid(unsafe_code)]`), no `unwrap`/`expect`/`panic!`/indexing-by-integer-on-`&str` in `src/` outside `main.rs` and tests.
2. **Parse with `char_indices`/`peek` or byte inspection**; position is tracked as a **byte offset** into the original `&str`. Line/column are computed from the offset only when an error is built.
3. **The grammar is RFC 8259 JSON, strictly**: no trailing commas, no comments, no leading zeros, no `+1`, no `.5`, no `NaN`, no single quotes, no raw control characters in strings.
4. **No `clone()` in v2** (the borrowed parser) except in `Value::into_owned` tests. The test suite checks pointer identity for borrowed strings.
5. In v1, any `clone()` needs a comment `// clone: <what borrow was rejected and why>`.
6. `cargo clippy --all-targets -- -D warnings` clean at each milestone.

### Forbidden shortcuts (and why)

| Shortcut | Why it is off-limits |
|---|---|
| `str::parse::<f64>` on the *raw remaining input*, or on anything before you have validated it against the JSON number grammar | `"inf"`, `".5"`, `"5."` all parse as `f64` (Lab 5); your grammar must decide first, `parse` converts afterwards |
| `char::is_whitespace` for skipping blanks | JSON allows exactly space, `\t`, `\n`, `\r`; Rust's predicate accepts many more (U+00A0, U+2003...) |
| `.chars().nth(i)` / `.chars().collect::<Vec<char>>()` to get random access | Turns the parser into O(n^2) or doubles the memory; the lesson is *byte offsets plus slicing* |
| `split(',')`/`split(':')` style tokenizing | Breaks on strings containing the delimiter; JSON is not regular |
| `String::from_utf8_lossy` or `from_utf8_unchecked` to "fix" offsets | Input is already `&str`; if you need bytes use `str::as_bytes` and keep boundaries valid |
| `char::from_u32(x).unwrap()` for `\uXXXX` | Surrogates (D800-DFFF) are not `char`s; `from_u32` returns `None` and you must produce a specific error or combine the pair |
| An `enum Value` containing `Box<dyn Trait>` | The data model is the lesson |

## Concept labs (do these BEFORE the milestone that needs them)

### Lab 1 — recursive types and size (broken on purpose; before M1)

```rust
enum List { Cons(i32, List), Nil }
fn main() { let _l = List::Nil; }
```

**Predict:** the error code and what "infinite size" means for a `Cons` value.
**Run it.** `E0072` recursive type `List` has infinite size.
**Fix it two ways:** (a) `Cons(i32, Box<List>)`; (b) `Cons(i32, Vec<List>)` (a silly shape, but it compiles). Print `size_of::<List>()` for both.
**Explain:** a value must have a size known at compile time; a field that contains its own type makes the size a fixed-point equation with no solution. A `Box` or `Vec` stores a pointer to heap memory, so the *field* has a fixed size. Therefore: `Value::Array(Vec<Value>)` already has the indirection and needs no `Box`. Write down where in this project a recursive type has no collection in between.

### Lab 2 — bytes, chars, and a panic you chose (before M1)

```rust
fn main() {
    let s = "héllo";
    println!("{:?}", s.char_indices().collect::<Vec<_>>());
    println!("{} {}", s.len(), s.chars().count());
    println!("{:?}", s.get(0..2));
    println!("{}", &s[0..3]);
    println!("{}", &s[0..2]);
}
```

**Predict:** every line, and what the last line does.
**Run it.** `[(0, 'h'), (1, 'é'), (3, 'l'), (4, 'l'), (5, 'o')]`, `6 5`, `None`, `hé`, then a panic: `end byte index 2 is not a char boundary; it is inside 'é' (bytes 1..3 of string)`.
**Explain:** offsets are bytes; `char_indices` gives you the *start* of every char, so `i + c.len_utf8()` is always the next boundary. `get` returns `Option`; indexing panics. Your parser will take slices only at offsets that came from `char_indices` (or after ASCII bytes you matched), so it never needs to panic. For every `&src[a..b]` in your code, write the one-line reason `a` and `b` are boundaries.

### Lab 3 — which input does the output borrow from? (broken on purpose; before M5)

```rust
fn longer(a: &str, b: &str) -> &str {
    if a.len() >= b.len() { a } else { b }
}
fn main() { println!("{}", longer("ab", "c")); }
```

**Predict:** the error code and which sentence of the message names the problem.
**Run it.** `E0106` missing lifetime specifier ("this function's return type contains a borrowed value, but the signature does not say whether it is borrowed from `a` or `b`").
**Fix it two ways:** (a) `fn longer<'a>(a: &'a str, b: &'a str) -> &'a str`; (b) return an owned `String`. Then write a *third* signature where the result borrows only from `a`, and explain what the caller may now do with `b` after the call.
**Explain:** lifetimes are names for "this output is valid as long as that input is". In `fn parse<'a>(src: &'a str) -> Result<Value<'a>, ParseError>` the name connects the parsed tree to the source text, and the borrow checker enforces it at every call site.

### Lab 4 — `Cow`: borrowed until it must not be (before M5)

```rust
use std::borrow::Cow;
fn main() {
    let a = String::from_utf8_lossy(b"abc");
    println!("{}", matches!(a, Cow::Borrowed(_)));
    let b = String::from_utf8_lossy(&[b'a', 0xFF, b'b']);
    println!("{} {}", matches!(b, Cow::Owned(_)), b);
    let mut c: Cow<str> = Cow::Borrowed("hi");
    c.to_mut().push('!');
    println!("{} {}", c, matches!(c, Cow::Owned(_)));
}
```

**Predict:** the five values printed (note the replacement character in the second line).
**Run it.** `true`, `true a\u{FFFD}b`, `hi! true`.
**Explain:** `Cow<'a, str>` is `enum { Borrowed(&'a str), Owned(String) }` with `Deref<Target = str>`; `to_mut` clones into `Owned` on first write and is free afterwards. This is exactly the shape of "a JSON string without escapes is a slice of the input; one with `\n` needs a new buffer". Which of the two variants does `Cow<str>` need in your v2 `Value` for `"plain"` and for `"line\nbreak"`?

### Lab 5 — numbers: formatting and the parse trap (before M2)

```rust
fn main() {
    println!("{} {:?} {} {:?}", 1.0f64, 1.0f64, 0.1f64 + 0.2, 1e21f64);
    println!("{:?} {:?} {:?} {:?}", "inf".parse::<f64>(), ".5".parse::<f64>(), "5.".parse::<f64>(), "1_0".parse::<f64>().is_err());
    println!("[{:width$}{}]", "", "x", width = 4);
    println!("{} {}", -0.0f64, f64::NAN);
}
```

**Predict:** every value.
**Run it.** `1 1.0 0.30000000000000004 1e21`; `Ok(inf) Ok(0.5) Ok(5.0) true`; `[    x]`; `-0 NaN`.
**Explain:** `Display` for `f64` never uses an exponent and drops a trailing `.0` (check `{}` of `1e21`: it prints 22 digits), which is valid JSON for finite values; `Debug` keeps `.0` and switches to exponent form for very large or small magnitudes, so the two give different text for the same number. Pick one on purpose and test it. `parse::<f64>` is far more permissive than JSON, so it is a converter, not a validator. `{:width$}` with an empty string is how you emit indentation without allocating a string of spaces. And `NaN`/`inf` have no JSON spelling: decide what your printer does with them (Requirements R3).

## Requirements

**R1 — data model.** `Value` with `Null, Bool(bool), Number(f64), String(String), Array(Vec<Value>), Object(Vec<(String, Value)>)`. Objects keep **insertion order** and reject duplicate keys. Weigh `Vec<(String, Value)>` against `BTreeMap<String, Value>` and `HashMap`, and record your reasoning in `DESIGN.md`. Derive `Debug, Clone, PartialEq` (what does `PartialEq` mean for `f64` and why not `Eq`?).

**R2 — parser.** `parse(&str) -> Result<Value, ParseError>`; leading and trailing JSON whitespace allowed, anything else after the value is `TrailingCharacters`.
- Strings: escapes `\" \\ \/ \b \f \n \r \t \uXXXX`; surrogate pairs combine (`😀` is U+1F600); a lone surrogate (high without a following `\u` low, a high followed by a non-low `\u` escape, or a lone low) or an invalid hex digit is an error with the position *of the backslash that starts the `\u` escape* (for a failed pair, the backslash of the *high* surrogate); raw characters below U+0020 are errors.
- Numbers: `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?`, scanned by you, converted afterwards. `-0` is accepted and yields `-0.0`; `01`, `1.`, `.1`, `+1`, `1e`, `-` are errors. Overflow (`1e400` converts to infinity) is an error; underflow (`1e-400`) is accepted and yields `0.0`.
- Depth limit (default 128, configurable): the number of *nested open containers*; 128 nested `[` parse, the 129th `[` is `DepthExceeded` (reported at that bracket). It is **never a stack overflow**, so choose the limit check so a 1 000-deep or 100 000-deep input fails cleanly. Duplicate keys report `DuplicateKey` at the offset of the second key's opening quote; a raw control character is reported at that character.
- `ParseError { kind, offset, line, column }`: `offset` is a byte offset, `line` is 1-based, `column` is 1-based and counts **chars** (not bytes) since the last `\n`. `Display`: `expected ',' or ']', found '2' at line 1, column 10`.

**R3 — printer.** `impl fmt::Display for Value`: compact by default (`{"a":[1,2]}`), pretty with the alternate flag (`{:#}`: two-space indent, each array element and object member on its own line, `[]` and `{}` for empty containers). Strings escape `"`, `\`, and control characters (`\n`, `\t`, `\r`, `\b`, `\f`, otherwise `\u00XX`); non-ASCII is emitted verbatim. Numbers use `f64`'s `Display`; non-finite numbers print as `null` (documented). Property: `parse(&v.to_string()) == Ok(v)` for every `v` your generator makes (finite numbers only, no duplicate keys within an object, strings drawn from all of ASCII including control characters plus some non-ASCII). The pretty printer's fixed two-space indent comes from `{:#}`; `fmt --indent N` needs your own printing function taking an indent width, which `Display` can call.

**R4 — query language and evaluation.**

```text
query   := path | "length(" query ")" | "keys(" query ")"
path    := "." | segment+
segment := "." ident | "." string | "[" integer "]"      ident = [A-Za-z_][A-Za-z0-9_]*, string = "..." (JSON escapes)
```

`.` is the root; `.a.b[2]` indexes; `[-1]` is the last element; `length` works on arrays, objects (member count), and strings (in **chars**); `keys` works on objects. Evaluation returns `Result<Cow<'v, Value>, QueryError>` so plain paths **borrow** from the document and `length`/`keys` return owned results. `QueryError` carries the path prefix that failed: ``path .users[5]: index 5 out of range (array has 2 elements)``. The prefix is rendered as written (so `[-3]` on a 2-element array reports `index -3 out of range`). A missing key, a segment applied to the wrong type (`.a` on an array), or `length`/`keys` on an unsupported type are also `QueryError`s with a message of your design that names the prefix.

**R5 — CLI.**

```text
jsonlite parse [FILE]              validate; print "ok" or the error with a caret snippet; exit 1 on error
jsonlite fmt   [FILE] [--indent N] [--compact]
jsonlite get   QUERY [FILE]        FILE omitted or "-" means stdin
```

Errors go to stderr. The snippet gutter is two spaces, the line number, then ` | `; the caret line uses blanks of the same width in place of the number, and the caret sits under the error column.

```text
$ echo '{"users":[{"name":"Ada","langs":["en","fr"]},{"name":"Bo"}],"n":2}' > d.json
$ jsonlite get '.users[0].langs[1]' d.json
"fr"
$ jsonlite get 'length(.users)' d.json
2
$ jsonlite get 'keys(.users[0])' d.json
["name","langs"]
$ jsonlite get '.users[5]' d.json ; echo $?
error: path .users[5]: index 5 out of range (array has 2 elements)
1
$ printf '{"a": [1 2]}' | jsonlite parse
error: expected ',' or ']', found '2' at line 1, column 10
  1 | {"a": [1 2]}
    |          ^
$ jsonlite fmt d.json
{
  "users": [
    {
      "name": "Ada",
      "langs": [
        "en",
        "fr"
      ]
    },
    {
      "name": "Bo"
    }
  ],
  "n": 2
}
```

**R6 — borrowed parser (v2).** `borrowed::Value<'a>` with `String(Cow<'a, str>)` and object keys `Cow<'a, str>`; `borrowed::parse<'a>(&'a str) -> Result<Value<'a>, ParseError>`; `Value::into_owned(self) -> crate::Value`. A string with no escapes **must** be `Cow::Borrowed` and point into the input; with an escape it is `Cow::Owned`. Same grammar and same errors as v1 (run the same test corpus through both).

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | Cursor, whitespace, literals, `ParseError` with line/column | `null true false` parse; errors have correct positions on ASCII and on `"é"`-containing input |
| M2 | Numbers and strings (all escapes, surrogates) | Every case in R2 passes, including `-0`, `1e400` (overflow to inf is an error), and `"😀"` |
| M3 | Arrays and objects, depth limit, `Display` (compact + pretty) | Round-trip property; 1 000-deep input errors with `DepthExceeded` at the default |
| M4 | Query parser and evaluator with `Cow`; the CLI | The R5 session reproduces exactly |
| M5 | Borrowed parser `borrowed::Value<'a>` | Same corpus passes; pointer-identity test passes; `parse_borrowed` of a temporary fails to compile (record the error code) |
| M6 | Iterative parser (explicit stack), `DESIGN.md` | Same corpus passes; input nested 5 000 deep succeeds with `max_depth = 10_000`; explain the `Drop` finding |

**Think first / Checkpoint, per milestone.**

- **M1.** *Think first:* what is the parser's state (which fields, which borrow the input)? What type does `peek` return and does it need `&mut self`? How will you turn a byte offset into line and column *cheaply*, given errors are rare? *Checkpoint:* why do you slice the input with offsets rather than keeping a `Vec<char>`?
- **M2.** *Think first:* what is the exact moment a string needs an owned buffer? What does the scanner return for a number: a `&str` slice or an `f64`? Where does the conversion fail, and which `ErrorKind`? *Checkpoint:* how do you combine a surrogate pair into one `char`, and what is the error offset when the low surrogate is missing?
- **M3.** *Think first:* the type of the recursion: `fn value(&mut self) -> Result<Value, ParseError>`; where is `depth` incremented and decremented, and what ensures it is decremented on the error path? *Checkpoint:* where did `?` let you delete code, and what would the code look like with `match` everywhere?
- **M4.** *Think first:* the signature of `eval`: why `Cow<'v, Value>`, and what does `'v` tie together? What is `Query`'s shape and which variants need `Box`? *Checkpoint:* explain `eval(Length(Path(..)))` ownership: who allocates, who owns the returned `Number`?
- **M5.** *Think first:* write the lifetime of every field of `Parser<'a>` and of the returned `Value<'a>`. Which function in the parser creates `Cow::Owned`? *Checkpoint:* why can `Value<'a>` not outlive the `String` you read the file into, and what do you do in `main` to satisfy that?
- **M6.** *Think first:* what is one *frame* of the explicit stack, and what data lives in it (partial array, partial object plus pending key)? *Checkpoint:* why does `drop(deeply_nested_value)` overflow the stack even though no function of yours recursed?

## Implementation guidance

### Suggested layout (signatures only)

```rust
// src/value.rs
#[derive(Clone, Debug, PartialEq)]
pub enum Value { Null, Bool(bool), Number(f64), String(String), Array(Vec<Value>), Object(Vec<(String, Value)>) }
impl fmt::Display for Value { /* check f.alternate() */ }

// src/error.rs
pub enum ErrorKind { UnexpectedEof, Expected { expected: &'static str, found: Option<char> }, BadEscape(char), TrailingCharacters, DepthExceeded, DuplicateKey(String) /* ... */ }
pub struct ParseError { pub kind: ErrorKind, pub offset: usize, pub line: usize, pub column: usize }
impl fmt::Display for ParseError {}  impl std::error::Error for ParseError {}

// src/parser.rs
pub fn parse(src: &str) -> Result<Value, ParseError>;
struct Parser<'a> { src: &'a str, pos: usize, depth: usize, max_depth: usize }
impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char>;
    fn bump(&mut self) -> Option<char>;
    fn value(&mut self) -> Result<Value, ParseError>;
    fn raw_string(&mut self) -> Result<Cow<'a, str>, ParseError>;   // shared by v1 (into_owned) and v2
    fn error(&self, kind: ErrorKind) -> ParseError;                  // computes line/column here
}

// src/query.rs
pub enum Segment { Key(String), Index(i64) }
pub enum Query { Path(Vec<Segment>), Length(Box<Query>), Keys(Box<Query>) }
pub fn parse_query(s: &str) -> Result<Query, QueryError>;
pub fn eval<'v>(q: &Query, root: &'v Value) -> Result<Cow<'v, Value>, QueryError>;

// src/borrowed.rs
pub enum Value<'a> { /* ... String(Cow<'a, str>), Array(Vec<Value<'a>>), Object(Vec<(Cow<'a, str>, Value<'a>)>) */ }
pub fn parse<'a>(src: &'a str) -> Result<Value<'a>, ParseError>;
impl<'a> Value<'a> { pub fn into_owned(self) -> crate::Value; }
```

### Decisions to make and justify in DESIGN.md

1. **`peek` returning `Option<char>` versus `Option<&char>`/`Peekable`.** A `Peekable<CharIndices>` is convenient but `peek` takes `&mut self` and returns a reference tied to that borrow. A `pos: usize` into `&'a str` with `src[pos..].chars().next()` costs a decode per call but borrows nothing long-lived. Which gives simpler signatures, and which one do you need to slice token text out of the source later?
2. **One string scanner or two?** Fast path: scan to the closing quote; if you never saw `\`, return the slice (`Cow::Borrowed`). Slow path: allocate and decode. Can v1 and v2 share that function? What does v1 do with the `Cow` it gets back?
3. **Error position strategy.** Track line and column as you go (cost on every char, simple) or compute from `offset` on error by scanning `src[..offset]` (cost only on failure)? What does `column` mean for `"é"` and why must it count chars? (What about emoji with combining marks? Decide and write the limitation down.)
4. **Where does the depth counter live and how is it restored on early return?** A guard struct with `Drop` is the Rust way; a decrement after the call is the shortcut. When does the shortcut give the wrong answer?
5. **`Object` as `Vec<(String, Value)>` and duplicate detection.** Linear scan is O(n^2) for big objects. Is that acceptable? What would you reach for if not, and what changes about ordering?
6. **`eval` ownership.** Plain paths return `Cow::Borrowed(&'v Value)`; `length` returns `Cow::Owned(Value::Number(..))`. What trait must `Value` implement for `Cow<'v, Value>` to exist?

### Compiler errors you WILL hit

| Error | Why the compiler is right | Shape of the fix |
|---|---|---|
| `E0072` recursive type has infinite size | No indirection in a self-referential field | `Vec`, `Box`, or `Option<Box<_>>` where recursion happens without a collection |
| `E0499` cannot borrow `*self` as mutable more than once (`let c = self.it.peek(); self.bump();`) | `Peekable::peek` takes `&mut self` and its result borrows it; `bump` needs `&mut self` again while `c` lives | Copy the `char` out first (`.copied()`), or use `pos: usize` instead of an iterator |
| `E0106` missing lifetime specifier | A function or struct returns/holds a reference with several possible sources | Name the lifetime and connect it to the input it truly borrows from |
| `E0308` expected `String`, found `&str` (or `Cow` versus `&str`) | The two types are different; `String::from`/`.to_owned()`/`.into()` is an explicit allocation | Decide which side should change: usually the *field* type becomes `Cow<'a, str>` |
| `E0507` cannot move out of `*self` / of a reference | `match *self { Value::String(s) => s }` tries to move `s` out of a borrowed value | Match on `&self` (binding is `&String`), or take `self` by value if the function should consume |
| `E0515` cannot return value referencing local variable | Returning `&str` into a `String` you built inside the function | Return `Cow::Owned`/`String`, or take the buffer as a `&mut String` parameter |
| `E0597` / `E0716` borrowed value does not live long enough | `Value<'a>` borrows `src`; `src` was a temporary or dropped earlier in `main` | Bind the `String` to a `let` that outlives the value |
| `E0369` binary operation `==` cannot be applied to type `Value` | No `PartialEq` impl | `#[derive(PartialEq)]` (not `Eq`: `f64` is only `PartialEq`) |
| `E0509` cannot move out of type `Value`, which implements `Drop` | Types with a destructor cannot be destructured by move | Only when you implement iterative `Drop` (stretch): use `std::mem::take`/`replace` in the destructor and keep matching by reference elsewhere |
| `E0277` `Value` doesn't implement `std::fmt::Display` | `{}` needs the trait | Implement it; do not call `format!("{:?}")` as a substitute |

<details><summary>Hint 1: M1 line and column (nudge)</summary>

You do not need running counters. At error time you have `offset`. Everything before it is `&src[..offset]`: how many `'\n'` does it contain, and how many *chars* follow the last one? Two iterator adaptors answer both. Check your answer against input with `é` in the first line.
</details>

<details><summary>Hint 2: M2 strings (concept pointer)</summary>

Start the string at the byte after the opening quote and scan with `char_indices`. Keep `start`. On `"` with no backslash seen, the content is `&src[start..i]`. On the first `\`, copy what you have so far into a `String` (`push_str(&src[start..i])`) and switch to decoding mode, appending as you go. Test the *two* exits from this function with different inputs; they are the borrowed and owned cases of Lab 4.
</details>

<details><summary>Hint 3: M3 depth guard (concept pointer)</summary>

Incrementing `depth` on entry to `value` and decrementing on the way out is easy to get wrong on error paths. Two honest options: (a) pass `depth + 1` as a *parameter* to the recursive call (nothing to restore); (b) a small struct with `Drop`. Compare them, then notice that (a) is the one that makes the recursion itself the bookkeeping.
</details>

<details><summary>Hint 4: M5 lifetimes (shape of solution)</summary>

If `Parser<'a>` holds `src: &'a str`, a method can return a slice of it typed `&'a str`, *independent of the `&mut self` borrow* (slicing through a shared reference stored in a field does not need the outer borrow to stay alive). The catch is the signature: if you write `fn tok(&mut self) -> &str`, lifetime elision ties the result to `&mut self`, and the *second* call in a row fails with E0499 while the first result is still in use. Write `-> &'a str` explicitly and the error disappears. Try both and explain the difference in `DESIGN.md`.
</details>

<details><summary>Hint 5: M6 explicit stack (shape of solution)</summary>

One frame per open container: `enum Frame { Array(Vec<Value>), Object { members: Vec<(String, Value)>, key: Option<String> } }`. Loop: on a scalar, hand it to the top frame (or finish if the stack is empty); on `[`/`{`, push a frame; on `]`/`}`, pop the frame, turn it into a `Value`, and hand *that* to the new top. The grammar (comma, colon placement) becomes a small state variable instead of a call stack.
</details>

## Acceptance criteria

- `cargo test` passes; `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` are clean.
- A conformance corpus in `tests/corpus/` with at least 25 files named `y_*.json` (must parse) and 25 named `n_*.json` (must fail), including: empty input, `[1,]`, `{"a":1,}`, `01`, `"\x"`, `"\ud800"`, unescaped tab in a string, `[` x 200 (default depth), `{"a":1,"a":2}`, BOM at start (decide and document), lone `-`, `1e400` (an `n_` file), and valid inputs with `é`, an emoji, and `\u0000`. The same corpus runs against v1, v2 and the iterative parser.
- Position tests: error at a non-ASCII line reports the right char column; error on line 3 reports line 3.
- Round trip: for 1 000 randomly generated `Value`s (hand-written PRNG, depth-limited), `parse(&v.to_string()) == Ok(v)` and the same for `{:#}`.
- Pointer identity: for `r#"{"k":"plain"}"#`, the `Cow` for `"plain"` is `Borrowed` and `s.as_ptr()` lies within `src.as_ptr()..src.as_ptr() + src.len()`.
- `jsonlite parse` over a 20 MB generated file completes in well under 2 s in `--release` and its peak memory stays reasonable; `get` on it does not clone the tree (check by counting allocations with a counting `GlobalAlloc` in a separate test binary with exactly one `#[test]` (a global counter races with other tests running in parallel), which needs a small `unsafe impl` and so lives outside the `forbid(unsafe_code)` library crate, or explain why you could not). Generate the file as many small records in one array, not a few huge objects, since the duplicate-key scan is quadratic per object.
- No `unwrap`, `expect`, `as` casts of lengths, or `[..]` indexing on `&str` without a boundary justification in `src/`.
- `DESIGN.md` answers all Think-first questions and the Reflection.

## Reflection (write in DESIGN.md)

1. Why can `Value` hold itself through a `Vec` without `Box`, while `Query::Length(Query)` could not? What is the exact thing the compiler needs to know?
2. Explain in your own words why `"héllo"[0..2]` panics but `"héllo".get(0..2)` returns `None`, and why Rust has *no* `str[i]` returning a char.
3. `Value<'a>` versus `Value`: what does the `'a` forbid at the call site? Write a three-line `main` that fails to compile because of it, name the error code, and say what a `String` owning version would let you do instead.
4. What would break if `ParseError` stored `&'a str` snippets of the source instead of byte offsets? Think about returning errors up through functions and about `Box<dyn Error>`.
5. Where does your `column` count differ from what an editor shows for a line containing a tab or a combining accent? Why is "correct" ill-defined?
6. Why does dropping a 100 000-deep `Value` crash the process even if the parser was iterative? What are two ways out and what does each cost (hint: E0509)?
7. How would you write this parser in your first language (probably with garbage collection and indexable strings)? List two things Rust made you decide explicitly (ownership of text, what an index means) that the other language decided for you, and what bug each decision prevents.
8. What would break if `eval` returned `&'v Value` always, and how does `Cow` repair it without cloning the document?

## Stretch goals

1. **Iterative `Drop`** for `Value` using `mem::take` on children and a work list; meet E0509 and rewrite the places that destructure by value. Concept: `Drop` interacts with moves; destructors are code you can get wrong (preview of [Module 08](../modules/08-smart-pointers-interior-mutability/README.md)).
2. **Streaming tokenizer** `impl Iterator<Item = Result<Token<'a>, ParseError>>` and a `Value` builder on top. Concept: iterator state machines and lifetimes in `Item` (preview of [Module 05](../modules/05-collections-iterators-closures/README.md)).
3. **`FromStr for Value`, `TryFrom<&Value> for i64`/`&str`, and `From<i32>`/`From<&str>`/`From<Vec<T>>` conversions**, and an `Index<&str>`/`Index<usize>` impl returning a static `Null` for misses. Concept: trait-based API design (Module 06, [Module 14](../modules/14-idioms-api-design/README.md)).
4. **`Number` as an enum `{ Int(i64), Float(f64) }`** that preserves integers above 2^53; decide equality semantics. Concept: modelling data so invalid states are unrepresentable.
5. **A `jsonlite diff a.json b.json`** producing a recursive `Diff` enum (this one needs `Box`), printed as a path-indexed list of changes. Concept: structural recursion over two values at once.
6. **Interned keys**: share repeated object keys with `Rc<str>` and measure memory on a 20 MB array of records. Concept: `Rc` versus `Arc`, and why the tree stops being `Send` (preview of Modules 08-09).

## Further reading

- RFC 8259 (JSON), sections 2-9; json.org grammar diagrams. The "JSONTestSuite" naming convention (`y_`/`n_`/`i_`) is worth looking up for your corpus.
- The Rust Book: ch. 4 (ownership, string slices), ch. 8.2 (strings and UTF-8), ch. 9, ch. 10.3 (lifetimes), ch. 15.1 (`Box` and recursive types).
- std docs: `str::char_indices`, `str::get`, `char::len_utf8`, `std::borrow::Cow`, `std::fmt::Formatter::alternate`, `char::from_u32`, `std::mem::take`.
- Rust Reference: "Lifetime elision"; std docs for `Cow` (the module docs have worked examples).
- Crafting Interpreters (Nystrom), ch. 4 "Scanning" for the scanner/cursor vocabulary.
