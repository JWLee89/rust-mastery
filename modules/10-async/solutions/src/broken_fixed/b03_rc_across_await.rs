//! b03 — `Rc` alive across `.await` makes the future `!Send`.
//!
//! **Why it fails:** `Rc`'s refcount is non-atomic, so `Rc<T>: !Send`. Because `shared` is used
//! after the `.await`, it is stored in the state machine, and the future inherits `!Send`.
//!
//! **Fix (a):** use `Arc` (atomic refcount; costs an atomic op per clone/drop).
//! **Fix (b, shown):** don't keep the `Rc` alive across the await. Compute what you need, let the
//! `Rc` die in an inner scope, then await. The compiler's analysis is scope-based, so an explicit
//! block (not just `drop(shared)`) is the reliable way to end the borrow of the type.
//! Of course here an `Rc` is pointless; in real code it might come from a `!Send` API.

use std::future::Future;
use std::rc::Rc;

fn require_send<F: Future + Send + 'static>(f: F) -> F {
    f
}

async fn flush() {}

pub fn task(name: String) -> impl Future<Output = usize> {
    require_send(async move {
        let len = {
            let shared = Rc::new(name);
            shared.len() * 2
        };
        flush().await;
        len
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::super::drive(super::task("abc".into())), 6);
    }
}
