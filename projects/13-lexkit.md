# Project 13 — `lexkit`: a zero-copy lexer and Pratt parser where nothing owns the text twice

You will build a lexer and a Pratt (precedence-climbing) parser for a small imperative language called `kit`. Every token and every AST identifier is a `&'src str` slice into the original source: no `String` is allocated for any identifier, keyword, number or operator. That single constraint turns lifetimes from a syntax annoyance into the design. You will write structs that hold references, iterators that return borrowed data, functions with multiple lifetimes, and then discover why the "obvious" `Parser { source: String, tokens: Vec<Token<'?>> }` is impossible, and rebuild it three different ways.

* **Difficulty:** ★★★★☆
* **Estimated time:** 14–18 hours over 1–2 weeks
* **Prerequisites:** [Module 02 — ownership and borrowing](../modules/02-ownership-borrowing/README.md), [Module 03 — structs, enums, patterns](../modules/03-structs-enums-patterns/README.md), [Module 05 — collections, iterators, closures](../modules/05-collections-iterators-closures/README.md), [Module 06 — traits and generics](../modules/06-traits-generics/README.md), [Module 07 — lifetimes](../modules/07-lifetimes/README.md) (primary).

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| Lifetime elision rules | Methods like `fn rest(&self) -> &str` vs. `-> &'src str` | Which of the three elision rules applied, and why is the elided answer *wrong* for a lexer? |
| Structs holding references | `Lexer<'src>`, `Token<'src>`, `Expr<'src>` | Why does the lifetime parameter appear on the struct *and* every `impl`? What does it promise? |
| Returning borrowed data from methods | `peek()`, `next_token()`, `ident_text()` | When does a returned `&T` borrow `self`, and when does it borrow what `self` borrows? |
| Multiple lifetimes | `Parser<'src, 'arena>`, or a `Diagnostic<'src, 'msg>` | When do you need two lifetime parameters instead of one? What does one lifetime wrongly force? |
| Byte-offset slicing of `&str` | Token text is `&src[start..end]`; UTF-8 boundaries | Why does slicing by byte offset panic in the middle of a char and how does `char_indices` avoid that? |
| Self-referential structs and the three escapes | `Parser { src: String, tokens: Vec<Token<'?>> }` | Why can't it be written, and what are the split-ownership, index, and arena/interner solutions' trade-offs? |
| `impl<'a> Iterator for Lexer<'a>` | Token stream as an iterator | Why can `Lexer` be a normal `Iterator` while a streaming CSV reader cannot (preview of Project 15)? |
| Variance (preview) | Storing `&'static str` keywords in a table used with `&'a str` | Why is `&'a T` covariant in `'a` but `&mut &'a str` invariant? |
| Enums, `Box`, recursion, patterns | `Expr<'src>` is a recursive enum | What is the size of `Expr`, and why must the recursive children be `Box`ed? |
| Error design | `ParseError` carrying spans and what-was-found | Should an error borrow from the source (`'src`) or own its data? What does each choice do to callers? |

## The language `kit`

```text
// comments run to end of line
let x = 1 + 2 * y;
print "hello", x;
fn area(w, h) { return w * h; }
if x >= 3 && !done { y = -x ^ 2; } else { print "small"; }
while i < 10 { i = i + 1; }
```

Grammar (EBNF, you must implement exactly this):

```text
program   = { stmt } ;
stmt      = "let" IDENT "=" expr ";" | "print" expr { "," expr } ";" | "return" [expr] ";"
          | "fn" IDENT "(" [ IDENT { "," IDENT } ] ")" block
          | ifstmt | "while" expr block
          | block | IDENT "=" expr ";" | expr ";" ;
ifstmt    = "if" expr block [ "else" ( block | ifstmt ) ] ;
block     = "{" { stmt } "}" ;
expr      = prefix-op expr | expr infix-op expr | expr "(" [ expr { "," expr } ] ")" | atom ;
atom      = INT | FLOAT | STRING | "true" | "false" | IDENT | "(" expr ")" ;
```

Note that `==`/`!=` do not chain: `a == b == c` is a parse error (the Pratt loop needs a rule for this; find it yourself, Hint 3 gives the loop shape).

