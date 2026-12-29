//! # ex18 — Dyn-compatibility surgery: make a trait usable as `dyn Trait`
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** You inherited this design, which is **not** dyn compatible:
//!
//! ```text
//! trait Animal: Clone {                     // Clone: Sized supertrait  -> not dyn compatible
//!     fn new(name: &str) -> Self;           // no receiver, returns Self
//!     fn name(&self) -> String;
//!     fn eat<F: Food>(&mut self, food: F);  // generic method
//!     fn sound(&self) -> String;
//! }
//! ```
//!
//! Rework it into `Animal` below so that `Vec<Box<dyn Animal>>` works, **and** the vector itself is
//! `Clone` (deep-copying each animal). Keep the ergonomic constructor for concrete types.
//!
//! Because the exercise crate must compile, the reworked *signatures* are already given in the
//! stub. Your job here: implement every body, and be able to explain why each signature change
//! was needed. Then do the surgery from scratch, without the stub, in
//! `broken/b06_dyn_incompatible.rs` (`rustc --edition 2024 --crate-type lib broken/b06_dyn_incompatible.rs`).
//!
//! **Concepts:** dyn-compatibility rules (no `Sized` supertrait, no generic methods, no `Self` in
//! arguments/returns except the receiver, no associated consts), `where Self: Sized` escape hatch,
//! replacing a generic parameter with `&dyn Trait`, the `clone_box` pattern with a blanket
//! helper trait, `impl Clone for Box<dyn Animal>`.
//!
//! **Hints (progressive):**
//! 1. `fn new(name: &str) -> Self where Self: Sized;` keeps the constructor but removes it from
//!    the vtable.
//! 2. `fn eat(&mut self, food: &dyn Food)`: one vtable entry instead of infinitely many
//!    monomorphized ones.
//! 3. Cloning: add `fn clone_box(&self) -> Box<dyn Animal>` to the trait. To avoid writing it in
//!    every impl, put it in a helper supertrait `CloneAnimal` with a blanket
//!    `impl<T: Animal + Clone + 'static> CloneAnimal for T`.
//! 4. Then `impl Clone for Box<dyn Animal> { fn clone(&self) -> Self { self.clone_box() } }`.
//!    Careful: inside, `self` is `&Box<dyn Animal>`; `(**self).clone_box()` makes the target explicit.
//!
//! **Run:** `cargo test -p m06-exercises ex18`

pub trait Food {
    fn calories(&self) -> u32;
    fn label(&self) -> &str;
}

pub struct Carrot;
impl Food for Carrot {
    fn calories(&self) -> u32 {
        25
    }
    fn label(&self) -> &str {
        "carrot"
    }
}

pub struct Steak {
    pub grams: u32,
}
impl Food for Steak {
    fn calories(&self) -> u32 {
        self.grams * 3
    }
    fn label(&self) -> &str {
        "steak"
    }
}

/// Helper supertrait whose only job is to provide `clone_box` via a blanket impl.
pub trait CloneAnimal {
    fn clone_box(&self) -> Box<dyn Animal>;
}

impl<T> CloneAnimal for T
where
    T: Animal + Clone + 'static,
{
    fn clone_box(&self) -> Box<dyn Animal> {
        Box::new(self.clone())
    }
}

/// Dyn compatible.
pub trait Animal: CloneAnimal {
    /// Constructor for concrete types only (excluded from the vtable).
    fn new(name: &str) -> Self
    where
        Self: Sized;

    fn name(&self) -> String;

    /// Total calories eaten so far.
    fn calories(&self) -> u32;

    /// Takes a trait object instead of a generic `F: Food`.
    fn eat(&mut self, food: &dyn Food);

    fn sound(&self) -> String;

    /// Default method available on `dyn Animal` too: `"<name> says <sound>"`.
    fn speak(&self) -> String {
        format!("{} says {}", self.name(), self.sound())
    }
}

impl Clone for Box<dyn Animal> {
    fn clone(&self) -> Self {
        // `**self`: &Box<dyn Animal> -> Box<dyn Animal> -> dyn Animal; dispatch via its vtable.
        // (Calling `self.clone()` here would recurse forever.)
        (**self).clone_box()
    }
}

#[derive(Debug, Clone)]
pub struct Rabbit {
    name: String,
    eaten: u32,
}

impl Animal for Rabbit {
    fn new(name: &str) -> Self {
        Self { name: name.to_string(), eaten: 0 }
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn calories(&self) -> u32 {
        self.eaten
    }
    /// Rabbits only eat carrots (by label); anything else is ignored.
    fn eat(&mut self, food: &dyn Food) {
        if food.label() == "carrot" {
            self.eaten += food.calories();
        }
    }
    fn sound(&self) -> String {
        "...".to_string()
    }
}

#[derive(Debug, Clone)]
pub struct Wolf {
    name: String,
    eaten: u32,
}

impl Animal for Wolf {
    fn new(name: &str) -> Self {
        Self { name: name.to_string(), eaten: 0 }
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn calories(&self) -> u32 {
        self.eaten
    }
    /// Wolves eat everything.
    fn eat(&mut self, food: &dyn Food) {
        self.eaten += food.calories();
    }
    fn sound(&self) -> String {
        "Awoo".to_string()
    }
}

/// Feed every animal every food. Works on a heterogeneous zoo thanks to dyn compatibility.
pub fn feed_all(zoo: &mut [Box<dyn Animal>], foods: &[&dyn Food]) {
    for animal in zoo.iter_mut() {
        for food in foods {
            animal.eat(*food);
        }
    }
}

/// Generic convenience still possible on top: build a zoo of one species.
pub fn herd<A: Animal + 'static>(names: &[&str]) -> Vec<Box<dyn Animal>> {
    names.iter().map(|n| Box::new(A::new(n)) as Box<dyn Animal>).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zoo() -> Vec<Box<dyn Animal>> {
        vec![Box::new(Rabbit::new("Bun")), Box::new(Wolf::new("Fang"))]
    }

    #[test]
    fn speak_via_vtable() {
        let z = zoo();
        let lines: Vec<String> = z.iter().map(|a| a.speak()).collect();
        assert_eq!(lines, ["Bun says ...", "Fang says Awoo"]);
    }

    #[test]
    fn eat_with_dyn_food() {
        let mut z = zoo();
        feed_all(&mut z, &[&Carrot, &Steak { grams: 100 }]);
        assert_eq!(z[0].calories(), 25);
        assert_eq!(z[1].calories(), 325);
    }

    #[test]
    fn box_dyn_animal_is_clone_and_deep() {
        let mut z = zoo();
        let snapshot = z.clone(); // Vec<Box<dyn Animal>>: Clone because Box<dyn Animal>: Clone
        feed_all(&mut z, &[&Carrot]);
        assert_eq!(z[0].calories(), 25);
        assert_eq!(snapshot[0].calories(), 0, "clone must be deep, not shared");
        assert_eq!(snapshot[1].name(), "Fang");
    }

    #[test]
    fn concrete_constructor_and_herd() {
        let w = Wolf::new("Grey");
        assert_eq!(w.name(), "Grey");
        let h = herd::<Rabbit>(&["a", "b", "c"]);
        assert_eq!(h.len(), 3);
        assert!(h.iter().all(|a| a.sound() == "..."));
        assert_eq!(h[2].name(), "c");
    }

    #[test]
    fn clone_box_preserves_state() {
        let mut r = Rabbit::new("Thumper");
        r.eat(&Carrot);
        r.eat(&Carrot);
        let b: Box<dyn Animal> = r.clone_box();
        assert_eq!(b.calories(), 50);
    }
}
