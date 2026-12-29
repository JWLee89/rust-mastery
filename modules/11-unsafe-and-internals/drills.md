# Module 11 Drills — Unsafe Rust, Layout & std Types from Scratch

Katas to build muscle memory. Rules:

1. **Blank file, no peeking.** Use a scratch crate (`cargo new --lib /tmp/kata11`) so you can
   run `cargo test` *and* `cargo +nightly miri test`. Single-file alternative:
   `rustc --edition 2024 --test kata.rs && ./kata`.
2. **Start a timer.** Stop when it compiles, your quick tests pass, **and Miri is clean**.
   Record the time.
3. **Check yourself** against the "What to check" list, then compare with the reference solution.
4. **Repeat on schedule:** on the day it is introduced (day 0), then on **day 1, 3, 7, 14 and 30**.
   Once you beat the target time twice in a row, keep only the 14/30-day reviews.
5. **Write the `// SAFETY:` comments as you type, not afterwards.** In unsafe code the
   comment is the proof, so it's part of the kata. A drill with a missing or hand-wavy SAFETY
   comment counts as failed.

| # | Kata | Target | Introduced (day of module) |
|---|---|---|---|
| D1 | Raw-pointer walking: `sum_via_ptr`, `reverse_in_place`, `u32_le_at` | 8 min | 1 |
| D2 | `split_at_mut` + `get_many_mut` by hand | 8 min | 1 |
| D3 | `AsciiStr` (repr(transparent) DST) + `Opcode: TryFrom<u8>` | 10 min | 2 |
| D4 | Layout flash cards (size/align/offsets on paper) | 5 min | 3 |
| D5 | `align_up` + `repr_c_layout` with `Layout::extend` | 6 min | 3 |
| D6 | `array_from_fn` with `MaybeUninit` and a drop guard | 10 min | 4 |
| D7 | `MyBox<T>` (alloc, ZST, Drop, into_inner) | 10 min | 5 |
| D8 | `RawVec<T>` + `MyVec<T>` (push/pop/insert/remove/Deref/Drop) | 25 min | 6 |
| D9 | `MyRc<T>` + `MyWeak<T>` with the implicit weak | 18 min | 7 |
| D10 | `MyCell<T>` + atomic global counter + `static` Mutex | 6 min | 7 |
| D11 | Bump arena: `alloc_layout`, `alloc<T>`, `Drop` | 15 min | 8 |
| D12 | `ArrayVec<T, N>`: try_push/pop/truncate/Deref/Drop | 12 min | 9 |
| D13 | FFI: `unsafe extern` + `strlen` + qsort callback + `CString` round trip | 10 min | 8 |

---

## D1 — Raw-pointer walking (8 min)

Write from memory:

- `sum_via_ptr(xs: &[i64]) -> i64` walking a `*const i64` from start to one-past-the-end;
- `reverse_in_place<T>(xs: &mut [T])` with two indices and `ptr::swap`;
- `u32_le_at(buf: &[u8], offset: usize) -> Option<u32>` using `read_unaligned`, overflow-safe.

**What to check:** `p.add(len)` (one past the end) is allowed; you never dereference `end`;
`checked_add` on `offset + 4`; `read_unaligned` (a `&[u8]` is only 1-aligned); `u32::from_le`
after the read; `ptr::swap` (not `mem::swap(&mut *a, &mut *b)`, which creates two `&mut`).

<details><summary>Reference solution</summary>

```rust
use std::ptr;

pub fn sum_via_ptr(xs: &[i64]) -> i64 {
    let mut total = 0;
    let mut p = xs.as_ptr();
    // SAFETY: one past the end of the slice's allocation is a valid `add` target.
    let end = unsafe { p.add(xs.len()) };
    while p != end {
        // SAFETY: start <= p < end: in bounds, aligned, initialized.
        total += unsafe { *p };
        // SAFETY: p < end, so p + 1 <= end.
        p = unsafe { p.add(1) };
    }
    total
}

pub fn reverse_in_place<T>(xs: &mut [T]) {
    let len = xs.len();
    let base = xs.as_mut_ptr();
    for i in 0..len / 2 {
        // SAFETY: i and len-1-i are distinct, in-bounds indices; ptr::swap creates no &mut.
        unsafe { ptr::swap(base.add(i), base.add(len - 1 - i)) };
    }
}

pub fn u32_le_at(buf: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    if end > buf.len() {
        return None;
    }
    // SAFETY: 4 bytes at `offset` are in bounds; unaligned read; any bits are a valid u32.
    let raw = unsafe { buf.as_ptr().add(offset).cast::<u32>().read_unaligned() };
    Some(u32::from_le(raw))
}
```
</details>