Operators and binding powers (higher binds tighter; use these numbers):

| Operator | Kind | Left bp | Right bp |
|---|---|---|---|
| `\|\|` | infix, left-assoc | 1 | 2 |
| `&&` | infix, left-assoc | 3 | 4 |
| `==` `!=` | infix, non-chaining | 5 | 6 |
| `<` `<=` `>` `>=` | infix, left-assoc | 7 | 8 |
| `+` `-` | infix, left-assoc | 9 | 10 |
| `*` `/` `%` | infix, left-assoc | 11 | 12 |
| unary `-` `!` | prefix | — | 13 |
| `^` | infix, **right**-assoc | 15 | 14 |
| call `(` | postfix | 17 | — |

## Ground rules

1. **No crates** (no `logos`, `nom`, `chumsky`, `pest`, `bumpalo`). std only.
2. **Zero-copy:** lexing and parsing must not allocate a `String` for any token text or identifier. Vectors of tokens/AST nodes and `Box<Expr>` are allowed. Prove it with the allocation test in the Acceptance criteria.
3. **No `unsafe`** and no `Box::leak` in the main solution (the latter appears in a lab as an escape hatch you must evaluate and then *not* ship).
4. **No `unwrap()`/`expect()` in `src/`.** A lexer on arbitrary input must never panic: malformed input yields `Err`, never a crash.
5. **Never slice a `&str` with offsets you did not obtain from `char_indices` / `str::len` boundaries** (see Lab 2). `get(range)` returning `None` is *not* an acceptable way to survive; the lexer must by construction only produce valid boundaries.
6. **Annotate lifetimes explicitly** in every signature in M1–M3, even where elision would work. Remove them in M6 once you can name which rule applies; this is a deliberate exercise.
7. **`Token` is `Copy`.** If the compiler fights you on that, you have probably added an owned field; find out which.

**Forbidden shortcuts:**

* `str::split`, `split_whitespace`, `split_once`, `char::is_alphanumeric` + `collect::<String>()` and regexes for tokenization. Hand-roll the scanner with `char_indices()` and `Peekable` (or a byte cursor) so that you must reason about offsets and boundaries yourself. (`char::is_ascii_digit` and friends are fine.)
* `.to_string()`/`.to_owned()`/`String::from` on token text. If you "need" it, the borrow structure is wrong.
* `Rc<str>` / `Arc<str>` interning in M1–M5. Interning appears as escape #3 in M5; you must first fail without it.
* Returning `Vec<Token>` from a `lex(&str)` function and calling the project done; the lexer must be a *lazy* iterator (a `Vec`-collecting convenience function on top is fine).

## Concept labs (do these BEFORE the milestone that needs them)

### Lab 1 — before M1: elision, broken then fixed

```rust
fn longer(a: &str, b: &str) -> &str { if a.len() >= b.len() { a } else { b } }
fn main() { println!("{}", longer("ab", "c")); }
```

**Predict:** the error code and which of the three elision rules failed to produce an output lifetime. Then **fix it two ways:** (a) one named lifetime for both inputs, (b) a signature where the output is tied to only one input (what must the body then look like?). Finally write `fn first_word(s: &str) -> &str` (body of your choice) and say which rule gave it a lifetime.
**Run it.** `E0106`. Expected output after the fix: `ab`.
**Explain:** rule 1 gives each elided input its own lifetime; rule 2 applies if there is exactly one input lifetime; rule 3 applies if one of the inputs is `&self`/`&mut self`. With two unrelated inputs and no `self`, the compiler will not guess.

### Lab 2 — before M1: dangling tokens and byte offsets

```rust
#[derive(Debug)]
struct Tok<'s> { text: &'s str }
fn main() {
    let tok;
    {
        let src = String::from("let x");
        tok = Tok { text: &src[0..3] };
    }
    println!("{:?}", tok);
}
```

**Predict:** error code, and *which line* is blamed for the borrow ending too early. **Fix it two ways:** (a) move the declaration so `src` outlives `tok`, (b) make `Tok` own its text. State which one `lexkit` forbids and why.
**Run it.** `E0597`.
Second experiment, byte offsets: run

