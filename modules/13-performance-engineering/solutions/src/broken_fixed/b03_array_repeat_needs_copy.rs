//! # b03 — E0277: `[expr; N]` requires `Copy`
//!
//! **Why it fails:** a repeat expression `[x; N]` evaluates `x` *once* and then bit-copies it
//! N times. That is only sound for `Copy` types (or constants, which are re-evaluated per
//! element). A `T: Default` such as `String` must not be duplicated bitwise: two elements would
//! own the same heap buffer and it would be freed twice.
//!
//! **Fixes:** (a) add `T: Copy` (what ex05 does — fine for ids, indices, small numbers);
//! (b) build the array element by element with `std::array::from_fn(|_| T::default())`, which
//! calls the closure N times and needs no `Copy` (shown below); (c) use `MaybeUninit<T>` storage
//! and only initialise up to `len` (what the `arrayvec` crate does; Module 11 material).

pub struct ArrayVec<T: Default, const N: usize> {
    items: [T; N],
    len: usize,
}

impl<T: Default, const N: usize> ArrayVec<T, N> {
    pub fn new() -> Self {
        Self {
            items: std::array::from_fn(|_| T::default()),
            len: 0,
        }
    }

    pub fn push(&mut self, v: T) -> Result<(), T> {
        if self.len == N {
            return Err(v);
        }
        self.items[self.len] = v;
        self.len += 1;
        Ok(())
    }

    pub fn as_slice(&self) -> &[T] {
        &self.items[..self.len]
    }
}

impl<T: Default, const N: usize> Default for ArrayVec<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works_with_non_copy_types() {
        let mut v: ArrayVec<String, 2> = ArrayVec::new();
        v.push("a".into()).unwrap();
        v.push("b".into()).unwrap();
        assert_eq!(v.push("c".into()), Err("c".to_string()));
        assert_eq!(v.as_slice(), ["a", "b"]);
    }
}
