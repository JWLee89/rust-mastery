# Project 05 — `exprkit`: parse, evaluate, print, differentiate, and simplify expressions

You will build a complete little algebra system: a hand-written tokenizer, the shunting-yard algorithm to reach
reverse Polish notation, an AST builder, an evaluator, a parenthesis-minimal pretty printer, symbolic differentiation, and a
simplifier. Everything pivots on one recursive `enum Expr` built from `Box`es. That makes it the best project for *pattern
matching*: nested patterns, guards, `@` bindings, binding modes, moving out of boxes, and the
difference between a function that **borrows** a tree (`diff(&self)`) and one that **consumes** it (`simplify(self)`).

**Difficulty:** ★★★. **Time:** 10-14 hours.
**Prerequisites:** [Module 01](../modules/01-basics/README.md), [Module 02 — ownership and borrowing](../modules/02-ownership-borrowing/README.md),
[Module 03 — structs, enums, patterns](../modules/03-structs-enums-patterns/README.md). Error handling with `?` is
introduced in the labs; [Module 04](../modules/04-errors-modules-testing/README.md) goes deeper later.

## What you will learn

| Rust concept | Where it bites in this project | The question you must be able to answer afterward |
|---|---|---|
| `Box<T>` and recursive enums | `Add(Box<Expr>, Box<Expr>)` | Why is `Box` needed here, what does `*b` do, and why can you move out of a `Box` but not out of an `Rc` or a `&Box`? |
| Pattern matching, nested | `Mul(a, b)` where `*a` is `Num(0.0)` | How do you match two levels deep through a `Box` on stable Rust (there are no `box` patterns)? |
| Guards and `@` bindings | `(Num(z), e) if z == 0.0 => e` | What is the order of evaluation of arms, and why does the compiler refuse to count a guarded arm toward exhaustiveness? |
| Default binding modes | `match &expr { Add(l, r) => ... }` gives `l: &Box<Expr>` | What type is `l`, and how does `match &mut e` let you edit in place? |
| Ownership-consuming transformations | `fn simplify(self) -> Expr` | Why can `simplify(self)` avoid every `clone()` while `diff(&self)` cannot (product rule uses `u` twice)? |
| Partial moves | `match e { Add(l, _) => .. }` then using `e` | Why is `e` "partially moved", and what does the compiler allow you to still use? |
| `Result`, `?`, custom errors | Each pipeline stage returns `Result<_, ParseError>` | Which stage can fail, and what does `?` do when the error types differ? |
| `FromStr` and `Display` | `"x^2".parse::<Expr>()`, `{}` on `Expr` | Why do `parse` and `to_string` have to be inverse, and how do you test that? |
| Lifetimes in tokens | `Token<'s>::Ident(&'s str)` borrows the source | What does the `'s` prevent you from doing with the token vector? |
| Floating-point in patterns and equality | `x - x → 0` needs `PartialEq`; `NaN != NaN` | What breaks if a simplifier ever produces `NaN`? |

## Ground rules

1. **No crates; `#![forbid(unsafe_code)]`.** No `unwrap`/`expect`/`panic!` in `src/` outside `main.rs` and tests; every stage returns `Result` or is total.
2. **The pipeline is fixed:** `tokenize -> to_rpn -> build_ast`. `FromStr` is the composition of those three. A recursive-descent parser is a legitimate stretch goal, **not** a substitute.
3. **`simplify(self)` takes ownership and must not call `.clone()`.** `diff(&self, ..)` may clone, but every `clone` carries a `// clone: <why a borrow cannot do it>` comment.
4. **No wildcard `_ =>` arm in a `match` over `Expr` in `eval`, `diff`, and `Display`.** (`simplify` legitimately ends with a catch-all; justify each one.)
5. **No `Rc`, `Arc`, or `RefCell`** anywhere in v1. When you are tempted to share a subtree, write down why you cannot, then clone.
6. `cargo clippy --all-targets -- -D warnings` clean at each milestone. Answer each **Think first** in `DESIGN.md` before coding that milestone.

### Forbidden shortcuts (and why)

| Shortcut | Why it is off-limits |
|---|---|
| `str::split_whitespace`/`split` to tokenize | Expressions are not space-separated (`2*x+1`); you need a `char_indices` scanner with spans |
| `str::parse::<f64>` on the rest of the input, or before you have scanned the digits | It accepts `inf`, `nan`, `1e3`, `.5`, `5.` (Lab 5); the tokenizer decides what a number *is*, `parse` only converts the lexeme |
| Any expression-parsing or symbolic-algebra crate; `eval` crates | The algorithm is the lesson |
| `box` patterns (`Neg(box Num(n))`) | The syntax has been removed from the compiler (Lab 2 shows the message). Learn the stable way to see through a `Box` |
| `mem::transmute`, `unsafe` to move out of a box | `*boxed` already moves out safely; understand why |
| Recursive-descent parsing in M2/M3 | Shunting-yard is *explicitly* the stack machine behind precedence climbing; you must see the operator stack |
| Naming a variable `gen` | It is a reserved keyword in edition 2024 (`r#gen` escapes it). A free lesson from the real compiler |

