//! # ex14 — Associated types vs generic parameters; implementing `Iterator`
//!
//! **Difficulty:** ★★★
//!
//! **Goal:**
//! - Implement `Iterator` for `Fib` (associated type `Item = u64`), stopping cleanly on overflow.
//! - Implement a generic iterator adapter `Pairs<I>` that yields consecutive pairs, plus an
//!   extension method `.pairs()` on every iterator.
//! - Design a `Codec` trait with an **associated type** `Output` and an **associated const** `NAME`,
//!   implement it twice, and write generic code over it.
//! - Contrast with a **generic-parameter** trait (`Scale<T>`), which a type can implement many times.
//!
//! **Concepts:** `type Item`, `Self::Item`, `I::Item` in bounds, `Option<I::Item>` state in an
//! adapter, `FusedIterator`, `size_hint`, associated consts, "one impl per type" (associated type)
//! vs "many impls per type" (generic param).
//!
//! **Hints (progressive):**
//! 1. `Fib` state: `(a, b)` and a `done` flag. Yield `a`; compute next with `checked_add`. When it
//!    overflows, yield the remaining value(s) you already have, then `None` forever.
//! 2. `Pairs<I: Iterator>` needs to remember the previous item: `prev: Option<I::Item>`.
//!    Yielding `(prev, cur)` and keeping `cur` requires `I::Item: Clone`.
//! 3. Extension: `trait PairsExt: Iterator + Sized { fn pairs(self) -> Pairs<Self> { .. } }` with a
//!    blanket impl.
//! 4. `Rle::encode("aaab")` -> `vec![(b'a', 3), (b'b', 1)]`.
//!
//! **Run:** `cargo test -p m06-exercises ex14`

use std::iter::FusedIterator;

/// 0, 1, 1, 2, 3, 5, ... up to the largest Fibonacci number that fits in `u64`, then `None`.
#[derive(Debug, Clone)]
pub struct Fib {
    // `None` in `next` marks exhaustion; `Option<u64>` lets the final value be yielded once.
    curr: Option<u64>,
    next: Option<u64>,
}

impl Fib {
    pub fn new() -> Self {
        Self { curr: Some(0), next: Some(1) }
    }
}

impl Default for Fib {
    fn default() -> Self {
        Self::new()
    }
}

impl Iterator for Fib {
    type Item = u64;

    fn next(&mut self) -> Option<u64> {
        let out = self.curr?;
        // Shift the window; `checked_add` yields `None` on overflow, which ends the sequence
        // after the values we already hold are emitted.
        let after = match self.next {
            Some(n) => out.checked_add(n),
            None => None,
        };
        self.curr = self.next;
        self.next = after;
        Some(out)
    }
}

// Once it returns None it stays None: advertise it so `.fuse()` is free.
impl FusedIterator for Fib {}

/// Yields `(x0, x1), (x1, x2), ...`. Fewer than 2 items -> nothing.
#[derive(Debug, Clone)]
pub struct Pairs<I: Iterator> {
    inner: I,
    prev: Option<I::Item>,
}

impl<I> Iterator for Pairs<I>
where
    I: Iterator,
    I::Item: Clone,
{
    type Item = (I::Item, I::Item);

    fn next(&mut self) -> Option<Self::Item> {
        if self.prev.is_none() {
            self.prev = Some(self.inner.next()?);
        }
        let cur = self.inner.next()?;
        // `replace` puts `cur` (cloned) in as the new prev and gives us the old one by value.
        let prev = self.prev.replace(cur.clone())?;
        Some((prev, cur))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let (lo, hi) = self.inner.size_hint();
        // If we haven't primed `prev` yet, one inner item is "used up" as the first left element.
        let adjust = |n: usize| if self.prev.is_some() { n } else { n.saturating_sub(1) };
        (adjust(lo), hi.map(adjust))
    }
}

pub trait PairsExt: Iterator + Sized {
    fn pairs(self) -> Pairs<Self> {
        Pairs { inner: self, prev: None }
    }
}
impl<I: Iterator> PairsExt for I {}

/// A codec: each implementor picks ONE output type (associated type) and has a compile-time name.
pub trait Codec {
    type Output;
    const NAME: &'static str;
    fn encode(&self, input: &[u8]) -> Self::Output;
}

/// Lowercase hex: `b"\x01\xff"` -> `"01ff"`.
pub struct Hex;
impl Codec for Hex {
    type Output = String;
    const NAME: &'static str = "hex";
    fn encode(&self, input: &[u8]) -> String {
        use std::fmt::Write;
        let mut s = String::with_capacity(input.len() * 2);
        for b in input {
            // Writing to a String never fails.
            write!(s, "{b:02x}").expect("writing to String is infallible");
        }
        s
    }
}

