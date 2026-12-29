//! broken/b06 — format string / argument mismatch  (expected error: no code —
//! "2 positional arguments in format string, but there is 1 argument")
//!
//! Task: fix it so `pair(3, 4)` returns "(3, 4)". Prefer inline captured identifiers
//! (`{x}`) — clippy's pedantic `uninlined_format_args` lint nudges you there.
//!
//!     rustc --edition 2024 --crate-type lib broken/b06_format_arg_count.rs
//!
//! Lesson: `format!`/`println!` are macros that are expanded and CHECKED at compile
//! time. In C, `printf("%d %d", x)` compiles and reads garbage; in Rust it can't compile.

pub fn pair(x: i32, y: i32) -> String {
    let _ = y;
    format!("({}, {})", x)
}
