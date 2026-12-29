//! b07 fixed. Indexing `v[i]` borrows (from the checker's point of view) the WHOLE slice: it does
//! not evaluate `from != to`. `split_at_mut` proves disjointness structurally (it is implemented
//! with a little `unsafe` inside std, audited once, used everywhere).

pub fn transfer(v: &mut [i64], from: usize, to: usize, amount: i64) {
    assert!(from < to);
    let (left, right) = v.split_at_mut(to); // left = [0, to), right = [to, len)
    let a = &mut left[from];
    let b = &mut right[0];
    *a -= amount;
    *b += amount;
}

/// Modern alternative (Rust 1.86+): runtime-checked disjoint borrows of any indices.
pub fn transfer_any(v: &mut [i64], from: usize, to: usize, amount: i64) {
    let [a, b] = v
        .get_disjoint_mut([from, to])
        .expect("distinct, in-bounds indices");
    *a -= amount;
    *b += amount;
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        let mut v = [10, 0, 0];
        super::transfer(&mut v, 0, 2, 4);
        assert_eq!(v, [6, 0, 4]);
        super::transfer_any(&mut v, 2, 1, 1);
        assert_eq!(v, [6, 1, 3]);
    }
}
