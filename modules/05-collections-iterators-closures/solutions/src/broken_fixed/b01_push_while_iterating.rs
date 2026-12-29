//! b01 — E0502: pushing to a Vec while iterating over it.
//!
//! **Why it fails:** `v.iter()` holds a shared borrow of the Vec for the whole loop. `push` needs
//! `&mut Vec`, and may *reallocate* the buffer — which would leave the iterator's internal
//! pointer dangling (the classic C++ iterator-invalidation bug, or Java's
//! ConcurrentModificationException at runtime). Rust rejects it at compile time.
//!
//! **Fix:** compute the new elements first (collect into a temporary), then `extend`.
//! Only the *new* items are copied, not the whole Vec. An index loop over `0..original_len`
//! also works (`for i in 0..n { let x = v[i]; if .. { v.push(x * 2) } }`), because indexing
//! re-borrows on every iteration instead of holding one long borrow.

pub fn append_doubles(v: &mut Vec<i32>) {
    let doubles: Vec<i32> = v.iter().filter(|&&x| x % 2 == 0).map(|&x| x * 2).collect();
    v.extend(doubles);
}

#[cfg(test)]
mod tests {
    #[test]
    fn appends_doubles_of_original_evens_only() {
        let mut v = vec![1, 2, 3, 4];
        super::append_doubles(&mut v);
        assert_eq!(v, vec![1, 2, 3, 4, 4, 8]);
    }
}
