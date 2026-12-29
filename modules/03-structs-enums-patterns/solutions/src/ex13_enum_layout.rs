//! # Exercise 13 — Enum memory layout & niche optimization (★★★)
//!
//! **Goal:** predict `size_of` for enums *before* running anything, then use
//! what you learned: a `NonZeroU32` id whose `Option` is free, and a
//! `#[repr(u8)]` opcode enum converted to/from bytes.
//!
//! **Part A — predict.** Each `sN` returns your predicted `size_of` in bytes
//! for a 64-bit target (x86_64 / aarch64). Work it out on paper:
//! *size = discriminant + largest payload, rounded up to alignment* — unless a
//! **niche** (an invalid bit-pattern of the payload, like a null pointer, a
//! `bool` value of 2, or a `char` above `0x10FFFF`) can store the tag for free.
//!
//! **Part B — use.**
//!
//! **Hints (progressive):**
//! 1. `&T`, `Box<T>`, `NonZero*`, `bool`, `char`, enums with spare values all
//!    have niches; `u32`, `u64`, `f64`, `usize` use every bit pattern: no niche.
//! 2. `String`/`Vec` = (ptr, cap, len). The pointer is non-null *and* `cap` is
//!    at most `isize::MAX`, so the compiler has niches there.
//! 3. A data-less enum with 3 variants needs 1 byte; `Option` of it can use
//!    value 3 as `None`.
//! 4. Part B: `NonZeroU32::new(raw)` returns `Option<NonZeroU32>` already.
//!    For `Opcode::from_byte`, `match` on the byte with literal patterns.
//!
//! **Run:** `cargo test -p m03-exercises ex13`

use std::num::NonZeroU32;

// ---------------- Part A: predict ----------------

#[allow(dead_code)]
pub enum Dir {
    North,
    East,
    South,
    West,
}

#[allow(dead_code)]
pub enum Mixed {
    Small(u8),
    Big(u64),
}

#[allow(dead_code)]
pub enum Msg {
    Quit,
    Move { x: i32, y: i32 },
    Write(String),
}

/// `size_of::<Option<u32>>()` — u32 has no niche: 4 (tag, padded to align 4) + 4.
pub fn s1() -> usize {
    8
}
/// `size_of::<Option<&u8>>()` — references are never null: None = null. Same as `&u8`.
pub fn s2() -> usize {
    8
}
/// `size_of::<Option<Box<u64>>>()` — Box is non-null too.
pub fn s3() -> usize {
    8
}
/// `size_of::<Option<NonZeroU32>>()` — 0 is the niche.
pub fn s4() -> usize {
    4
}
/// `size_of::<Option<u8>>()` — no niche: 1 tag + 1 payload.
pub fn s5() -> usize {
    2
}
/// `size_of::<Option<bool>>()` — bool only uses 0 and 1; 2 = None.
pub fn s6() -> usize {
    1
}
/// `size_of::<Option<Option<bool>>>()` — 2 and 3 are both available.
pub fn s7() -> usize {
    1
}
/// `size_of::<Dir>()` — 4 data-less variants fit in one byte.
pub fn s8() -> usize {
    1
}
/// `size_of::<Mixed>()` — largest payload u64 (align 8) + tag -> rounded to 16.
pub fn s9() -> usize {
    16
}
/// `size_of::<Option<String>>()` — niche in String's pointer/capacity.
pub fn s10() -> usize {
    24
}
/// `size_of::<Msg>()` — `Write(String)` is 24 bytes; `Quit` and `Move` hide in
/// String's niche (capacity values > isize::MAX); Move's two i32s live in the
/// other 16 bytes, which don't overlap the niche field. (Layout of a non-repr
/// enum is unspecified, so treat this as observed behaviour, not a guarantee.)
pub fn s11() -> usize {
    24
}
/// `size_of::<Option<f64>>()` — every f64 bit pattern is valid (NaNs too).
pub fn s12() -> usize {
    16
}
/// `size_of::<Option<char>>()` — char only goes to 0x10FFFF.
pub fn s13() -> usize {
    4
}
/// `size_of::<Option<&str>>()` — fat pointer (ptr, len), ptr non-null.
pub fn s14() -> usize {
    16
}
/// `size_of::<Result<u64, String>>()` — Ok's u64 fits beside String's niche.
pub fn s15() -> usize {
    24
}
/// `size_of::<Option<usize>>()` — usize uses all bits.
pub fn s16() -> usize {
    16
}

// ---------------- Part B: use ----------------

/// A ticket id that can never be zero, so `Option<TicketId>` costs nothing extra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TicketId(NonZeroU32);

impl TicketId {
    /// `None` for 0.
    pub fn new(raw: u32) -> Option<Self> {
        // `NonZeroU32::new` does the check; `map` wraps the newtype.
        NonZeroU32::new(raw).map(TicketId)
        // A tuple-struct name is also a constructor *function*:
        // `TicketId: fn(NonZeroU32) -> TicketId` — that's why `map(TicketId)` works.
    }

    pub fn get(self) -> u32 {
        self.0.get()
    }

    /// The next id, or `None` on overflow (u32::MAX has no successor).
    pub fn next(self) -> Option<Self> {
        // checked_add on NonZeroU32 keeps the non-zero guarantee.
        self.0.checked_add(1).map(TicketId)
    }
}

