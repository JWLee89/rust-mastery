//! b11 fixed. Reading a union field reinterprets bytes and the compiler doesn't track the
//! active field, so it's unsafe (E0133). Here it's sound (every bit pattern is a valid u32),
//! but std already has the safe, zero-cost version.

#[repr(C)]
pub union FloatBits {
    pub float: f32,
    pub bits: u32,
}

pub fn as_bits(x: f32) -> u32 {
    let u = FloatBits { float: x };
    // SAFETY: both fields are 4 bytes and every bit pattern is a valid u32.
    unsafe { u.bits }
}

/// The idiomatic version: no union, no unsafe.
pub fn as_bits_idiomatic(x: f32) -> u32 {
    x.to_bits()
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::as_bits(1.0), 0x3F80_0000);
        assert_eq!(super::as_bits(-0.0), super::as_bits_idiomatic(-0.0));
    }
}
