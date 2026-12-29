//! Fixed versions of `broken/bNN_*.rs`, one submodule each, with the *why* in comments.
//! Try each broken file yourself first: `rustc --edition 2024 --crate-type lib broken/b01_use_after_move.rs`

/// b01 (E0382). `shout` only reads its input, so it should borrow: `&str`.
/// Now `name` is never moved and can be returned afterwards.
pub mod b01 {
    pub fn shout(s: &str) -> String {
        s.to_uppercase()
    }

    pub fn greet() -> (String, String) {
        let name = String::from("ferris");
        let loud = shout(&name); // &String coerces to &str
        (name, loud)
    }
}

/// b02 (E0382 in a loop). `for line in log` calls `IntoIterator::into_iter(log)`,
/// which consumes the Vec on the first round. Iterate by reference instead:
/// `for line in &log` == `for line in log.iter()` yields `&String`.
pub mod b02 {
    pub fn print_three_times(log: &[String]) -> usize {
        let mut printed = 0;
        for _round in 0..3 {
            for line in log {
                println!("{line}");
                printed += 1;
            }
        }
        printed
    }
    // Also valid: keep `log: Vec<String>` and write `for line in &log`.
    // Changing the parameter to `&[String]` is better: the function never needed ownership.
}

/// b03 (E0499). The compiler can't prove `v[0]` and `v[last]` are different places
/// (indices are runtime values), so two `&mut` into `v` conflict.
pub mod b03 {
    /// Fix 1: the purpose-built method.
    pub fn swap_ends(v: &mut [i32]) {
        if v.len() >= 2 {
            let last = v.len() - 1;
            v.swap(0, last);
        }
    }

    /// Fix 2: split into provably disjoint parts.
    pub fn swap_ends_split(v: &mut [i32]) {
        if let Some((first, rest)) = v.split_first_mut()
            && let Some(last) = rest.last_mut()
        {
            std::mem::swap(first, last);
        }
    }

    /// Fix 3: slice patterns produce disjoint bindings too.
    pub fn swap_ends_pattern(v: &mut [i32]) {
        if let [first, .., last] = v {
            std::mem::swap(first, last);
        }
    }
}

/// b04 (E0502). `push` may reallocate, which would free the buffer the iterator is
/// reading — a use-after-free in C++. Rust refuses. Fixes: iterate by index over the
/// ORIGINAL length (indices don't borrow), or compute the additions first.
pub mod b04 {
    pub fn append_doubled_evens(v: &mut Vec<i32>) {
        let n = v.len();
        for i in 0..n {
            if v[i] % 2 == 0 {
                v.push(v[i] * 2); // two-phase borrow: `v[i]` is read before push activates
            }
        }
    }

    /// Phase-separated version: collect, then extend. Clearer intent, one extra allocation.
    pub fn append_doubled_evens_collect(v: &mut Vec<i32>) {
        let extra: Vec<i32> = v.iter().filter(|&&x| x % 2 == 0).map(|x| x * 2).collect();
        v.extend(extra);
    }
}

/// b05 (E0502). `first` borrows into the Vec's buffer; `push` may move that buffer.
/// Copy the `i32` out (it's `Copy`) so no borrow is held across `push`.
pub mod b05 {
    pub fn report(v: &mut Vec<i32>) -> (i32, usize) {
        let first = v[0]; // a copy, not a reference
        v.push(42);
        (first, v.len())
    }
}

/// b06 (E0505). You can't move `v` into `consume` while `first` still borrows it.
/// Finish all reading first, keep only owned/Copy results, then move.
pub mod b06 {
    pub fn consume(v: Vec<String>) -> usize {
        v.len()
    }

    pub fn run() -> (usize, usize) {
        let v = vec![String::from("a"), String::from("bb")];
        let longest = v.iter().map(|s| s.len()).max();
        let first_len = v[0].len(); // usize, no borrow survives
        let n = consume(v);
        (n, first_len + longest.unwrap_or(0))
    }
}

/// b07 (E0506). Assigning to `*counter` would destroy the String `old` points to.
/// `mem::replace` swaps in the new value and hands back the old one, owned.
pub mod b07 {
    pub fn bump(counter: &mut String) -> (String, String) {
        let new = format!("{counter}+1");
        let old = std::mem::replace(counter, new);
        (old, counter.clone()) // this clone IS the requested output, not a workaround
    }
}

/// b08 (E0507). Moving out from behind `&mut` would leave a hole. Leave something behind.
pub mod b08 {
    pub struct Slot {
        pub name: String,
        pub pending: Option<String>,
    }

    pub fn take_name(slot: &mut Slot) -> String {
        std::mem::take(&mut slot.name) // leaves String::new() (no allocation)
    }

    pub fn take_pending(slot: &mut Slot) -> Option<String> {
        slot.pending.take() // leaves None
    }

    pub fn take_third(v: &mut Vec<String>) -> String {
        // O(1), but moves the last element into index 2 (order changes).
        // Use `v.remove(2)` to keep order (O(n)), or `mem::take(&mut v[2])`
        // to keep the length and leave an empty String.
        v.swap_remove(2)
    }
}

/// b09 (E0515). `s` is dropped when the function returns; a reference to it would
/// dangle. The function *creates* data, so it must return owned data.
pub mod b09 {
    pub fn make_greeting(name: &str) -> String {
        format!("hello, {name}")
    }
}

