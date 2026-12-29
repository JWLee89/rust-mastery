//! b08 fixed. `NonNull<T>` is `!Send`/`!Sync` so that types built on it must opt in
//! consciously. `Buffer` uniquely owns a `Box<[u64]>`-like allocation, so it can be Send.

use std::ptr::NonNull;

pub struct Buffer {
    ptr: NonNull<u64>,
    len: usize,
}

// SAFETY: Buffer is the unique owner of its allocation (like Box<[u64]>), and u64 is Send,
// so moving the owner to another thread is fine. Sync would be sound too: `&Buffer` only
// exposes `&[u64]`, and u64 is Sync.
unsafe impl Send for Buffer {}
// SAFETY: see above.
unsafe impl Sync for Buffer {}

impl Buffer {
    pub fn from_vec(v: Vec<u64>) -> Buffer {
        let b = Box::leak(v.into_boxed_slice());
        Buffer {
            len: b.len(),
            ptr: NonNull::from(b).cast(),
        }
    }

    pub fn as_slice(&self) -> &[u64] {
        // SAFETY: ptr/len describe the leaked boxed slice we own until Drop.
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        let slice = std::ptr::slice_from_raw_parts_mut(self.ptr.as_ptr(), self.len);
        // SAFETY: reconstructs exactly the Box<[u64]> leaked in `from_vec`, once.
        drop(unsafe { Box::from_raw(slice) });
    }
}

pub fn spawn_and_sum(b: Buffer) -> u64 {
    std::thread::spawn(move || b.as_slice().iter().sum())
        .join()
        .unwrap()
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::spawn_and_sum(super::Buffer::from_vec(vec![1, 2, 3])), 6);
    }
}