## Concept labs (do these BEFORE the milestone that needs them)

### Lab 1 — moving out of a `Box`, and why you cannot out of an `Rc` (before M3)

```rust
fn main() {
    let b = Box::new((String::from("l"), String::from("r")));
    let (l, r) = *b;                       // moves both Strings out of the box
    println!("{l}{r}");
    let b2 = Box::new(String::from("whole"));
    let s: String = *b2;
    println!("{s}");
}
```

**Predict:** does it compile? What is printed?
**Run it.** It compiles: `lr`, then `whole`.
Now the broken twin:

```rust
use std::rc::Rc;
fn main() {
    let r = Rc::new(String::from("x"));
    let s: String = *r;
    println!("{s}");
}
```

**Predict:** the error code. **Run it.** `E0507` cannot move out of an `Rc`.
**Fix it two ways:** (a) `(*r).clone()` (what does it cost?); (b) `Rc::try_unwrap(r)` (what does it return, and when does it fail?).
**Explain:** `Box<T>` uniquely owns its heap value, so dereferencing by value may move out (the box is then freed without dropping the contents again). `Rc` is shared: others may still see the value, so moving out is forbidden. In your `simplify(self)` you will move children out of boxes constantly; this is *why* it needs no clones.

### Lab 2 — matching through a `Box` (broken on purpose; before M3)

```rust
#[derive(Debug)]
enum E { Num(i64), Neg(Box<E>) }
fn depth(e: &E) -> u32 {
    match e {
        E::Num(_) => 0,
        E::Neg(inner) => match inner {
            E::Num(_) => 1,
            E::Neg(_) => 2,
        },
    }
}
fn main() { println!("{}", depth(&E::Neg(Box::new(E::Num(1))))); }
```

**Predict:** the error code, how many times it is reported, and the *type* of `inner`.
**Run it.** `E0308` (twice): `inner` is `&Box<E>` (default binding mode through the `&E` scrutinee), but the arms are patterns of type `E`.
**Fix it two ways:** (a) `match inner.as_ref()`; (b) `match &**inner` (read it right to left: `inner: &Box<E>`, `*inner: Box<E>`, `**inner: E`, `&**inner: &E`). Both compile and print `1` for the test input.
**Explain:** patterns see through references (match ergonomics) but **not through smart pointers**. The compiler cannot guess that you want to call `Deref` for you inside a pattern, so *you* write the dereference in the scrutinee. Also try `E::Neg(box E::Num(n))`: the compiler reports that `box` patterns have been removed, hence the forbidden shortcut above.

### Lab 3 — a method that consumes `self` (broken on purpose; before M5)

```rust
#[derive(Debug)]
enum E { Num(i64), Neg(Box<E>) }
impl E {
    fn flip(self) -> E { E::Neg(Box::new(self)) }
}
fn main() {
    let e = E::Num(1);
    let f = e.flip();
    println!("{:?} {:?}", e, f);
}
```

**Predict:** the error code and the line it blames.
**Run it.** `E0382` borrow of moved value: `e` (`flip(self)` took ownership).
**Fix it two ways:** (a) derive `Clone` and call `e.clone().flip()`; (b) shadow: `let e = e.flip();` and never touch the old one. Which one allocates more? Which one expresses "I am transforming this tree into that tree"?
**Explain:** a `self`-by-value method is a *transformation* in the type system: the old value ceases to exist. That is the right model for `simplify`. A method that needs the original afterwards (`diff`) must take `&self`.
**Partial moves.** Also try: `match e { E::Neg(inner) => drop(inner), E::Num(_) => {} }` followed by `println!("{:?}", e)`. `E0382` "borrow of partially moved value". Which fields of `e` may you still use after the match, and why is the whole not usable?

### Lab 4 — binding modes, `@`, and guards (before M3)