---

## D2 — `split_at_mut` and `get_many_mut` (8 min)

Write `my_split_at_mut<T>(s: &mut [T], mid: usize) -> (&mut [T], &mut [T])` (panics if
`mid > len`) and `get_many_mut<T, const N: usize>(s: &mut [T], idx: [usize; N]) ->
Option<[&mut T; N]>` (None on out-of-bounds or duplicate indices).

**What to check:** the `assert!` comes *before* the unsafe block and your SAFETY comment
mentions it; you take `as_mut_ptr()` **once** and derive both halves from it; every index is
validated (bounds + pairwise distinct) before *any* reference is created; `idx.map(..)` builds
the array.

<details><summary>Reference solution</summary>

```rust
use std::slice;

pub fn my_split_at_mut<T>(s: &mut [T], mid: usize) -> (&mut [T], &mut [T]) {
    let len = s.len();
    assert!(mid <= len, "mid > len");
    let p = s.as_mut_ptr();
    // SAFETY: [0, mid) and [mid, len) are in bounds (asserted) and disjoint; both
    // borrow `s` for its whole lifetime.
    unsafe { (slice::from_raw_parts_mut(p, mid), slice::from_raw_parts_mut(p.add(mid), len - mid)) }
}

pub fn get_many_mut<T, const N: usize>(s: &mut [T], idx: [usize; N]) -> Option<[&mut T; N]> {
    for (k, &i) in idx.iter().enumerate() {
        if i >= s.len() || idx[..k].contains(&i) {
            return None;
        }
    }
    let p = s.as_mut_ptr();
    // SAFETY: all indices in bounds and pairwise distinct: disjoint &muts into `s`.
    Some(idx.map(|i| unsafe { &mut *p.add(i) }))
}
```
</details>

---

## D3 — `AsciiStr` and `Opcode` (10 min)

1. `#[repr(transparent)] pub struct AsciiStr([u8]);` with `from_bytes(&[u8]) ->
   Option<&AsciiStr>`, `as_str(&self) -> &str` (using `from_utf8_unchecked`) and
   `make_ascii_uppercase(&mut self)`.
2. `#[repr(u8)] enum Opcode { Nop = 0, Push = 1, Add = 0x10, Halt = 0xFF }` with
   `TryFrom<u8>` (error = the bad byte).

**What to check:** the `*const [u8] as *const AsciiStr` cast and why it needs
`repr(transparent)`; the type-level invariant written as a doc comment; no safe method
exposes `&mut [u8]`; `TryFrom` uses a `match`, not `transmute`.

<details><summary>Reference solution</summary>

```rust
/// Invariant: every byte is ASCII (< 128). `as_str` relies on it.
#[repr(transparent)]
pub struct AsciiStr([u8]);

impl AsciiStr {
    pub fn from_bytes(bytes: &[u8]) -> Option<&AsciiStr> {
        if !bytes.is_ascii() {
            return None;
        }
        // SAFETY: repr(transparent) => same layout and metadata as [u8]; invariant checked.
        Some(unsafe { &*(bytes as *const [u8] as *const AsciiStr) })
    }

    pub fn as_str(&self) -> &str {
        // SAFETY: ASCII is valid UTF-8 (type invariant).
        unsafe { std::str::from_utf8_unchecked(&self.0) }
    }

    pub fn make_ascii_uppercase(&mut self) {
        self.0.make_ascii_uppercase(); // ASCII in, ASCII out
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcode { Nop = 0, Push = 1, Add = 0x10, Halt = 0xFF }

impl TryFrom<u8> for Opcode {
    type Error = u8;
    fn try_from(b: u8) -> Result<Self, u8> {
        Ok(match b {
            0 => Opcode::Nop,
            1 => Opcode::Push,
            0x10 => Opcode::Add,
            0xFF => Opcode::Halt,
            other => return Err(other),
        })
    }
}
```
</details>

---

## D4 — Layout flash cards (5 min, paper only)

Write `(size, align)` for each, on a 64-bit target, then check with a test using `size_of`,
`align_of` and `offset_of!`:

1. `struct A { a: u8, b: u32, c: u16 }` 2. the same with `#[repr(C)]` (plus offsets)
3. `#[repr(C)] struct B { a: u8, b: u64, c: u8 }` 4. `(u8, u64, u8)`
5. `#[repr(C, packed)] struct P { a: u8, b: u32 }` 6. `#[repr(C, align(16))] struct L(u8);`
7. `Option<Box<u8>>` 8. `Option<u64>` 9. `Option<NonZeroU32>` 10. `Option<Option<bool>>`
11. `&[u32]` 12. `Box<dyn Fn()>` 13. `enum Shape { Circle(f32), Rect(f32, f32) }`
14. `Option<*const u8>` 15. `[(); 1000]` 16. `#[repr(C)] union U { a: u8, b: u32, c: [u8; 5] }`

**What to check:** you can explain each answer in one sentence (padding, reordering, niche,
fat pointer, tag).

<details><summary>Answers</summary>

1. (8, 4) reordered b, c, a + 1 pad. 2. (12, 4), offsets a=0, b=4, c=8. 3. (24, 8).
4. (16, 8) reordered. 5. (5, 1). 6. (16, 16). 7. (8, 8) null niche. 8. (16, 8) no niche.
9. (4, 4). 10. (1, 1). 11. (16, 8). 12. (16, 8) data + vtable. 13. (12, 4) tag + 2 f32.
14. (16, 8) raw pointers can be null: no niche. 15. (0, 1). 16. (8, 4) 5 rounded up to align 4.
</details>

---

## D5 — `align_up` and `repr_c_layout` (6 min)

`align_up(x, align) -> Option<usize>` (power-of-two align, `None` on overflow) and
`repr_c_layout(fields: &[Layout]) -> Result<(Layout, Vec<usize>), LayoutError>`.

**What to check:** the mask trick `(x + a - 1) & !(a - 1)` with `checked_add`; starting from
`Layout::from_size_align(0, 1)`; `pad_to_align()` at the end (the trailing padding).

<details><summary>Reference solution</summary>

```rust
use std::alloc::{Layout, LayoutError};

pub fn align_up(x: usize, align: usize) -> Option<usize> {
    assert!(align.is_power_of_two());
    Some(x.checked_add(align - 1)? & !(align - 1))
}

pub fn repr_c_layout(fields: &[Layout]) -> Result<(Layout, Vec<usize>), LayoutError> {
    let mut acc = Layout::from_size_align(0, 1)?;
    let mut offsets = Vec::with_capacity(fields.len());
    for &f in fields {
        let (next, off) = acc.extend(f)?;
        acc = next;
        offsets.push(off);
    }
    Ok((acc.pad_to_align(), offsets))
}
```
</details>

---

## D6 — `array_from_fn` with a drop guard (10 min)

`array_from_fn<T, const N: usize>(f: impl FnMut(usize) -> T) -> [T; N]`. If `f` panics
after producing `k` elements, exactly those `k` are dropped. Test it with a drop counter and
`catch_unwind`.

**What to check:** `[const { MaybeUninit::uninit() }; N]`; a guard struct holding
`&mut [MaybeUninit<T>; N]` + `initialized`; `initialized += 1` *after* `write`;
`mem::forget(guard)` on success; final read via `as_ptr().cast::<[T; N]>().read()` (not
`transmute`: E0512).

<details><summary>Reference solution</summary>

```rust
use std::mem::{self, MaybeUninit};

pub fn array_from_fn<T, const N: usize>(mut f: impl FnMut(usize) -> T) -> [T; N] {
    struct Guard<'a, T, const N: usize> {
        arr: &'a mut [MaybeUninit<T>; N],
        initialized: usize,
    }
    impl<T, const N: usize> Drop for Guard<'_, T, N> {
        fn drop(&mut self) {
            for slot in &mut self.arr[..self.initialized] {
                // SAFETY: exactly the first `initialized` slots were written.
                unsafe { slot.assume_init_drop() };
            }
        }
    }

    let mut arr: [MaybeUninit<T>; N] = [const { MaybeUninit::uninit() }; N];
    let mut g = Guard { arr: &mut arr, initialized: 0 };
    for i in 0..N {
        g.arr[i].write(f(i));
        g.initialized += 1;
    }
    mem::forget(g);
    // SAFETY: all N initialized; same layout; MaybeUninit never drops, so no double drop.
    unsafe { arr.as_ptr().cast::<[T; N]>().read() }
}
```
</details>

---

## D7 — `MyBox<T>` (10 min)

