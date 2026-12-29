//! # ex12: `MyRc<T>` and `MyWeak<T>` from scratch ★★★★
//!
//! **Goal:** build a reference-counted pointer with weak references. Learn why std keeps
//! an *implicit* weak reference owned collectively by all strong references, and why
//! dropping the value and freeing the allocation are two separate events.
//!
//! ```text
//!   MyRc<T> ---+                      heap: RcInner<T>
//!   MyRc<T> ---+---> NonNull ----->  +---------------------------+
//!   MyWeak<T> -+                      | strong: Cell<usize> = 2   |
//!                                     | weak:   Cell<usize> = 2   |  (1 real + 1 implicit)
//!                                     | value:  ManuallyDrop<T>   |
//!                                     +---------------------------+
//!   strong -> 0 : drop the value (in place), then release the implicit weak
//!   weak   -> 0 : free the allocation
//! ```
//!
//! **Concepts:** shared ownership with `Cell` counters, `Box::into_raw`/`from_raw` as the
//! allocator, `ManuallyDrop` fields, `PhantomData` for drop check, reentrancy during drop
//! (a value whose destructor drops a weak pointer to itself), `!Send`/`!Sync` by default.
//!
//! **Hints (progressive):**
//! 1. Allocate with `Box::new(RcInner { .. })` then `Box::into_raw` into a `NonNull`.
//!    Free with `drop(Box::from_raw(ptr))`. Because `value` is `ManuallyDrop<T>`, freeing
//!    the box never drops `T` a second time.
//! 2. Strong count hits 0: drop the value with `ManuallyDrop::drop`, *then* decrement
//!    the weak count (the implicit weak). Free only if weak is now 0.
//! 3. Why the implicit weak? If the value's destructor drops the last *real* `MyWeak` to
//!    the same allocation, a naive "free when strong == 0 && weak == 0" frees the memory
//!    from inside `T::drop`, and then `MyRc::drop` frees it again. The implicit weak keeps
//!    the allocation alive until `MyRc::drop` is completely done.
//! 4. `weak_count()` must not show the implicit weak: report `weak - 1` while strong > 0.
//! 5. `MyRc` must be `!Send` (two threads bumping a `Cell` = data race). `NonNull` already
//!    makes it `!Send + !Sync`, so just don't add unsafe impls.
//!
//! Run: `cargo test -p m11-exercises ex12`

use std::cell::Cell;
use std::fmt;
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::ops::Deref;
use std::ptr::NonNull;

struct RcInner<T> {
    strong: Cell<usize>,
    /// Number of `MyWeak`s, **plus one** while any `MyRc` exists.
    weak: Cell<usize>,
    value: ManuallyDrop<T>,
}

pub struct MyRc<T> {
    ptr: NonNull<RcInner<T>>,
    /// Dropping a `MyRc<T>` may drop a `T`; tell drop check.
    _owns: PhantomData<RcInner<T>>,
}

pub struct MyWeak<T> {
    ptr: NonNull<RcInner<T>>,
    // No ownership of T claimed: a weak never drops the value.
    _marker: PhantomData<RcInner<T>>,
}

impl<T> MyRc<T> {
    pub fn new(value: T) -> Self {
        todo!()
    }

    fn inner(&self) -> &RcInner<T> {
        todo!()
    }

    pub fn strong_count(this: &Self) -> usize {
        todo!()
    }

    pub fn weak_count(this: &Self) -> usize {
        todo!()
    }

    pub fn ptr_eq(a: &Self, b: &Self) -> bool {
        todo!()
    }

    pub fn downgrade(this: &Self) -> MyWeak<T> {
        todo!()
    }

    /// `&mut T` only if we are the *only* pointer of any kind (no other strong, no weak).
    pub fn get_mut(this: &mut Self) -> Option<&mut T> {
        todo!()
    }

    /// Take the value out if this is the only strong pointer. Weak pointers are fine:
    /// they'll just fail to upgrade afterwards.
    pub fn try_unwrap(this: Self) -> Result<T, Self> {
        todo!()
    }

    /// Drop the implicit weak; free the allocation if it was the last weak.
    ///
    /// # Safety
    /// `ptr` must be live, strong must be 0 and the value already dropped or moved out.
    unsafe fn release_implicit_weak(ptr: NonNull<RcInner<T>>) {
        todo!()
    }
}

impl<T> Clone for MyRc<T> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<T> Deref for MyRc<T> {
    type Target = T;
    fn deref(&self) -> &T {
        todo!()
    }
}

impl<T> Drop for MyRc<T> {
    fn drop(&mut self) {
        // TODO: implement. (Left empty instead of todo!(): a panic inside Drop
        // while a failing test unwinds would abort the whole test binary.)
    }
}

impl<T> MyWeak<T> {
    pub fn upgrade(&self) -> Option<MyRc<T>> {
        todo!()
    }

    pub fn strong_count(&self) -> usize {
        todo!()
    }
}

