//! # ex09 — lifetime bounds (`T: 'a`), trait-object lifetimes, and `impl Trait` capture rules
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** write signatures where the *bounds* carry the lesson:
//! - `T: 'a` — "every borrow inside T outlives `'a`" — needed to store a `T` in a `'a`-bounded box;
//! - `Box<dyn Trait + 'a>` — overriding the default `'static` object lifetime;
//! - edition 2024 `impl Trait` captures *all* in-scope lifetimes; `+ use<..>` narrows that.
//!
//! **Concepts:** outlives bounds, implied bounds (`&'a T` implies `T: 'a`), default object
//! lifetime rules, precise capturing (`use<>`), E0310/E0309 "the parameter type `T` may not live
//! long enough".
//!
//! **Hints:**
//! 1. `Bag<'a>` holds `Vec<Box<dyn Display + 'a>>`. `push<T: Display + 'a>` — remove `+ 'a`
//!    and read the error!
//! 2. `boxed_iter` must spell `+ 'a` on the trait object or it means `+ 'static`.
//! 3. `index_range(v)` returns `0..v.len()`: it does not need the borrow, so say `+ use<T>`
//!    (today `use<..>` must still list every type parameter in scope; only lifetimes can be left out).
//! 4. `lines_containing<'t>(text, needle) -> impl Iterator<Item=&'t str> + use<'t>` — the
//!    iterator may NOT keep borrowing `needle`, so clone it into the closure.
//!
//! **Run:** `cargo test -p m07-exercises ex09`

use std::fmt::Display;

/// A heterogeneous bag of displayable things that may borrow data living at least `'a`.
#[derive(Default)]
pub struct Bag<'a> {
    items: Vec<Box<dyn Display + 'a>>,
}

impl<'a> Bag<'a> {
    pub fn new() -> Self {
        Bag { items: Vec::new() }
    }

    /// `T: 'a` is REQUIRED: we are about to erase T into `dyn Display + 'a`, so T must not
    /// contain any borrow that could expire before `'a`. Without it: error[E0309].
    pub fn push<T: Display + 'a>(&mut self, item: T) {
        self.items.push(Box::new(item));
    }

    /// All items rendered and joined by `", "`.
    pub fn render(&self) -> String {
        self.items
            .iter()
            .map(|d| d.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Type-erased iterator over a borrowed slice. `+ 'a` overrides the default `+ 'static`
/// (a `Box<dyn Trait>` in a return type with no lifetime means `Box<dyn Trait + 'static>`).
pub fn boxed_iter<'a, T>(v: &'a [T], reverse: bool) -> Box<dyn Iterator<Item = &'a T> + 'a> {
    // Two different concrete iterator types -> boxing gives them one type (dynamic dispatch).
    if reverse {
        Box::new(v.iter().rev())
    } else {
        Box::new(v.iter())
    }
}

/// A greeter closure that borrows `name`. Same lesson for `dyn Fn`.
pub fn make_greeter<'a>(name: &'a str) -> Box<dyn Fn(&str) -> String + 'a> {
    Box::new(move |greeting| format!("{greeting}, {name}!"))
}

/// `0..v.len()`. The hidden type `Range<usize>` holds no borrow, so we opt OUT of capturing
/// the input lifetime with `use<>`; callers can drop `v` and keep iterating.
pub fn index_range<T>(v: &[T]) -> impl Iterator<Item = usize> + use<T> {
    0..v.len()
}

/// Lines of `text` containing `needle`. The result borrows ONLY `text` (`use<'t>`), so the
/// closure must own its own copy of the needle.
pub fn lines_containing<'t>(
    text: &'t str,
    needle: &str,
) -> impl Iterator<Item = &'t str> + use<'t> {
    let needle = needle.to_owned(); // one small allocation buys independence from the caller's needle
    text.lines().filter(move |l| l.contains(needle.as_str()))
}

/// A borrowed wrapper. The bound `T: 'a` is IMPLIED by the field type `&'a T` (since 2018 you
/// don't have to write it), and `?Sized` lets `T = str` or `T = [u8]`.
#[derive(Debug, Clone, Copy)]
pub struct Ref<'a, T: ?Sized>(pub &'a T);

impl<'a, T: ?Sized + Display> Ref<'a, T> {
    /// Returns the inner reference with its FULL lifetime `'a` (not tied to `&self`).
    pub fn get(&self) -> &'a T {
        self.0
    }

    pub fn shout(&self) -> String {
        self.0.to_string().to_uppercase()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bag_holds_owned_and_borrowed() {
        let local = String::from("borrowed");
        let mut bag = Bag::new();
        assert!(bag.is_empty());
        bag.push(1);
        bag.push(2.5);
        bag.push(&local); // &String: Display + 'a where 'a <= local's scope
        bag.push(String::from("owned"));
        assert_eq!(bag.len(), 4);
        assert_eq!(bag.render(), "1, 2.5, borrowed, owned");
    }

    #[test]
    fn empty_bag_renders_empty() {
        assert_eq!(Bag::new().render(), "");
    }

    #[test]
    fn boxed_iter_both_directions() {
        let v = vec![1, 2, 3];
        assert_eq!(
            boxed_iter(&v, false).copied().collect::<Vec<_>>(),
            [1, 2, 3]
        );
        assert_eq!(boxed_iter(&v, true).copied().collect::<Vec<_>>(), [3, 2, 1]);
        let e: [u8; 0] = [];
        assert_eq!(boxed_iter(&e, true).count(), 0);
    }

    #[test]
    fn greeter_borrows_name() {
        let name = String::from("Ferris");
        let g = make_greeter(&name);
        assert_eq!(g("Hello"), "Hello, Ferris!");
        assert_eq!(g("Bye"), "Bye, Ferris!");
    }

    #[test]
    fn index_range_outlives_input() {
        let it;
        {
            let v = vec!["a", "b", "c"];
            it = index_range(&v);
        }
        assert_eq!(it.collect::<Vec<_>>(), [0, 1, 2]);
    }

    #[test]
    fn lines_containing_outlives_needle() {
        let text = String::from("apple pie\nbanana\npineapple\ncherry");
        let it;
        {
            let needle = String::from("apple");
            it = lines_containing(&text, &needle);
        }
        assert_eq!(it.collect::<Vec<_>>(), ["apple pie", "pineapple"]);
        assert_eq!(lines_containing("", "x").count(), 0);
    }

    #[test]
    fn ref_wrapper_unsized_and_long_get() {
        let s = String::from("hi");
        let inner;
        {
            let r: Ref<'_, str> = Ref(s.as_str());
            assert_eq!(r.shout(), "HI");
            inner = r.get();
        }
        assert_eq!(inner, "hi");
        assert_eq!(Ref(&5).shout(), "5");
    }
}
