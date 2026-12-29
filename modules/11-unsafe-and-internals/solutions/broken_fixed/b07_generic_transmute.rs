//! b07 fixed. `transmute` requires sizes known equal *before* monomorphization, and with a
//! generic `N` the compiler can't prove it (E0512). Read the array out through a pointer cast.

use std::mem::MaybeUninit;

pub fn filled<T: Clone, const N: usize>(value: T) -> [T; N] {
    let mut arr: [MaybeUninit<T>; N] = [const { MaybeUninit::uninit() }; N];
    for slot in &mut arr {
        slot.write(value.clone()); // (if clone panics, earlier clones leak: safe, not ideal)
    }
    // SAFETY: every slot was initialized above; `[MaybeUninit<T>; N]` and `[T; N]` have the
    // same layout. `read` makes a bitwise copy, and `arr` is never dropped as `T`s
    // (MaybeUninit has no drop glue), so each element has exactly one owner: the result.
    unsafe { arr.as_ptr().cast::<[T; N]>().read() }
    // Best: no unsafe. `std::array::from_fn(|_| value.clone())`
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        let a: [String; 3] = super::filled(String::from("x"));
        assert_eq!(a, ["x", "x", "x"]);
    }
}
