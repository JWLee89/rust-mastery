//! b09 — `*mut T` makes a type invariant, which breaks lifetime shortening
//!
//! Task: make `shorten` compile by changing *only the field types* of `Ptr<T>` so the
//! type becomes covariant in `T`, while it still holds a non-null raw pointer.
//! Run:  rustc --edition 2024 --crate-type lib broken/b09_raw_pointer_invariance.rs
//!
//! Hint 1: `*mut T` is invariant in `T` (like `&mut T`); `*const T` and `NonNull<T>` are
//!         covariant.
//! Hint 2: This is why std's `Box`, `Vec` and `Rc` are built on `NonNull<T>`, plus
//!         `PhantomData<T>` to tell drop check they own a `T`.

pub struct Ptr<T> {
    raw: *mut T,
}

impl<T> Ptr<T> {
    pub fn new(r: &mut T) -> Self {
        Ptr { raw: r }
    }
}

pub fn shorten<'short, 'long: 'short>(p: Ptr<&'long str>) -> Ptr<&'short str> {
    p
}