`MyBox<T>` with `new`, `into_inner`, `Deref`, `DerefMut`, `Drop`, plus `Send`/`Sync` impls.
Must work for ZSTs and be pointer-sized with a niche (`Option<MyBox<T>>` = 8 bytes).

**What to check:** `NonNull<T>` + `PhantomData<T>`; ZST path uses `NonNull::dangling()` and
never deallocates; `handle_alloc_error` on null; `Drop` = `drop_in_place` **then** `dealloc`;
`into_inner` reads the value, frees memory, and skips `Drop` (`ManuallyDrop::new(self)`).

<details><summary>Reference solution</summary>

```rust
use std::alloc::{self, Layout};
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::ops::{Deref, DerefMut};
use std::ptr::NonNull;

pub struct MyBox<T> { ptr: NonNull<T>, _owns: PhantomData<T> }

// SAFETY: unique owner of a T, like Box<T>.
unsafe impl<T: Send> Send for MyBox<T> {}
// SAFETY: &MyBox<T> only exposes &T.
unsafe impl<T: Sync> Sync for MyBox<T> {}

impl<T> MyBox<T> {
    pub fn new(value: T) -> Self {
        let layout = Layout::new::<T>();
        let ptr = if layout.size() == 0 {
            NonNull::dangling()
        } else {
            // SAFETY: nonzero size.
            let raw = unsafe { alloc::alloc(layout) }.cast::<T>();
            NonNull::new(raw).unwrap_or_else(|| alloc::handle_alloc_error(layout))
        };
        // SAFETY: fresh, aligned, uninitialized slot (or ZST).
        unsafe { ptr.as_ptr().write(value) };
        MyBox { ptr, _owns: PhantomData }
    }

    pub fn into_inner(self) -> T {
        let this = ManuallyDrop::new(self);
        // SAFETY: initialized; we free the memory below and never touch it again.
        let value = unsafe { this.ptr.as_ptr().read() };
        // SAFETY: from `new`; the value was just moved out.
        unsafe { Self::free(this.ptr) };
        value
    }

    /// # Safety
    /// `ptr` must come from `new` and the value must already be dropped or moved out.
    unsafe fn free(ptr: NonNull<T>) {
        let layout = Layout::new::<T>();
        if layout.size() != 0 {
            // SAFETY: allocated in `new` with this layout.
            unsafe { alloc::dealloc(ptr.as_ptr().cast(), layout) };
        }
    }
}

impl<T> Deref for MyBox<T> {
    type Target = T;
    // SAFETY: valid and initialized for as long as self lives.
    fn deref(&self) -> &T { unsafe { self.ptr.as_ref() } }
}

impl<T> DerefMut for MyBox<T> {
    // SAFETY: as above, plus &mut self is unique.
    fn deref_mut(&mut self) -> &mut T { unsafe { self.ptr.as_mut() } }
}

impl<T> Drop for MyBox<T> {
    fn drop(&mut self) {
        // SAFETY: drop the value once, then free its memory.
        unsafe {
            std::ptr::drop_in_place(self.ptr.as_ptr());
            Self::free(self.ptr);
        }
    }
}
```
</details>

---

## D8 — `RawVec<T>` + `MyVec<T>` (25 min)

The big one. From a blank file: `RawVec { ptr: NonNull<T>, cap }` with `new`, `grow`, `Drop`;
`MyVec { buf: RawVec<T>, len }` with `push`, `pop`, `insert`, `remove`, `Deref`/`DerefMut`
to `[T]`, `Drop`. ZST-safe.

**What to check:** ZST: `cap = usize::MAX`, never allocate; `Layout::array::<T>(new_cap)`
(rejects > `isize::MAX`); `alloc` first time, `realloc(old_ptr, old_layout, new_size)` after;
`pop` decrements before reading; `push` increments after writing; `ptr::copy` (memmove) in
`insert`/`remove`; `MyVec::drop` drops elements via `drop_in_place(&mut **self as *mut [T])`
and `RawVec::drop` frees memory.

<details><summary>Reference solution</summary>

