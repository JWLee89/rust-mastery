// Make it compile: a heterogeneous zoo stored as `Vec<Box<dyn Animal>>` that can be cloned.
// Run: rustc --edition 2024 --crate-type lib broken/b06_dyn_incompatible.rs
// Expected error: E0038 (the trait `Animal` is not dyn compatible). rustc may report only one
// violation at a time; there are three (the supertrait, `new`, and `eat`). Fix them all.
// Goal: do the surgery from exercise ex18 without looking: keep `Rabbit::new("x")` working for
// concrete types, keep eating any `Food`, and make `Vec<Box<dyn Animal>>: Clone` (deep clone).

pub trait Food {
    fn calories(&self) -> u32;
}

pub struct Carrot;
impl Food for Carrot {
    fn calories(&self) -> u32 {
        25
    }
}

pub trait Animal: Clone {
    fn new(name: &str) -> Self;
    fn name(&self) -> String;
    fn eat<F: Food>(&mut self, food: F);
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
    fn eat<F: Food>(&mut self, food: F) {
        self.eaten += food.calories();
    }
}

pub fn zoo() -> Vec<Box<dyn Animal>> {
    let z: Vec<Box<dyn Animal>> = vec![Box::new(Rabbit::new("Bun"))];
    let snapshot = z.clone();
    snapshot
}