```rust
fn main() {
    let s = "héllo";
    println!("{:?} {:?}", s.get(0..2), s.get(0..3));
    println!("{:?}", s.char_indices().map(|(i, _)| i).collect::<Vec<_>>());
    println!("{}", &s[0..2]);
}
```

**Predict** all three lines, including that the last panics. **Explain** with the byte layout of `é`. Expected: `None Some("hé")`, `[0, 1, 3, 4, 5]`, then a panic about a char boundary. Conclusion you must carry into M1: tokens store *byte* offsets that came from `char_indices`, plus `len_utf8()` for the width of the final char.

### Lab 3 — before M5: the self-referential struct (deliberately broken)

```rust
struct Parser<'a> { src: String, first: &'a str }
fn build<'a>(src: String) -> Parser<'a> {
    let first = &src[..1];
    Parser { src, first }
}
fn main() { let p = build("abc".to_string()); println!("{} {}", p.src, p.first); }
```

**Predict:** *two* errors this time. Give both codes and say which line each points at. **Run it:** `E0515` (return value references a local) and `E0505` (move out of `src` while borrowed).
**Explain** in your own words why no choice of `'a` can make this compile: the borrow `&src[..1]` is a borrow of the local variable `src`, so `src` can be neither moved into the struct (`E0505`) nor outlive the function (`E0515`). Even if the heap buffer would never move in practice, the compiler tracks borrows of *variables*, and the type system has no way to say "`first` borrows from a sibling field of the struct that contains it". Then think through the three standard escapes and write one sentence each in your notes:

1. **Split ownership:** `struct Source(String);` owned by the caller; `Parser<'a>` borrows `&'a Source`.
2. **Indices:** store `Range<usize>`/`Span { start, end }`; resolve with `src.slice(span)` when the text is needed.
3. **Arena / interner:** hand out `Symbol(u32)` from an `Interner` that owns the text; the AST holds `Symbol`s.

Also write the fourth, tempting, bad one: `Box::leak(src.into_boxed_str())` gives a `&'static str`. What does it cost, and why is it fine for a short-lived CLI but wrong for a long-running server or a library?

### Lab 4 — before M2: which borrow does a getter return?

```rust
struct Lexer<'a> { src: &'a str, pos: usize }
impl<'a> Lexer<'a> {
    fn peek_rest(&self) -> &str { &self.src[self.pos..] }
    fn bump(&mut self) { self.pos += 1; }
}
fn main() {
    let mut lx = Lexer { src: "abc", pos: 0 };
    let rest = lx.peek_rest();
    lx.bump();
    println!("{}", rest);
}
```

**Predict:** error code and the two borrows named in the message. **Run it:** `E0502`.
**Fix it** by changing *one token* in the signature of `peek_rest`. Then change `main` to print both `rest` and a fresh `lx.peek_rest()` after the bump. **Predict** both (note that `rest` was taken *before* the bump), then run it. Expected: `abc bc`.
**Explain:** with elision rule 3, `&self -> &str` means `&'self str`, a borrow of the *lexer*, not of the *source*. The lexer only *holds* a `&'a str`; copying it out gives a `&'a str` that does not depend on the lexer at all. This one distinction is the whole zero-copy lexer.

### Lab 5 — before M3: variance preview

```rust
fn overwrite<'a>(slot: &mut &'a str, new: &'a str) { *slot = new; }
fn main() {
    let mut keep: &'static str = "static";
    {
        let local = String::from("local");
        overwrite(&mut keep, &local);
    }
    println!("{}", keep);
}
```

**Predict:** compile or not? If not, the code. **Run it:** `E0597`.
**Explain:** `&'static str` can be used where `&'a str` is expected (covariance: a longer-lived reference is a subtype of a shorter-lived one). But behind `&mut`, the type is *invariant*: if `&mut &'static str` could be treated as `&mut &'a str`, `overwrite` would store a short-lived pointer in a slot that promises `'static`. Then answer: your keyword table `static KEYWORDS: [(&str, TokenKind); N]` is used from a `Lexer<'src>`; which direction of coercion happens and why is it safe?

## Requirements