```rust
#[derive(Debug)]
#[allow(dead_code)]
enum E { Num(i64), Neg(Box<E>) }
fn main() {
    let mut e = E::Neg(Box::new(E::Num(1)));
    if let E::Neg(inner) = &mut e {
        **inner = E::Num(7);
    }
    println!("{:?}", e);
    for n in [3, 4, 12, 0, -2] {
        let s = match n {
            x @ 1..=9 if x % 2 == 0 => format!("small even {x}"),
            x @ 1..=9 => format!("small odd {x}"),
            0 => "zero".to_string(),
            x if x < 0 => format!("neg {x}"),
            _ => "big".to_string(),
        };
        println!("{s}");
    }
}
```

**Predict:** all six lines. Also: what is the type of `inner` in the `if let`, and why does assigning need two `*`?
**Run it.** `Neg(Num(7))`, `small odd 3`, `small even 4`, `big`, `zero`, `neg -2`.
**Explain:** matching `&mut e` makes bindings `&mut` (default binding modes), so `inner: &mut Box<E>`; `**inner` is the `E` itself, and assignment replaces the child *in place*. `x @ 1..=9` binds the matched value while testing it against a pattern; the first arm whose pattern *and guard* succeed wins, so the second `1..=9` arm sees only the odd values. Reorder the first two arms and predict what changes.

### Lab 5 — float patterns, and what `parse` accepts (before M1)

```rust
fn classify(x: f64) -> &'static str { match x { 0.0 => "zero", 1.0 => "one", _ => "other" } }
fn main() {
    println!("{} {} {}", classify(0.0), classify(-0.0), classify(f64::NAN));
    println!("{:?} {:?}", "".parse::<i64>(), "+3".parse::<i64>());
    println!("{:?} {:?} {:?}", "1e3".parse::<f64>(), ".5".parse::<f64>(), "5.".parse::<f64>());
    println!("{:?}", "inf".parse::<f64>());
}
```

**Predict:** all lines. Is a float literal even allowed as a pattern?
**Run it.** `zero zero other`; `Err(ParseIntError { kind: Empty }) Ok(3)`; `Ok(1000.0) Ok(0.5) Ok(5.0)`; `Ok(inf)`.
**Explain:** float literals are allowed in patterns and compare with `==`, so `-0.0` matches `0.0` and `NaN` equals nothing, so it matches no literal pattern and falls through to `_`. `str::parse::<f64>` is far more liberal than your calculator's grammar, so it is a *converter*; your tokenizer must be the validator. Where else in this project can a `NaN` or `inf` appear (`0.0 / 0.0`, `ln(-1)`, `(-8)^(1/3)`), and which stages should refuse to create one?

## Requirements

**R1 — tokens and errors.** Tokens carry byte spans: `Spanned<Token<'s>> { value, span: Range<usize> }` with `Token::{Num(f64), Ident(&'s str), Plus, Minus, Star, Slash, Caret, LParen, RParen}`. Whitespace is skipped. Numbers are `digits [ '.' digits ]` (so `3`, `3.14`; no leading `.`, no trailing `.`, no exponent, no sign: unary minus is an operator). Identifiers are `[A-Za-z_][A-Za-z0-9_]*`. Anything else is `ParseErrorKind::UnexpectedChar(c)` with the char's span (width `len_utf8`). `ParseError { kind, span }` implements `Display` (see CLI) and `std::error::Error`.

**R2 — shunting-yard.** Precedence, low to high: `+ -` (1, left), `* /` (2, left), unary `-` (3, prefix), `^` (4, **right**). Therefore `-2^2` is `-(2^2)`, `2^3^2` is `2^(3^2)`, `2^-3` is `2^(-3)`, and `a - b - c` is `(a - b) - c`. A `-` is unary when it appears at the start, after `(`, or after another operator. Function calls are an identifier whose *next token* is `(` (whitespace between them is fine: `sin (x)` is a call; `x (y)` is therefore `UnknownFunction("x")`); supported functions `sin cos exp ln`; an unknown name is `UnknownFunction`; an identifier not followed by `(` is a variable. Output `Vec<RpnItem<'s>>`. `to_rpn` validates function names, so `RpnItem::Call` carries a `Func`. Errors: `ExpectedOperand` (at the offending token, e.g. `*` in `2 + * 3` or the `)` in `()` and `sin()`; at end of input the span is the empty range at the end of the last token, since `to_rpn` only sees tokens), `ExpectedOperator` (an operand, identifier or `(` directly after an operand, e.g. `1 2`, `sin x`, `2 (3)`; span of the offending token; `to_rpn` must detect this itself because RPN items carry no spans), `UnclosedParen` (span of the `(`), `UnmatchedParen` (span of the `)`), `UnknownFunction(String)`, `Empty`.

**R3 — AST, `FromStr`, `Display`.** `Expr` is exactly:

```rust
pub enum Expr { Num(f64), Var(String), Neg(Box<Expr>),
                Add(Box<Expr>, Box<Expr>), Sub(Box<Expr>, Box<Expr>), Mul(Box<Expr>, Box<Expr>),
                Div(Box<Expr>, Box<Expr>), Pow(Box<Expr>, Box<Expr>), Call(Func, Box<Expr>) }
```

`build_ast` consumes the RPN with a stack and reports a leftover operand as `ExpectedOperator`, a missing operand as `ExpectedOperand`, and an empty RPN as `Empty` (RPN items carry no spans, so these errors use the span `0..0`; they cannot occur on `to_rpn` output and exist so the function is total). It also enforces `MAX_DEPTH = 256` (a leaf has depth 1): a tree deeper than that is `ParseErrorKind::TooDeep` (carry each node's depth alongside it on the stack, and check when you create the node, not afterwards). This protects `eval`, `Display`, and the compiler-generated `Drop`, which all recurse. The limit is deliberately small: a debug-build `eval` frame is a couple of KB and a `cargo test` thread has a 2 MiB stack, so a natural `eval` overflows somewhere above ~800 levels; `diff` can also roughly double the depth of what you then evaluate. `Display`: spaces around `+` and `-` only (`2*x + 3`), no spaces for `* / ^`; **parentheses exactly where needed** so that `parse(&e.to_string())` yields an identical tree for any tree with non-negative numbers, with one aesthetic exception: a negative exponent (or any `Neg`) as the right operand of `^` is always parenthesized (`c^(-2)`). A negative `Num` (produced by simplification) is printed like `Neg`: `(-2)^2`.

```text
3 + 4 * 2 / (1 - 5) ^ 2 ^ 3   ->  rpn:   3 4 2 * 1 5 - 2 3 ^ ^ / +
                                  print: 3 + 4*2/(1 - 5)^2^3
-(a+b)*c^-2                   ->  print: -(a + b)*c^(-2)
-(-x)                         ->  print: --x
a-(b-c)  a*(b*c)  (2^3)^2     ->  print: a - (b - c)   a*(b*c)   (2^3)^2     (all parentheses needed)
```

**R4 — evaluation.** `type Env = HashMap<String, f64>`; `eval(&self, &Env) -> Result<f64, EvalError>`. Errors: `Unbound(String)`, `DivideByZero` (divisor exactly `0.0`), `Domain { func, arg }` for `ln(x <= 0)`, and `NonFinite(String)` for any other operation whose result is not finite (`NaN`/`inf`, e.g. `exp(1000)`, `0^-1`, `(-8)^(1/3)`; the string is the printed sub-expression). Note `0^-1` is `NonFinite`, not `DivideByZero`. Variable lookup must not allocate: `env.get(name)` with a `&str`.

**R5 — differentiation and simplification.**
`diff(&self, var: &str) -> Expr` returns the *raw* derivative with exactly these rules (so raw outputs are reproducible):

| Expression | Derivative |
|---|---|
| `n` (number), `y` (other variable) | `0` |
| `x` (the variable) | `1` |
| `-u` | `-(u')` |
| `u + v`, `u - v` | `u' + v'`, `u' - v'` |
| `u * v` | `u'*v + u*v'` |
| `u / v` | `(u'*v - u*v')/v^2` |
| `u ^ n` for a literal `Expr::Num` `n` | `(n * u^(n - 1)) * u'` |
| `sin(u)` / `cos(u)` / `exp(u)` / `ln(u)` | `cos(u)*u'` / `-(sin(u)*u')` / `exp(u)*u'` / `u'/u` |

`u ^ v` whose exponent is not a literal `Expr::Num` node is out of scope for `diff` (the general rule is a stretch goal), so `diff` returns `Result<Expr, DiffError>` and reports `DiffError::NonConstantExponent`. This includes `x^-2`, whose exponent parses as `Neg(Num(2.0))`; the CLI prints it as an error and exits 1.
`simplify(self) -> Expr` rewrites **bottom-up** (simplify children first, then the node) with these rules: fold `Neg(Num)`, `Num op Num` (all five operators including `^`; for `/` only if divisor is non-zero, and **never produce a non-finite `Num`: if folding would, leave the node as is**); `--x -> x`; `x + 0`, `0 + x -> x`; `x - 0 -> x`; `0 - x -> -x`; `x - x -> 0` (structural equality); `x * 1`, `1 * x -> x`; `x * 0`, `0 * x -> 0` (documented: assumes finite operands); `0 / x -> 0`; `x / 1 -> x`; `x ^ 1 -> x`; `x ^ 0 -> 1`. Every rule's *output* must itself be in simplified form: e.g. `0 - x -> -x` must not build `--y` when `x` is `Neg(y)` (route every `Neg` you build through the same `--x -> x` / `Neg(Num)` logic), otherwise idempotence fails on inputs such as `0 - -(3/0)`. Properties: idempotent (`simplify(simplify(e)) == simplify(e)`) and semantics-preserving (same `eval` result on random environments where both sides evaluate).

**R6 — CLI.**

```text
exprkit tokens   "2*x+1"
exprkit rpn      "3 + 4 * 2 / (1 - 5) ^ 2 ^ 3"
exprkit ast      "-2^2"                       # derived Debug of the tree
exprkit print    "-(a+b)*c^-2"
exprkit eval     "x^2 + y" -D x=3 -D y=1
exprkit diff     "x^2 + 3*x" [--var x] [--raw]
exprkit simplify "x*1 + 0*y - (3 - 3)"
```

```text
$ exprkit tokens "2*x+1"
Num(2.0)@0..1 Star@1..2 Ident("x")@2..3 Plus@3..4 Num(1.0)@4..5
$ exprkit ast "-2^2"
Neg(Pow(Num(2.0), Num(2.0)))
$ exprkit eval "3 + 4 * 2 / (1 - 5) ^ 2 ^ 3"
3.0001220703125
$ exprkit eval "x^2 + y" -D x=3 -D y=1
10
$ exprkit diff "x^2 + 3*x" --raw
2*x^(2 - 1)*1 + (0*x + 3*1)
$ exprkit diff "x^2 + 3*x"
2*x + 3
$ exprkit diff "sin(x^2)"
cos(x^2)*(2*x)
$ exprkit diff "(x+1)/(x-1)"
(x - 1 - (x + 1))/(x - 1)^2
$ exprkit diff "cos(2*x)"
-(sin(2*x)*2)
$ exprkit simplify "x*1 + 0*y - (3 - 3)"
x
$ exprkit eval "2 + * 3" ; echo $?
error: expected an operand, found `*`
  2 + * 3
      ^
1
$ exprkit eval "ln(0 - 1)"
error: ln of non-positive number -1
```

Exit 0 on success, 1 on any parse/eval error (message on stderr), 2 on bad usage. `-D name=value` may repeat; the value is parsed with your own number grammar plus optional leading `-`.

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `tokenize`, spans, `ParseError` + `Display` with caret | Token tests incl. `é` as an unexpected char (span width 2); the caret example above |
| M2 | `to_rpn` (R2) | The 12 precedence/associativity cases in a table test; unary minus cases; function calls; every error kind |
| M3 | `build_ast`, `FromStr`, `Display` (R3) | Round-trip property on 10 000 generated trees (hand-written PRNG); print examples above |
| M4 | `eval`, `Env`, `EvalError` (R4) | Table of values and every error variant; no allocation in variable lookup |
| M5 | `diff` and `simplify` (R5) | All CLI examples reproduce; idempotence and semantics-preservation property tests pass |
| M6 | CLI + `DESIGN.md` | Session above reproduces; tests drive `run(args) -> (code, stdout, stderr)` |

**Think first / Checkpoint, per milestone.**

- **M1.** *Think first:* what does the scanner need to remember between characters, and what is the type of the loop's cursor (`char_indices().peekable()`, or a byte position)? Which tokens borrow from the source and which do not? *Checkpoint:* why is `Token<'s>` generic over a lifetime, and what stops you from returning tokens from a function that owns the source `String`?
- **M2.** *Think first:* draw the operator stack for `-2^2` and `2^-3^2`, and for `a - b - c`. What do "pop while the top has higher precedence, or equal and left-associative" and "prefix operators never pop" mean in terms of the stack? What marks a `(` and a function call on the stack? *Checkpoint:* why does making `^` right-associative change one comparison from `>=` to `>`?
- **M3.** *Think first:* what is the type of the AST-building stack, and which variants are binary? What is the minimum-parentheses rule for the right child of `-` versus of `^`? Define a `precedence(&Expr) -> u8` and state the rule in one sentence. *Checkpoint:* why must the right operand of a left-associative operator at equal precedence be parenthesized, but the left operand not?
- **M4.** *Think first:* the signature of `eval`: `&self`, and the recursion goes through `Box`es: what do you write to call `eval` on a `&Box<Expr>`? Where do domain errors get detected: before or after computing? *Checkpoint:* how does `?` shorten the `Add` arm, and what does it return when the left side fails?
- **M5.** *Think first:* for `Mul(l, r)` in `simplify(self)`, you hold two `Box<Expr>`: what are the types of `*l` and `l`, how do you match on **both** children at once, and what moves where? For `diff(&self)`: which sub-expressions occur *twice* in the output, and what does that force? *Checkpoint:* the order of arms in your `Mul` match: what bug appears if `(Num(z), _) if z == 0.0` comes after `(l, r) => Mul(l, r)`?
- **M6.** *Think first:* how many error types reach `main`, and how do they become one message and one exit code? *Checkpoint:* where in `main` does a `ParseError` get its caret rendering, and why does that need the source `&str`?

## Implementation guidance

### Suggested layout (signatures only)

```rust
// src/token.rs
pub enum Token<'s> { Num(f64), Ident(&'s str), Plus, Minus, Star, Slash, Caret, LParen, RParen }
pub struct Spanned<T> { pub value: T, pub span: Range<usize> }
pub fn tokenize(src: &str) -> Result<Vec<Spanned<Token<'_>>>, ParseError>;