```rust
use std::alloc::{self, Layout};
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::ptr::{self, NonNull};

pub struct RawVec<T> { ptr: NonNull<T>, cap: usize, _owns: PhantomData<T> }

impl<T> RawVec<T> {
    const IS_ZST: bool = size_of::<T>() == 0;

    pub fn new() -> Self {
        let cap = if Self::IS_ZST { usize::MAX } else { 0 };
        RawVec { ptr: NonNull::dangling(), cap, _owns: PhantomData }
    }

    pub fn grow(&mut self) {
        assert!(!Self::IS_ZST, "capacity overflow");
        let new_cap = if self.cap == 0 { 4 } else { 2 * self.cap };
        let new_layout = Layout::array::<T>(new_cap).expect("capacity overflow");
        let raw = if self.cap == 0 {
            // SAFETY: nonzero size.
            unsafe { alloc::alloc(new_layout) }
        } else {
            let old = Layout::array::<T>(self.cap).unwrap();
            // SAFETY: allocated by us with `old`; new size validated by Layout::array.
            unsafe { alloc::realloc(self.ptr.as_ptr().cast(), old, new_layout.size()) }
        };
        self.ptr = NonNull::new(raw.cast())
            .unwrap_or_else(|| alloc::handle_alloc_error(new_layout));
        self.cap = new_cap;
    }
}

impl<T> Drop for RawVec<T> {
    fn drop(&mut self) {
        if !Self::IS_ZST && self.cap != 0 {
            // SAFETY: allocated with exactly this layout; elements already dropped by owner.
            let layout = Layout::array::<T>(self.cap).unwrap();
            unsafe { alloc::dealloc(self.ptr.as_ptr().cast(), layout) };
        }
    }
}

pub struct MyVec<T> { buf: RawVec<T>, len: usize }

impl<T> MyVec<T> {
    pub fn new() -> Self { MyVec { buf: RawVec::new(), len: 0 } }
    fn ptr(&self) -> *mut T { self.buf.ptr.as_ptr() }

    pub fn push(&mut self, x: T) {
        if self.len == self.buf.cap { self.buf.grow(); }
        // SAFETY: len < cap: slot `len` is in the allocation and uninit.
        unsafe { self.ptr().add(self.len).write(x) };
        self.len += 1;
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 { return None; }
        self.len -= 1;
        // SAFETY: old last element, now outside [0, len): moved out exactly once.
        Some(unsafe { self.ptr().add(self.len).read() })
    }

    pub fn insert(&mut self, i: usize, x: T) {
        assert!(i <= self.len, "index out of bounds");
        if self.len == self.buf.cap { self.buf.grow(); }
        // SAFETY: cap > len so [i+1, len+1) fits; ptr::copy handles overlap.
        unsafe {
            let p = self.ptr().add(i);
            ptr::copy(p, p.add(1), self.len - i);
            p.write(x);
        }
        self.len += 1;
    }

    pub fn remove(&mut self, i: usize) -> T {
        assert!(i < self.len, "index out of bounds");
        // SAFETY: slot i initialized; shift the tail down over it.
        unsafe {
            self.len -= 1;
            let p = self.ptr().add(i);
            let out = p.read();
            ptr::copy(p.add(1), p, self.len - i);
            out
        }
    }
}

impl<T> Deref for MyVec<T> {
    type Target = [T];
    // SAFETY: [0, len) initialized; dangling-but-aligned ptr is fine for len 0.
    fn deref(&self) -> &[T] { unsafe { std::slice::from_raw_parts(self.ptr(), self.len) } }
}

impl<T> DerefMut for MyVec<T> {
    // SAFETY: as above + unique.
    fn deref_mut(&mut self) -> &mut [T] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr(), self.len) }
    }
}

impl<T> Drop for MyVec<T> {
    fn drop(&mut self) {
        // SAFETY: exactly the initialized elements, dropped once. `buf` frees memory after.
        unsafe { ptr::drop_in_place(&mut **self as *mut [T]) };
    }
}
```
</details>

---

## D9 — `MyRc<T>` + `MyWeak<T>` (18 min)

`MyRc` with `new`, `clone`, `Deref`, `Drop`, `downgrade`, `strong_count`, `weak_count`;
`MyWeak` with `upgrade`, `Drop`. The allocation holds `strong`, `weak` (real weaks + 1 implicit)
and `value: ManuallyDrop<T>`.

**What to check:** `weak` starts at **1**; strong → 0: drop the value, *then* release the implicit
weak; free only when weak → 0; `weak_count` subtracts the implicit one; `upgrade` fails when
strong == 0; no `Send`/`Sync` impls; allocation via `Box::leak` / `Box::from_raw`.

<details><summary>Reference solution</summary>

