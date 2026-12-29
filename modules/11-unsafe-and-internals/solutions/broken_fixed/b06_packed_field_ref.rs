//! b06 fixed. In a `repr(packed)` struct, `len` sits at offset 1, so `&w.len` would be a
//! misaligned `&u32`, which is UB to even create (E0793). Copy the field out by value instead;
//! the compiler then emits an unaligned load.

#[repr(C, packed)]
pub struct Wire {
    pub tag: u8,
    pub len: u32,
    pub kind: u16,
}

fn add_ref(acc: u32, x: &u32) -> u32 {
    acc.wrapping_add(*x)
}

pub fn checksum(w: &Wire) -> u32 {
    let len = w.len; // a by-value copy into an aligned local
    add_ref(u32::from(w.tag), &len)
    // Raw-pointer alternative: `unsafe { (&raw const w.len).read_unaligned() }`
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works() {
        assert_eq!(size_of::<Wire>(), 7);
        let w = Wire { tag: 1, len: 10, kind: 0 };
        assert_eq!(checksum(&w), 11);
    }
}
