//! b02 — E0277 `dyn Shape` is not `Sized`: `&impl Trait` silently means `T: Sized`.
//!
//! **Why it fails:** `fn describe(s: &impl Shape)` desugars to `fn describe<T: Shape>(s: &T)`, and
//! every type parameter carries an implicit `T: Sized` bound. `dyn Shape` is unsized (its size
//! is only known at runtime, from the vtable), so `T = dyn Shape` is rejected.
//!
//! **Fix:** name the parameter and opt out with `?Sized`. The function only touches `T` behind a
//! reference, so it never needs to know the size. Now there is one monomorphized copy for
//! `Square` (static dispatch) and one for `dyn Shape` (dynamic dispatch inside).

pub trait Shape {
    fn area(&self) -> f64;
}

pub struct Square(pub f64);

impl Shape for Square {
    fn area(&self) -> f64 {
        self.0 * self.0
    }
}

pub fn describe<S: Shape + ?Sized>(s: &S) -> String {
    format!("area = {:.1}", s.area())
}

pub fn demo() -> (String, String) {
    let sq = Square(2.0);
    let d: &dyn Shape = &sq;
    (describe(&sq), describe(d))
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_calls_work() {
        assert_eq!(super::demo(), ("area = 4.0".to_string(), "area = 4.0".to_string()));
    }
}
