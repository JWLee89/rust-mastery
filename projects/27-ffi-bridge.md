# Project 27 — `ffi-bridge`: Rust calling C, and C calling Rust

Build a bridge in **both directions** with nothing but `std`, a C compiler and your own discipline. First you wrap a small C library (an in-memory key/value
store with an opaque handle, borrowed strings, an out-parameter struct and a callback) in a *safe* Rust API. Then you do the reverse:
export a Rust library through a C ABI (`cdylib` + `staticlib`, a hand-written header) and drive it from a C test program, including the
case where Rust code panics and the C caller must not notice anything worse than an error code. FFI is where "who owns this memory, for how long, and who frees it"
stops being a compiler check and becomes a *written contract*. This is the project that teaches you to write it down.

**Difficulty:** ★★★★☆  **Estimated time:** 18–26 hours
**Prerequisites:** [Module 11 (unsafe & internals)](../modules/11-unsafe-and-internals/README.md),
[Module 08 (smart pointers)](../modules/08-smart-pointers-interior-mutability/README.md),
[Module 04 (errors, modules, testing)](../modules/04-errors-modules-testing/README.md),
[Module 02 (ownership)](../modules/02-ownership-borrowing/README.md). You also need a C compiler (`cc` on PATH; Xcode command-line tools on macOS, `build-essential` on Linux) and basic C literacy (pointers, `malloc/free`, `const char *`).

---

## What you will learn

| Rust concept | Where it bites in THIS project | Question you must be able to answer afterward |
|---|---|---|
| `unsafe extern "C"` blocks, `safe fn` items (edition 2024) | Declaring the C API | Why did the 2024 edition make `extern` blocks `unsafe`, and what does marking one item `safe fn` assert? |
| `#[repr(C)]` and layout agreement | `kv_stats`, `wf_entry` shared with C | What is the *only* layout guarantee of `repr(Rust)` structs, and how do you check that both sides agree? |
| Opaque handles | `kv_store*` | How do you declare a C type you never look inside, so that it is `!Send`, `!Sync`, `!Unpin` and not constructible in Rust? |
| `CString` / `CStr` / NUL handling | Every string crossing the boundary | Why is `CString::new(s).unwrap().as_ptr()` a dangling pointer by the next statement? |
| Ownership transfer (`Box::into_raw` / `from_raw`) | `wf_new` / `wf_free` | Who frees what, with which allocator, and what happens if you free a Rust allocation with C's `free`? |
| Niches: `Option<NonNull<T>>`, `Option<extern "C" fn>` | Nullable pointers and callbacks | Why can `Option<extern "C" fn(..)>` be passed where C expects a nullable function pointer, but `Option<*const T>` is *not* the same size as `*const T`? |
| Callbacks with user-data (`*mut c_void` + trampoline) | `kv_foreach` | How does a *generic* Rust closure become a single C function pointer, and where does the closure live while C runs? |
| Unwinding across FFI | A panic in a callback or an exported function | What happens when a panic leaves an `extern "C" fn`, and what is `extern "C-unwind"` for? |
| `catch_unwind` and `UnwindSafe` | The panic boundary in every exported function | Why is `AssertUnwindSafe` a promise by *you*, and what state can a caught panic leave behind? |
| `#[unsafe(no_mangle)]`, crate types | Exporting symbols | What is name mangling, and why did 2024 require `unsafe(...)` around `no_mangle`? |
| Safety documentation as design | `# Safety` on every `unsafe fn` and the C header comments | For each pointer parameter: *null? aligned? initialised? lifetime? aliasing? thread?* |
| Miri's limits | Testing | Why can Miri not run your FFI tests, and how do you still get sanitizer-grade checking? |

## Ground rules

* **std only** in Rust: no `libc`, `cc` (the *crate*), `bindgen`, `cbindgen`, `cstr`, `errno`. The C compiler is invoked via `std::process::Command` from `build.rs` (or a documented manual step for part 1; both are acceptable, a `build.rs` is better practice). Declare every extern function yourself, from the header, by hand.
* **Edition 2024 syntax only:** `unsafe extern "C" { .. }`, `#[unsafe(no_mangle)]`, `unsafe { }` inside `unsafe fn`.
* **The safe wrapper may not expose a raw pointer, `*mut c_void`, `CString`, or any `unsafe fn` in its public API.** Everything public is safe *and sound*: no sequence of safe calls may cause UB.
* **No `unwrap()`/`expect()`/`panic!` on the C-facing side of the exported library** except inside a `catch_unwind` closure. Every exported function returns a status code and cannot unwind.
* **Every `unsafe` block has a `// SAFETY:` comment; every `unsafe fn` has `# Safety`; every C function declaration you write has a comment copying the contract from the header** (ownership, nullability, lifetime, thread-safety).
* **Never take a Rust `enum`, `bool`, `char`, `&T`, `&mut T`, `Box<T>`, `String`, or `Vec<T>` as a parameter of an `extern "C" fn` that C calls.** C may pass any bit pattern; validity invariants are *your* problem. Use integers, raw pointers, `NonNull`, `Option<NonNull<_>>` and `Option<extern "C" fn>`; convert and validate inside.
* **The C code is compiled with `-std=c11 -Wall -Wextra -Werror`** and, for the C-only tests, with `-fsanitize=address,undefined`.
* **Forbidden shortcuts:**

