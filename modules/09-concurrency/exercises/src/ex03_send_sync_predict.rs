//! # ex03 — predict `Send` / `Sync`
//!
//! **Difficulty:** ★★
//!
//! **Concepts:** the precise definitions (`T: Send` = safe to move to another thread;
//! `T: Sync` = `&T: Send`), auto traits, how wrappers propagate them
//! (`Arc<T>: Send + Sync` iff `T: Send + Sync`, `Mutex<T>: Sync` iff `T: Send`).
//!
//! **Hints (read one at a time, only when stuck):**
//! 1. `T: Sync` means exactly `&T: Send`. `&mut T: Send` iff `T: Send`.
//! 2. `Arc<T>` needs `T: Send + Sync` for both; `Mutex<T>` needs only `T: Send` for both; `RwLock<T>` needs `T: Send + Sync` to be `Sync`.
//! 3. `MutexGuard` is `!Send` (some OSes require unlocking on the locking thread). Check std docs' "Auto Trait Implementations" section to confirm afterwards.
//!
//! **Run:** `cargo test -p m09-exercises ex03`

/// Your prediction for one type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Traits {
    pub send: bool,
    pub sync: bool,
}

/// Shorthand: write your answer as `t(send, sync)`, e.g. `t(true, false)`.
const fn t(send: bool, sync: bool) -> Traits {
    Traits { send, sync }
}

/// Predict: is `Rc<i32>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn rc_i32() -> Traits {
    todo!()
}

/// Predict: is `Arc<i32>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn arc_i32() -> Traits {
    todo!()
}

/// Predict: is `Cell<i32>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn cell_i32() -> Traits {
    todo!()
}

/// Predict: is `RefCell<i32>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn refcell_i32() -> Traits {
    todo!()
}

/// Predict: is `&RefCell<i32>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn ref_to_refcell() -> Traits {
    todo!()
}

/// Predict: is `Arc<RefCell<i32>>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn arc_refcell() -> Traits {
    todo!()
}

/// Predict: is `Mutex<Cell<i32>>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn mutex_cell() -> Traits {
    todo!()
}

/// Predict: is `Mutex<Rc<i32>>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn mutex_rc() -> Traits {
    todo!()
}

/// Predict: is `MutexGuard<'static, i32>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn mutex_guard() -> Traits {
    todo!()
}

/// Predict: is `RwLock<Cell<i32>>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn rwlock_cell() -> Traits {
    todo!()
}

/// Predict: is `*const i32` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn raw_const_ptr() -> Traits {
    todo!()
}

/// Predict: is `std::sync::mpsc::Receiver<i32>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn mpsc_receiver() -> Traits {
    todo!()
}

/// Predict: is `std::sync::mpsc::Sender<i32>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn mpsc_sender() -> Traits {
    todo!()
}

/// Predict: is `Box<dyn Fn() + Send>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn box_dyn_fn_send() -> Traits {
    todo!()
}

/// Predict: is `std::sync::atomic::AtomicUsize` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn atomic_usize() -> Traits {
    todo!()
}

/// Predict: is `&mut Cell<i32>` Send? Is it Sync? Justify it in one sentence before running the test.
pub fn mut_ref_cell() -> Traits {
    todo!()
}

#[cfg(test)]
mod tests {
    //! The tests compute the TRUE answer at compile time with "autoref specialization":
    //! method lookup tries the receiver type `&Probe<T>` first (finds `YesSend::send`
    //! only if `T: Send`), and only then auto-refs to `&&Probe<T>` (finds `NotSend::send`).
    //! You don't need to understand this trick to solve the exercise.
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::marker::PhantomData;
    use std::rc::Rc;
    use std::sync::atomic::AtomicUsize;
    use std::sync::{Arc, Mutex, MutexGuard, RwLock, mpsc};

    struct Probe<T: ?Sized>(PhantomData<T>);
    trait NotSend {
        fn send(&self) -> bool {
            false
        }
    }
    impl<T: ?Sized> NotSend for &Probe<T> {}
    trait YesSend {
        fn send(&self) -> bool {
            true
        }
    }
    impl<T: ?Sized + Send> YesSend for Probe<T> {}
    trait NotSync {
        fn sync(&self) -> bool {
            false
        }
    }
    impl<T: ?Sized> NotSync for &Probe<T> {}
    trait YesSync {
        fn sync(&self) -> bool {
            true
        }
    }
    impl<T: ?Sized + Sync> YesSync for Probe<T> {}

    macro_rules! truth {
        ($t:ty) => {
            Traits {
                send: (&Probe::<$t>(PhantomData)).send(),
                sync: (&Probe::<$t>(PhantomData)).sync(),
            }
        };
    }

    #[test]
    fn rc() {
        assert_eq!(rc_i32(), truth!(Rc<i32>));
    }
    #[test]
    fn arc() {
        assert_eq!(arc_i32(), truth!(Arc<i32>));
    }
    #[test]
    fn cell() {
        assert_eq!(cell_i32(), truth!(Cell<i32>));
    }
    #[test]
    fn refcell() {
        assert_eq!(refcell_i32(), truth!(RefCell<i32>));
    }
    #[test]
    fn shared_ref_to_refcell() {
        assert_eq!(ref_to_refcell(), truth!(&'static RefCell<i32>));
    }
    #[test]
    fn arc_of_refcell() {
        assert_eq!(arc_refcell(), truth!(Arc<RefCell<i32>>));
    }
    #[test]
    fn mutex_of_cell() {
        assert_eq!(mutex_cell(), truth!(Mutex<Cell<i32>>));
    }
    #[test]
    fn mutex_of_rc() {
        assert_eq!(mutex_rc(), truth!(Mutex<Rc<i32>>));
    }
    #[test]
    fn guard() {
        assert_eq!(mutex_guard(), truth!(MutexGuard<'static, i32>));
    }
    #[test]
    fn rwlock_of_cell() {
        assert_eq!(rwlock_cell(), truth!(RwLock<Cell<i32>>));
    }
    #[test]
    fn raw_pointer() {
        assert_eq!(raw_const_ptr(), truth!(*const i32));
    }
    #[test]
    fn receiver() {
        assert_eq!(mpsc_receiver(), truth!(mpsc::Receiver<i32>));
    }
    #[test]
    fn sender() {
        assert_eq!(mpsc_sender(), truth!(mpsc::Sender<i32>));
    }
    #[test]
    fn boxed_closure() {
        assert_eq!(box_dyn_fn_send(), truth!(Box<dyn Fn() + Send>));
    }
    #[test]
    fn atomic() {
        assert_eq!(atomic_usize(), truth!(AtomicUsize));
    }
    #[test]
    fn exclusive_ref_to_cell() {
        assert_eq!(mut_ref_cell(), truth!(&'static mut Cell<i32>));
    }
}
