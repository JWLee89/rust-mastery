# Project 15 — `csvstream`: a zero-copy streaming CSV reader and the iterator that Rust's `Iterator` cannot be

You will build a streaming CSV reader (RFC 4180: quoting, embedded delimiters and newlines, `""` escapes) whose records *borrow from one reused line buffer*, so reading a gigabyte file performs no per-record allocation. The standard `Iterator` trait cannot express "each item borrows from the iterator and is invalid after the next call" (the lending iterator problem), so you will find out exactly why, design the API around that limit, and build typed column extraction on top with a trait that has its own lifetime parameter and a higher-ranked bound. The result is the most direct way to understand *why* signatures like `fn next_record(&mut self) -> Option<Record<'_>>` look the way they do.

* **Difficulty:** ★★★★☆
* **Estimated time:** 12–16 hours over 1–2 weeks
* **Prerequisites:** [Module 04 — errors, modules, testing](../modules/04-errors-modules-testing/README.md), [Module 05 — collections, iterators, closures](../modules/05-collections-iterators-closures/README.md), [Module 06 — traits and generics](../modules/06-traits-generics/README.md), [Module 07 — lifetimes](../modules/07-lifetimes/README.md) (primary). Recommended first: [Project 13 — lexkit](13-lexkit.md), where `Iterator` *can* yield borrows (of a source it does not own).

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| The lending iterator problem | `impl Iterator for Reader` yielding `&str` from `self.buf` is impossible | Which part of the `Iterator::next` signature makes it impossible, precisely? |
| Lifetimes tied to `&mut self` | `fn next_record(&mut self) -> Option<Record<'_>>` | Why does one live `Record` forbid the next call to `next_record`, and why is that exactly right? |
| Disjoint field borrows | `Record` borrows `self.buf` and `self.spans` at once | Why can two fields be borrowed together inside one method but not through two method calls? |
| `Cow<'a, str>` | A quoted field with `""` needs a new string; one without does not | When is conditional ownership better than always-`String` or always-`&str`? |
| Traits with a lifetime parameter | `trait FromField<'a>` so that `&'a str` and `Cow<'a, str>` can be targets | Why can `FromField` not simply return `Self` from `&str` without a lifetime? |
| Higher-ranked trait bounds (`for<'a>`) | `collect_column::<T>` demands `T: for<'a> FromField<'a>`; closures that take `Record<'_>` | In your own words, what does `for<'a>` quantify, and why does `Vec<&str>` fail it? |
| GATs (preview) | A `LendingIterator` trait with `type Item<'a>` | What does a generic associated type add that `type Item;` cannot express? |
| `BufRead::read_line` semantics | It *appends*; returns bytes read; `0` means EOF; keeps the newline | What goes wrong if you forget to `clear()` the buffer, or forget the `\r`? |
| Error types with vs. without lifetimes | `CsvError` (owned, line number) vs `FieldError<'a>` (borrows the field text) | When should an error borrow from the input, and who can then hold it? |
| UTF-8 and byte scanning | Scanning for ASCII `,` and `"` as bytes then slicing as `&str` | Why is slicing at the position of an ASCII byte always a valid `str` boundary? |

## Ground rules

1. **No crates** (no `csv`, `serde`, `memchr`, `bytecount`). std only.
2. **No per-record allocation in the hot path.** Reading a record must not create a `String` or `Vec` once buffers have warmed up. The only allocation allowed per record is the `Owned` branch of a `Cow` when a quoted field actually contains `""`.
3. **No `unsafe`.** No `str::from_utf8_unchecked`, no pointer arithmetic to fake a lending iterator.
4. **No `unwrap()`/`expect()` in `src/`.** Malformed input and I/O errors are `Err`. The reader must never panic on arbitrary bytes (invalid UTF-8 is an error with a line number, not a panic).
5. **No `.lines()`**, no `split(',')`, no `split_once`, no `trim_matches` to find fields. Scan bytes by hand with a small state machine. These shortcuts hide the quote state that makes RFC 4180 hard, and `.lines()` allocates a `String` per line, which is the thing you are avoiding.
6. **No `Vec<Vec<String>>` anywhere** except inside an explicit "owned" comparison API you build in M5 to measure what zero-copy bought you.
7. **Never make the code compile by `.to_string()`-ing a borrowed field into a struct that outlives the record,** except in the `Table` summarizer where you must own data (and you must say in a comment which values and why).