```rust
use std::cell::Cell;
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::ops::Deref;
use std::ptr::NonNull;

struct Inner<T> { strong: Cell<usize>, weak: Cell<usize>, value: ManuallyDrop<T> }
pub struct MyRc<T> { ptr: NonNull<Inner<T>>, _owns: PhantomData<Inner<T>> }
pub struct MyWeak<T> { ptr: NonNull<Inner<T>> }

impl<T> MyRc<T> {
    pub fn new(v: T) -> Self {
        let value = ManuallyDrop::new(v);
        let b = Box::new(Inner { strong: Cell::new(1), weak: Cell::new(1), value });
        MyRc { ptr: NonNull::from(Box::leak(b)), _owns: PhantomData }
    }
    // SAFETY: strong >= 1 while a MyRc exists, so the allocation is live.
    fn inner(&self) -> &Inner<T> { unsafe { self.ptr.as_ref() } }
    pub fn strong_count(this: &Self) -> usize { this.inner().strong.get() }
    pub fn weak_count(this: &Self) -> usize { this.inner().weak.get() - 1 }
    pub fn downgrade(this: &Self) -> MyWeak<T> {
        let w = &this.inner().weak;
        w.set(w.get() + 1);
        MyWeak { ptr: this.ptr }
    }
}

/// # Safety
/// `p` must be live with weak >= 1; frees the allocation if this was the last weak.
unsafe fn release_weak<T>(p: NonNull<Inner<T>>) {
    // SAFETY: caller guarantees liveness.
    let w = unsafe { &p.as_ref().weak };
    w.set(w.get() - 1);
    if w.get() == 0 {
        // SAFETY: no strong (value gone) and no weak remain; came from Box.
        drop(unsafe { Box::from_raw(p.as_ptr()) });
    }
}

impl<T> Clone for MyRc<T> {
    fn clone(&self) -> Self {
        let s = &self.inner().strong;
        s.set(s.get() + 1);
        MyRc { ptr: self.ptr, _owns: PhantomData }
    }
}

impl<T> Deref for MyRc<T> {
    type Target = T;
    fn deref(&self) -> &T { &self.inner().value }
}

impl<T> Drop for MyRc<T> {
    fn drop(&mut self) {
        let p = self.ptr.as_ptr();
        // SAFETY: live while we exist. Value dropped once when strong hits 0; the
        // implicit weak keeps the allocation alive during T::drop.
        unsafe {
            let s = &(*p).strong;
            s.set(s.get() - 1);
            if s.get() == 0 {
                ManuallyDrop::drop(&mut (*p).value);
                release_weak(self.ptr);
            }
        }
    }
}

impl<T> MyWeak<T> {
    pub fn upgrade(&self) -> Option<MyRc<T>> {
        // SAFETY: a weak keeps the allocation (not the value) alive.
        let inner = unsafe { self.ptr.as_ref() };
        let s = inner.strong.get();
        if s == 0 { return None; }
        inner.strong.set(s + 1);
        Some(MyRc { ptr: self.ptr, _owns: PhantomData })
    }
}

impl<T> Drop for MyWeak<T> {
    // SAFETY: we hold one weak count.
    fn drop(&mut self) { unsafe { release_weak(self.ptr) } }
}
```
</details>

---

## D10 — `MyCell<T>` and globals without `static mut` (6 min)

`MyCell<T>` on `UnsafeCell<T>` with `new`, `get` (`T: Copy`), `set`, `replace`; a global
`hit() -> u64` counter; a global `register(name) -> usize` registry.

**What to check:** no `unsafe impl Sync` (it must stay `!Sync`); no method returns a
reference into the cell; `set` drops the old value *after* the `&mut` is gone; `AtomicU64` +
`fetch_add(.., Relaxed) + 1`; `static M: Mutex<Vec<String>> = Mutex::new(Vec::new())`.

<details><summary>Reference solution</summary>

```rust
use std::cell::UnsafeCell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

pub struct MyCell<T> { v: UnsafeCell<T> }

impl<T> MyCell<T> {
    pub const fn new(v: T) -> Self { MyCell { v: UnsafeCell::new(v) } }
    pub fn replace(&self, new: T) -> T {
        // SAFETY: !Sync => one thread; no references into the cell exist anywhere.
        unsafe { std::mem::replace(&mut *self.v.get(), new) }
    }
    pub fn set(&self, new: T) { drop(self.replace(new)); }
}

impl<T: Copy> MyCell<T> {
    // SAFETY: as in replace.
    pub fn get(&self) -> T { unsafe { *self.v.get() } }
}

static HITS: AtomicU64 = AtomicU64::new(0);
pub fn hit() -> u64 { HITS.fetch_add(1, Ordering::Relaxed) + 1 }

static NAMES: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub fn register(name: &str) -> usize {
    let mut n = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    n.push(name.to_owned());
    n.len()
}
```
</details>