/// b10 (E0597). `words` died at the inner `}` while `longest` still pointed into it.
/// Move the owner to the outer scope so it outlives the borrow.
pub mod b10 {
    pub fn pick() -> usize {
        let words = String::from("alpha beta gamma-delta");
        let longest: &str = words.split(' ').max_by_key(|w| w.len()).unwrap();
        longest.len()
    }
}

/// b11 (E0716). `raw.to_lowercase()` creates a temporary `String` that is dropped at the
/// `;` — but `trim()` returned a slice into it. Bind the owner to a named variable.
pub mod b11 {
    pub fn trimmed_len(raw: &str) -> usize {
        let lower = raw.to_lowercase();
        let t: &str = lower.trim();
        t.len()
        // Or skip the named borrow: `raw.to_lowercase().trim().len()` — the temporary
        // lives until the end of *that* statement, which is all we need.
    }
}

/// b12 (E0502 via closure). The closure holds `&mut count` from creation to its last
/// call. Reading `count` in between conflicts. Fix: get the value from the closure's
/// own return value, and only read `count` after the closure's last use.
pub mod b12 {
    pub fn count_calls() -> u32 {
        let mut count = 0;
        let mut inc = || {
            count += 1;
            count
        };
        inc();
        let so_far = inc();
        println!("so far: {so_far}");
        // `inc` is dead now (NLL), so `count` is readable again.
        count
    }
}

/// b13 (E0502). `self.items()` borrows *all* of `self` immutably; `self.add(..)` needs
/// *all* of `self` mutably. Borrow the fields directly — the checker understands that
/// `self.items` and `self.total` are disjoint places.
pub mod b13 {
    pub struct Report {
        pub items: Vec<u32>,
        pub total: u64,
    }

    impl Report {
        pub fn recompute(&mut self) {
            self.total = 0;
            for &x in &self.items {
                self.total += u64::from(x); // disjoint field: OK
            }
            // Idiomatic: self.total = self.items.iter().map(|&x| u64::from(x)).sum();
        }
    }
}

/// b14 (E0382 partial move). `let title = doc.title;` moves one field out; `doc` as a
/// whole is then unusable (though `doc.body` still is). Do whole-value work first,
/// then move the field out last.
pub mod b14 {
    pub struct Doc {
        pub title: String,
        pub body: String,
    }

    pub fn word_count(d: &Doc) -> usize {
        d.body.split_whitespace().count()
    }

    pub fn describe(doc: Doc) -> (String, usize) {
        let words = word_count(&doc);
        (doc.title, words) // partial move at the very end: fine
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b01_greet() {
        assert_eq!(b01::greet(), ("ferris".into(), "FERRIS".into()));
    }

    #[test]
    fn b02_prints_all_rounds() {
        let log = vec!["a".to_string(), "b".to_string()];
        assert_eq!(b02::print_three_times(&log), 6);
        assert_eq!(log.len(), 2, "still usable: we only borrowed it");
    }

    #[test]
    fn b03_all_variants() {
        for f in [b03::swap_ends, b03::swap_ends_split, b03::swap_ends_pattern] {
            let mut v = [1, 2, 3];
            f(&mut v);
            assert_eq!(v, [3, 2, 1]);
            let mut one = [7];
            f(&mut one);
            assert_eq!(one, [7]);
            f(&mut []);
        }
    }

    #[test]
    fn b04_both_variants() {
        let mut a = vec![1, 2, 3, 4];
        b04::append_doubled_evens(&mut a);
        assert_eq!(a, [1, 2, 3, 4, 4, 8]);
        let mut b = vec![1, 2, 3, 4];
        b04::append_doubled_evens_collect(&mut b);
        assert_eq!(b, a);
    }

    #[test]
    fn b05_report() {
        let mut v = vec![5];
        assert_eq!(b05::report(&mut v), (5, 2));
    }

    #[test]
    fn b06_run() {
        assert_eq!(b06::run(), (2, 3));
    }

    #[test]
    fn b07_bump() {
        let mut c = String::from("v");
        assert_eq!(b07::bump(&mut c), ("v".into(), "v+1".into()));
    }

    #[test]
    fn b08_takes() {
        let mut s = b08::Slot { name: "n".into(), pending: Some("p".into()) };
        assert_eq!(b08::take_name(&mut s), "n");
        assert_eq!(s.name, "");
        assert_eq!(b08::take_pending(&mut s), Some("p".into()));
        assert_eq!(s.pending, None);
        let mut v: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        assert_eq!(b08::take_third(&mut v), "c");
        assert_eq!(v, ["a", "b", "d"]);
    }

    #[test]
    fn b09_to_b14() {
        assert_eq!(b09::make_greeting("x"), "hello, x");
        assert_eq!(b10::pick(), "gamma-delta".len());
        assert_eq!(b11::trimmed_len("  HeLLo "), 5);
        assert_eq!(b12::count_calls(), 2);
        let mut r = b13::Report { items: vec![1, 2, 3], total: 99 };
        r.recompute();
        assert_eq!(r.total, 6);
        let d = b14::Doc { title: "T".into(), body: "one two  three".into() };
        assert_eq!(b14::describe(d), ("T".into(), 3));
    }
}
