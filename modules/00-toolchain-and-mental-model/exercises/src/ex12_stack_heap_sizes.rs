//! # ex12 — Stack vs heap: sizes and locations (first intuition)  (★★)
//!
//! **Goal:** predict `std::mem::size_of` for common types and say where their bytes
//! live. This is the seed of the mental model that modules 02, 08 and 11 build on.
//! Assume a 64-bit target (pointer = 8 bytes). **Predict first, then run.**
//!
//! **Concepts:** stack vs heap vs static data, fat pointers (`&str`), the
//! `String`/`Vec` header (ptr, cap, len), `Box`, zero-sized types, the niche
//! optimization (`Option<Box<T>>`), alignment padding.
//!
//! **Hints:**
//! 1. `&str` = pointer + length.
//! 2. `String` and `Vec<T>` = pointer + capacity + length, regardless of `T` or length.
//! 3. A `Box<T>` can never be null. How could `Option` use that?
//! 4. `(u8, u32)`: the `u32` must sit at an address divisible by 4.
//!
//! **Run:** `cargo test -p m00-exercises ex12`

/// Where a value's bytes live.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Location {
    Stack,
    Heap,
    StaticData,
}

/// Predict `size_of::<i32>()`.
pub fn size_i32() -> usize {
    todo!()
}
/// Predict `size_of::<char>()`.
pub fn size_char() -> usize {
    todo!()
}
/// Predict `size_of::<bool>()`.
pub fn size_bool() -> usize {
    todo!()
}
/// Predict `size_of::<()>()`.
pub fn size_unit() -> usize {
    todo!()
}
/// Predict `size_of::<&str>()`.
pub fn size_str_ref() -> usize {
    todo!()
}
/// Predict `size_of::<String>()`.
pub fn size_string() -> usize {
    todo!()
}
/// Predict `size_of::<Vec<u64>>()`.
pub fn size_vec_u64() -> usize {
    todo!()
}
/// Predict `size_of::<Box<i32>>()`.
pub fn size_box_i32() -> usize {
    todo!()
}
/// Predict `size_of::<Option<Box<i32>>>()`.
pub fn size_option_box_i32() -> usize {
    todo!()
}
/// Predict `size_of::<Option<i32>>()`.
pub fn size_option_i32() -> usize {
    todo!()
}
/// Predict `size_of::<[u8; 16]>()`.
pub fn size_array_u8_16() -> usize {
    todo!()
}
/// Predict `size_of::<(u8, u32)>()`.
pub fn size_tuple_u8_u32() -> usize {
    todo!()
}

/// Where do the bytes of `"hello"` (a string literal) live?
pub fn literal_bytes_location() -> Location {
    todo!()
}
/// `let v = vec![1, 2, 3];` inside a function — where do the 3 elements live?
pub fn vec_elements_location() -> Location {
    todo!()
}
/// Same `v` — where does its (ptr, cap, len) header live?
pub fn vec_header_location() -> Location {
    todo!()
}
/// `let x: i32 = 5;` inside a function — where does x live?
pub fn local_i32_location() -> Location {
    todo!()
}
/// `let b = Box::new(5);` — where does the 5 live?
pub fn boxed_value_location() -> Location {
    todo!()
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
