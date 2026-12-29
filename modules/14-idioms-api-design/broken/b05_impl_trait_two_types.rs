// Make it compile: `impl Trait` in return position means ONE concrete type chosen by the callee.
//
// Run: rustc --edition 2024 --crate-type lib broken/b05_impl_trait_two_types.rs
// Expected error: E0308 "`if` and `else` have incompatible types" (two different closure /
//                 adapter types: `Filter<..>` vs `Rev<..>`)
//
// Fix it while still returning a lazy iterator. Options: make both branches the same type,
// return `Box<dyn Iterator<Item = &u32> + '_>`, or use an `Either`-style enum. Prefer the one
// with no allocation if you can find it.

pub fn evens_or_reversed(v: &[u32], evens: bool) -> impl Iterator<Item = &u32> {
    if evens {
        v.iter().filter(|x| *x % 2 == 0)
    } else {
        v.iter().rev()
    }
}
