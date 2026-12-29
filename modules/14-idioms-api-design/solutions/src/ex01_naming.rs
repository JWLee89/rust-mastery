//! # ex01 — Naming like the standard library
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Goal:** implement a small colour type and a collection type whose method names follow the
//! Rust API Guidelines (C-CONV, C-GETTER, C-ITER, C-CTOR), so a reader can predict the *cost* and
//! *ownership* of each call from its name alone.
//!
//! | prefix    | cost      | ownership                                   | std example            |
//! |-----------|-----------|---------------------------------------------|------------------------|
//! | `as_`     | free      | borrowed -> borrowed                        | `str::as_bytes`        |
//! | `to_`     | expensive | borrowed -> owned (or Copy -> Copy by value)| `str::to_lowercase`    |
//! | `into_`   | variable  | owned -> owned (consumes `self`)            | `String::into_bytes`   |
//!
//! Getters have **no** `get_` prefix (`r()`, not `get_r()`); iteration is `iter()` / `iter_mut()`
//! / `into_iter()`; constructors are `new` plus `from_*` / `with_*` variants.
//!
//! **Concepts:** conversion prefixes, getters, `From` both directions, `IntoIterator` for `&T`,
//! `&mut T` and `T`, `len` + `is_empty` (clippy `len_without_is_empty`).
//!
//! **Hints (progressive):**
//! 1. `Rgb` wraps a `[u8; 3]`, so `as_bytes` can return `&[u8; 3]` with no work at all.
//! 2. `to_hex` allocates a `String`: `format!("#{r:02x}{g:02x}{b:02x}")`.
//! 3. `from_hex` should accept exactly `#rrggbb`; use `u8::from_str_radix(&s[1..3], 16).ok()?`.
//!    Validate first that all six digits are `is_ascii_hexdigit()`: that makes byte slicing safe,
//!    and it matters because `from_str_radix("+f", 16)` is `Ok(15)` (a leading `+` is accepted).
//! 4. For `IntoIterator for &'a Palette`, the `IntoIter` type is `std::slice::Iter<'a, Rgb>`.
//!
//! **Run:** `cargo test -p m14-exercises ex01`

/// An sRGB colour. `Copy` because it is 3 bytes: passing it by value is cheaper than a pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rgb([u8; 3]);

impl Rgb {
    /// `const fn` so colours can be `const`s.
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb([r, g, b])
    }

    /// Parse `#rrggbb` (case-insensitive). Returns `None` for anything else.
    pub fn from_hex(s: &str) -> Option<Self> {
        // Guard first. Checking every byte is a hex digit also makes slicing safe (all ASCII, so
        // every index is a char boundary) AND rejects "+f": `from_str_radix` accepts a leading '+'!
        let digits = s.strip_prefix('#')?;
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
        Some(Rgb::new(channel(1)?, channel(3)?, channel(5)?))
    }

    /// Getter: no `get_` prefix (C-GETTER).
    pub const fn r(self) -> u8 {
        self.0[0]
    }
    pub const fn g(self) -> u8 {
        self.0[1]
    }
    pub const fn b(self) -> u8 {
        self.0[2]
    }

    /// `as_`: free, borrowed -> borrowed. Just hands out a reference to what we already store.
    pub const fn as_bytes(&self) -> &[u8; 3] {
        &self.0
    }

    /// `to_`: does real work and allocates, borrowed -> owned.
    pub fn to_hex(&self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// `to_` on a `Copy` type takes `self` by value (C-CONV): owned -> owned, does work.
    /// Integer luma approximation: (299 R + 587 G + 114 B) / 1000.
    pub fn to_grayscale(self) -> Rgb {
        let [r, g, b] = self.0.map(u32::from);
        let y = (299 * r + 587 * g + 114 * b) / 1000;
        // y <= 255 because the weights sum to 1000; `try_from` documents the invariant anyway.
        let y = u8::try_from(y).unwrap_or(u8::MAX);
        Rgb::new(y, y, y)
    }

    /// `with_`: builder-ish "copy with one field changed". Must be used, or it's a no-op.
    #[must_use = "with_red returns a new colour; it does not modify self"]
    pub const fn with_red(self, r: u8) -> Rgb {
        Rgb([r, self.0[1], self.0[2]])
    }

    /// `into_`: consumes self. For a Copy type it's still the honest name for "give me the guts".
    pub const fn into_inner(self) -> [u8; 3] {
        self.0
    }
}

// `From` in both directions: callers get `.into()` for free (never implement `Into` directly).
impl From<[u8; 3]> for Rgb {
    fn from(bytes: [u8; 3]) -> Self {
        Rgb(bytes)
    }
}

impl From<Rgb> for [u8; 3] {
    fn from(c: Rgb) -> Self {
        c.0
    }
}

/// An ordered collection of colours.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Palette {
    colors: Vec<Rgb>,
}

impl Palette {
    pub fn new() -> Self {
        Self::default()
    }

    /// `with_capacity` mirrors `Vec::with_capacity`: same name, same meaning.
    pub fn with_capacity(n: usize) -> Self {
        Palette {
            colors: Vec::with_capacity(n),
        }
    }

    pub fn push(&mut self, c: Rgb) {
        self.colors.push(c);
    }

    pub fn len(&self) -> usize {
        self.colors.len()
    }

