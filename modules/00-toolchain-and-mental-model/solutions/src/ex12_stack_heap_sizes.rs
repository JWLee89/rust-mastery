//! Solution: ex12 — Stack vs heap: sizes and locations (first intuition).
//!
//! Assumes a 64-bit target (pointers are 8 bytes), which is what you are on.
//!
//! ```text
//!   let s = String::from("hi");
//!
//!   STACK (s: 24 bytes)            HEAP (2 bytes, capacity 2)
//!   +-----------+                  +-----+-----+
//!   | ptr  ---------------------->  | 'h' | 'i' |
//!   | cap = 2   |                  +-----+-----+
//!   | len = 2   |
//!   +-----------+
//!
//!   let t: &str = "hi";
//!
//!   STACK (t: 16 bytes)            STATIC DATA (in the binary, read-only)
//!   +-----------+                  +-----+-----+
//!   | ptr  ---------------------->  | 'h' | 'i' |
//!   | len = 2   |                  +-----+-----+
//!   +-----------+
//! ```

/// Where a value's bytes live.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Location {
    Stack,
    Heap,
    StaticData,
}

pub fn size_i32() -> usize {
    4
}
pub fn size_char() -> usize {
    4 // a Unicode scalar value, always 4 bytes (not 1 like C's char)
}
pub fn size_bool() -> usize {
    1
}
pub fn size_unit() -> usize {
    0 // `()` is a zero-sized type (ZST)
}
pub fn size_str_ref() -> usize {
    16 // fat pointer: (ptr, len)
}
pub fn size_string() -> usize {
    24 // (ptr, capacity, len) — the bytes themselves are on the heap
}
pub fn size_vec_u64() -> usize {
    24 // same header shape as String, regardless of element type or count
}
pub fn size_box_i32() -> usize {
    8 // a thin pointer to a heap i32
}
pub fn size_option_box_i32() -> usize {
    8 // niche optimization: Box is never null, so None is encoded as null
}
pub fn size_option_i32() -> usize {
    8 // no niche in i32 (all bit patterns valid) → 4 bytes tag + 4 data
}
pub fn size_array_u8_16() -> usize {
    16 // arrays are inline: N * size_of::<T>(), no header
}
pub fn size_tuple_u8_u32() -> usize {
    8 // 1 + 4 = 5 bytes of data, padded to 8 so the u32 is 4-byte aligned
}

/// Where do the bytes of `"hello"` (a string literal) live?
pub fn literal_bytes_location() -> Location {
    Location::StaticData
}
/// `let v = vec![1, 2, 3];` inside a function — where do the 3 elements live?
pub fn vec_elements_location() -> Location {
    Location::Heap
}
/// Same `v` — where does its (ptr, cap, len) header live?
pub fn vec_header_location() -> Location {
    Location::Stack
}
/// `let x: i32 = 5;` inside a function — where does x live?
pub fn local_i32_location() -> Location {
    Location::Stack
}
/// `let b = Box::new(5);` — where does the 5 live?
pub fn boxed_value_location() -> Location {
    Location::Heap
}

#[cfg(test)]
mod tests {
    use super::*;
    // `size_of` and `size_of_val` are in the prelude since Rust 1.80.

    #[test]
    fn primitive_sizes() {
        assert_eq!(size_i32(), size_of::<i32>());
        assert_eq!(size_char(), size_of::<char>());
        assert_eq!(size_bool(), size_of::<bool>());
        assert_eq!(size_unit(), size_of::<()>());
    }

    #[test]
    fn pointer_like_sizes() {
        assert_eq!(size_str_ref(), size_of::<&str>());
        assert_eq!(size_string(), size_of::<String>());
        assert_eq!(size_vec_u64(), size_of::<Vec<u64>>());
        assert_eq!(size_box_i32(), size_of::<Box<i32>>());
    }

    #[test]
    fn option_sizes() {
        assert_eq!(size_option_box_i32(), size_of::<Option<Box<i32>>>());
        assert_eq!(size_option_i32(), size_of::<Option<i32>>());
    }

    #[test]
    fn inline_aggregate_sizes() {
        assert_eq!(size_array_u8_16(), size_of::<[u8; 16]>());
        assert_eq!(size_tuple_u8_u32(), size_of::<(u8, u32)>());
    }

    #[test]
    fn vec_header_size_is_independent_of_length() {
        let small: Vec<u64> = vec![1];
        let big: Vec<u64> = vec![0; 10_000];
        assert_eq!(size_of_val(&small), size_of_val(&big));
        assert_eq!(size_of_val(&small), size_vec_u64());
    }

    #[test]
    fn locations() {
        assert_eq!(literal_bytes_location(), Location::StaticData);
        assert_eq!(vec_elements_location(), Location::Heap);
        assert_eq!(vec_header_location(), Location::Stack);
        assert_eq!(local_i32_location(), Location::Stack);
        assert_eq!(boxed_value_location(), Location::Heap);
    }
}