impl<T> Clone for MyWeak<T> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<T> Drop for MyWeak<T> {
    fn drop(&mut self) {
        // TODO: implement. (Left empty instead of todo!(): a panic inside Drop
        // while a failing test unwinds would abort the whole test binary.)
    }
}

impl<T: fmt::Debug> fmt::Debug for MyRc<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

// Alternative approaches: std's `Rc` also supports `?Sized` values (`Rc<str>`, `Rc<dyn
// Trait>`) via `CoerceUnsized`, stores the counts *before* the value so `Rc<[T]>` can be
// built from a single allocation, and offers `Rc::new_cyclic` for self-referential setup.
// `Arc` is the same design with `AtomicUsize` counters and careful orderings (module 09).

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Tracked<'a>(&'a Cell<usize>);
    impl Drop for Tracked<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn clone_shares_and_counts() {
        let a = MyRc::new(String::from("hi"));
        assert_eq!(MyRc::strong_count(&a), 1);
        let b = a.clone();
        assert_eq!(MyRc::strong_count(&a), 2);
        assert!(MyRc::ptr_eq(&a, &b));
        assert_eq!(*b, "hi");
        assert_eq!(b.len(), 2); // auto-deref to String methods
        drop(a);
        assert_eq!(MyRc::strong_count(&b), 1);
    }

    #[test]
    fn value_dropped_exactly_once_when_last_strong_goes() {
        let drops = Cell::new(0);
        let a = MyRc::new(Tracked(&drops));
        let b = a.clone();
        let c = b.clone();
        drop(a);
        drop(c);
        assert_eq!(drops.get(), 0);
        drop(b);
        assert_eq!(drops.get(), 1);
    }

    #[test]
    fn weak_upgrade_and_counts() {
        let a = MyRc::new(5);
        let w = MyRc::downgrade(&a);
        assert_eq!(MyRc::weak_count(&a), 1);
        assert_eq!(w.strong_count(), 1);
        let a2 = w.upgrade().expect("value alive");
        assert_eq!(*a2, 5);
        assert_eq!(MyRc::strong_count(&a), 2);
        let w2 = w.clone();
        assert_eq!(MyRc::weak_count(&a), 2);
        drop(w2);
        assert_eq!(MyRc::weak_count(&a), 1);
        drop(a);
        drop(a2);
        assert!(w.upgrade().is_none());
        assert_eq!(w.strong_count(), 0);
    }

    #[test]
    fn weak_outlives_value_and_value_drops_early() {
        let drops = Cell::new(0);
        let w = {
            let a = MyRc::new(Tracked(&drops));
            MyRc::downgrade(&a)
        };
        assert_eq!(drops.get(), 1, "value dropped when last strong went away");
        assert!(w.upgrade().is_none());
        drop(w); // frees the allocation; run under Miri to check there's no leak
    }

    struct SelfRef {
        me: RefCell<Option<MyWeak<SelfRef>>>,
    }

    #[test]
    fn value_holding_weak_to_itself_does_not_double_free() {
        // The value's destructor drops the only real MyWeak. Without the implicit weak,
        // that drop would free the allocation mid-way through MyRc::drop.
        let rc = MyRc::new(SelfRef {
            me: RefCell::new(None),
        });
        *rc.me.borrow_mut() = Some(MyRc::downgrade(&rc));
        assert_eq!(MyRc::weak_count(&rc), 1);
        drop(rc); // Miri / the allocator would catch a double free here
    }

    #[test]
    fn get_mut_requires_uniqueness() {
        let mut a = MyRc::new(vec![1]);
        MyRc::get_mut(&mut a).unwrap().push(2);
        assert_eq!(*a, [1, 2]);
        let b = a.clone();
        assert!(MyRc::get_mut(&mut a).is_none());
        drop(b);
        let w = MyRc::downgrade(&a);
        assert!(MyRc::get_mut(&mut a).is_none(), "a weak could upgrade and alias");
        drop(w);
        assert!(MyRc::get_mut(&mut a).is_some());
    }

    #[test]
    fn try_unwrap_cases() {
        let a = MyRc::new(String::from("x"));
        let b = a.clone();
        let a = MyRc::try_unwrap(a).unwrap_err();
        drop(b);
        let w = MyRc::downgrade(&a);
        assert_eq!(MyRc::try_unwrap(a).unwrap(), "x");
        assert!(w.upgrade().is_none());
    }

    #[test]
    fn try_unwrap_does_not_drop_value() {
        let drops = Cell::new(0);
        let a = MyRc::new(Tracked(&drops));
        let t = MyRc::try_unwrap(a).ok().unwrap();
        assert_eq!(drops.get(), 0);
        drop(t);
        assert_eq!(drops.get(), 1);
    }

    #[test]
    fn rc_is_pointer_sized_with_niche() {
        assert_eq!(size_of::<MyRc<u64>>(), size_of::<usize>());
        assert_eq!(size_of::<Option<MyRc<u64>>>(), size_of::<usize>());
    }
}
