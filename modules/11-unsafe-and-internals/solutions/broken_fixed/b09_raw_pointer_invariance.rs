//! b09 fixed. `*mut T` is invariant in `T`, so `Ptr<&'long str>` couldn't become
//! `Ptr<&'short str>`. `NonNull<T>` is covariant (like `*const T`), which is what an owning or
//! shared pointer wants. (A type handing out `&mut T` to a *borrowed* T would need
//! invariance; then you'd keep `*mut T` or add `PhantomData<&'a mut T>`.)

use std::marker::PhantomData;
use std::ptr::NonNull;

pub struct Ptr<T> {
    raw: NonNull<T>,
    _marker: PhantomData<T>,
}

impl<T> Ptr<T> {
    pub fn new(r: &mut T) -> Self {
        Ptr {
            raw: NonNull::from(r),
            _marker: PhantomData,
        }
    }
}

pub fn shorten<'short, 'long: 'short>(p: Ptr<&'long str>) -> Ptr<&'short str> {
    p
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        let mut s: &'static str = "hi";
        let _p = super::shorten(super::Ptr::new(&mut s));
    }
}
