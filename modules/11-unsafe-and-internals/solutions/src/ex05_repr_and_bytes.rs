//! # ex05: `repr(u8)`, `repr(transparent)`, `repr(C)` and bytes ★★
//!
//! **Goal:** convert between raw bytes and typed values *soundly*: validate before you
//! reinterpret, and only reinterpret types whose layout is guaranteed.
//!
//! **Concepts:** `repr(u8)` enums and `as u8`, `TryFrom<u8>`, why `transmute::<u8, Opcode>`
//! on unchecked input is UB, `repr(transparent)` slice casts, `repr(C)` structs,
//! `read_unaligned`, endianness.
//!
//! **Hints (progressive):**
//! 1. `Opcode::Add as u8` gives the discriminant. The reverse direction needs a `match`
//!    (or a check followed by a transmute).
//! 2. `&[f32]` to `&[Celsius]`: `slice::from_raw_parts(ptr.cast::<Celsius>(), len)`.
//!    Sound because `Celsius` is `repr(transparent)` over `f32`.
//! 3. `Header` is 8 bytes with no padding (4 + 2 + 2). Read it with
//!    `ptr.cast::<Header>().read_unaligned()`, then fix each field's endianness.
//!    Every bit pattern is valid for u32/u16, so reading arbitrary bytes is fine.
//!
//! Run: `cargo test -p m11-exercises ex05`

use std::mem::size_of;
use std::slice;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcode {
    Nop = 0x00,
    Push = 0x01,
    Pop = 0x02,
    Add = 0x10,
    Halt = 0xFF,
}

impl TryFrom<u8> for Opcode {
    type Error = u8;

    /// Returns the offending byte on failure.
    fn try_from(b: u8) -> Result<Self, u8> {
        // A match is the idiom: no unsafe, and rustc compiles it to a range check or a
        // small table. `transmute(b)` without this check would create an invalid enum
        // value for e.g. 0x03: instant UB, even if you never `match` on it.
        Ok(match b {
            0x00 => Opcode::Nop,
            0x01 => Opcode::Push,
            0x02 => Opcode::Pop,
            0x10 => Opcode::Add,
            0xFF => Opcode::Halt,
            other => return Err(other),
        })
    }
}

/// Decode a whole program. On failure, return the *index* of the first bad byte.
pub fn decode_program(bytes: &[u8]) -> Result<Vec<Opcode>, usize> {
    bytes
        .iter()
        .enumerate()
        .map(|(i, &b)| Opcode::try_from(b).map_err(|_| i))
        .collect() // Result<Vec<_>, _>: FromIterator short-circuits on the first Err
}

/// Encode back to bytes: `as u8` on a `repr(u8)` enum is the discriminant.
pub fn encode_program(ops: &[Opcode]) -> Vec<u8> {
    ops.iter().map(|&op| op as u8).collect()
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Celsius(pub f32);

/// Reinterpret a slice of raw `f32` as a slice of `Celsius`, with no copying.
pub fn as_celsius(raw: &[f32]) -> &[Celsius] {
    // SAFETY: `Celsius` is repr(transparent) over `f32`: same size, alignment and
    // validity, so a `[f32]` region is a valid `[Celsius]` region of the same length.
    // The returned slice borrows `raw` (same lifetime via elision).
    unsafe { slice::from_raw_parts(raw.as_ptr().cast::<Celsius>(), raw.len()) }
}

/// A file header as it appears on disk: little-endian, packed into 8 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub magic: u32,
    pub version: u16,
    pub flags: u16,
}

pub const MAGIC: u32 = 0x3131_4D52; // "RM11" when stored little-endian

/// Parse a header from the start of `buf`. Returns `None` if `buf` is too short or the
/// magic number is wrong.
pub fn parse_header(buf: &[u8]) -> Option<Header> {
    // Compile-time proof that there is no padding to worry about.
    const _: () = assert!(size_of::<Header>() == 8);
    if buf.len() < size_of::<Header>() {
        return None;
    }
    // SAFETY: at least 8 bytes are readable (checked). `read_unaligned` because a
    // `&[u8]` is only 1-aligned. Header is repr(C) with only integer fields and no
    // padding, so any 8 bytes form a valid Header.
    let raw = unsafe { buf.as_ptr().cast::<Header>().read_unaligned() };
    let h = Header {
        magic: u32::from_le(raw.magic),
        version: u16::from_le(raw.version),
        flags: u16::from_le(raw.flags),
    };
    (h.magic == MAGIC).then_some(h)
    // Production alternative with zero unsafe:
    //   let magic = u32::from_le_bytes(buf.get(0..4)?.try_into().ok()?); ...
    // It compiles to the same loads. Crates like `zerocopy`/`bytemuck` automate
    // the "any bit pattern is valid" proof with derive macros.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discriminants() {
        assert_eq!(Opcode::Nop as u8, 0);
        assert_eq!(Opcode::Add as u8, 0x10);
        assert_eq!(Opcode::Halt as u8, 0xFF);
        assert_eq!(size_of::<Opcode>(), 1);
    }

    #[test]
    fn try_from_valid_and_invalid() {
        assert_eq!(Opcode::try_from(0x01), Ok(Opcode::Push));
        assert_eq!(Opcode::try_from(0xFF), Ok(Opcode::Halt));
        assert_eq!(Opcode::try_from(0x03), Err(0x03));
        assert_eq!(Opcode::try_from(0x11), Err(0x11));
    }

    #[test]
    fn every_byte_roundtrips_or_errors() {
        for b in 0..=u8::MAX {
            match Opcode::try_from(b) {
                Ok(op) => assert_eq!(op as u8, b),
                Err(e) => assert_eq!(e, b),
            }
        }
    }

    #[test]
    fn decode_and_encode() {
        let prog = [0x01, 0x01, 0x10, 0x02, 0xFF];
        let ops = decode_program(&prog).unwrap();
        assert_eq!(
            ops,
            [Opcode::Push, Opcode::Push, Opcode::Add, Opcode::Pop, Opcode::Halt]
        );
        assert_eq!(encode_program(&ops), prog);
        assert_eq!(decode_program(&[]), Ok(vec![]));
    }

    #[test]
    fn decode_reports_first_bad_index() {
        assert_eq!(decode_program(&[0x00, 0x01, 0x42, 0x43]), Err(2));
    }

    #[test]
    fn celsius_view_is_zero_copy() {
        let raw = [20.5_f32, -3.0, 100.0];
        let c = as_celsius(&raw);
        assert_eq!(c, [Celsius(20.5), Celsius(-3.0), Celsius(100.0)]);
        assert_eq!(c.as_ptr().cast::<f32>(), raw.as_ptr());
        assert!(as_celsius(&[]).is_empty());
    }

    #[test]
    fn header_parse_ok_at_unaligned_offset() {
        let mut buf = vec![0u8; 1];
        buf.extend_from_slice(b"RM11");
        buf.extend_from_slice(&3u16.to_le_bytes());
        buf.extend_from_slice(&0x8001u16.to_le_bytes());
        buf.push(0xEE); // trailing data is fine
        let h = parse_header(&buf[1..]).unwrap();
        assert_eq!(
            h,
            Header {
                magic: MAGIC,
                version: 3,
                flags: 0x8001
            }
        );
    }

    #[test]
    fn header_rejects_short_or_bad_magic() {
        assert_eq!(parse_header(b"RM11\x01\x00\x00"), None);
        assert_eq!(parse_header(b"XM11\x01\x00\x00\x00"), None);
        assert_eq!(parse_header(&[]), None);
    }
}