**Forbidden shortcuts:**

* Implementing `Iterator` for `Reader` by *cloning* each record into owned data "so it works with `for`". Build that only as the explicitly named baseline in M5.
* `Box::leak` / `mem::transmute` to extend a lifetime to `'static`. If the compiler says the lifetime is too short, the compiler is correct; change the design.
* Reading the whole file with `read_to_string` and calling it streaming. The input is any `BufRead`, possibly a pipe from stdin; memory use must be O(longest record), not O(file).

## Concept labs (do these BEFORE the milestone that needs them)

### Lab 1 — before M1: why `Iterator` cannot lend (deliberately broken)

```rust
struct Reader { buf: String, n: usize }
impl Iterator for Reader {
    type Item = &str;
    fn next(&mut self) -> Option<&str> { self.n += 1; Some(&self.buf[..]) }
}
fn main() {}
```

**Predict:** the compiler's complaint. (There is no `E` code; the message mentions "associated type `Iterator::Item` is declared without lifetime parameters".) Where would you write a lifetime for `Item`? Try: change `type Item = &'static str;` and `next` accordingly. **Predict** the new error (again no code: "lifetime may not live long enough"). **Explain** with the real signature:

```text
fn next(&mut self) -> Option<Self::Item>      // Self::Item cannot mention the lifetime of &mut self
```

`Item` is chosen once per *impl*, before any call to `next` exists, so it cannot name the lifetime of a particular call's `&mut self`. And `collect()` would need *all* items alive at once, which would require several simultaneous `&mut self` borrows. Write down which of those two reasons is "the" reason (hint: both, but only the first is about the trait *signature*).

### Lab 2 — before M1: `read_line` appends

```rust
use std::io::{BufRead, Cursor};
fn main() {
    let mut r = Cursor::new("a,b\nc,d\n");
    let mut buf = String::new();
    let n1 = r.read_line(&mut buf).unwrap();
    let n2 = r.read_line(&mut buf).unwrap();
    let n3 = r.read_line(&mut buf).unwrap();
    println!("{n1} {n2} {n3} {:?}", buf);
}
```

**Predict** the three numbers and the final buffer. **Run it.** Expected: `4 4 0 "a,b\nc,d\n"`.
**Explain:** `read_line` *appends* including the trailing `\n` and returns the number of bytes read; `0` means EOF. That append behaviour is a feature for you: a quoted field that contains a newline requires you to keep appending lines to the same buffer until the quote closes. But it also means: when do you call `buf.clear()`, and why must the previous record be dead by then? (Do not answer "because the borrow checker says so": say *what would be dangling*.)

### Lab 3 — before M3: `Cow` as conditional ownership

```rust
use std::borrow::Cow;
fn unq(s: &str) -> Cow<'_, str> {
    if s.contains("\"\"") { Cow::Owned(s.replace("\"\"", "\"")) } else { Cow::Borrowed(s) }
}
fn main() {
    let a = unq("plain"); let b = unq("say \"\"hi\"\"");
    println!("{} {}", matches!(a, Cow::Borrowed(_)), matches!(b, Cow::Owned(_)));
    println!("{b}");
}
```

**Predict** the output (`true true` then `say "hi"`). Then answer: what is `size_of::<Cow<'_, str>>()`? (Print it: it is 24, the same as `String`. A `Cow` has a discriminant *and* two possible payloads, so where did the discriminant go? Think about niches in `String`'s capacity field.) Predict what `a.into_owned()` costs for each variant. Write `unq`'s signature with an explicit lifetime and say which elision rule gave it the one above.
**Explain:** `Cow<'a, str>` is "a `&'a str`, or an owned `String`, decided at runtime", and derefs to `&str` either way.

### Lab 4 — before M4: higher-ranked bounds (deliberately broken)

```rust
fn call<'x, F: Fn(&'x str) -> &'x str>(f: F) -> usize {
    let s = String::from("local");
    f(&s).len()
}
fn main() { println!("{}", call(|s| s)); }
```

**Predict:** the code (`E0597`) and *why the compiler is right*: `'x` is chosen by the **caller** of `call` and must outlive the function body, but `s` is a local. **Fix it** by moving the quantifier: `F: for<'x> Fn(&'x str) -> &'x str`. Expected output after the fix: `5`.
Second experiment (this is the heart of M4):

