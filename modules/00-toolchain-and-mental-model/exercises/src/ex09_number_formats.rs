//! # ex09 — Hex, binary, octal, and back again  (★★)
//!
//! **Goal:** master radix formatting — you'll read hex dumps, bit flags and
//! addresses constantly in systems work (and in module 11's memory layouts).
//!
//! **Concepts:** `{:x} {:X} {:b} {:o}`, the `#` flag, zero-padded width with prefix,
//! `str::strip_prefix`, `u32::from_str_radix`, `Result::ok`, `count_ones`.
//!
//! **Hints:**
//! 1. `{:#x}` adds `0x`. With a width, the prefix counts toward it: `{:#04X}`.
//! 2. `{:08b}` pads binary to 8 digits.
//! 3. `s.strip_prefix("0x")` returns `Option<&str>`; chain with `.or_else(...)` and `.unwrap_or(s)`.
//! 4. `u32::from_str_radix(digits, 16)` — then `.ok()`.
//!
//! **Run:** `cargo test -p m00-exercises ex09`

/// `255 -> "0xff"` (lowercase, `0x` prefix, no padding).
pub fn to_hex(n: u32) -> String {
    todo!()
}

/// `15 -> "0x0F"`: prefix + exactly two UPPERCASE hex digits.
pub fn to_hex_byte_upper(n: u8) -> String {
    todo!()
}

/// `5 -> "00000101"`: exactly 8 binary digits.
pub fn to_bits(n: u8) -> String {
    todo!()
}

/// `8 -> "0o10"`.
pub fn to_octal(n: u32) -> String {
    todo!()
}

/// Parses hex with optional `0x`/`0X` prefix. Returns `None` if invalid or too large.
pub fn parse_hex(s: &str) -> Option<u32> {
    todo!()
}

/// Number of set bits in `n`.
pub fn ones(n: u32) -> u32 {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_lower_with_prefix() {
        assert_eq!(to_hex(255), "0xff");
        assert_eq!(to_hex(0), "0x0");
        assert_eq!(to_hex(u32::MAX), "0xffffffff");
    }

    #[test]
    fn hex_byte_upper_padded() {
        assert_eq!(to_hex_byte_upper(15), "0x0F");
        assert_eq!(to_hex_byte_upper(0), "0x00");
        assert_eq!(to_hex_byte_upper(255), "0xFF");
    }

    #[test]
    fn bits_padded_to_eight() {
        assert_eq!(to_bits(5), "00000101");
        assert_eq!(to_bits(0), "00000000");
        assert_eq!(to_bits(255), "11111111");
        assert_eq!(to_bits(128), "10000000");
    }

    #[test]
    fn octal_with_prefix() {
        assert_eq!(to_octal(8), "0o10");
        assert_eq!(to_octal(0o755), "0o755");
    }

    #[test]
    fn parse_hex_variants() {
        assert_eq!(parse_hex("0xff"), Some(255));
        assert_eq!(parse_hex("0XFF"), Some(255));
        assert_eq!(parse_hex("ff"), Some(255));
        assert_eq!(parse_hex("DeadBeef"), Some(0xDEAD_BEEF));
    }

    #[test]
    fn parse_hex_invalid() {
        assert_eq!(parse_hex("0xg1"), None);
        assert_eq!(parse_hex(""), None);
        assert_eq!(parse_hex("0x"), None);
        assert_eq!(parse_hex("1_0000_0000"), None);
        // Too big for u32.
        assert_eq!(parse_hex("100000000"), None);
    }

    #[test]
    fn round_trip() {
        for n in [0_u32, 1, 42, 0xABCD, u32::MAX] {
            assert_eq!(parse_hex(&to_hex(n)), Some(n));
        }
    }

    #[test]
    fn count_ones() {
        assert_eq!(ones(0), 0);
        assert_eq!(ones(0b1011), 3);
        assert_eq!(ones(u32::MAX), 32);
    }
}
