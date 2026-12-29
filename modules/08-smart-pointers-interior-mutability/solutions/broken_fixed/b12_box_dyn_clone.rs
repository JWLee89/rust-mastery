//! b12 fixed. `Clone` has `Sized` as a supertrait (`clone` returns `Self` by value), and a
//! `dyn Shape` is unsized, so a trait with a `Clone` supertrait is not dyn-compatible (E0038). The
//! standard workaround: put a method that returns `Box<dyn Shape>` into the vtable, then implement
//! `Clone` for the box. (The `dyn-clone` crate packages this pattern.)

pub trait Shape {
    fn area(&self) -> f64;
    fn box_clone(&self) -> Box<dyn Shape>;
}

#[derive(Clone)]
pub struct Square(pub f64);

impl Shape for Square {
    fn area(&self) -> f64 {
        self.0 * self.0
    }
    fn box_clone(&self) -> Box<dyn Shape> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn Shape> {
    fn clone(&self) -> Self {
        self.box_clone()
    }
}

pub fn duplicate(shapes: &[Box<dyn Shape>]) -> Vec<Box<dyn Shape>> {
    shapes.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works() {
        let v: Vec<Box<dyn Shape>> = vec![Box::new(Square(2.0))];
        let d = duplicate(&v);
        assert_eq!(d[0].area(), 4.0);
    }
}