```rust
trait From1<'a>: Sized { fn conv(s: &'a str) -> Option<Self>; }
impl<'a> From1<'a> for &'a str { fn conv(s: &'a str) -> Option<Self> { Some(s) } }
impl<'a> From1<'a> for i64 { fn conv(s: &'a str) -> Option<Self> { s.parse().ok() } }
fn all<T: for<'a> From1<'a>>(rows: &[String]) -> Vec<T> { rows.iter().filter_map(|r| T::conv(r)).collect() }
fn main() {
    let v: Vec<i64> = all(&["1".to_string()]);
    println!("{:?}", v);
    let w: Vec<&str> = all(&["1".to_string()]);
}
```

**Predict** which `main` line fails and the message ("implementation of `From1` is not general enough", again no code). **Explain:** `T: for<'a> From1<'a>` says "T can be built from a `&str` of *any* lifetime". `i64` can. `&'a str` can only be built from a `&'a str` of that *particular* `'a`, so `&str` cannot satisfy it, which is exactly right, because the `&str` would have to outlive the borrow inside `all`.

### Lab 5 — before M2: a lending iterator via GATs, and its limit

```rust
trait Lending { type Item<'a> where Self: 'a; fn next<'a>(&'a mut self) -> Option<Self::Item<'a>>; }
struct Win<'d> { data: &'d mut [i32], pos: usize }
impl<'d> Lending for Win<'d> {
    type Item<'a> = &'a mut [i32] where Self: 'a;
    fn next<'a>(&'a mut self) -> Option<&'a mut [i32]> {
        let w = self.data.get_mut(self.pos..self.pos + 2)?;
        self.pos += 1;
        Some(w)
    }
}
fn main() {
    let mut v = [1, 2, 3, 4];
    let mut w = Win { data: &mut v, pos: 0 };
    while let Some(s) = w.next() { s[1] += s[0]; }
    println!("{:?}", v);
}
```

**Predict** the final array (`[1, 3, 6, 10]`: overlapping windows each add the previous element, running sums). **Run it.** Then replace the `while` loop with `let a = w.next(); let b = w.next(); println!("{:?} {:?}", a, b);` and **predict** the error (`E0499`). **Explain:** the GAT `Item<'a>` lets the *item type* mention the lifetime of each `next` call, which is precisely what `Iterator::Item` cannot. The `E0499` is the limit you *want*: two live items would alias the same mutable buffer. This is why `for` loops do not work on lending iterators and why your API will use `while let Some(rec) = reader.next_record()?`.

## Requirements

**R1. Dialect.** `Dialect { delimiter: u8 (ASCII, default b','), quote: u8 (default b'"'), strict: bool, skip_blank_lines: bool }`. `Reader::new(input: R) -> Reader<R>` (default dialect, cannot fail) and `Reader::with_dialect(input, d) -> Result<Reader<R>, CsvError>` for `R: BufRead`. `with_dialect` rejects, with an error (e.g. `ErrorKind::BadDialect`, line 0), a non-ASCII delimiter or quote, a delimiter equal to the quote, and either being `\n` or `\r` (why must they be ASCII for your byte scanning? see "UTF-8 and byte scanning").

