//! Solution: ex09 — Hex, binary, octal, and back again.
//!
//! Alternative approaches: `parse_hex` could use `s.strip_prefix("0x").unwrap_or(s)`
//! to accept both forms; we deliberately accept either `0x` or `0X`.

/// 255 -> "0xff"
pub fn to_hex(n: u32) -> String {
    // `#` adds the `0x` prefix.
    format!("{n:#x}")
}

/// 15 -> "0x0F" (always 2 uppercase hex digits after the prefix)
pub fn to_hex_byte_upper(n: u8) -> String {
    // Width 4 counts the "0x" prefix too, so 2 digits remain; `0` pads with zeros
    // *after* the prefix.
    format!("{n:#04X}")
}

/// 5 -> "00000101"
pub fn to_bits(n: u8) -> String {
    format!("{n:08b}")
}

/// 8 -> "0o10"
pub fn to_octal(n: u32) -> String {
    format!("{n:#o}")
}

/// "0xff" / "0XFF" / "ff" -> Some(255); invalid -> None
pub fn parse_hex(s: &str) -> Option<u32> {
    let digits = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    // `from_str_radix` returns Result; `.ok()` turns it into Option (drops the error).
    u32::from_str_radix(digits, 16).ok()
}

/// Number of 1 bits.
pub fn ones(n: u32) -> u32 {
    // Compiles to a single `popcnt`/`cnt` instruction on targets that have one —
    // much faster than a manual loop over bits.
    n.count_ones()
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