    /// clippy::len_without_is_empty fires if you add a public `len` without this.
    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
    }

    /// Returning the concrete `slice::Iter` (instead of `impl Iterator`) gives callers
    /// `DoubleEndedIterator`, `ExactSizeIterator`, `Clone`... for free.
    pub fn iter(&self) -> std::slice::Iter<'_, Rgb> {
        self.colors.iter()
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, Rgb> {
        self.colors.iter_mut()
    }

    /// Borrowed view: callers that only read should not need to know we use a Vec.
    pub fn as_slice(&self) -> &[Rgb] {
        &self.colors
    }

    pub fn into_vec(self) -> Vec<Rgb> {
        self.colors
    }
}

// The three IntoIterator impls make `for c in &p`, `for c in &mut p`, `for c in p` all work.
impl<'a> IntoIterator for &'a Palette {
    type Item = &'a Rgb;
    type IntoIter = std::slice::Iter<'a, Rgb>;
    fn into_iter(self) -> Self::IntoIter {
        self.colors.iter()
    }
}

impl<'a> IntoIterator for &'a mut Palette {
    type Item = &'a mut Rgb;
    type IntoIter = std::slice::IterMut<'a, Rgb>;
    fn into_iter(self) -> Self::IntoIter {
        self.colors.iter_mut()
    }
}

impl IntoIterator for Palette {
    type Item = Rgb;
    type IntoIter = std::vec::IntoIter<Rgb>;
    fn into_iter(self) -> Self::IntoIter {
        self.colors.into_iter()
    }
}

// FromIterator makes `.collect::<Palette>()` work: a collection type should support it (C-COLLECT).
impl FromIterator<Rgb> for Palette {
    fn from_iter<I: IntoIterator<Item = Rgb>>(iter: I) -> Self {
        Palette {
            colors: iter.into_iter().collect(),
        }
    }
}

impl Extend<Rgb> for Palette {
    fn extend<I: IntoIterator<Item = Rgb>>(&mut self, iter: I) {
        self.colors.extend(iter);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn getters_and_as_bytes() {
        let c = Rgb::new(10, 20, 30);
        assert_eq!((c.r(), c.g(), c.b()), (10, 20, 30));
        assert_eq!(c.as_bytes(), &[10, 20, 30]);
    }

    #[test]
    fn const_constructor_works_in_const() {
        const RED: Rgb = Rgb::new(255, 0, 0);
        assert_eq!(RED.r(), 255);
    }

    #[test]
    fn to_hex_is_lowercase_and_padded() {
        assert_eq!(Rgb::new(255, 0, 10).to_hex(), "#ff000a");
        assert_eq!(Rgb::new(0, 0, 0).to_hex(), "#000000");
    }

    #[test]
    fn from_hex_roundtrip_and_case() {
        assert_eq!(Rgb::from_hex("#FF000a"), Some(Rgb::new(255, 0, 10)));
        let c = Rgb::new(1, 2, 3);
        assert_eq!(Rgb::from_hex(&c.to_hex()), Some(c));
    }

    #[test]
    fn from_hex_rejects_bad_input() {
        for bad in [
            "", "#", "ff000a", "#ff000", "#ff000aa", "#gg0000", "#ff00é", "#+f0000",
        ] {
            assert_eq!(Rgb::from_hex(bad), None, "input {bad:?}");
        }
    }

    #[test]
    fn grayscale() {
        assert_eq!(
            Rgb::new(255, 255, 255).to_grayscale(),
            Rgb::new(255, 255, 255)
        );
        assert_eq!(Rgb::new(0, 0, 0).to_grayscale(), Rgb::new(0, 0, 0));
        // 299*100/1000 = 29 (integer division)
        assert_eq!(Rgb::new(100, 0, 0).to_grayscale(), Rgb::new(29, 29, 29));
    }

    #[test]
    fn with_red_and_into_inner() {
        let c = Rgb::new(1, 2, 3);
        let d = c.with_red(9);
        assert_eq!(
            c.into_inner(),
            [1, 2, 3],
            "with_red must not modify the original"
        );
        assert_eq!(d.into_inner(), [9, 2, 3]);
    }

    #[test]
    fn from_conversions_both_ways() {
        let c: Rgb = [7, 8, 9].into();
        let back: [u8; 3] = c.into();
        assert_eq!(back, [7, 8, 9]);
    }

    #[test]
    fn palette_len_is_empty_push() {
        let mut p = Palette::new();
        assert!(p.is_empty());
        p.push(Rgb::new(1, 1, 1));
        assert_eq!(p.len(), 1);
        assert!(!p.is_empty());
        assert!(Palette::with_capacity(8).is_empty());
    }

    #[test]
    fn palette_three_ways_to_iterate() {
        let mut p: Palette = [[1, 0, 0], [2, 0, 0]].into_iter().map(Rgb::from).collect();
        let reds: Vec<u8> = (&p).into_iter().map(|c| c.r()).collect();
        assert_eq!(reds, [1, 2]);
        for c in &mut p {
            *c = c.with_red(c.r() * 10);
        }
        assert_eq!(p.iter().rev().map(|c| c.r()).collect::<Vec<_>>(), [20, 10]);
        assert_eq!(p.iter().len(), 2, "iter() should be ExactSizeIterator");
        for c in p.iter_mut() {
            *c = Rgb::default();
        }
        let owned: Vec<Rgb> = p.into_iter().collect();
        assert_eq!(owned, [Rgb::default(), Rgb::default()]);
    }

    #[test]
    fn palette_extend_as_slice_into_vec() {
        let mut p = Palette::new();
        p.extend([Rgb::new(1, 2, 3), Rgb::new(4, 5, 6)]);
        assert_eq!(p.as_slice().len(), 2);
        assert_eq!(p.into_vec()[1], Rgb::new(4, 5, 6));
    }
}