**R1. Spans and tokens.** `Span { start: u32, end: u32 }` (byte offsets, `end` exclusive, `Copy`). `Token<'src> { kind: TokenKind, text: &'src str, span: Span }`, with `text == &src[span.start..span.end]` as an invariant (test it). `TokenKind` is a fieldless `Copy` enum covering: `Ident`, `Int`, `Float`, `Str` (the `text` *includes* the quotes; unescaping is a stretch goal), all keywords (`let print return fn if else while true false`), all operators and punctuation in the grammar, and `Eof`. Whitespace and `//` comments are skipped, but still affect offsets.

**R2. Lexer.** `Lexer<'src>` implements `Iterator<Item = Result<Token<'src>, LexError>>` and returns `None` after `Eof` is produced once (decide whether `Eof` is yielded as a token; document). Errors: unterminated string (span covers from the opening quote), unexpected character (span covers that whole char, which may be multi-byte), malformed number (`1.`, `1.2.3`, `12ab`). An unterminated string's span runs from the opening quote to the end of input; a malformed number's span covers the whole maximal run of ASCII letters, digits, `_` and `.` starting at the first digit (so `1.2.3` and `12ab` are one error each, and `1.` is one error covering `1.`). After an error the lexer must *resume* at the next char (after the span just reported) so that one run reports several errors.

**R3. Numbers and identifiers.** Identifiers: `[A-Za-z_][A-Za-z0-9_]*` (ASCII only; document that non-ASCII identifiers are rejected with `LexError::UnexpectedChar` and the correct multi-byte span). Ints: decimal digits. Floats: digits `.` digits. A keyword is an identifier whose text matches the table exactly.

**R4. AST** (all text borrowed):

```rust
pub enum Expr<'src> {
    Int(&'src str), Float(&'src str), Str(&'src str), Bool(bool),
    Ident(&'src str),
    Unary   { op: UnOp,  rhs: Box<Expr<'src>>, span: Span },
    Binary  { op: BinOp, lhs: Box<Expr<'src>>, rhs: Box<Expr<'src>>, span: Span },
    Call    { callee: Box<Expr<'src>>, args: Vec<Expr<'src>>, span: Span },
}
pub enum Stmt<'src> { Let{..}, Assign{..}, Print(Vec<Expr<'src>>), Return(Option<Expr<'src>>), Fn{..}, If{..}, While{..}, Block(Vec<Stmt<'src>>), Expr(Expr<'src>) }
```

Literals keep their text unparsed (`Int("42")`); a later pass converts. Say why that is a good (or bad) choice in DESIGN.md.

**R5. Parser.** `Parser<'src>` with `pub fn new(src: &'src str) -> Self` and `pub fn parse_program(&mut self) -> Result<Vec<Stmt<'src>>, Vec<ParseError>>`. Expressions via Pratt parsing using the binding-power table above; statements by recursive descent. On a syntax error, *recover* by skipping to the next `;` or `}` and continue, collecting multiple errors (maximum 20). `ParseError` has a span, a message, and what token text was found. The lexer's `Result` items must reach the parser too: since `peek` returns a plain `Token`, decide how a `LexError` becomes a `ParseError` (for example record it and keep scanning for the next good token) and document it. Because lookahead is one token, `IDENT "=" expr ";"` versus `expr ";"` cannot be told apart by peeking once: parse an expression first and decide afterwards whether it was a bare `Ident` followed by `=`.

**R6. Pretty-printer.** `impl Display for Expr<'_>` / `Stmt<'_>` printing a fully parenthesised S-expression, e.g. `1 + 2 * 3` -> `(+ 1 (* 2 3))`, `-x ^ 2` -> `(- (^ x 2))`, `a ^ b ^ c` -> `(^ a (^ b c))`, `f(1, 2)(3)` -> `(call (call f 1 2) 3)`. This is your oracle for precedence tests.

**R7. Diagnostics.** `render_error(src: &str, err: &ParseError) -> String` produces

```text
error: expected `;`, found `}`
 --> 3:11
  |
3 | let x = 5 }
  |           ^
```

