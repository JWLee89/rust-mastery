// Make it compile: a stack-allocated, fixed-capacity vector (like ex05's ArrayVec).
// Run: rustc --edition 2024 --crate-type lib broken/b03_array_repeat_needs_copy.rs
// Expected error: E0277 (the trait bound `T: Copy` is not satisfied) on `[T::default(); N]`
// Goal: make it compile in the simplest way that keeps it allocation-free, and explain why a
// repeat expression `[expr; N]` needs `Copy` (or a const). Bonus: name the std function that
// builds `[T; N]` from a closure without requiring Copy.

pub struct ArrayVec<T: Default, const N: usize> {
    items: [T; N],
    len: usize,
}

impl<T: Default, const N: usize> ArrayVec<T, N> {
    pub fn new() -> Self {
        Self { items: [T::default(); N], len: 0 }
    }

    pub fn push(&mut self, v: T) -> Result<(), T> {
        if self.len == N {
            return Err(v);
        }
        self.items[self.len] = v;
        self.len += 1;
        Ok(())
    }
}
