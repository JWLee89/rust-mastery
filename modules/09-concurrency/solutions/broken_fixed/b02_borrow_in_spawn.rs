//! b02 fixed. Cause: `thread::spawn` requires `F: 'static` because the thread may outlive
//! the function; a closure borrowing the local `data` is not `'static`.
//! Fix (a): `move` the Vec into the thread. Fix (b): `thread::scope`, which joins before
//! returning, so borrowing is fine.
use std::thread;

// The Vec mirrors the broken file (an owned heap value); clippy would prefer an array.

#[allow(clippy::useless_vec)]
pub fn sum_in_background_move() -> i32 {
    let data = vec![1, 2, 3];
    let handle = thread::spawn(move || data.iter().sum::<i32>());
    handle.join().unwrap()
}

#[allow(clippy::useless_vec)]
pub fn sum_in_background_scoped() -> i32 {
    let data = vec![1, 2, 3];
    let sum = thread::scope(|s| s.spawn(|| data.iter().sum::<i32>()).join().unwrap());
    assert_eq!(data.len(), 3, "still ours: it was only borrowed");
    sum
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_work() {
        assert_eq!(super::sum_in_background_move(), 6);
        assert_eq!(super::sum_in_background_scoped(), 6);
    }
}
