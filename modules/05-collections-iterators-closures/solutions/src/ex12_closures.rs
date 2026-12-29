//! # ex12 — Closures: capturing, the Fn traits, returning closures
//!
//! **Difficulty:** ★★
//!
//! **Goal:** write functions that *produce* and *consume* closures, choosing the right bound
//! (`Fn` / `FnMut` / `FnOnce`) and the right return form (`impl Fn` vs `Box<dyn Fn>`).
//!
//! **Concepts:** `move` closures, closures that own mutable state (counters), generic closure
//! parameters, composing closures, `impl Trait` in return position (one concrete type) vs
//! `Box<dyn Fn>` (different closure types behind one type), `FnOnce` for consume-once actions.
//!
//! **Hints (progressive):**
//! 1. A counter is a closure that owns a `u32` and mutates it: `move || { n += 1; n }` — it is
//!    `FnMut`, so the return type is `impl FnMut() -> u32`.
//! 2. `make_adder` must `move` `n` in, otherwise the closure would borrow a local (E0373).
//! 3. `compose(f, g)` returns `move |x| g(f(x))`. Generic over `A, B, C` and `F: Fn(A) -> B`,
//!    `G: Fn(B) -> C`.
//! 4. `make_op` returns *different* closures from different `match` arms: each closure has its
//!    own unique type, so you need `Box<dyn Fn(i64, i64) -> i64>`.
//! 5. `apply_n` takes `impl Fn(T) -> T`; `run_once` takes `impl FnOnce() -> R` — the most
//!    permissive bound for a caller that calls exactly once.
//!
//! **Run:** `cargo test -p m05-exercises ex12`

/// Returns a closure yielding 1, 2, 3, ... on successive calls.
pub fn make_counter() -> impl FnMut() -> u32 {
    let mut n = 0;
    // `move` transfers `n` into the closure's own state. Each counter gets an independent copy.
    move || {
        n += 1;
        n
    }
}

/// Returns a closure yielding `start, start+step, ...`.
pub fn make_stepper(start: i64, step: i64) -> impl FnMut() -> i64 {
    let mut next = start;
    move || {
        let out = next;
        next += step;
        out
    }
}

/// Returns `|x| x + n`.
pub fn make_adder(n: i32) -> impl Fn(i32) -> i32 {
    move |x| x + n
}

/// Returns `|x| g(f(x))`.
pub fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    // f and g are moved into the returned closure; it owns them, so it can outlive this call.
    move |x| g(f(x))
}

/// Apply `f` to `x`, `n` times.
pub fn apply_n<T>(f: impl Fn(T) -> T, n: usize, x: T) -> T {
    // fold is the "loop with an accumulator" shape. `FnMut` would also work and is a more
    // permissive bound; we keep `Fn` because the signature is what the tests use.
    (0..n).fold(x, |acc, _| f(acc))
}

/// Map an operator name to a boxed closure. Unknown names -> None.
/// Supports "add", "sub", "mul", and "pow" (`a.pow(b)`; a negative exponent is treated as 0).
pub fn make_op(name: &str) -> Option<Box<dyn Fn(i64, i64) -> i64>> {
    // Each closure literal has a distinct anonymous type; the Box<dyn Fn> erases them into one.
    // Non-capturing closures are zero-sized, so Box::new does not even allocate here.
    let op: Box<dyn Fn(i64, i64) -> i64> = match name {
        "add" => Box::new(|a, b| a + b),
        "sub" => Box::new(|a, b| a - b),
        "mul" => Box::new(|a, b| a * b),
        "pow" => Box::new(|a, b| a.pow(u32::try_from(b).unwrap_or(0))),
        _ => return None,
    };
    Some(op)
}

/// Call a consume-once action exactly once and return its result.
/// `FnOnce` is the loosest bound: callers can pass closures that move captured values out.
pub fn run_once<R>(f: impl FnOnce() -> R) -> R {
    f()
}

/// Sort `people` by age descending, then name ascending — using closures passed to std APIs.
pub fn sort_people(people: &mut [(String, u32)]) {
    // sort_by with a comparator closure; `then_with` chains a second key lazily.
    people.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
}

/// Build a predicate that is true for numbers in `lo..=hi` that are NOT in `banned`.
/// The closure must own `banned` (a Vec) so it can be returned.
pub fn make_filter(lo: i32, hi: i32, banned: Vec<i32>) -> impl Fn(&i32) -> bool {
    move |x| (lo..=hi).contains(x) && !banned.contains(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_are_independent() {
        let mut a = make_counter();
        let mut b = make_counter();
        assert_eq!(a(), 1);
        assert_eq!(a(), 2);
        assert_eq!(b(), 1);
        assert_eq!(a(), 3);
    }

    #[test]
    fn stepper_works() {
        let mut s = make_stepper(10, -3);
        let v: Vec<i64> = (0..4).map(|_| s()).collect();
        assert_eq!(v, vec![10, 7, 4, 1]);
    }

    #[test]
    fn counter_as_iterator_source() {
        // An FnMut() -> T plus from_fn is an iterator.
        let mut c = make_counter();
        let v: Vec<u32> = std::iter::from_fn(|| Some(c())).take(3).collect();
        assert_eq!(v, vec![1, 2, 3]);
    }

    #[test]
    fn adder_and_compose() {
        let add5 = make_adder(5);
        assert_eq!(add5(1), 6);
        let f = compose(add5, |x: i32| x * 2);
        assert_eq!(f(1), 12);
        let to_len = compose(|s: &str| s.trim(), str::len);
        assert_eq!(to_len("  hi  "), 2);
    }

    #[test]
    fn apply_n_cases() {
        assert_eq!(apply_n(|x| x * 2, 10, 1), 1024);
        assert_eq!(apply_n(|x: i32| x + 1, 0, 7), 7);
        assert_eq!(apply_n(|s: String| s + "a", 3, String::new()), "aaa");
    }

    #[test]
    fn make_op_cases() {
        assert_eq!(make_op("add").unwrap()(2, 3), 5);
        assert_eq!(make_op("sub").unwrap()(2, 3), -1);
        assert_eq!(make_op("mul").unwrap()(4, 3), 12);
        assert_eq!(make_op("pow").unwrap()(2, 10), 1024);
        assert_eq!(make_op("pow").unwrap()(2, -1), 1);
        assert!(make_op("div").is_none());
    }

    #[test]
    fn ops_in_a_vec() {
        let ops: Vec<_> = ["add", "mul", "sub"].iter().filter_map(|n| make_op(n)).collect();
        let results: Vec<i64> = ops.iter().map(|f| f(6, 2)).collect();
        assert_eq!(results, vec![8, 12, 4]);
    }

    #[test]
    fn run_once_accepts_moving_closure() {
        let s = String::from("owned");
        let out = run_once(move || s); // moves `s` out of the closure: only FnOnce
        assert_eq!(out, "owned");
    }

    #[test]
    fn sort_people_by_closure() {
        let mut p = vec![
            ("bob".to_string(), 30),
            ("amy".to_string(), 25),
            ("cat".to_string(), 30),
            ("al".to_string(), 25),
        ];
        sort_people(&mut p);
        let names: Vec<&str> = p.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["bob", "cat", "al", "amy"]);
    }

    #[test]
    fn make_filter_owns_its_data() {
        let keep = {
            let banned = vec![3, 4];
            make_filter(1, 6, banned)
        }; // `banned` was moved into the closure, so this is fine
        let v: Vec<i32> = (0..10).filter(keep).collect();
        assert_eq!(v, vec![1, 2, 5, 6]);
    }
}