// src/rpn.rs
pub enum RpnItem<'s> { Num(f64), Var(&'s str), Neg, Bin(BinOp), Call(Func) }
pub fn to_rpn<'s>(tokens: &[Spanned<Token<'s>>]) -> Result<Vec<RpnItem<'s>>, ParseError>;

// src/expr.rs
pub enum Expr { /* exactly as R3 */ }
pub fn build_ast(rpn: Vec<RpnItem<'_>>) -> Result<Expr, ParseError>;
impl FromStr for Expr { type Err = ParseError; }
impl fmt::Display for Expr {}

// src/ops.rs
pub type Env = HashMap<String, f64>;
impl Expr {
    pub fn eval(&self, env: &Env) -> Result<f64, EvalError>;
    pub fn diff(&self, var: &str) -> Result<Expr, DiffError>;
    pub fn simplify(self) -> Expr;
}
```

### Decisions to make and justify in DESIGN.md

1. **Variants per operator or one `Bin(Op, Box, Box)`?** The spec fixes per-operator variants. Count the arms in `eval`, `diff`, `simplify` and `Display` for both designs, and say which patterns (`Mul(a, b)` with a guard on `a`) each makes easier. What would a `Bin` variant make easier (hint: `Display`, and adding an operator)?
2. **Operator stack contents.** One enum for "operator, `(` marker, function" or separate stacks? What does each design say about illegal states?
3. **Unary minus detection:** in the tokenizer (a `Neg` token), in the shunting-yard (state `prev_was_operand`), or in the parser? Which keeps the tokenizer context-free?
4. **How `Display` decides parentheses:** a `precedence` function plus a minimum-precedence argument per side, or a per-variant `match` of cases? Which one is hardest to get wrong?
5. **`diff(&self)` ownership.** The product rule needs `u` and `v` in two places in the result. Options: clone the subtrees; return `Rc<Expr>` sharing (forbidden in v1); or differentiate and simplify in the same pass. State the cost of clone and when it matters (derivative of a deep product is exponential in size without simplification).
6. **Equality of floats in `simplify`.** `x - x -> 0` uses `PartialEq`; folding can create `NaN` (which is `!= NaN`). Why does that break idempotence, and how do the rules in R5 avoid it?

### Compiler errors you WILL hit

| Error | Why the compiler is right | Shape of the fix |
|---|---|---|
| `E0308` mismatched types when matching `&Box<Expr>` against `Expr::Num(_)` | Patterns do not auto-deref smart pointers (Lab 2) | `match &**b` or `b.as_ref()` in the scrutinee |
| `E0507` cannot move out of `*l` which is behind a shared reference | `simplify(&self)`-style matching on `&Expr` cannot take ownership of children | Take `self` by value and match on `*l`, or match by reference and clone deliberately (and say why) |
| `E0382` borrow of partially moved value `e` | `match e { Add(l, _) => .. }` moved `l` out of `e` | Match all fields you need in one pattern, or match `&e`; do not use `e` afterwards |
| `E0382` use of moved value `l` | `match (l.simplify(), r.simplify())` consumed the boxes; you used `l` again in a fallback arm | Rebuild from the **new** bindings in the tuple, not the old names |
| `E0004` non-exhaustive patterns | A new `Expr`/`Func`/`Token` variant exists | Add the arm; for `simplify`, the final catch-all must be intentional |
| `E0277` the `?` operator can only be used in a function that returns `Result` / `couldn't convert the error` | `?` calls `From::from` on the error; no `From<ParseError> for CliError` exists | Write the `impl From`, or `map_err` at that call |
| `E0369` binary operation `==` cannot be applied to type `Expr` | No `PartialEq` impl | `#[derive(PartialEq)]` (not `Eq`: `f64`) |
| `E0597`/`E0515` tokens outlive or return references into the source | `Token<'s>` borrows `src`; `src` was local | Make the caller own the `String`; thread `'s` through signatures |
| `E0382` in `for tok in tokens` then using `tokens` again | `for x in vec` consumes the vector | `for tok in &tokens` or `tokens.iter()` |
| error: `box` patterns have been removed | The syntax no longer exists | Match on `*l`/`&**l` as in Lab 2 |

<details><summary>Hint 1: M2 the one comparison that matters (nudge)</summary>

When you meet a binary operator `o1`, you pop operators `o2` from the stack into the output while `o2` binds tighter than `o1`, *or binds equally and `o1` is left-associative*. Write that sentence as a boolean expression of two precedences and one flag. Then ask what changes for `^` (right) and why prefix `-` never pops anything when it is pushed.
</details>

<details><summary>Hint 2: M3 minimal parentheses (concept pointer)</summary>

Give each node a precedence number (atoms highest). When printing child `c` of an operator with precedence `p`, parenthesize if `precedence(c) < min`, where `min` is `p` for the child on the *associative side* and `p + 1` for the other. Which side is which for `+`, for `/`, and for `^`? Test with `a - (b - c)`, `a*(b*c)`, `(a - b) - c`, `2^3^2`, `(2^3)^2`. If the round-trip property fails, the failing tree it prints is your best teacher.
</details>

<details><summary>Hint 3: M5 simplify without clones (concept pointer)</summary>

```text
fn simplify(self) -> Expr {
    match self {
        Expr::Mul(l, r) => match (l.simplify(), r.simplify()) {
            (Expr::Num(z), _) | (_, Expr::Num(z)) if z == 0.0 => /* ? */,
            /* more arms ... */
        },
        /* other variants ... */
    }
}
```

Calling `l.simplify()` on a `Box<Expr>` moves the `Expr` out of the box (Lab 1) and consumes it, returning a new `Expr`. Match on a *tuple of the two results*; the arms bind the children by value. Ask: for the rule `x * 1 -> x`, which binding is "the other child", and can an arm simply *return* that binding? If so, what happened to the clone you thought you needed? Also work out why or-patterns (`A | B`) require both alternatives to bind the *same names with the same types*.
</details>

<details><summary>Hint 3b: M5 one rule written out (shape of solution; try without it first)</summary>

The two orderings of "a child equal to 1" can be one arm: `(Expr::Num(o), e) | (e, Expr::Num(o)) if o == 1.0 => e`. Both alternatives bind `o: f64` and `e: Expr`, and the guard sees whichever alternative matched. The remaining rules are variations on this shape; write them yourself, and put the catch-all `(l, r) => Mul(Box::new(l), Box::new(r))` last.
</details>

<details><summary>Hint 4: M5 diff and clones (shape of solution)</summary>

`diff(&self)` returns a new tree, but the product rule puts `u` and `v` into it. You hold `&Box<Expr>`; building `Mul(Box::new(u.diff()), v.clone())` needs an owned `Expr` for the new box. That `clone` is *the* reason `diff` is an observer while `simplify` is a transformer. Measure it: build `x*x*x*x*x*x*x*x` (8 factors), print the node count of the raw derivative and of the simplified one, and put the numbers in `DESIGN.md`.
</details>

## Acceptance criteria

- `cargo test` passes; `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` clean.
- Table tests with at least these inputs and results for `to_rpn`+`build_ast`+`Display`: `1+2*3`, `(1+2)*3`, `1-2-3`, `1-(2-3)`, `2^3^2`, `(2^3)^2`, `-2^2`, `(-2)^2`, `2^-3`, `-(-x)`, `sin(x)^2`, `f(1)` (unknown function), `1 +`, `(1`, `1)`, `""`, `1 2`, `2*é`.
- Property tests with a hand-written PRNG (xorshift) over at least 10 000 trees of depth 5: print/parse round trip; `simplify` idempotent; `simplify` semantics-preserving (compare `eval` with a tolerance of `1e-9` relative on finite results, skipping environments where either side errors).
- Every CLI example in R6 is a test (stdout, stderr, and exit code).
- `eval` and `Display` match on `Expr` without a wildcard arm (`grep -n "_ =>" src/ops.rs src/expr.rs` is reviewed and each hit justified in a comment).
- `simplify` contains no `.clone()` (`grep -n "clone()" src/ops.rs` shows only `diff`'s commented ones).
- A 100 000-term sum `1+1+...+1` returns `Err(TooDeep)` (not a crash) while a 200-term sum evaluates correctly, in a normal debug-mode test thread.
- `DESIGN.md` answers every Think-first and Reflection question.

## Reflection (write in DESIGN.md)

1. Why can you write `let x = *boxed;` but not `let x = *rc;`? What does the compiler know about each that makes the difference?
2. In Lab 2, what exactly is the type of `inner`, and why does the compiler not auto-dereference it inside a pattern when it does for method calls (`inner.len()`)?
3. What would break in `simplify` if you changed `fn simplify(self) -> Expr` to `fn simplify(&self) -> Expr`? List the specific lines that would need a `clone()` and what each would cost on a tree with a million nodes.
4. Explain the difference between `match e { Add(l, r) => ... }`, `match &e { Add(l, r) => ... }` and `match &mut e { Add(l, r) => ... }` in terms of the types of `l` and `r` and what you may do with them. Which of the three did each of your `eval`, `diff`, and `simplify` use, and why?
5. The or-pattern `(Num(o), e) | (e, Num(o)) if o == 1.0 => e` needs both sides to bind the same names. Why is that a *safety* requirement and not a syntactic whim? What happens to the guard when only the second alternative matched?
6. A left-leaning tree of depth 100 000 would make recursive `eval` and the generated `Drop` overflow the stack. Which stages of your pipeline recurse and which use an explicit stack? Why does a depth limit protect *all* the recursive stages at once, and what would a real fix cost (an explicit-stack `eval`; an iterative `Drop`, and what E0509 then does to your `match self` arms in `simplify`)?
7. How would you do the symbolic part in your first language (probably with garbage collection, class hierarchies, or sum types with free sharing)? What does the garbage collector let you do in `diff` that Rust makes you pay for or restructure, and what does `simplify(self)` give you that the other language cannot promise?
8. What would break if `Token<'s>::Ident` held a `String` instead of `&'s str`? Is the lifetime version actually *better* here, or only different? Defend your answer with an allocation count.

## Stretch goals

1. **Recursive-descent / Pratt parser** producing the same `Expr`, run against the same corpus and compare error spans. Concept: precedence climbing as the call-stack version of the operator stack ([Module 04](../modules/04-errors-modules-testing/README.md) testing helps here).
2. **General power rule** `u^v = exp(v*ln(u))`-style derivative, and `Display` for `exp`/`ln` forms. Concept: when a "total function" signature (`Result<Expr, DiffError>`) can be tightened.
3. **Substitution and pattern-based rewrite rules as data**: `struct Rule { lhs: Expr, rhs: Expr }` with `Var`-as-metavariable matching returning `Option<HashMap<&str, &Expr>>`. Concept: borrowed bindings in a map and lifetimes tying them to the tree (preview of [Module 07](../modules/07-lifetimes/README.md)).
4. **Hash-consing / `Rc<Expr>` sharing** to make `diff` not clone, plus a node-count benchmark. Concept: when sharing beats ownership, and what `Rc::try_unwrap` and `make_mut` change about `simplify` (preview of [Module 08](../modules/08-smart-pointers-interior-mutability/README.md)).
5. **`impl Add/Sub/Mul/Div/Neg for Expr`** (and for `&Expr`) so you can write `x.clone() * Expr::from(2.0) + Expr::from(1.0)`, plus `From<f64>`, `From<&str>` for `Expr`. Concept: operator traits and conversions as an API (preview of [Module 06](../modules/06-traits-generics/README.md)).
6. **Compile `Expr` to a closure** `Box<dyn Fn(&Env) -> f64>` or to `minivm` bytecode from Project 02, and benchmark against the tree walker. Concept: trait objects and dynamic dispatch versus an enum interpreter (Modules 06 and [13](../modules/13-performance-engineering/README.md)).

## Further reading

- The Rust Book: ch. 6 (enums, `match`), ch. 15.1 (`Box<T>`), the chapter "Patterns and Matching" (refutability, guards, `@` bindings, destructuring), ch. 9 (errors).
- The Rust Reference: "Patterns" (binding modes, or-patterns, range patterns, literal patterns), "Destructors" (drop order and why deep recursion in `Drop` matters).
- std docs: `std::str::FromStr`, `std::fmt::Display`, `std::iter::Peekable`, `str::char_indices`, `Box::as_ref`, `Rc::try_unwrap`.
- Dijkstra's "shunting yard" algorithm (the original 1961 report is short; the Wikipedia article has a clear worked example for `3 + 4 * 2 / (1 - 5) ^ 2 ^ 3` which this project reuses).
- Crafting Interpreters (Nystrom), ch. 17 "Compiling Expressions" for Pratt parsing (stretch 1), and ch. 5-8 for AST and evaluation vocabulary.