Line and column are 1-based; column counts *chars*, not bytes. The gutter is as wide as the line number's digits (one space of padding on each side of `|`); the caret line puts `column - 1` spaces before the `^`. (Where do you get line start offsets without allocating per-line strings?)

**R8. Environment-based evaluator (optional but recommended for M6).** `Interp<'src> { vars: HashMap<&'src str, Value<'src>> }` evaluates `let/assign/print/while/if` over ints, floats, bools and strings, and calls to user `fn`s. Keys borrow from the source. What does that imply about how long an `Interp` can live relative to the source text?

## Milestones

| # | What | Done when | Think first | Checkpoint question |
|---|---|---|---|---|
| M1 | `Span`, `Token<'src>`, `Lexer<'src>` cursor with `peek_char`, `advance`, and slicing by offset (no iterator impl yet) | Lexes the sample program to the expected `(kind, text)` list; Lab 2 behaviour reproduced in a unit test with `héllo` | Where is the cursor measured (byte offset or char index)? Which struct field holds what, and what is each field's lifetime? What does `Token<'src>` borrow from? | Why is `Token<'src>: Copy` sound even though it contains a reference? |
| M2 | `impl<'src> Iterator for Lexer<'src>`, error recovery, numbers, comments | Error tests (R2) pass incl. multi-byte unexpected char; `Lexer::new("…").collect::<Result<Vec<_>,_>>()` works | What exactly is `Item`'s type? Should `next` take the cursor path from M1, or a different path? Which method signature in Lab 4 do you need, `&self -> &str` or `-> &'src str`? | Can you hold a `Token` after the `Lexer` is dropped? Why? Show the line that proves it in a test. |
| M3 | `Parser<'src>` skeleton with one-token lookahead, `expect`, `check`, and Pratt `parse_expr(min_bp)` | R6 oracle tests pass for 25+ expression strings; right-assoc `^` and unary-vs-power are correct | Where does the lookahead token live and is it a `Token<'src>` (copied) or a reference to one? What does `peek()` return? Why? | Why does `fn peek(&mut self) -> Option<&Token>` cause borrow trouble that `-> Option<Token<'src>>` avoids? |
| M4 | Statements, blocks, `fn`, `if`/`while`, error recovery | Sample program parses; 6 error-recovery tests each yield >= 2 errors | What is the recursion structure? How do you ensure the recovery loop always makes progress (no infinite loop on a bad token)? | Prove that `parse_program` terminates on every input. |
| M5 | The ownership escapes: a `SourceFile` type and `Parsed` result type that *bundle* AST + source; implement index-based `SpanToken` and a `Symbol` interner variant of identifiers | `parse_file(path) -> ...` can read a file and give the caller everything it needs without a dangling reference (it returns the owning `SourceFile`, or the lifetime-free index/`Symbol` AST plus its source, never a borrowed AST next to the `String` it borrows); both variants pass the same tests | See Lab 3. For the bundle: who owns what, and can you return `(String, Vec<Stmt<'?>>)`? If not, what do you return instead? | Which escape is zero-allocation, which is zero-lifetime-parameter, and what does each cost you? |
| M6 | Diagnostics (R7), evaluator (R8), remove redundant lifetime annotations, polish | Evaluator runs three example programs; clippy clean | Which signatures can drop explicit lifetimes and which must keep them? | State the elision rule that applies to each of your remaining `impl` methods. |

## Implementation guidance

### Suggested layout (signatures only)

```rust
// span.rs / token.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct Span { pub start: u32, pub end: u32 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct Token<'src> { pub kind: TokenKind, pub text: &'src str, pub span: Span }

// lexer.rs
pub struct Lexer<'src> { /* src: &'src str, chars: Peekable<CharIndices<'src>> or (pos: usize) */ }
impl<'src> Lexer<'src> {
    pub fn new(src: &'src str) -> Lexer<'src>;
    fn slice(&self, start: usize, end: usize) -> &'src str;     // not tied to &self; why?
}
impl<'src> Iterator for Lexer<'src> { type Item = Result<Token<'src>, LexError>; fn next(&mut self) -> Option<Self::Item>; }

// parser.rs
pub struct Parser<'src> { /* lexer: Lexer<'src>, lookahead: Option<Token<'src>>, errors: Vec<ParseError> */ }
impl<'src> Parser<'src> {
    fn peek(&mut self) -> Token<'src>;
    fn expr_bp(&mut self, min_bp: u8) -> Result<Expr<'src>, ParseError>;
}

// ownership escapes (M5)
pub struct SourceFile { text: String }                 // owner
impl SourceFile { pub fn parse(&self) -> Result<Vec<Stmt<'_>>, Vec<ParseError>>; }
pub struct Interner { /* Vec<String> + HashMap<..> or similar */ }   // how will the HashMap key be borrowed? self-reference alert!
```

