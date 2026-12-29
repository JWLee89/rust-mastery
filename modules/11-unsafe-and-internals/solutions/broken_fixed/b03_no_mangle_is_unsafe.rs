//! b03 fixed. `no_mangle` (and `export_name`, `link_section`) can cause UB through symbol
//! clashes the compiler can't see, so edition 2024 requires `#[unsafe(...)]`.

#[unsafe(no_mangle)]
pub extern "C" fn m11_add(a: i32, b: i32) -> i32 {
    a.wrapping_add(b)
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::m11_add(2, 3), 5);
    }
}
