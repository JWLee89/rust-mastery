//! # ex03 — predict `Send` / `Sync` (solution)
//!
//! **Difficulty:** ★★
//!
//! **Concepts:** the precise definitions (`T: Send` = safe to move to another thread;
//! `T: Sync` = `&T: Send`), auto traits, how wrappers propagate them
//! (`Arc<T>: Send + Sync` iff `T: Send + Sync`, `Mutex<T>: Sync` iff `T: Send`).
//!
//! **Run:** `cargo test -p m09-solutions ex03`

/// Your prediction for one type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Traits {
    pub send: bool,
    pub sync: bool,
}

const fn t(send: bool, sync: bool) -> Traits {
    Traits { send, sync }
}

/// `Rc<i32>`: the refcount is a plain `Cell<usize>`. Two threads cloning clones of the
/// same `Rc` would race on it, so moving even ONE clone to another thread is unsound
/// (the other clones stay behind). Neither Send nor Sync.
pub fn rc_i32() -> Traits {
    t(false, false)
}

/// `Arc<i32>`: atomic refcount, and `i32` is Send + Sync.
pub fn arc_i32() -> Traits {
    t(true, true)
}

/// `Cell<i32>`: you may MOVE a Cell to another thread (the old thread loses access), but
/// sharing `&Cell` would allow unsynchronized `set` from two threads: Send, !Sync.
pub fn cell_i32() -> Traits {
    t(true, false)
}

/// `RefCell<i32>`: same reasoning; its borrow flag is a non-atomic counter.
pub fn refcell_i32() -> Traits {
    t(true, false)
}

/// `&RefCell<i32>`: `&T: Send` iff `T: Sync`, and `&T: Sync` iff `T: Sync`.
/// RefCell is !Sync, so the reference is neither.
pub fn ref_to_refcell() -> Traits {
    t(false, false)
}

/// `Arc<RefCell<i32>>`: `Arc<T>` is Send/Sync only if `T: Send + Sync` (an Arc gives
/// every thread a `&T`). RefCell is !Sync, so neither.
pub fn arc_refcell() -> Traits {
    t(false, false)
}

/// `Mutex<Cell<i32>>`: `Mutex<T>: Send` iff `T: Send`, `Mutex<T>: Sync` iff `T: Send`.
/// The mutex ensures only one thread at a time touches the Cell, which is exactly the
/// "moving it between threads" situation. Send + Sync.
pub fn mutex_cell() -> Traits {
    t(true, true)
}

/// `Mutex<Rc<i32>>`: a Mutex cannot fix an Rc: a thread could clone the Rc out of the lock
/// and keep the clone after unlocking. Rc is !Send, so the Mutex is neither.
pub fn mutex_rc() -> Traits {
    t(false, false)
}

/// `MutexGuard<'static, i32>`: !Send because some platforms (pthreads) require the thread
/// that locked a mutex to unlock it. Sync when `T: Sync` (sharing `&guard` only gives `&T`).
pub fn mutex_guard() -> Traits {
    t(false, true)
}

/// `RwLock<Cell<i32>>`: RwLock hands out `&T` to MANY readers at once, so it needs
/// `T: Sync` to be Sync. Send (Cell is Send), !Sync.
pub fn rwlock_cell() -> Traits {
    t(true, false)
}

/// `*const i32`: raw pointers opt out of both, as a lint-like safety net for types that
/// contain them (you must `unsafe impl` to opt back in).
pub fn raw_const_ptr() -> Traits {
    t(false, false)
}

/// `std::sync::mpsc::Receiver<i32>`: single consumer. Movable, not shareable.
pub fn mpsc_receiver() -> Traits {
    t(true, false)
}

/// `std::sync::mpsc::Sender<i32>`: Send, and Sync since Rust 1.72 (mpsc is built on the
/// crossbeam-channel algorithm now).
pub fn mpsc_sender() -> Traits {
    t(true, true)
}

/// `Box<dyn Fn() + Send>`: a trait object is only as Send/Sync as its bounds say.
/// `+ Send` gives Send; nothing says Sync.
pub fn box_dyn_fn_send() -> Traits {
    t(true, false)
}

/// `std::sync::atomic::AtomicUsize`: built for sharing.
pub fn atomic_usize() -> Traits {
    t(true, true)
}

/// `&mut Cell<i32>`: `&mut T: Send` iff `T: Send` (exclusive access moves with it);
/// `&mut T: Sync` iff `T: Sync`.
pub fn mut_ref_cell() -> Traits {
    t(true, false)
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
