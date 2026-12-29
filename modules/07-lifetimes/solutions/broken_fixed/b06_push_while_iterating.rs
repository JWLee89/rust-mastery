//! b06 fixed. `v.iter()` holds `&*v` for the whole loop; `push` needs `&mut *v` and may
//! reallocate, which would leave the iterator pointing at freed memory (iterator invalidation,
//! a classic C++ bug). Two sound designs:

/// 1. Compute first (shared borrow ends), then mutate. One temporary allocation.
pub fn double_evens(v: &mut Vec<i32>) {
    let extra: Vec<i32> = v.iter().filter(|x| *x % 2 == 0).map(|x| x * 2).collect();
    v.extend(extra);
}

/// 2. Index over the ORIGINAL length: each `v[i]` read is a short borrow that ends before the
///    `push`. No temporary Vec. (`clippy::needless_range_loop` does not fire here because we
///    mutate `v` inside the loop.)
pub fn double_evens_by_index(v: &mut Vec<i32>) {
    let n = v.len();
    for i in 0..n {
        let x = v[i]; // copy out: i32 is Copy
        if x % 2 == 0 {
            v.push(x * 2);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_agree() {
        let mut a = vec![1, 2, 3, 4];
        let mut b = a.clone();
        super::double_evens(&mut a);
        super::double_evens_by_index(&mut b);
        assert_eq!(a, [1, 2, 3, 4, 4, 8]);
        assert_eq!(a, b);
    }
}
