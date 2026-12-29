//! b04 fixed. Cause: `MutexGuard: !Send`. Some platforms' mutexes (pthreads) require that
//! the thread that locked is the one that unlocks; a guard dropped on another thread would
//! unlock from the wrong thread.
//! Fix: pass the `&Mutex` (Mutex<T>: Sync when T: Send) and lock inside the thread.
use std::sync::Mutex;
use std::thread;

pub fn push_from_helper(m: &Mutex<Vec<i32>>) {
    thread::scope(|s| {
        s.spawn(|| m.lock().unwrap().push(1));
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn pushes() {
        let m = std::sync::Mutex::new(vec![]);
        super::push_from_helper(&m);
        assert_eq!(*m.lock().unwrap(), [1]);
    }
}