/// Run-length encoding.
pub struct Rle;
impl Codec for Rle {
    type Output = Vec<(u8, usize)>;
    const NAME: &'static str = "rle";
    fn encode(&self, input: &[u8]) -> Vec<(u8, usize)> {
        // `chunk_by` (stable since 1.77) groups consecutive equal bytes.
        input.chunk_by(|a, b| a == b).map(|run| (run[0], run.len())).collect()
    }
}

/// Generic over any codec; the return type mentions the associated type.
pub fn encode_labeled<C: Codec>(codec: &C, input: &[u8]) -> (&'static str, C::Output) {
    (C::NAME, codec.encode(input))
}

/// Bound *on the associated type*: only codecs whose output is a `String`.
pub fn encode_joined<C>(codec: &C, inputs: &[&[u8]], sep: &str) -> String
where
    C: Codec<Output = String>,
{
    inputs.iter().map(|i| codec.encode(i)).collect::<Vec<_>>().join(sep)
}

/// Generic-parameter trait: a type may implement `Scale<T>` for many `T`; the *caller* picks.
pub trait Scale<T> {
    fn scale(&self, by: T) -> Self;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Money {
    pub cents: i64,
}

impl Scale<i64> for Money {
    fn scale(&self, by: i64) -> Self {
        Money { cents: self.cents * by }
    }
}

impl Scale<f64> for Money {
    /// Rounds to the nearest cent.
    fn scale(&self, by: f64) -> Self {
        Money { cents: (self.cents as f64 * by).round() as i64 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fib_prefix() {
        let v: Vec<u64> = Fib::new().take(10).collect();
        assert_eq!(v, [0, 1, 1, 2, 3, 5, 8, 13, 21, 34]);
    }

    #[test]
    fn fib_stops_at_u64_limit_and_stays_done() {
        let all: Vec<u64> = Fib::default().collect();
        assert_eq!(all.len(), 94); // F(0)..=F(93) fit in u64
        assert_eq!(*all.last().unwrap(), 12_200_160_415_121_876_738);
        let mut f = Fib::new();
        for _ in 0..94 {
            assert!(f.next().is_some());
        }
        assert_eq!(f.next(), None);
        assert_eq!(f.next(), None);
    }

    #[test]
    fn pairs_basic_and_short() {
        let v: Vec<(i32, i32)> = [1, 2, 3, 4].into_iter().pairs().collect();
        assert_eq!(v, [(1, 2), (2, 3), (3, 4)]);
        assert_eq!([7].into_iter().pairs().next(), None);
        assert_eq!(std::iter::empty::<u8>().pairs().count(), 0);
    }

    #[test]
    fn pairs_with_strings_and_size_hint() {
        let words = ["a", "b", "c"].map(String::from);
        let p = words.iter().cloned().pairs();
        assert_eq!(p.size_hint(), (2, Some(2)));
        let joined: Vec<String> = p.map(|(x, y)| x + &y).collect();
        assert_eq!(joined, ["ab", "bc"]);
    }

    #[test]
    fn pairs_detect_increasing() {
        let increases = [1, 3, 2, 5, 8].into_iter().pairs().filter(|(a, b)| b > a).count();
        assert_eq!(increases, 3);
    }

    #[test]
    fn codecs() {
        assert_eq!(Hex.encode(&[0x01, 0xff, 0x10]), "01ff10");
        assert_eq!(Hex.encode(&[]), "");
        assert_eq!(Rle.encode(b"aaabcc"), vec![(b'a', 3), (b'b', 1), (b'c', 2)]);
        assert_eq!(Rle.encode(b""), vec![]);
    }

    #[test]
    fn generic_over_codec() {
        assert_eq!(encode_labeled(&Hex, b"A"), ("hex", "41".to_string()));
        assert_eq!(encode_labeled(&Rle, b"zz"), ("rle", vec![(b'z', 2)]));
        assert_eq!(<Rle as Codec>::NAME, "rle");
        assert_eq!(encode_joined(&Hex, &[b"a", b"bc"], "-"), "61-6263");
    }

    #[test]
    fn generic_param_trait_many_impls() {
        let m = Money { cents: 250 };
        assert_eq!(m.scale(3_i64), Money { cents: 750 });
        assert_eq!(m.scale(0.5_f64), Money { cents: 125 });
        // Caller disambiguates when needed:
        assert_eq!(<Money as Scale<f64>>::scale(&m, 1.1), Money { cents: 275 });
    }
}