| Shortcut | Why not |
|---|---|
| `std::mem::transmute` between pointer/integer/function types | Hides provenance and ABI assumptions; `as` casts, `NonNull::cast`, and `Option<..>` cover every case here. |
| `Box::from_raw` on a pointer that came from C's `malloc`, or `free` on one from `Box::into_raw` | Different allocators: UB. Each side frees only what it allocated. |
| Returning `CString::as_ptr()` from a function that drops the `CString` | Dangling. Use `into_raw` and a matching `*_free`. |
| `Vec<u8>` + manual NUL appending instead of `CString` | Misses interior-NUL validation; that is a bug source *you must learn to see*. |
| `String::from_utf8_unchecked` / `CStr::to_str().unwrap()` on bytes from C | C strings are not guaranteed UTF-8. Decide: error, lossy conversion, or bytes. |
| Copy-pasting the header into Rust with `bindgen`-style tools | The learning is in reading each prototype and choosing the Rust type. |

## Concept labs (do these BEFORE the milestone that needs them)

Run them in a scratch directory with `rustc --edition 2024 file.rs`.

### Lab A — the edition 2024 FFI syntax (before M1). Two deliberately broken programs

```rust
extern "C" { fn abs(x: i32) -> i32; }
fn main() { println!("{}", unsafe { abs(-3) }); }
```

**Predict:** compile? **Run.** Error: "extern blocks must be unsafe" (no code). Fix by `unsafe extern "C" { safe fn abs(x: i32) -> i32; fn strlen(s: *const std::ffi::c_char) -> usize; }`; call `abs(-3)` *without* `unsafe` and `strlen(c"hello".as_ptr())` *with* it (`c"..."` is a C-string literal, giving a `&CStr`). Observed output: `3` and `5`.
**Explain:** an `extern` block is a *promise by you* about someone else's code; the compiler cannot verify the signature. `safe fn` lets you say "calling this is safe for every possible argument": is that true of `strlen`? Why is it true for `abs`?
Second program:

```rust
#[no_mangle]
pub extern "C" fn answer() -> i32 { 42 }
fn main() {}
```