/// A byte-coded instruction set. `#[repr(u8)]` pins the discriminant type and
/// values, so `op as u8` is well defined and the enum is exactly 1 byte.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcode {
    Nop = 0x00,
    Push = 0x01,
    Pop = 0x02,
    Add = 0x10,
    Sub = 0x11,
    Halt = 0xFF,
}

impl Opcode {
    pub fn to_byte(self) -> u8 {
        // `as` on a field-less enum reads the discriminant. Only this
        // direction is allowed: `0x10 as Opcode` does not compile.
        self as u8
    }

    /// Decode a byte; unknown bytes -> `None`.
    pub fn from_byte(b: u8) -> Option<Opcode> {
        // Never transmute an arbitrary u8 into an enum: an out-of-range
        // discriminant is instant undefined behaviour. A match is safe and
        // compiles to a jump table or a few comparisons.
        Some(match b {
            0x00 => Opcode::Nop,
            0x01 => Opcode::Push,
            0x02 => Opcode::Pop,
            0x10 => Opcode::Add,
            0x11 => Opcode::Sub,
            0xFF => Opcode::Halt,
            _ => return None,
        })
    }
}

/// Decode a whole program, stopping at the first unknown byte with
/// `Err(index_of_bad_byte)`.
pub fn decode(bytes: &[u8]) -> Result<Vec<Opcode>, usize> {
    let mut out = Vec::with_capacity(bytes.len());
    for (i, &b) in bytes.iter().enumerate() {
        out.push(Opcode::from_byte(b).ok_or(i)?); // ok_or(i): i is a cheap usize
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;
    use std::mem::size_of;

    #[test]
    fn predict_sizes_simple() {
        assert_eq!(s1(), size_of::<Option<u32>>(), "Option<u32>");
        assert_eq!(s2(), size_of::<Option<&u8>>(), "Option<&u8>");
        assert_eq!(s3(), size_of::<Option<Box<u64>>>(), "Option<Box<u64>>");
        assert_eq!(s4(), size_of::<Option<NonZeroU32>>(), "Option<NonZeroU32>");
        assert_eq!(s5(), size_of::<Option<u8>>(), "Option<u8>");
        assert_eq!(s6(), size_of::<Option<bool>>(), "Option<bool>");
        assert_eq!(s7(), size_of::<Option<Option<bool>>>(), "Option<Option<bool>>");
        assert_eq!(s8(), size_of::<Dir>(), "Dir");
    }

    #[test]
    fn predict_sizes_harder() {
        assert_eq!(s9(), size_of::<Mixed>(), "Mixed");
        assert_eq!(s10(), size_of::<Option<String>>(), "Option<String>");
        assert_eq!(s11(), size_of::<Msg>(), "Msg");
        assert_eq!(s12(), size_of::<Option<f64>>(), "Option<f64>");
        assert_eq!(s13(), size_of::<Option<char>>(), "Option<char>");
        assert_eq!(s14(), size_of::<Option<&str>>(), "Option<&str>");
        assert_eq!(s15(), size_of::<Result<u64, String>>(), "Result<u64, String>");
        assert_eq!(s16(), size_of::<Option<usize>>(), "Option<usize>");
    }

    #[test]
    fn niche_facts_hold() {
        // These are guaranteed by the std docs, not just observed.
        assert_eq!(size_of::<Option<&u8>>(), size_of::<&u8>());
        assert_eq!(size_of::<Option<Box<u8>>>(), size_of::<Box<u8>>());
        assert_eq!(size_of::<Option<NonZeroU32>>(), size_of::<u32>());
        assert_eq!(size_of::<Option<Ordering>>(), 1);
    }

    #[test]
    fn ticket_id_is_free_in_option() {
        assert_eq!(size_of::<Option<TicketId>>(), 4);
        assert_eq!(TicketId::new(0), None);
        let t = TicketId::new(7).unwrap();
        assert_eq!(t.get(), 7);
        assert_eq!(t.next().map(TicketId::get), Some(8));
        assert_eq!(TicketId::new(u32::MAX).unwrap().next(), None);
        assert!(TicketId::new(1) < TicketId::new(2));
    }

    #[test]
    fn opcode_roundtrip() {
        assert_eq!(size_of::<Opcode>(), 1);
        for op in [
            Opcode::Nop,
            Opcode::Push,
            Opcode::Pop,
            Opcode::Add,
            Opcode::Sub,
            Opcode::Halt,
        ] {
            assert_eq!(Opcode::from_byte(op.to_byte()), Some(op));
        }
        assert_eq!(Opcode::Add.to_byte(), 0x10);
        assert_eq!(Opcode::Halt.to_byte(), 0xFF);
        assert_eq!(Opcode::from_byte(0x03), None);
        assert_eq!(Opcode::from_byte(0x12), None);
    }

    #[test]
    fn decode_program() {
        assert_eq!(
            decode(&[0x01, 0x01, 0x10, 0xFF]),
            Ok(vec![Opcode::Push, Opcode::Push, Opcode::Add, Opcode::Halt])
        );
        assert_eq!(decode(&[]), Ok(vec![]));
        assert_eq!(decode(&[0x00, 0x02, 0x42, 0x99]), Err(2));
    }
}
