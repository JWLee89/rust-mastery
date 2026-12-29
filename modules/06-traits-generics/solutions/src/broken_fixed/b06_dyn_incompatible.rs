//! b06 — E0038: three dyn-compatibility violations in one trait.
//!
//! **Why it fails:** a `dyn Animal` vtable needs one function pointer per method, each callable
//! with an erased `self` of unknown size and type.
//! 1. `trait Animal: Clone`: `Clone` requires `Sized` (`clone` returns `Self` by value), and a
//!    `Sized` supertrait means `dyn Animal` (unsized) could never implement `Animal`.
//! 2. `fn new(name: &str) -> Self`: no receiver (nothing to dispatch on) and returns `Self`,
//!    whose size is unknown behind `dyn`.
//! 3. `fn eat<F: Food>(..)`: a generic method is an infinite family of functions; a vtable has a
//!    fixed number of slots.
//!
//! **Fix:**
//! 1. Replace the `Clone` supertrait with a `clone_box(&self) -> Box<dyn Animal>` method,
//!    supplied by a blanket helper trait so implementors don't write it, then
//!    `impl Clone for Box<dyn Animal>`.
//! 2. `where Self: Sized` on `new`: kept for concrete types, excluded from the vtable.
//! 3. Take `&dyn Food` instead of a generic: one vtable slot, dynamic dispatch on the argument.

pub trait Food {
    fn calories(&self) -> u32;
}

pub struct Carrot;
impl Food for Carrot {
    fn calories(&self) -> u32 {
        25
    }
}

pub trait CloneAnimal {
    fn clone_box(&self) -> Box<dyn Animal>;
}

impl<T: Animal + Clone + 'static> CloneAnimal for T {
    fn clone_box(&self) -> Box<dyn Animal> {
        Box::new(self.clone())
    }
}

pub trait Animal: CloneAnimal {
    fn new(name: &str) -> Self
    where
        Self: Sized;
    fn name(&self) -> String;
    fn calories(&self) -> u32;
    fn eat(&mut self, food: &dyn Food);
}

impl Clone for Box<dyn Animal> {
    fn clone(&self) -> Self {
        (**self).clone_box()
    }
}

#[derive(Clone)]
pub struct Rabbit {
    name: String,
    eaten: u32,
}

impl Animal for Rabbit {
    fn new(name: &str) -> Self {
        Rabbit { name: name.to_string(), eaten: 0 }
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn calories(&self) -> u32 {
        self.eaten
    }
    fn eat(&mut self, food: &dyn Food) {
        self.eaten += food.calories();
    }
}

pub fn zoo() -> Vec<Box<dyn Animal>> {
    let z: Vec<Box<dyn Animal>> = vec![Box::new(Rabbit::new("Bun"))];
    z.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clone_is_deep() {
        let mut z = zoo();
        let snap = z.clone();
        z[0].eat(&Carrot);
        assert_eq!(z[0].calories(), 25);
        assert_eq!(snap[0].calories(), 0);
        assert_eq!(snap[0].name(), "Bun");
    }
}