---

## D11 — Bump arena (15 min)

`Arena::new(chunk_size)`, `alloc_layout(&self, Layout) -> NonNull<u8>`, `alloc<T>(&self, T) -> &mut T`,
and `Drop` freeing every chunk. Zero-size requests use no memory.

**What to check:** `Cell<*mut u8>` for `ptr`/`end`, `RefCell<Vec<(NonNull<u8>, Layout)>>` for
chunks; padding computed from `addr()` but the pointer derived with `add()` (provenance);
new chunk size `max(chunk_size, size + align)`; `#[allow(clippy::mut_from_ref)]` with a reason;
values are never dropped (documented).

<details><summary>Reference solution</summary>

```rust
use std::alloc::{self, Layout};
use std::cell::{Cell, RefCell};
use std::ptr::{self, NonNull};

pub struct Arena {
    ptr: Cell<*mut u8>,
    end: Cell<*mut u8>,
    chunks: RefCell<Vec<(NonNull<u8>, Layout)>>,
    chunk_size: usize,
}

impl Arena {
    pub fn new(chunk_size: usize) -> Self {
        Arena { ptr: Cell::new(ptr::null_mut()), end: Cell::new(ptr::null_mut()),
                chunks: RefCell::new(Vec::new()), chunk_size: chunk_size.max(1) }
    }

    fn try_bump(&self, size: usize, align: usize) -> Option<NonNull<u8>> {
        let p = self.ptr.get();
        if p.is_null() { return None; }
        let pad = p.addr().checked_next_multiple_of(align)? - p.addr();
        if pad.checked_add(size)? > self.end.get().addr() - p.addr() { return None; }
        // SAFETY: pad + size fits in the current chunk.
        unsafe {
            let start = p.add(pad);
            self.ptr.set(start.add(size));
            Some(NonNull::new_unchecked(start))
        }
    }

    pub fn alloc_layout(&self, l: Layout) -> NonNull<u8> {
        if l.size() == 0 {
            // SAFETY: align is nonzero.
            return unsafe { NonNull::new_unchecked(ptr::without_provenance_mut(l.align())) };
        }
        if let Some(p) = self.try_bump(l.size(), l.align()) { return p; }
        let bytes = self.chunk_size.max(l.size() + l.align());
        let cl = Layout::from_size_align(bytes, l.align().max(16)).unwrap();
        // SAFETY: nonzero size.
        let raw = unsafe { alloc::alloc(cl) };
        let chunk = NonNull::new(raw).unwrap_or_else(|| alloc::handle_alloc_error(cl));
        self.chunks.borrow_mut().push((chunk, cl));
        self.ptr.set(raw);
        // SAFETY: one past the end of the chunk.
        self.end.set(unsafe { raw.add(bytes) });
        self.try_bump(l.size(), l.align()).unwrap()
    }

    #[allow(clippy::mut_from_ref)] // each allocation is fresh, disjoint memory
    pub fn alloc<T>(&self, v: T) -> &mut T {
        let p = self.alloc_layout(Layout::new::<T>()).cast::<T>();
        // SAFETY: aligned, fresh, lives as long as &self (chunks freed only in Drop).
        unsafe { p.as_ptr().write(v); &mut *p.as_ptr() }
    }
}

impl Drop for Arena {
    fn drop(&mut self) {
        for &(p, l) in self.chunks.get_mut().iter() {
            // SAFETY: allocated with layout `l`; no borrows of the arena remain.
            unsafe { alloc::dealloc(p.as_ptr(), l) };
        }
    }
}
```
</details>

---

## D12 — `ArrayVec<T, N>` (12 min)

`const fn new`, `try_push -> Result<(), T>`, `pop`, `truncate`, `Deref`/`DerefMut` to `[T]`,
`Drop`.

**What to check:** `[const { MaybeUninit::uninit() }; N]`; `try_push` returns the value in
`Err`; `pop` uses `assume_init_read` after decrementing; `truncate` sets `len` before
`drop_in_place`; `Drop` calls `truncate(0)`.