### Key design decisions (choose and justify in DESIGN.md)

1. **Cursor: `CharIndices` + `Peekable`, or a manual byte cursor with `src[pos..].chars().next()`?** The first keeps boundary safety automatic but you need the offset of the *end* of a token (the next char's offset or `src.len()`). The second is simple but easy to get UTF-8 wrong. Which would you test hardest?
2. **One lifetime or two in the parser?** If errors borrow from the source they carry `'src`. If you add a diagnostic sink `&'sink mut Vec<..>`, there are two independent lifetimes. Write a function where tying them together with a single `'a` makes a call fail to compile.
3. **Lookahead representation:** `Option<Token<'src>>` (Copy; trivial), `Peekable<Lexer<'src>>` (peek returns `Option<&Item>`, which borrows the *peekable*), or two-token buffer. Compare ergonomics of each against rule `E0502`.
4. **Error type:** `ParseError<'src> { found: &'src str, .. }` (zero-copy but infects every `Result` with a lifetime and prevents returning errors beyond the source's life) vs. owned `String` messages (one allocation on the failure path). Pick one and defend it with who consumes errors.
5. **Where do binding powers live?** A `fn infix_bp(kind: TokenKind) -> Option<(u8, u8)>` match, a static table, or methods on `TokenKind`. How would you test the table separately from the parser?
6. **Do AST nodes carry `Span`?** Cheap (8 bytes) but doubles the size of small nodes: measure `size_of::<Expr>()` with and without and record it.

### Compiler errors you WILL hit

* **`E0106` missing lifetime specifier** on `struct Token { text: &str }`. The compiler cannot invent a name for a struct field. Fix shape: `Token<'src>` and propagate to every use site.
* **`E0261` undeclared lifetime** in `impl Iterator for Lexer<'src>`. A lifetime must be declared on the `impl` (`impl<'src> ...`) before use; the struct's `<'src>` is a *use*, not a declaration.
* **`E0502` / `E0499` from `fn peek(&mut self) -> Option<&Token<'src>>`.** The returned reference borrows `self`, so you cannot call `self.advance()` while holding it. Fix shape: return the `Copy` token by value (or its `kind`), not a reference to it.
* **"lifetime may not live long enough" (no error code)** in `next`: you wrote `fn slice(&self, ..) -> &str` (elision rule 3), and now `Token<'src>.text` cannot be filled with a `&'self str`. Read the message: it names both lifetimes. Fix shape: give `slice` the signature from Lab 4's fix.
* **`E0716` temporary value dropped while borrowed:** `let t = Lexer::new(&String::from("a b")).next();` followed by any later use of `t`. The `String` temporary dies at the semicolon while `t` still holds slices into it. Fix shape: bind the `String` to a variable first. Ask: which of the three escapes would have made this "just work", and at what price?
* **`E0507` cannot move out of `self.lookahead` which is behind a mutable reference:** `Option<Token>` is `Copy` only if `Token: Copy`; if you see this, find the non-`Copy` field you added, or use `.take()`.
* **`E0597` / `E0515` / `E0505` in M5** when you try to bundle `(String, Vec<Stmt<'?>>)` in a returned struct. Same family as Lab 3; do not "fix" it with `unsafe`.
* **`E0308` on `Box<Expr>` vs. `Expr`** in recursive variants: patterns on `Box<Expr>` need `*boxed` or `&**boxed`; ask yourself what `box` patterns would be and why they are not stable.

### Hints

<details><summary>Hint 1: nudge — "what does the token point into?"</summary>

Draw boxes. `src: &'src str` is a pointer + length; `Token.text` is *another* pointer + length into the same bytes. Neither points into the `Lexer`. So how could the token's lifetime ever depend on the lexer's own lifetime (the borrow of `&mut self` during `next`)?
</details>

<details><summary>Hint 2: concept pointer — keeping the cursor boundary-safe</summary>

When you consume a char at offset `i` with width `c.len_utf8()`, the new cursor is `i + c.len_utf8()`, always a boundary. The *start* of a token is the offset of its first char; the *end* is the offset of the first char **not** in it (or `src.len()`). A helper `fn eat_while(&mut self, pred: impl Fn(char) -> bool) -> usize` returning the end offset removes most off-by-one bugs.
</details>

<details><summary>Hint 3: concept pointer — Pratt loop shape</summary>

Parse a prefix (atom, unary operator, or parenthesised expr) into `lhs`. Then loop: peek the next token; if it is not an infix/postfix operator, or its *left* bp is `< min_bp`, break; otherwise consume it and parse the right-hand side with `min_bp = right bp`. Left-assoc means `left bp < right bp`; right-assoc means the reverse. The call operator `(` is a postfix with only a left bp.
</details>

<details><summary>Hint 4: concept pointer — recovery that always progresses</summary>

Recovery loops must consume at least one token per iteration or they can spin forever on `}` at the top level. Write the invariant as a comment next to the loop: "position strictly increases". Test with input `"} } }"` and `"let let let"`. (With the skip-to-`;`-or-`}` rule, `"let let let"` and `"((((("` contain neither, so they yield a single error and then reach `Eof`; they test termination, not error counts. For the ">= 2 errors" tests use inputs that contain several `;`.)
</details>

<details><summary>Hint 5: shape of the solution — the file/AST bundle</summary>

You cannot return the string and the AST borrowing it together in one struct. Options: (a) return only the `SourceFile`, and make `parse(&self)` produce a short-lived AST each time; (b) have the caller keep the `String` (a `let src = std::fs::read_to_string(..)` in `main`, `parse(&src)` after); (c) use indices (`SpanToken`) so the AST has no lifetime at all. Choose (b) for the CLI and implement (c) as your index experiment.
</details>

## Acceptance criteria

* **Tests (at least):** `lex_sample_program`, `token_text_matches_span` (invariant over a generated corpus), `multibyte_unexpected_char_span`, `unterminated_string_reports_start`, `resume_after_error_reports_multiple`, 25+ `precedence` oracle cases (including `-x ^ 2`, `a ^ b ^ c`, `a == b == c` must be a parse error, `!a && b || c`), `call_chain`, `recovery_makes_progress` (inputs `"} } }"`, `"let let let"`, `"((((("`), `render_error_columns_count_chars`.
* **Fuzz-ish robustness:** with a hand-written xorshift PRNG, generate 100,000 random strings over an alphabet that includes multi-byte chars (`é`, `λ`, `😀`) and punctuation; `Lexer` must never panic and every returned `Token`'s `text == &src[span]`. No external fuzzer allowed.
* **Zero-copy proof:** a test installs a counting `#[global_allocator]` (a small `unsafe impl GlobalAlloc` wrapper around `System` is permitted *in the test file only*), lexes a 1 MB generated source, and asserts the allocation count during lexing is 0 when the iterator is consumed without collecting. Put it in its own integration-test file (`tests/alloc.rs`) so the allocator affects only that binary, and count with a `thread_local!` counter that has a `const` initialiser (a `Cell<usize>`), so allocations made by the test harness's other threads cannot pollute the number and the counter itself never allocates.
* `cargo clippy --all-targets -- -D warnings` clean; `grep -rn unsafe src/` empty; `grep -rnE "unwrap\(|expect\(|to_string\(|to_owned\(|String::from" src/lexer.rs src/parser.rs` empty (error rendering code may allocate).
* `size_of::<Token>()` and `size_of::<Expr>()` recorded in DESIGN.md; `size_of::<Token>()` is 32 on 64-bit targets; explain the breakdown (a `&str` is 16 bytes, `Span` 8, `TokenKind` 1 plus 7 bytes of padding) and reorder-or-shrink experiments (what if `Span` used `usize`?).
* DESIGN.md contains the Lab 3 notes with your own words on the three escapes and which you chose for the CLI and why.

## Reflection (write in DESIGN.md)

1. Walk through the borrow-checker's reasoning for Lab 4: which two borrows conflict, what each one's region is, and why the fix removes the conflict without `unsafe`.
2. Why can `Lexer<'src>` implement the standard `Iterator` trait with `Item = Result<Token<'src>, LexError>` when a "line reader that yields `&str` into its own buffer" cannot (preview of Project 15)? Pinpoint which lifetime in the `Item` type the trait would need to mention.
3. **What would break if you changed `Token<'src>` to own its text as `String`?** Quantify: count allocations for the 1 MB test, and name two API ergonomics that improve and one that worsens.
4. **How would this look in your first language and why is the Rust version different?** (Substrings that share memory? A GC making "who keeps the source alive" irrelevant? Interned strings by default?) What guarantee does the Rust compiler give you here that the other language leaves as a convention?
5. Why is the single-`'a` version of your two-lifetime function (decision 2) too restrictive? Describe a caller that needs the second lifetime.
6. Explain variance using your keyword table: why can `static` `&'static str` data flow into `Token<'src>` but a `&mut Vec<&'static str>` cannot be used as a `&mut Vec<&'a str>`?
7. What exactly makes the self-referential `Parser { src: String, tokens: Vec<Token<'?>> }` impossible: moves, the lack of a lifetime name for "my sibling field", or both? What does `Pin` (Modules 10-11) change, and what does it not?

## Stretch goals

1. **String escapes with `Cow<'src, str>`:** `Str` literals with `\n`, `\"`, `\\` unescape lazily: borrowed when there are no escapes, owned when there are. Concept: conditional ownership (feeds directly into Project 15).
2. **Arena allocation for the AST:** replace `Box<Expr>` with `&'arena Expr<'src>` from a hand-written `Arena` (a `Vec<Box<[...]>>` or `typed_arena`-like design without `unsafe`: is it possible? If not, what *minimum* `unsafe` would you need and what invariant would you document?). Concept: two lifetimes `'src` and `'arena`, and `'src: 'arena`-style outlives bounds (preview of [Module 11](../modules/11-unsafe-and-internals/README.md)).
3. **Visitor with HRTB:** a `fn walk<F>(e: &Expr<'_>, f: &mut F) where F: for<'a> FnMut(&'a Expr<'_>)`; contrast with a trait-based visitor and discuss why the closure needs `for<'a>`.
4. **Incremental relexing:** given an edit `(range, replacement)`, re-lex only the damaged region by storing token offsets. Concept: invalidation of borrows when the source *changes*; why this requires indices instead of `&str` slices.
5. **Compile to a stack VM:** a bytecode compiler whose constants table borrows from the source, then a `Vm<'src>`. Concept: lifetimes through several pipeline stages; preview of [Module 15](../modules/15-capstone-systems/README.md).
6. **`Send` the AST:** can `Vec<Stmt<'src>>` be sent to another thread? With which lifetime requirement on `thread::spawn` vs `thread::scope`? Make it work with scoped threads (preview of [Module 09](../modules/09-concurrency/README.md)).

## Further reading

* The Rust Book: "Validating References with Lifetimes", "Processing a Series of Items with Iterators", and the `Box<T>` section of "Smart Pointers" (recursive types). Chapter numbers shift between editions.
* The Rust Reference: "Lifetime elision", "Subtyping and variance", "Trait and lifetime bounds".
* The Rustonomicon: "Lifetimes", "Subtyping and Variance", "Limits of Lifetimes", "Implementing Vec" for background on why self-reference is hard.
* *Crafting Interpreters* by Robert Nystrom: chapters "Scanning", "Parsing Expressions" (precedence), and "Compiling Expressions" (Pratt parsing in the bytecode half).
* Matklad, "Simple but Powerful Pratt Parsing" (blog post) for the binding-power formulation.
* std docs: `str::char_indices`, `char::len_utf8`, `std::iter::Peekable`, `std::alloc::GlobalAlloc`.
