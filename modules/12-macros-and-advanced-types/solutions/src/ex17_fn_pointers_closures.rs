//! # ex17 — `fn` items, `fn` pointers, closures, and generic trait objects
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** know exactly what each "callable" is, what it costs, and when to use which.
//!
//! * `predict_sizes()`: predict `size_of_val` for 6 callables (see the function).
//! * `apply_n<F: FnMut(i32) -> i32>(f, x, n)`: apply `f` n times (static dispatch).
//! * `compose(f, g)` returns `impl Fn(A) -> C` computing `g(f(a))`.
//! * `op_table()`: `[(&'static str, fn(i64, i64) -> i64); 4]` for `+ - * max`, built from a mix of
//!   non-capturing closures and fn items/paths (`i64::max`). `eval(op, a, b)` looks one up.
//! * `make_pipeline(&[(char, i32)]) -> Vec<Box<dyn Fn(i32) -> i32>>`: a runtime-built list of
//!   *capturing* closures (`('+', 3)` -> add 3, `('*', 2)` -> times 2, anything else -> identity).
//!   `run_pipeline` folds a value through it.
//! * `trait Handler<E>` + blanket `impl<E, F: FnMut(&E)> Handler<E> for F`, and
//!   `EventBus<E>` storing `Vec<Box<dyn Handler<E>>>`: a trait object **with a generic
//!   parameter**. `subscribe`, `publish(&E)`, `len`.
//!
//! **Concepts:** each fn item and each closure has its own unique zero-sized (for fn items and
//! non-capturing closures) type; coercion to `fn` pointers (only non-capturing closures);
//! `Fn`/`FnMut`/`FnOnce`; closure size = size of its captures; `impl Fn` (static) vs
//! `Box<dyn Fn>` (dynamic) vs `fn` (pointer, no captures); `dyn Trait<E>` where E is generic.
//!
//! **Hints (progressive):**
//! 1. A closure is a struct of its captures; with `move`, each captured value is a field.
//! 2. `compose`: `move |a| g(f(a))`. Bounds: `impl Fn(A) -> B` and `impl Fn(B) -> C`.
//! 3. `op_table`: `("+", |a, b| a + b)` coerces because the array type says `fn(i64, i64) -> i64`.
//! 4. `make_pipeline`: `match op { '+' => Box::new(move |x| x + n), ... }`. Every arm must have
//!    the same type: the `Box<dyn Fn>` annotation makes each arm coerce.
//! 5. `EventBus::subscribe(&mut self, h: impl Handler<E> + 'static)`.
//!
//! **Run:** `cargo test -p m12-exercises ex17`

/// Predict (64-bit target) `size_of_val` of, in order:
/// 1. `double` (a fn item, `fn double(x: i32) -> i32`);
/// 2. `double as fn(i32) -> i32` (a fn pointer);
/// 3. `|x: i32| x + 1` (non-capturing closure);
/// 4. `move |x: i32| x + a` where `a: i32`;
/// 5. `move |x: i32| x + a + b as i32` where `a: i32`, `b: u8`;
/// 6. `Box::new(|x: i32| x) as Box<dyn Fn(i32) -> i32>`.
pub fn predict_sizes() -> [usize; 6] {
    // 1: fn items are ZSTs: the function is identified by the *type*, not by a value.
    // 2: a fn pointer is a code address: 8.
    // 3: no captures -> ZST.
    // 4: one i32 capture -> 4.
    // 5: i32 + u8 fields, padded to align 4 -> 8.
    // 6: Box<dyn Fn> is a fat pointer (data ptr + vtable ptr) -> 16.
    [0, 8, 0, 4, 8, 16]
}

/// Used by `predict_sizes` tests.
pub fn double(x: i32) -> i32 {
    x * 2
}

/// Applies `f` to `x`, `n` times. Generic `F` = static dispatch: one copy per closure type, fully
/// inlinable. `FnMut` is the most permissive bound for a callable we call repeatedly.
pub fn apply_n<F: FnMut(i32) -> i32>(mut f: F, x: i32, n: usize) -> i32 {
    (0..n).fold(x, |acc, _| f(acc))
}

/// `g ∘ f`. The returned closure stores `f` and `g` by value; if both are ZSTs, so is it.
pub fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |a| g(f(a))
}

/// A binary operation as a plain function pointer.
pub type BinOp = fn(i64, i64) -> i64;