**R2. RFC 4180 parsing.**
* Records end at `\n` or `\r\n` outside quotes; a final record may lack a terminator.
* A field is *quoted* iff its first byte is the quote. A quoted field may contain delimiters, `\r`, `\n`, and doubled quotes `""` meaning one `"`.
* After the closing quote the next byte must be the delimiter or the record end; otherwise `CsvError { kind: TextAfterQuote }`. In `strict` mode a quote inside an unquoted field is `QuoteInUnquoted`; in lenient mode it is literal text.
* A quote that never closes before EOF is `UnterminatedQuote`, reported with the physical line number where the unterminated field *started* (a record can span several lines, so in `"a\nb","c\nd` that is line 2, not the record's first line; track a per-field start line). `TextAfterQuote` and `QuoteInUnquoted` report the physical line on which the offending byte sits.
* Empty input yields no records. A blank line yields no record if `skip_blank_lines`, else one record with a single empty field.
* Invalid UTF-8 is `CsvError { kind: InvalidUtf8 }` with the physical line number (decide how you detect it when `read_line` already fails with `InvalidData`).

**R3. Core API (zero-copy).**

```rust
impl<R: BufRead> Reader<R> {
    pub fn next_record(&mut self) -> Result<Option<Record<'_>>, CsvError>;
    pub fn line(&self) -> u64;               // 1-based physical line of the start of the last record; NOT callable while a Record is alive (E0502), so use Record::line below inside loops
    pub fn for_each_record<E>(&mut self, f: impl FnMut(Record<'_>) -> Result<(), E>) -> Result<(), ForEachError<E>>;   // enum ForEachError<E> { Csv(CsvError), Callback(E) }
}
impl<'a> Record<'a> {
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;             // required by clippy::len_without_is_empty under -D warnings
    pub fn line(&self) -> u64;                  // physical start line of this record
    pub fn get(&self, i: usize) -> Option<Field<'a>>;
    pub fn iter(&self) -> impl Iterator<Item = Field<'a>> + '_;
    pub fn get_as<T: FromField<'a>>(&self, i: usize) -> Result<T, FieldError<'a>>;   // i >= len(): Err with an empty `field` and expected = "column" (decide and document)
}
impl<'a> Field<'a> {
    pub fn raw(&self) -> &'a str;               // exactly as in the file, quotes included
    pub fn text(&self) -> Cow<'a, str>;         // unquoted and unescaped
    pub fn is_quoted(&self) -> bool;
}
```

`Record<'a>` owns no heap data (it holds two borrows: the text and the field spans). Document in a doc-comment what *invalidates* a `Record` and show it as a `compile_fail` doc-test (call `next_record` while holding one: `E0499`).

**R4. Typed extraction.**

```rust
pub trait FromField<'a>: Sized { fn from_field(f: Field<'a>) -> Result<Self, FieldError<'a>>; }
```
Implement for `&'a str` (only if the field is unquoted-without-escapes: otherwise `Err`; why?), `Cow<'a, str>`, `String`, `bool` (`true/false/1/0/yes/no` case-insensitively), `i32`, `i64`, `u64`, `f64`, and `Option<T: FromField<'a>>` (empty field => `None`). Add `pub fn collect_column<R: BufRead, T: for<'a> FromField<'a>>(r: &mut Reader<R>, col: usize, skip_header: bool) -> Result<Vec<T>, CsvError>`; a `Vec<&str>` result must be a *compile error*, and you must be able to explain the message. A `FieldError<'a>` cannot escape this function (it borrows the record), so convert it into an owned `CsvError` (add an `ErrorKind` variant such as `Field { expected: &'static str, text: String }`, owning a copy of the offending text) carrying the record's line number (use `Record::line`, since `Reader::line` is unavailable while the record is alive).

**R5. `Table` summarizer.** `summarize<R: BufRead>(r: &mut Reader<R>, header: bool) -> Result<Table, CsvError>` produces a `Table { columns: Vec<ColumnSummary> }`, where `ColumnSummary { name: String, kind: Kind (Int | Float | Bool | Text | Empty), rows: u64, empty: u64, min/max (numeric), mean (numeric), shortest/longest (Text), distinct: Option<usize> (capped at 1000, then `None`) }`. Type inference: a column is `Int` if every non-empty field parses as `i64`, else `Float` if all parse as `f64`, else `Bool`, else `Text`. This must stream: memory O(columns + distinct cap). With `header == false` name columns `col0`, `col1`, ... Note that `"nan"`, `"inf"` and `"infinity"` parse as `f64`, so decide (and document) whether a text column containing them becomes `Float`. Ragged rows (record length != header length) are counted in `Table::ragged_rows` and processed as far as they go.

**R6. CLI `csvstream`.**

```text
$ csvstream summarize data.csv
col  kind   rows  empty  min    max     mean   distinct
id   Int    1000  0      1      1000    500.5  1000
city Text   1000  12     -      -       -      37
$ csvstream cut -f 1,3 < data.csv        # re-quotes output fields as needed
$ csvstream count data.csv               # number of records, streaming
```

Reading from a file path or from stdin (`-` or no path). Errors print `file:line: message` and exit non-zero. `cut` must re-quote fields containing delimiter/quote/newline, with a `Display` adapter (e.g. `struct Quoted<'a>(&'a str)`).

## Milestones

| # | What | Done when | Think first (DESIGN.md) | Checkpoint question |
|---|---|---|---|---|
| M1 | `Reader` skeleton: line-buffer reuse with `read_line`, multi-line quoted records (R2 minus validation), `next_record` returning a `Record` that exposes the raw record text | Unit tests with quoted newlines; the buffer's capacity does not grow after warm-up | Which struct fields do you need (`buf: String`, `spans: Vec<Span>`, `line_no`)? What is each field's lifetime? Who clears what, when? | What exactly does the elided `'_` in `Record<'_>` borrow, and for how long? |
| M2 | Field scanning: byte state machine fills `spans`; `Field::raw`; Lab 1 and Lab 5 written up | All R2 positive cases pass on a 40-case table-driven test | What are the states of the quote machine (start-of-field, in-unquoted, in-quoted, after-quote-maybe-escape)? Draw it. What does the machine record: ranges or slices? Why ranges into `Vec` not `Vec<&str>` stored in `self`? | Why can `spans` not be a `Vec<&str>` field pointing into `self.buf`? (Name the Lab 3-from-Project-13 concept.) |
| M3 | `Field::text() -> Cow`, errors (R2 negative cases), strict/lenient | Property: for 10k generated records, `write -> read` round-trips | Where is the first byte you must look at to decide quoted vs. unquoted? What is the lifetime in `text`'s return type: `'a` or `'_`? | In which case does `text()` allocate? Prove it with a test using a pointer comparison (`as_ptr()`) or `matches!(.., Cow::Borrowed(_))`. |
| M4 | `FromField<'a>`, impls, `get_as`, `collect_column`, `for_each_record` | A test that `collect_column::<String>` works and `collect_column::<&str>` is a documented `compile_fail` | Why does `FromField` need a lifetime parameter but `FromStr` does not? What happens to `T = &'a str` when the *record* is short-lived? | Explain `for<'a>` in `collect_column`'s bound using Lab 4's second experiment. |
| M5 | `Table` summarizer, the CLI, and an owned baseline (`read_all_owned() -> Vec<Vec<String>>`) | CLI works on stdin and files; the benchmark compares owned vs. zero-copy on a 200 MB generated file | Which `Table` fields *must* own data? Where is the one `to_owned` you cannot avoid? | By how much did zero-copy reduce allocations (count them) and what did it cost in API shape? |
| M6 | Docs, `compile_fail` doc-tests, polish, DESIGN.md, the GAT `LendingIterator` wrapper (Lab 5 applied to your reader) | All acceptance criteria | Can your `Reader` implement `LendingIterator` with `type Item<'a> = Result<Record<'a>, CsvError>`? What does it buy over `next_record`? | Why can't `for rec in reader` work, and what is the smallest language change that would allow it? |

## Implementation guidance

### Suggested layout (signatures only)

```rust
// lib.rs
pub struct Reader<R> { /* input: R, buf: String, spans: Vec<Span>, dialect: Dialect, line_no: u64, rec_line: u64 */ }
#[derive(Clone, Copy)] struct Span { start: usize, end: usize, quoted: bool }

pub struct Record<'a> { /* text: &'a str, spans: &'a [Span], delim/quote info as needed */ }
pub struct Field<'a>  { /* raw: &'a str, quoted: bool */ }

impl<R: std::io::BufRead> Reader<R> {
    fn fill_record(&mut self) -> Result<bool, CsvError>;        // reads physical lines until the quote state is balanced
    fn scan_fields(&mut self) -> Result<(), CsvError>;          // fills self.spans from self.buf
    pub fn next_record(&mut self) -> Result<Option<Record<'_>>, CsvError>;
}

// errors
#[derive(Debug)] pub struct CsvError { pub line: u64, pub kind: ErrorKind }
#[derive(Debug)] pub enum ErrorKind { Io(std::io::Error), InvalidUtf8, UnterminatedQuote, TextAfterQuote, QuoteInUnquoted, BadDialect, /* Field {..} */ }
#[derive(Debug)] pub struct FieldError<'a> { pub field: &'a str, pub expected: &'static str }
```

### Key design decisions (choose and justify)

1. **`Result<Option<Record>>` or `Option<Result<Record>>`?** The first works with `while let Some(rec) = reader.next_record()?`, the second matches `Iterator`'s shape. Write the call-site for each and compare. Which composes with `?`?
2. **Two fields in `Record`, or one packed field?** If `Record` holds `&'a str` and `&'a [Span]`, it has two borrows of `self`'s fields from *one* `&'a mut self` method. Why is that allowed here? (Disjoint field borrows through a reborrow in a single function body.) Does `next_record` implemented as `self.fill(); self.scan(); self.make_record()` (three method calls, `make_record(&self) -> Record<'_>` last) compile? Try it, then reorder so the record is created *before* a `&mut self` helper call and read the error (`E0502` when the record came from a `&self` method, `E0499` if from `&mut self`). The rule: a conflict arises only if a record is alive across a later `&mut self` call.
3. **Where does the scan happen?** Eagerly in `next_record` (cost on every record, simple `Record`) or lazily in `Field` access (no cost for skipped columns, but `Record` needs scanning state and `get(i)` becomes O(i) or must memoize). Which one makes `cut -f 3` fast on wide files?
4. **Error ownership.** `CsvError` is owned and `'static` (line + kind), so it can cross `?` boundaries and thread boundaries. `FieldError<'a>` borrows the field text for good error messages without copying. State where each is used and why you did not make `FieldError` own a `String`. What does `Box<dyn Error>` require of `FieldError<'a>` (hint: `'static` is the default object bound, so a borrowing error cannot be boxed this way)?
5. **`&'a str` as a `FromField` target.** Allowed only for fields that need no unescaping. Alternatively `Cow<'a, str>` is always allowed. Decide whether `&str` should exist at all in the trait's impl list, and document the failure mode for users.
6. **UTF-8 validation.** `read_line` validates the *whole line* on append, which is correct but may split an invalid sequence across lines? (Can it? Think about whether `\n` can appear inside a multi-byte sequence.) Alternative: `read_until(b'\n')` into a `Vec<u8>`, validate once per record with `str::from_utf8`. Which gives better error messages and fewer copies?

### Compiler errors you WILL hit

* **`E0499` "cannot borrow `*self` as mutable more than once"** in `next_record` if you split work into helper methods taking `&mut self` while holding the `Record`. The record borrows part of `self`; a method call borrows *all* of it. Fix shape: free functions or helper methods that take exactly the fields they need (`fn scan(buf: &str, spans: &mut Vec<Span>, d: &Dialect)`), or do the helper work *before* creating the record.
* **`E0499` in the user's loop:** `let first = reader.next_record()?; let second = reader.next_record()?; use(first)`. This is Lab 5's error showing up in your public API; your docs must show this exact example as `compile_fail`.
* **"lifetime may not live long enough" (no code)** returning `Field<'a>` from a method with `&self` where `Record<'a>` stores `&'a str`. If you write `fn get(&self, i: usize) -> Field<'_>`, the field is tied to the short borrow of the *record*, not the buffer. Compare with Project 13 Lab 4: the same one-token fix.
* **`E0106` missing lifetime specifier** when a struct `Record { text: &str }` lacks its parameter. See Project 13.
* **"implementation of `FromField` is not general enough" (no code)** at `collect_column::<&str>` call sites. Do *not* try to fix it: it is the compiler telling you the API is safe. Read it, write what it means in DESIGN.md, and make your docs mention it.
* **"lifetime may not live long enough" (no code) on `?`** when a function returning `Result<_, Box<dyn Error>>` propagates a `FieldError<'a>`. The message says the argument's lifetime "must outlive `'static`": `Box<dyn Error>` means `Box<dyn Error + 'static>`, and a borrowing error is not `'static`. (First make sure `FieldError` and `CsvError` implement `Debug + Display + Error`, or you get a plain `E0277`. The message above appears when the `Reader` is borrowed from a parameter; if the reader is a local of the same function you get `E0515` "cannot return value referencing local variable" instead.) Fix shape: convert to an owned error at the boundary (`map_err(|e| e.into_owned())`), or return `Box<dyn Error + 'a>`, and say which you prefer.
* **`E0310`** if you write a generic wrapper `fn boxed<'a, T: FromField<'a>>(t: T) -> Box<dyn Any>`. Resolve by re-reading Project 11 Lab 2 and ask: should a record-borrowing value ever be `'static`?
* **`E0507` cannot move out of `self.buf`** when you try `let line = self.buf; self.buf = String::new();` to "reset" it. Use `clear()`; know why `mem::take` is the wrong tool here (it throws away the capacity you are trying to reuse).

### Hints

<details><summary>Hint 1: nudge — what does `read_line` hand you?</summary>

A `String` you own and keep reusing, containing exactly one *physical* line plus its terminator. A *logical* record may need several physical lines. Think about when you can tell a record is complete: it is when the parser is not inside an open quoted field at the end of the buffer. Do *not* decide this by counting quote bytes: in lenient mode `5" pipe,x` has one quote that is literal text, and counting would swallow the following lines. Run the state machine (Hint 2) over the buffer; the record is incomplete only if it ends in the `Quoted` state. Simplest is to rescan the whole buffer after each appended line (quadratic for a huge multi-line field); carrying the state across lines is the optimisation.
</details>

<details><summary>Hint 2: concept pointer — the quote state machine</summary>

Four states: `FieldStart`, `Unquoted`, `Quoted`, `QuoteSeen` (inside quoted, just saw a quote: next byte decides between escaped quote, delimiter/end, or error). Iterate over `buf.as_bytes()` with `enumerate`. Slicing the *string* at the byte index of an ASCII delimiter or quote is always valid UTF-8, because UTF-8 continuation bytes are all `>= 0x80`. That single fact is why you never need `char_indices` here.
</details>

<details><summary>Hint 3: concept pointer — avoiding the self-referential trap</summary>

You will be tempted to store `Vec<&str>` in `Reader`. That would be `Reader` borrowing from itself (Project 13, Lab 3). Store `Span { start, end }` (plain numbers) and build `&str` slices *at the moment you create the `Record`*, from a single `&'a mut self` reborrow. Numbers have no lifetime; slices do.
</details>

<details><summary>Hint 4: concept pointer — one `&mut self`, two borrows</summary>

Inside `next_record`, after the mutation work is done, write `let Reader { buf, spans, .. } = &*self;` (a destructuring *reborrow* as shared) and construct `Record { text: buf.as_str(), spans: spans.as_slice() }`. Both fields get the same lifetime as the original `&mut self` borrow when returned. Check what lifetime annotation, if any, you need on the function.
</details>

<details><summary>Hint 5: shape of the solution — `for_each_record`</summary>

Internal iteration sidesteps the lending problem: *you* hold the loop, so the borrow of each record ends before the next iteration begins, and the callback's parameter type is `Record<'_>` for *every* call, which means `F: FnMut(Record<'_>) -> ...` is secretly `for<'r> FnMut(Record<'r>) -> ...`. Check that it is, by trying to stash the record in a captured `Vec` and reading the error.
</details>

## Acceptance criteria

* **Tests (at least):** a table-driven suite with 40+ RFC 4180 cases (quoted comma, quoted newline, `""` escapes, empty fields at start/middle/end, `\r\n`, no trailing newline, blank lines both modes, unterminated quote, text after quote, strict vs lenient quote-in-field, multi-byte UTF-8 in fields and in the delimiter position error, invalid UTF-8 input as `InvalidUtf8`, 1 MB single field, 100k columns); `buffer_capacity_stabilises`; `text_borrows_when_no_escape`; `text_allocates_only_with_escape` (counting allocator in a test binary, or the `Cow::Borrowed` check); `collect_column_i64_f64_string`; `option_empty_is_none`; `summary_infers_kinds`; `round_trip_writer_reader` (a hand-rolled `write_record` with a seeded PRNG generating nasty fields containing commas, quotes, `\r\n`, emoji).
* **Compile-fail doc-tests:** (1) two live records (`E0499`), (2) `collect_column::<&str>` (no code; use `compile_fail` without a code), (3) iterating with `for rec in reader` (find the error code yourself and put it in the fence).
* **Performance:** `cargo run --release --bin bench` generates a 200 MB CSV (10 columns, 5% quoted) into a temp file and times (a) `count` with zero-copy, (b) full read into `Vec<Vec<String>>`, (c) `summarize`. Record MB/s and total allocations (count with a `#[global_allocator]` wrapper that increments an atomic; the `unsafe impl GlobalAlloc` is permitted *in the bench binary only*). Zero-copy `count` must allocate fewer than 1,000 times in total.
* `cargo clippy --all-targets -- -D warnings` clean. `grep -rn unsafe src/` empty. No `unwrap`/`expect` in `src/`.
* `cargo test --doc` passes, including the `compile_fail` fences.
* Run under `cargo +nightly miri test` is *not* required (no unsafe), but you should be able to explain why Miri would have nothing to say.
* DESIGN.md: Lab 1 conclusion, the quote automaton diagram, answers to "Think first" for each milestone, and the benchmark table.

## Reflection (write in DESIGN.md)

1. State, in terms of the signature of `Iterator::next`, why `Reader` cannot implement `Iterator<Item = Record<'_>>`. Then state how `next_record` differs at the signature level, naming the lifetime that connects the `&mut self` to the `Record`.
2. Why is "the previous record is invalid after the next call" not a convention in your API but a *compile-time guarantee*? What precisely does the borrow checker track, and which line in `next_record`'s signature encodes it?
3. **What would break if you changed `Span { start, end }` to `&'a str` stored inside `Reader`?** Describe the exact moment the compiler stops you, and which of the three standard escapes (split ownership, indices, arena) your real design uses.
4. **How would this look in your first language and why is the Rust version different?** (A generator/iterator yielding string slices that silently alias a reused buffer? A GC'd per-record array of substrings? An iterator you can `collect`?) What bug class does Rust rule out here, and what ergonomic thing do you lose (`for`, `collect`, `map`)?
5. Why does `FromField` take a lifetime parameter, and why does `FromStr` not? What can `FromField<'a>` produce that `FromStr` cannot?
6. Explain `T: for<'a> FromField<'a>` to someone who knows generics but not lifetimes, using `Vec<i64>` and `Vec<&str>` as the two examples.
7. When does `Cow<'a, str>` pay for itself in this project, and when would a plain `String` have been simpler *and* fine? Use your benchmark numbers.
8. Which of your error types borrow and which own, and what does that choice make impossible for callers (boxing, sending across threads, storing past the next record)?

## Stretch goals

1. **`LendingIterator` + adapters:** build `trait LendingIterator { type Item<'a> where Self: 'a; ... }` with `map`, `filter` and a `for_each`; discover which adapters cannot be written (those that must hold two items at once) and why (preview of GATs in [Module 12](../modules/12-macros-and-advanced-types/README.md)).
2. **`FromRecord` for tuples:** `let (id, name, score): (i64, &str, f64) = record.parse()?;` using a macro for tuple arities 1..=8. Concept: trait impls over tuples and macro-generated impls; observe the lifetime of the `&str` element (preview of [Module 12](../modules/12-macros-and-advanced-types/README.md)).
3. **Parallel summarize:** split a seekable file into chunks at record boundaries, run a `Reader` per chunk in `thread::scope`, merge `ColumnSummary`s. Concept: `Send` bounds on `R`, scoped borrows. Where does quote-state ambiguity at a chunk boundary bite? (preview of [Module 09](../modules/09-concurrency/README.md)).
4. **`mmap`-style slice reader:** `SliceReader<'a>` over an in-memory `&'a [u8]` whose records borrow from the *input* itself, not a buffer. Now it *can* implement `Iterator<Item = Record<'a>>`. Why? Compare with the buffered design (same lesson as Project 13).
5. **Async reader preview:** sketch `AsyncBufRead`-based `next_record` and explain why holding a `Record` across an `.await` makes the future self-referential (preview of [Module 10](../modules/10-async/README.md), `Pin`).
6. **SIMD-free speedup:** replace the byte-at-a-time scan with a bulk search for the next special byte using `slice::iter().position` / `chunks_exact` on `u64` words; benchmark and check generated assembly or counters (preview of [Module 13](../modules/13-performance-engineering/README.md)).

## Further reading

* RFC 4180 (Common Format and MIME Type for CSV Files), a two-page document; read all of it.
* The Rust Book: "Validating References with Lifetimes", "Processing a Series of Items with Iterators", and the error-handling chapter. Chapter numbers shift between editions.
* The Rust Reference: "Lifetime elision", "Higher-ranked trait bounds", "Generic associated types" (in "Associated items").
* std docs: `std::io::BufRead` (`read_line`, `read_until`), `std::borrow::Cow`, `str::from_utf8`, the `Iterator` trait docs (the "Implementing Iterator" section).
* The GATs stabilization announcement on the official Rust blog ("Generic associated types to be stable in Rust 1.65") for the lending iterator motivation, including its limitations.
* The Rustonomicon: "Higher-Rank Trait Bounds", "Subtyping and Variance".