<details><summary>Reference solution</summary>

```rust
use std::mem::MaybeUninit;
use std::ops::{Deref, DerefMut};
use std::{ptr, slice};

pub struct ArrayVec<T, const N: usize> { len: usize, data: [MaybeUninit<T>; N] }

impl<T, const N: usize> ArrayVec<T, N> {
    pub const fn new() -> Self { ArrayVec { len: 0, data: [const { MaybeUninit::uninit() }; N] } }

    pub fn try_push(&mut self, v: T) -> Result<(), T> {
        if self.len == N { return Err(v); }
        self.data[self.len].write(v);
        self.len += 1;
        Ok(())
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 { return None; }
        self.len -= 1;
        // SAFETY: was the last initialized slot, now outside the prefix.
        Some(unsafe { self.data[self.len].assume_init_read() })
    }

    pub fn truncate(&mut self, n: usize) {
        if n >= self.len { return; }
        let tail: *mut [T] = &mut self[n..];
        self.len = n;
        // SAFETY: initialized, no longer reachable through self.
        unsafe { ptr::drop_in_place(tail) };
    }
}

impl<T, const N: usize> Deref for ArrayVec<T, N> {
    type Target = [T];
    // SAFETY: [0, len) initialized; MaybeUninit<T> has T's layout.
    fn deref(&self) -> &[T] {
        unsafe { slice::from_raw_parts(self.data.as_ptr().cast(), self.len) }
    }
}

impl<T, const N: usize> DerefMut for ArrayVec<T, N> {
    // SAFETY: as above + unique.
    fn deref_mut(&mut self) -> &mut [T] {
        unsafe { slice::from_raw_parts_mut(self.data.as_mut_ptr().cast(), self.len) }
    }
}

impl<T, const N: usize> Drop for ArrayVec<T, N> {
    fn drop(&mut self) { self.truncate(0); }
}
```
</details>

---

## D13 — FFI round trip (10 min)

Declare `strlen` and `qsort` in an `unsafe extern "C"` block; write safe
`c_strlen(&CStr) -> usize`, `qsort_i32(&mut [i32])` with an `extern "C"` comparator, and an
exported `#[unsafe(no_mangle)] extern "C"` pair `greet(name) -> *mut c_char` /
`free_string(*mut c_char)`.

**What to check:** `unsafe extern`, not `extern`; `Option<unsafe extern "C" fn(..) -> c_int>`
for the comparator; `a.cmp(&b) as c_int` (not `a - b`: overflow); exported pointer-taking
functions are `unsafe extern "C" fn` with `# Safety` docs; null checks; `CString::into_raw`
paired with `CString::from_raw`.

<details><summary>Reference solution</summary>

```rust
use std::ffi::{CStr, CString, c_char, c_int, c_void};

unsafe extern "C" {
    fn strlen(s: *const c_char) -> usize;
    fn qsort(base: *mut c_void, n: usize, size: usize,
             cmp: Option<unsafe extern "C" fn(*const c_void, *const c_void) -> c_int>);
}

pub fn c_strlen(s: &CStr) -> usize {
    // SAFETY: &CStr is NUL-terminated and alive during the call.
    unsafe { strlen(s.as_ptr()) }
}

unsafe extern "C" fn cmp_i32(a: *const c_void, b: *const c_void) -> c_int {
    // SAFETY: qsort passes pointers to elements of our [i32].
    let (a, b) = unsafe { (*a.cast::<i32>(), *b.cast::<i32>()) };
    a.cmp(&b) as c_int
}

pub fn qsort_i32(xs: &mut [i32]) {
    // SAFETY: base/len/size describe the slice; comparator matches the C signature.
    unsafe { qsort(xs.as_mut_ptr().cast(), xs.len(), size_of::<i32>(), Some(cmp_i32)) }
}

/// # Safety
/// `name` must be NULL or a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greet(name: *const c_char) -> *mut c_char {
    if name.is_null() { return std::ptr::null_mut(); }
    // SAFETY: caller contract.
    let Ok(name) = unsafe { CStr::from_ptr(name) }.to_str() else { return std::ptr::null_mut() };
    CString::new(format!("hello, {name}!")).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// # Safety
/// `s` must be NULL or come from `greet`, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn free_string(s: *mut c_char) {
    if !s.is_null() {
        // SAFETY: came from CString::into_raw.
        drop(unsafe { CString::from_raw(s) });
    }
}
```
</details>