/// A dispatch table of plain function pointers: `Copy`, `'static`, no allocation, no captures.
pub fn op_table() -> [(&'static str, BinOp); 4] {
    [
        ("+", |a, b| a + b),
        ("-", |a, b| a - b),
        ("*", |a, b| a * b),
        // A path to an inherent method is a fn item too; it coerces just like a closure.
        ("max", i64::max),
    ]
}

/// Looks up `op` in `op_table` and applies it.
pub fn eval(op: &str, a: i64, b: i64) -> Option<i64> {
    op_table()
        .iter()
        .find(|(name, _)| *name == op)
        .map(|(_, f)| f(a, b))
}

/// Builds a list of capturing closures from runtime data. Each closure has a different type, so a
/// homogeneous `Vec` needs type erasure: `Box<dyn Fn>`.
pub fn make_pipeline(ops: &[(char, i32)]) -> Vec<Box<dyn Fn(i32) -> i32>> {
    ops.iter()
        .map(|&(op, n)| -> Box<dyn Fn(i32) -> i32> {
            match op {
                '+' => Box::new(move |x| x + n),
                '*' => Box::new(move |x| x * n),
                // Non-capturing closure in a Box: a ZST, so `Box::new` does not even allocate.
                _ => Box::new(|x| x),
            }
        })
        .collect()
}

/// Runs `x` through every stage, in order.
pub fn run_pipeline(stages: &[Box<dyn Fn(i32) -> i32>], x: i32) -> i32 {
    stages.iter().fold(x, |acc, f| f(acc))
}

/// Something that reacts to events of type `E`.
pub trait Handler<E> {
    fn handle(&mut self, event: &E);
}

/// Every `FnMut(&E)` closure is a handler: callers can subscribe closures *or* structs.
impl<E, F: FnMut(&E)> Handler<E> for F {
    fn handle(&mut self, event: &E) {
        self(event)
    }
}

/// A bus for events of type `E`. `dyn Handler<E>` is a trait object whose trait is generic:
/// `EventBus<String>` and `EventBus<u32>` use two different vtable layouts/trait instances.
pub struct EventBus<E> {
    handlers: Vec<Box<dyn Handler<E>>>,
}

impl<E> EventBus<E> {
    pub fn new() -> Self {
        EventBus {
            handlers: Vec::new(),
        }
    }

    /// `'static` because a `Box<dyn Handler<E>>` defaults to `Box<dyn Handler<E> + 'static>`.
    pub fn subscribe(&mut self, handler: impl Handler<E> + 'static) {
        self.handlers.push(Box::new(handler));
    }

    pub fn publish(&mut self, event: &E) {
        for h in &mut self.handlers {
            h.handle(event);
        }
    }

    pub fn len(&self) -> usize {
        self.handlers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.handlers.is_empty()
    }
}

impl<E> Default for EventBus<E> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::mem::size_of_val;
    use std::rc::Rc;

    #[test]
    fn size_prediction() {
        let a: i32 = 1;
        let b: u8 = 2;
        let boxed: Box<dyn Fn(i32) -> i32> = Box::new(|x: i32| x);
        let actual = [
            size_of_val(&double),
            size_of_val(&(double as fn(i32) -> i32)),
            size_of_val(&|x: i32| x + 1),
            size_of_val(&move |x: i32| x + a),
            size_of_val(&move |x: i32| x + a + b as i32),
            size_of_val(&boxed),
        ];
        assert_eq!(predict_sizes(), actual);
    }

    #[test]
    fn apply_n_with_fn_item_and_closures() {
        assert_eq!(apply_n(double, 1, 10), 1024);
        assert_eq!(apply_n(|x| x + 3, 0, 4), 12);
        let mut calls = 0;
        let r = apply_n(
            |x| {
                calls += 1;
                x - 1
            },
            10,
            3,
        );
        assert_eq!((r, calls), (7, 3));
        assert_eq!(apply_n(double, 5, 0), 5);
    }

    #[test]
    fn compose_functions() {
        let inc_then_double = compose(|x: i32| x + 1, double);
        assert_eq!(inc_then_double(4), 10);
        let len_then_str = compose(str::len, |n: usize| format!("{n} bytes"));
        assert_eq!(len_then_str("hello"), "5 bytes");
        // Composing two ZST callables yields a ZST.
        assert_eq!(size_of_val(&compose(double, double)), 0);
    }

    #[test]
    fn op_table_lookup() {
        assert_eq!(eval("+", 2, 3), Some(5));
        assert_eq!(eval("-", 2, 3), Some(-1));
        assert_eq!(eval("*", 4, 5), Some(20));
        assert_eq!(eval("max", -4, -9), Some(-4));
        assert_eq!(eval("/", 1, 1), None);
        let t = op_table();
        let copy = t; // fn pointers are Copy, so is the table
        assert_eq!(copy.len(), t.len());
    }

    #[test]
    fn runtime_pipeline() {
        let p = make_pipeline(&[('+', 3), ('*', 2), ('?', 100), ('+', -1)]);
        assert_eq!(p.len(), 4);
        assert_eq!(run_pipeline(&p, 1), 7); // ((1 + 3) * 2) - 1
        assert_eq!(run_pipeline(&[], 9), 9);
    }

    #[test]
    fn event_bus_with_closures_and_structs() {
        struct Collector(Rc<RefCell<Vec<String>>>);
        impl Handler<String> for Collector {
            fn handle(&mut self, e: &String) {
                self.0.borrow_mut().push(e.to_uppercase());
            }
        }

        let log = Rc::new(RefCell::new(Vec::new()));
        let count = Rc::new(RefCell::new(0));
        let mut bus: EventBus<String> = EventBus::new();
        assert!(bus.is_empty());

        bus.subscribe(Collector(Rc::clone(&log)));
        let c = Rc::clone(&count);
        bus.subscribe(move |_e: &String| *c.borrow_mut() += 1);
        assert_eq!(bus.len(), 2);

        bus.publish(&"start".to_string());
        bus.publish(&"stop".to_string());
        assert_eq!(*log.borrow(), ["START", "STOP"]);
        assert_eq!(*count.borrow(), 2);
    }

    #[test]
    fn event_bus_is_generic_over_event_type() {
        let total = Rc::new(RefCell::new(0u32));
        let t = Rc::clone(&total);
        let mut bus: EventBus<u32> = EventBus::default();
        bus.subscribe(move |n: &u32| *t.borrow_mut() += n);
        for n in 1..=4 {
            bus.publish(&n);
        }
        assert_eq!(*total.borrow(), 10);
    }
}
