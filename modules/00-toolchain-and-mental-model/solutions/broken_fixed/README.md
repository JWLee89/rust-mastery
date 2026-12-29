# Module 00: fixed versions of `broken/`

Try each file in `../../broken/` yourself before you read this. Run the compiler, read the
**whole** error, run `rustc --explain CODE`, and fix it. All the fixes below were compiled with
`rustc --edition 2024 --crate-type lib` (Rust 1.100).

| File | Error | Stage that reports it | One-line cause |
|------|-------|-----------------------|----------------|
| b01 | E0308 | type checking (HIR) | trailing `;` makes the body evaluate to `()` |
| b02 | E0384 | borrow checking (MIR) | assigning to a binding that isn't `mut` |
| b03 | E0277 | trait solving during type checking | `{}` needs `Display` |
| b04 | E0425 | name resolution (AST) | typo in the identifier |
| b05 | E0382 | borrow checking (MIR) | `name` was moved into `shout` and then used again |
| b06 | (no code) | macro expansion (AST) | the format string has 2 `{}` but only 1 argument was passed |
| b07 | `unused_mut` lint, denied | borrow checking (MIR), which is where `unused_mut` is computed | `mut` was never needed |

## b01: trailing semicolon (E0308)

```rust
pub fn area(width: i32, height: i32) -> i32 {
    width * height // no `;`: this is the tail expression, so it is the return value
}
```

The block `{ width * height; }` has no tail expression, so its value is `()`. The help line
`remove this semicolon to return this value` says exactly this.

## b02: immutable binding (E0384)

The smallest fix:

```rust
pub fn count_evens(numbers: &[i32]) -> usize {
    let mut count = 0;
    for n in numbers {
        if n % 2 == 0 {
            count += 1;
        }
    }
    count
}
```

The idiomatic version has no mutable state at all. Iterators are covered in module 05:

```rust
pub fn count_evens(numbers: &[i32]) -> usize {
    numbers.iter().filter(|&&n| n % 2 == 0).count()
}
```

Fun fact: E0384 comes from the borrow checker (MIR), not from the type checker. "Is this local
assigned twice?" is a flow-sensitive question, so it gets answered on the control-flow graph.

## b03: missing `Display` (E0277)

(a) Debug fix. Derive `Debug` and use `{:?}`. Use this for logs and while you're debugging:

```rust
#[derive(Debug)]
pub struct Celsius(pub f64);

pub fn describe(t: Celsius) -> String {
    format!("It is {t:?} outside") // "It is Celsius(21.5) outside"
}
```

(b) User-facing fix. Implement `Display`:

```rust
use std::fmt;

pub struct Celsius(pub f64);

impl fmt::Display for Celsius {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}°C", self.0)
    }
}

pub fn describe(t: Celsius) -> String {
    format!("It is {t} outside") // "It is 21.5°C outside"
}
```

Rule of thumb: derive `Debug` on nearly every type (C-DEBUG in the API guidelines), and
implement `Display` only when the type has one obvious human-readable form.

## b04: typo (E0425)

```rust
pub fn fahrenheit_to_celsius(fahrenheit: f64) -> f64 {
    (fahrenheit - 32.0) * 5.0 / 9.0
}
```

## b05: use after move (E0382)

(a) Clone. This compiles, but it costs a second heap allocation and a byte copy:

```rust
let loud = shout(name.clone());
```

(b) Borrow. This is better: `shout` only reads its input, so it should not take ownership.

```rust
pub fn shout(s: &str) -> String {
    s.to_uppercase()
}

pub fn greet_twice() -> String {
    let name = String::from("ferris");
    let loud = shout(&name); // &String auto-derefs to &str
    format!("{name} / {loud}")
}
```

Clippy's `needless_pass_by_value` lint (pedantic) flags parameters like the original
`s: String`, because the function never consumes them. The general rule is to take `&str`
rather than `String` (and `&[T]` rather than `Vec<T>`) when you only need to read.

## b06: format argument count (compile-time format checking)

```rust
pub fn pair(x: i32, y: i32) -> String {
    format!("({x}, {y})")
}
```

## b07: denied lint

Fix the code, not the attribute:

```rust
#![deny(unused_mut)]

pub fn double(x: i32) -> i32 {
    x * 2
}
```

If you only delete `mut` and leave `let result = x * 2; result`, rustc is satisfied, but
`clippy::let_and_return` (style, warn by default) will flag it. Return the expression directly.
In CI, `cargo clippy --all-targets -- -D warnings` does the same thing as `#![deny(warnings)]`,
but without hard-coding it into the source. That matters because new compiler versions add
lints, and you don't want a library to stop compiling for its users when that happens.