**Predict, run:** "unsafe attribute used without unsafe". Fix with `#[unsafe(no_mangle)]`. **Explain:** exporting an unmangled symbol can collide with any other symbol of that name in the final binary (including libc's), and that is link-time UB the compiler cannot detect.

### Lab B — niches across the boundary (before M1)

```rust
use std::mem::size_of;
use std::ptr::NonNull;
fn main() {
    println!("{} {}", size_of::<extern "C" fn(i32)>(), size_of::<Option<extern "C" fn(i32)>>());
    println!("{} {}", size_of::<*const u8>(), size_of::<Option<*const u8>>());
    println!("{} {}", size_of::<NonNull<u8>>(), size_of::<Option<NonNull<u8>>>());
    println!("{} {}", size_of::<&u8>(), size_of::<Option<&u8>>());
    println!("{} {}", size_of::<bool>(), size_of::<Option<bool>>());
}
```

**Predict** all ten. **Run.** (64-bit: `8 8`, `8 16`, `8 8`, `8 8`, `1 1`.)
**Explain:** `fn` pointers, `&T` and `NonNull<T>` can never be null, so `None` is represented *by* null: `Option<extern "C" fn>` is ABI-compatible with a nullable C function pointer. A raw pointer *can* be null, so it has no niche. Which of these types would you use for (a) a C function that may return NULL, (b) a callback parameter that C allows to be NULL, (c) a parameter that must never be NULL?

### Lab C — `CString`, `CStr`, and the dangling temporary (before M2)

```rust
use std::ffi::{CStr, CString};
fn main() {
    println!("{:?}", CString::new("a\0b").is_err());
    let c = CString::new("héllo").unwrap();
    println!("{} {}", c.as_bytes().len(), c.as_bytes_with_nul().len());
    println!("{:?}", CStr::from_bytes_with_nul(b"hi\0").is_ok());
    println!("{:?}", CStr::from_bytes_with_nul(b"hi").is_err());
    println!("{:?}", CStr::from_bytes_with_nul(b"h\0i\0").is_err());
    let bad = CStr::from_bytes_with_nul(b"\xff\xfe\0").unwrap();
    println!("{:?} {}", bad.to_str().is_err(), bad.to_string_lossy());
}
```

**Predict** all lines. **Run.** (`true`, `6 7`, `true`, `true`, `true`, `true` + replacement characters.)
Then, in another file, write `let p = CString::new("hi").unwrap().as_ptr();` and use `p`. **Predict** what the compiler says. **Run** with `-D warnings`: the lint `dangling_pointers_from_temporaries` fires ("this creates a dangling pointer because temporary `CString` is dropped at end of statement"). Fix it **two ways**: (a) bind the `CString` to a variable that outlives `p`'s use; (b) pass `c"literal".as_ptr()` when the string is a compile-time constant.
**Explain:** `as_ptr` returns a raw pointer, which carries *no lifetime*. Which API in your wrapper must therefore be a function taking a closure or a guard, and which can take `&CStr`?

### Lab D — `Box::into_raw` / `from_raw` accounting (before M4)

```rust
use std::cell::Cell;
thread_local! { static D: Cell<u32> = const { Cell::new(0) }; }
struct T(u32);
impl Drop for T { fn drop(&mut self) { D.set(D.get() + 1); } }
fn main() {
    let raw: *mut T = Box::into_raw(Box::new(T(1)));
    println!("after into_raw: drops={}", D.get());
    let _ = unsafe { &*raw }.0;
    drop(unsafe { Box::from_raw(raw) });
    println!("after from_raw+drop: drops={}", D.get());
    let leaked = Box::into_raw(Box::new(T(2)));
    let _ = leaked;
    println!("end: drops={}", D.get());
}
```

**Predict** the three counts. **Run.** (`0`, `1`, `1`.) **Explain:** `into_raw` *forgets* the box: the allocation and the value live on, owned by whoever holds `raw`. `from_raw` re-creates the owner, whose `Drop` then runs. What are the three ways this goes wrong with a handle given to C: *never freed*, *freed twice*, *freed with the wrong function*? Which of them can your `*_free` guard against (e.g. a null check), and which can it **not**?

### Lab E — panic across `extern "C"` (before M5)

```rust
use std::panic::catch_unwind;
extern "C" fn bad() { panic!("in extern C"); }
extern "C-unwind" fn ok() { panic!("in extern C-unwind"); }
fn main() {
    let r = catch_unwind(|| ok());
    println!("C-unwind caught: {}", r.is_err());
    let r = catch_unwind(|| bad());
    println!("unreachable: {}", r.is_err());
}
```

**Predict** each line, and the process exit status. **Run** (`echo $?`). First line prints `true`; then the `bad()` panic message is printed and the process **aborts** ("panic in a function that cannot unwind"), so the last `println!` never runs and the status is a signal (134 on Linux/macOS shells). **Explain:** since Rust 1.81 a panic reaching the end of a non-`unwind` `extern "C"` function aborts instead of being UB. That is the *safety net*, not the design. Your design must make panics impossible to leak. How is `C-unwind` different, and *when* is it the right ABI (hint: both sides are compiled with unwinding support and agree on it; a C library compiled without `-fexceptions` is not one of them)?

## Requirements

### Part 1 — wrap a C library (`tinykv`)

**R1. The C library.** Write `c/kv.c` (≤ 120 lines, `-std=c11 -Wall -Wextra -Werror`, no external deps) implementing this header (provided; do not change it). Use a plain growable or fixed array; speed is irrelevant.

```c
/* c/kv.h */
#ifndef KV_H
#define KV_H
#include <stddef.h>
#include <stdint.h>
typedef struct kv_store kv_store;                            /* opaque */
typedef struct { uint32_t len; uint32_t cap; int32_t last_error; } kv_stats;
typedef void (*kv_visit_fn)(const char *key, const char *value, void *user);

kv_store   *kv_open(size_t capacity);      /* NULL on OOM or capacity == 0. Caller owns; free with kv_close. */
void        kv_close(kv_store *s);         /* NULL is allowed. Invalidates all pointers returned by kv_get. */
int         kv_put(kv_store *s, const char *key, const char *value);
                                           /* copies both strings. 0 ok; -1 any NULL argument; -2 full / OOM. */
const char *kv_get(const kv_store *s, const char *key);
                                           /* BORROWED: valid until the next kv_put or kv_close on s. NULL if absent. */
size_t      kv_foreach(const kv_store *s, kv_visit_fn f, void *user);
                                           /* calls f for each entry (insertion order); returns the count.
                                              f must not call back into this store and must not longjmp or throw. */
void        kv_stats_get(const kv_store *s, kv_stats *out);   /* fills *out. */
char       *kv_dump(const kv_store *s);    /* NEW malloc'd "key=value\n"* string. Free with kv_free_string. NULL on OOM. */
void        kv_free_string(char *p);       /* NULL is allowed. Only for pointers from kv_dump. */
size_t      kv_debug_live_stores(void);    /* leak counters for tests: opened - closed */
size_t      kv_debug_live_strings(void);   /* kv_dump results not yet freed */
#endif
```

`kv_put` on an existing key replaces the value (the old value's pointer is then invalid: say so in your own comments). Behaviour the header comments leave open, which you must implement exactly so the wrapper and tests agree: `kv_stats.len` is the number of entries, `.cap` the capacity given to `kv_open`, and `.last_error` the code (`-2`) of the most recent failed `kv_put`, or `0` if none has failed; replacing an existing key in a *full* store succeeds (`0`); `kv_foreach` with a NULL `f` or NULL store returns `0`; `kv_stats_get`, `kv_get` and `kv_dump` with a NULL store do nothing / return NULL. Test the C library alone first with a C `main` under ASan/UBSan.
**R2. Build.** `tinykv-sys/build.rs` invokes `cc` (via `Command`, honouring `$CC` if set) to compile `kv.c` into an object, then `ar rcs libkv.a` (or `cc -shared` for a dylib: pick static), emits `cargo:rustc-link-search=native={OUT_DIR}`, `cargo:rustc-link-lib=static=kv`, and `cargo:rerun-if-changed=c/kv.c`/`c/kv.h`. It fails with a *readable* message if `cc` is missing.
**R3. Raw bindings (`tinykv-sys`).** One `unsafe extern "C"` block, hand-written, plus `#[repr(C)] pub struct kv_stats`, the callback type alias, and the opaque `kv_store` type. Use `Option<NonNull<kv_store>>` for the return of `kv_open`, `Option<unsafe extern "C" fn(..)>` for the callback type, `*const c_char` for strings. Add a layout test: `size_of::<kv_stats>() == 12` and `offset_of!(kv_stats, last_error) == 8`, mirrored by a `_Static_assert` in a C test.
**R4. Safe wrapper (`tinykv`).**

```rust
pub struct Store { raw: NonNull<ffi::kv_store> }        // Drop -> kv_close
impl Store {
    pub fn with_capacity(cap: usize) -> Result<Store, Error>;
    pub fn put(&mut self, key: &str, value: &str) -> Result<(), Error>;      // interior NUL -> Err, not panic
    pub fn get(&self, key: &str) -> Result<Option<&CStr>, Error>;            // borrow tied to &self
    pub fn get_str(&self, key: &str) -> Result<Option<&str>, Error>;         // UTF-8 checked
    pub fn for_each<F: FnMut(&CStr, &CStr)>(&self, f: F) -> usize;
    pub fn stats(&self) -> Stats;
    pub fn dump(&self) -> Result<String, Error>;                            // copies, then frees the C string
}
```

`Error` is an enum (`InteriorNul(NulError)`, `Full`, `NullArgument`, `Oom`, `Utf8(Utf8Error)`), implements `Display + std::error::Error`, and is `#[non_exhaustive]`.
**R5. Lifetimes encode the C contract.** `get` returns a reference that *cannot* outlive a later `put`: the test is a `compile_fail` doctest (`E0502`). Show the equivalent bug in C in a comment.
**R6. Callbacks.** `for_each` supports any `FnMut` closure through a generic trampoline. If the closure **panics**, the panic is caught inside the trampoline, remaining callbacks are skipped (C keeps calling the trampoline; it just returns immediately), and the panic is **re-raised with `resume_unwind` after `kv_foreach` returns**. A test proves no unwinding crosses C and the store stays usable.

### Part 2 — export Rust as a C library (`wordfreq`)

**R7. Crate.** `wordfreq-c/Cargo.toml`: `[lib] crate-type = ["cdylib", "staticlib", "rlib"]`. Set `[lib] name = "wordfreq"` so the artifacts are `libwordfreq.{a,so,dylib}`. A hand-written `include/wordfreq.h` is the authoritative contract:

Wrap the declarations below in an include guard and `#include <stddef.h>` / `<stdint.h>` (the excerpt omits them; without them `size_t` and `uint32_t` do not compile).

```c
typedef struct wf_counter wf_counter;                                   /* opaque */
typedef struct { const char *word; uint32_t count; } wf_entry;           /* word: borrowed from the counter */
typedef void (*wf_visit_fn)(const char *word, uint32_t count, void *user);
#define WF_OK 0
#define WF_E_NULL (-1)
#define WF_E_UTF8 (-2)
#define WF_E_PANIC (-99)
wf_counter *wf_new(void);                              /* never NULL unless OOM-abort; free with wf_free */
void        wf_free(wf_counter *c);                    /* NULL allowed */
int32_t     wf_add(wf_counter *c, const char *text);   /* splits on Unicode whitespace, lower-cases (to_lowercase), counts. Returns WF_*. */
uint32_t    wf_count(const wf_counter *c, const char *word);          /* 0 if absent, NULL, or invalid UTF-8 */
size_t      wf_top(const wf_counter *c, wf_entry *out, size_t cap);   /* fills up to cap entries, count desc then word asc; returns n filled.
                                                                         word pointers valid until the next wf_add or wf_free on c */
int32_t     wf_each(const wf_counter *c, wf_visit_fn f, void *user);  /* calls f for each entry; f may be NULL -> WF_E_NULL */
char       *wf_report(const wf_counter *c);            /* NEW string, owned by the caller; free with wf_string_free ONLY */
void        wf_string_free(char *s);                   /* NULL allowed; ONLY for wf_report results */
const char *wf_version(void);                          /* static, never freed */
```

Details the header excerpt leaves open (put them in the real header's comments): `wf_count` is an exact lookup of the *already lower-cased* key (`wf_count(c, "The")` is `0`); `wf_each` visits entries in the same count-desc, word-asc order as `wf_top`; `wf_report` is one `"<word> <count>\n"` line per entry in that order (as in the session below), and returns NULL for a NULL counter; `wf_top` with `cap == 0` or a NULL `out` returns `0`.

**R8. Implementation constraints.** The counter stores keys as `CString` (decide *why*: so `wf_top` can hand out borrowed `const char *` without copying), `wf_new/wf_free` use `Box::into_raw/from_raw`, every exported function is `#[unsafe(no_mangle)] pub extern "C"`, takes only FFI-safe types, validates every pointer, and **cannot unwind**: the body is wrapped in `catch_unwind(AssertUnwindSafe(..))` returning `WF_E_PANIC` (or `0`/`NULL` for functions without a status). `wf_version` returns a pointer to a `'static` NUL-terminated string (a `c"..."` literal, or `concat!("wordfreq ", env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()`; the `.cast()` is needed because that pointer is `*const u8` and `c_char` is `i8` on Apple silicon).
**R9. Test hook.** Behind a Cargo feature `test-hooks`, `wf_add(c, "__panic__")` panics inside. The C test checks the call returns `WF_E_PANIC` and the counter is still usable (document what state a panic *midway through* `wf_add` can leave; make `wf_add` build its updates first and apply them after, so the answer is "unchanged").
**R10. C test program.** `ctest/test.c` (compiled with `-std=c11 -Wall -Wextra -Werror`) exercises every function, includes `_Static_assert(sizeof(wf_entry) == 2 * sizeof(void *), ..)`, passes a callback with user data, passes NULL everywhere NULL is documented, frees everything, and exits 0. A Rust *integration test* builds and runs it with `Command` against both the `staticlib` and the `cdylib`.
**R11. Example session.** `run.sh` first runs `cargo build -p wordfreq-c --features test-hooks` (so the `__panic__` hook is present), then compiles and runs the C test once against the static archive and once against the shared library.

(The deliberate panic also prints Rust's usual `thread '<unnamed>' panicked at ... hook` message on *stderr* before the `wf_add:` line; that is the panic hook, not a failure.)

```text
$ ctest/run.sh
cc -std=c11 -Wall -Wextra -Werror ctest/test.c -Iinclude -L target/debug -lwordfreq -Wl,-rpath,$PWD/target/debug -o target/ctest
wf_add: 0 0 -1 -99
top[0]=("the", 3) top[1]=("a", 2)
report:
the 3
a 2
...
wordfreq 0.1.0
ALL OK
```

## Milestones

| # | Milestone | Done when | Think first (DESIGN.md) | Checkpoint question |
|---|---|---|---|---|
| M1 | C library + header + C test under ASan/UBSan; raw `tinykv-sys` bindings, `build.rs`, Labs A, B (R1–R3) | `cargo run -p tinykv-sys --example raw` prints the dump; layout test green | For each C prototype: which Rust type, and why (`*const c_char` vs `&CStr`, `Option<NonNull<_>>` vs `*mut`)? How does the opaque type avoid being constructed or moved? | What exactly does `safe fn` promise, and which of your ten prototypes could honestly be marked `safe`? (Look at `kv_debug_live_stores`: what does "for every possible argument" mean for a function with no arguments, and what else must be true for it to be safe?) |
| M2 | `Store` open/close/put/get (R4 partly, R5), Lab C | Round trips, interior-NUL error, `get` borrow `compile_fail`, leak counters back to 0 | Who owns the `CString` during `kv_put`? During `kv_get`? What is the lifetime of the returned `&CStr` and what *in the C header* justifies it? | Why can the `&CStr` returned by `get` not be used after `put`, even though Rust cannot see C's `realloc`? Which Rust feature encodes the C comment? |
| M3 | `dump`, `stats`, errors (R4) | `dump` copies then frees exactly once (`kv_debug_live_strings() == 0`); `Error` conversions tested | Where is the one place a C-owned string becomes a Rust-owned one, and what happens to the C string if the UTF-8 conversion fails? | Make `dump` return early on an error *after* the C call: do you still free the C string? Show the guard type that guarantees it. |
| M4 | Callbacks: trampoline, closure user-data, panic containment (R6), Labs D, E | closure-captures test; panic test; early-skip test | What is `user` pointing at, and who owns it? How does the trampoline find the right `F`? | Why must the trampoline be `extern "C"` and *generic*, and what does `&mut f as *mut F as *mut c_void` rely on to be sound? |
| M5 | `wordfreq` crate (R7, R8) | All exports implemented; `cargo test` (Rust-side) green | Which pointer parameters can be NULL? Which return pointers are owned/borrowed/static? What state does a failed `wf_add` leave? | Why does the *header* (not the Rust code) have to be the source of truth? How could they drift apart, and how do you detect it? |
| M6 | C test program + panic hook + build integration (R9–R11) | `ctest/run.sh` prints `ALL OK` for static and dynamic | How do you locate the staticlib/cdylib from an integration test? What link flags does a static Rust library need (`rustc --print native-static-libs`)? | Why is `-Wl,-rpath` (or `LD_LIBRARY_PATH`) needed for the cdylib but not for the staticlib? |
| M7 | Hardening and docs | Acceptance criteria | Write the "contract table" (below) for every exported function. | Which assumptions in your contract table does the *compiler* check, and which are social? |

**Contract table** (fill in DESIGN.md; one row per function and per pointer argument): *function · arg · may be NULL? · who owns · lifetime of any borrowed pointer · thread-safety · what if violated.*

## Implementation guidance

### Layout

```text
ffi-bridge/
  Cargo.toml                 (workspace = tinykv-sys, tinykv, wordfreq-c)
  tinykv-sys/{build.rs, c/kv.h, c/kv.c, c/test.c, src/lib.rs}
  tinykv/src/lib.rs          (safe wrapper)
  wordfreq-c/{include/wordfreq.h, src/lib.rs, ctest/test.c, ctest/run.sh, tests/c_abi.rs}
```

```rust
// tinykv-sys/src/lib.rs
#[repr(C)] pub struct kv_store { _data: [u8; 0], _marker: PhantomData<(*mut u8, PhantomPinned)> }
pub type kv_visit_fn = Option<unsafe extern "C" fn(*const c_char, *const c_char, *mut c_void)>;
unsafe extern "C" { pub fn kv_open(capacity: usize) -> Option<NonNull<kv_store>>; /* ... */ }
// tinykv/src/lib.rs
unsafe extern "C" fn trampoline<F: FnMut(&CStr, &CStr)>(k: *const c_char, v: *const c_char, user: *mut c_void);
struct Ctx<F> { f: F, panic: Option<Box<dyn Any + Send>> }
// wordfreq-c/src/lib.rs
pub struct Counter { map: HashMap<CString, u32> }
#[unsafe(no_mangle)] pub extern "C" fn wf_new() -> *mut Counter;
#[unsafe(no_mangle)] pub unsafe extern "C" fn wf_add(c: *mut Counter, text: *const c_char) -> i32;
```

### Decisions you must make and justify

1. **Opaque type spelling.** Zero-length array plus `PhantomData<(*mut u8, PhantomPinned)>` (stable, makes the type `!Send + !Sync + !Unpin` and impossible to construct meaningfully) versus an empty `enum` (cannot be instantiated, but a *reference* to an uninhabited type is a misleading promise and is discouraged in current guidance) versus `extern type` (nightly). Pick the first and say what each marker field contributes.
2. **`Store: Send`? `Sync`?** The C library has no locks. `Send` is sound if the C library has no thread-affinity (check your `kv.c`: no thread-locals, no globals other than the debug counters, which are *not* atomic: what does that do to the claim?). `Sync` requires that every `&self` method is safe to call concurrently: `kv_get`, `kv_foreach`, `kv_stats_get` and `kv_dump` only read the store, but is that *documented in the header*? Decide with a proof, or leave `!Sync` and document. `NonNull<T>` is `!Send` and `!Sync` by default, so any `Send` needs an `unsafe impl` with a written safety comment.
3. **Error mapping.** C codes `-1/-2` to `Error` variants: one function `fn check(rc: c_int) -> Result<(), Error>`. Is `-1` (NULL argument) even reachable from safe Rust? If not, is it `unreachable!()` (can panic), a variant, or a `debug_assert`?
4. **Callback user-data lifetime.** `Ctx<F>` on the stack of `for_each`, passed as `*mut c_void`. Prove that C does not retain `user` after `kv_foreach` returns (header says so). What if it *did* retain it (like `signal` handlers)? Then you would need `Box<Ctx>` + a `Drop` + `'static` bound. State the difference.
5. **String policy.** `&CStr` out (zero-copy, may not be UTF-8) versus `&str` out (checked) versus `String`/`Cow<str>` (copying). Offer both `get` and `get_str`; explain which one you would put in the *default* name and why.
6. **Allocation ownership in part 2.** Strings that C receives from `wf_report` are allocated by Rust's global allocator; C must return them to `wf_string_free`. What if the Rust code were built with a different `#[global_allocator]`? What if you `CString::into_raw`'d vs `libc::malloc`'d? List the rule: *whoever allocates, frees.*
7. **Panic policy.** `catch_unwind` + status code versus building with `panic = "abort"` in the cdylib's profile (profile settings only take effect in the *workspace root* `Cargo.toml`). Compare behaviour, binary size and what the C caller observes. Is `catch_unwind` still useful with `panic=abort`? (No: explain why.)
8. **`HashMap` iteration order and the `wf_top` contract.** The header says count-desc, word-asc. Where is the sort and what keeps the `const char *` stable?

### Common compiler / linker / runtime errors you WILL hit

| Error | Why it is right | Shape of the fix |
|---|---|---|
| *(no code)* "extern blocks must be unsafe" | Lab A | `unsafe extern "C" { .. }` |
| *(no code)* "unsafe attribute used without unsafe" | Lab A | `#[unsafe(no_mangle)]` |
| **E0133** call to unsafe function in the wrapper | FFI functions are `unsafe` unless marked `safe fn` | One tiny `unsafe` block per call with `SAFETY:` |
| **E0308** `*mut kv_store` vs `NonNull<kv_store>` / `*const i8` vs `*const u8` | C `char` is `c_char` (`i8` on x86 and Apple silicon, `u8` on aarch64 Linux: use `std::ffi::c_char`, never `i8`/`u8`) | `c_char`; `.as_ptr()`, `NonNull::new(p)` |
| **E0277** "`*mut c_void` cannot be sent between threads safely" | Raw pointers are `!Send` | Don't put them in thread-crossing types, or `unsafe impl Send` with proof |
| **E0599** `no method named as_ptr` on `Result<CString, _>` | You forgot to handle `NulError` | `?` / `map_err` |
| *(warning, lint)* `dangling_pointers_from_temporaries` | Lab C | Bind the owner |
| *(runtime)* ASan: `attempting double-free` / `free(): invalid pointer` | A `*_free` ran twice, or Rust's `Box::from_raw` ran on a pointer C also frees | One owner per allocation; consume `self` in the wrapper; the C-facing `*_free` cannot detect this, so document it |
| *(linker)* `undefined symbols: _kv_open` / `undefined reference to kv_open` | `build.rs` did not run, the link-search path or library name is wrong, or the C symbol is not exported (`static`) | `cargo:rustc-link-lib=static=kv`; `nm libkv.a` |
| *(linker)* `undefined reference to pthread_...` / `dlsym` etc. when linking the Rust staticlib from C (typical on Linux; on macOS the list is just `-lSystem -lc -lm`, which `cc` already links, so it may link with no extra flags) | A static Rust library needs the system libs std uses | `rustc --print native-static-libs`, add exactly those flags |
| *(runtime)* `dyld: Library not loaded` / `error while loading shared libraries` | The loader cannot find the cdylib | `-Wl,-rpath,<dir>` (works on both), or set `LD_LIBRARY_PATH` / `DYLD_LIBRARY_PATH` |
| *(runtime)* `SIGABRT` "panic in a function that cannot unwind" | Lab E: your catch missed a path | Wrap the whole body; put `catch_unwind` *outside* any code that can panic |
| *(runtime)* ASan: heap-use-after-free in the C test | Your Rust wrapper freed or invalidated something C still reads | Re-read the lifetime column of your contract table |

### Hints

<details><summary>Hint 1 (nudge): `build.rs` without the `cc` crate</summary>

`Command::new(env::var("CC").unwrap_or("cc".into()))` with `-c`, `-o`, `-std=c11`, `-O2`, `-fPIC`; check `status.success()`. Then `ar rcs`. Print the `cargo:` lines to *stdout* with `println!`; anything on stderr is for humans. Remember `OUT_DIR` is an *env var at build-script run time*, not a compile-time `env!`.
</details>

<details><summary>Hint 2 (concept pointer): the opaque handle and `Drop`</summary>

`Store` holds `NonNull<kv_store>`. `Drop` calls `kv_close`. Your `with_capacity` turns `Option<NonNull<_>>` into `Result` by `ok_or(Error::Oom)`. No `Clone`. What does the type system now guarantee about double-close? (And what would `Store: Copy` do?)
</details>

<details><summary>Hint 3 (concept pointer): the trampoline</summary>

A generic function item `trampoline::<F>` is a *distinct* function per `F`; taking its address in a coercion to `unsafe extern "C" fn(..)` is allowed because no captured state is involved: the state travels in `user`. Inside, cast `user` back to `*mut Ctx<F>` and call `(ctx.f)(..)` through a `&mut`. Why is it OK to make a `&mut Ctx<F>` there (think: *aliasing* while C holds the raw pointer)?
</details>

<details><summary>Hint 4 (concept pointer): panic containment shape</summary>

Three steps. In the trampoline: skip the work if a panic is already stored; otherwise run the closure inside `catch_unwind` and stash any payload in the context. In `for_each`, after the C call returns: take the stored payload, if any, and re-raise it with `resume_unwind`. Why is `resume_unwind` better than `panic!(..)` here? (It does not run the panic hook a second time.)
</details>

<details><summary>Hint 5 (shape of solution): each exported function has the same skeleton</summary>

```text
extern "C" fn wf_X(args...) -> status {
    catch_unwind(AssertUnwindSafe(|| -> status {
        validate every pointer (null? utf-8?) -> return an error status early
        convert to safe Rust references with a short, commented `unsafe`
        do the work in safe code
    })).unwrap_or(WF_E_PANIC)
}
```

Write the skeleton once as a private generic helper (`fn guard<R>(default: R, f: impl FnOnce() -> R) -> R`) so *no* exported function can forget it. Is the helper itself allowed to panic?
</details>

<details><summary>Hint 6 (shape of solution): finding the artifact from a Rust integration test</summary>

Do **not** hard-code where `std::env::current_exe()` lives: older Cargo puts it at `target/debug/deps/c_abi-<hash>`, but recent Cargo versions (verified on 1.101) use `target/debug/build/<package>/<hash>/out/c_abi-<hash>` and there is no `deps/` directory at all, so "one directory up" is wrong. Walk `current_exe().ancestors()` to the first directory named `debug` or `release` (or ask `cargo metadata`/honour `CARGO_TARGET_DIR`); the library is `libwordfreq.a` / `.dylib` / `.so` directly in it (use `cfg!(target_os = "macos")` to pick the extension). **Do not assume** `cargo test` produced the `.a`/`.dylib`: it builds the `rlib` the test links against, not necessarily the `staticlib`/`cdylib` (check with `cargo clean && cargo test` and `ls target/debug`). Make the test run `Command::new(env!("CARGO")).args(["build", "-p", "wordfreq-c", "--features", "test-hooks"])` first (and decide what happens to the feature set when it differs from the test's own). With both `.a` and `.dylib`/`.so` in one directory, `-lwordfreq` picks the dynamic one: for the static run pass the archive path explicitly. Pass `-L`, `-l`, and the native-static-libs flags (hard-code per OS in the test; print what `rustc --print native-static-libs` says in DESIGN.md).
</details>

## Acceptance criteria

* `cargo build --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` all clean (clippy's `missing_safety_doc` on).
* The C library compiles with `-std=c11 -Wall -Wextra -Werror` and its C-only test passes under `-fsanitize=address,undefined`.
* **Leak accounting:** after every test in `tinykv`, `kv_debug_live_stores() == 0 && kv_debug_live_strings() == 0` (a test fixture asserts it in `Drop`). The counters are process-global and non-atomic, and `cargo test` runs tests on parallel threads, so a naive fixture is both flaky (another test's live store is counted) and a data race: have the fixture hold a static `Mutex` guard for the whole test (and think about what a panicking test does to a `Mutex`), or run these tests with `--test-threads=1`, and say which in DESIGN.md. Tests include: error returns mid-operation; a panicking callback; `dump` on UTF-8 failure; double `put` on one key.
* `compile_fail` doctests (≥ 3): (a) using a `get` result after `put` (E0502); (b) trying to construct `Store`/`kv_store` by hand; (c) calling `kv_open` without `unsafe` (E0133). **Caveat:** on stable, `rustdoc` only checks that the snippet fails to compile; it does *not* verify the `EXXXX` in `compile_fail,EXXXX` (try a wrong code and see). So also compile each snippet by hand with `rustc --edition 2024` and confirm the code you wrote, and keep a passing twin so the doctest cannot fail for an unrelated reason.
* Layout agreement test in **both** languages (`size_of`, `offset_of!` vs `sizeof`, `offsetof`, `_Static_assert`) for `kv_stats` and `wf_entry`.
* `ctest/run.sh` prints `ALL OK` against the static *and* dynamic library; the C test also passes `NULL` to every function where the header allows it, and checks the documented error code for every disallowed NULL.
* With `--features test-hooks`: the C test observes `WF_E_PANIC` and then keeps using the same counter successfully; **no `SIGABRT`**.
* **Miri:** run the pure-Rust parts (string conversion helpers, `Error`, the `HashMap<CString,u32>` logic, the `guard` helper) under `cargo +nightly miri test`; FFI tests are `#[cfg_attr(miri, ignore)]`. In DESIGN.md state *why* Miri cannot execute them (it interprets Rust MIR and has no way to run native C code, apart from a few shimmed libc calls), and what you use instead (ASan on the C side; the leak counters; a mock backend behind a trait is a stretch goal).
* DESIGN.md contains the filled contract table and answers to all Reflection questions.

## Reflection (write in DESIGN.md)

1. Take one `unsafe` block in `tinykv` and list every fact the compiler would need to check it, then say which of them *you* checked, how, and where it is written down.
2. Why is `Store::get` sound even though C could `realloc` its internals on the next `put`? Which two Rust rules together give the guarantee?
3. **What would break if you changed** `unsafe extern "C" fn trampoline<F>` into `extern "C-unwind" fn` and let the closure panic through `kv_foreach`? Distinguish: C library compiled with `-fexceptions` vs without; what the Rust reference says is UB; what you would *observe*.
4. Why is it a bug to `free()` the result of `wf_report` from C, even if the code seems to work on your machine? (Name two ways it can fail: different allocator, different CRT/`malloc` zone on Windows; a custom `#[global_allocator]`.)
5. **How would this look in your first language and why is the Rust version different?** (Python `ctypes`/`cffi`, Go `cgo`, Java JNI, C#'s P/Invoke: who manages the handle lifetime? Is there a "finalizer" you can rely on? What does the Rust `Drop` + borrow checker version prove at *compile* time that those cannot?)
6. Why must `wf_add` build its updates before applying them? Describe the state of the counter if the panic happened after half of the words were inserted, and how that interacts with `AssertUnwindSafe`.
7. `Option<unsafe extern "C" fn(..)>` is FFI-safe but `Option<Box<T>>` is, too. When is each *appropriate* in a signature C calls, and why is `Option<&T>` also OK, but `&T` with C-provided pointers is a trap?
8. Your header says "valid until next `wf_add`." You store keys in a `HashMap<CString, u32>`; after a rehash, are the `const char *` previously returned still valid? Explain precisely which allocation they point into. Would you *document* that stronger guarantee? Why not?

## Stretch goals

1. **Thread-local `wf_last_error()`** returning `const char *` (owned by the library, valid until the next call on this thread), the pattern used by many C libraries; discuss `thread_local!` with a destructor and `CString`.
2. **A mock backend** (`trait Backend`) so the wrapper's logic can run under Miri; compare coverage with the ASan approach.
3. **A `Windows`/`Linux` CI matrix** reasoning: write what you would change for `.dll`/`.lib`, `__declspec(dllexport)`, and `extern "system"` (do not need to run it).
4. **Make `wordfreq` thread-safe behind the C API:** `wf_new_shared()` returns a handle with an internal `Mutex`; define what `wf_top`'s borrowed pointers can still promise (spoiler: nothing: so introduce a snapshot API that copies). Preview of Module 09.
5. **ABI-stable versioning**: `wf_abi_version()`, struct-size-first-field (`size_t struct_size`) so structs can grow. Research why Windows APIs do this.
6. **Generate the header from a Rust test** (parse your own `extern "C"` items with a tiny hand-written scanner) and fail if the committed header differs: a mini `cbindgen`. Preview of Module 12's macros.
7. **`dlopen`-style loading** of your cdylib from Rust via `unsafe extern "C" { fn dlopen(..); fn dlsym(..); }` and call `wf_version` through a `Option<unsafe extern "C" fn() -> *const c_char>` obtained from `dlsym`. Discuss `transmute` vs `as` for the function pointer, and why this is the one place `transmute` is hard to avoid.

## Further reading

* The Rustonomicon: "Foreign Function Interface" (calling C, callbacks, opaque structs, FFI and unwinding, `repr(C)`).
* The Rust Reference: "External blocks", "Application Binary Interface" (`extern`, `C-unwind`), "Type layout" (`repr(C)`, niche/null-pointer optimisation), "Attributes: `no_mangle`, `unsafe` attributes".
* `std::ffi` docs (`CStr`, `CString`, `c_char`, `c_void`), `std::panic::catch_unwind`/`resume_unwind`, `Box::into_raw`/`from_raw` docs.
* The Rust Edition Guide, 2024 chapters "Unsafe extern", "Unsafe attributes", "`unsafe_op_in_unsafe_fn` warning".
* RFC 2945 (`C-unwind` ABI) summary in the Reference, and the "Panic in a function that cannot unwind" note in the 1.81 release notes.
* The Cargo Book: "Build Scripts" (`cargo:` directives, `OUT_DIR`, `rerun-if-changed`) and "Cargo Targets" (crate types `cdylib`, `staticlib`).
