//! # ex15 — Supertraits, blanket impls, and trait upcasting (incl. `dyn Any` downcasting)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:**
//! - `Greeter: Named` (supertrait): default `greet` uses `name()` from the supertrait.
//! - A blanket impl gives every `Debug` type a `Describe` impl.
//! - Upcast `&dyn Greeter` -> `&dyn Named` and `Box<dyn Greeter>` -> `Box<dyn Named>`
//!   (trait upcasting coercion, stable since Rust 1.86).
//! - An entity-component store: `Component: Any`; find a component by concrete type by upcasting
//!   `&dyn Component` to `&dyn Any` and calling `downcast_ref::<T>()`.
//!
//! **Concepts:** supertraits (`trait A: B`), what a supertrait means in the vtable (the `dyn A`
//! vtable also holds `B`'s methods; for upcasting rustc either reuses a prefix of it or stores a
//! pointer to a `B` vtable: an unspecified implementation detail), blanket impls and coherence,
//! `Any` + `TypeId`, `'static` requirement of `Any`.
//!
//! **Hints (progressive):**
//! 1. Upcasting is a plain coercion: `fn up(g: &dyn Greeter) -> &dyn Named { g }`.
//! 2. Pitfall: for `b: &Box<dyn Component>`, `b as &dyn Any` makes an `Any` of the **Box**, so
//!    `downcast_ref::<T>()` fails. Go through `b.as_ref()` (a `&dyn Component`) first.
//! 3. `find_mut` is the same with `as_mut()` and `downcast_mut`.
//!
//! **Run:** `cargo test -p m06-exercises ex15`

use std::any::Any;
use std::fmt::Debug;

pub trait Named {
    fn name(&self) -> String;
}

/// Anything that is a `Greeter` must also be `Named`.
pub trait Greeter: Named {
    /// `"Hello from <name>"`
    fn greet(&self) -> String {
        format!("Hello from {}", self.name())
    }
}

pub struct Robot {
    pub id: u32,
}
impl Named for Robot {
    fn name(&self) -> String {
        format!("robot-{}", self.id)
    }
}
impl Greeter for Robot {} // all defaults

pub struct Person {
    pub first: String,
}
impl Named for Person {
    fn name(&self) -> String {
        self.first.clone()
    }
}
impl Greeter for Person {
    fn greet(&self) -> String {
        format!("Hi, I'm {}!", self.name())
    }
}

/// Blanket impl target.
pub trait Describe {
    fn describe(&self) -> String;
}

/// Every `Debug` type (sized or not) is `Describe`: `"<{:?}>"`.
/// Coherence consequence: we can no longer write a *separate* `impl Describe for i32` (E0119),
/// because `i32: Debug` already makes it covered.
impl<T: Debug + ?Sized> Describe for T {
    fn describe(&self) -> String {
        format!("<{self:?}>")
    }
}

/// Upcast a reference. Since 1.86 this is an implicit coercion.
pub fn as_named(g: &dyn Greeter) -> &dyn Named {
    g
}

/// Upcast an owned box.
pub fn into_named(g: Box<dyn Greeter>) -> Box<dyn Named> {
    g
}

/// Names of all greeters via the upcast `Named` view.
pub fn all_names(gs: &[Box<dyn Greeter>]) -> Vec<String> {
    gs.iter().map(|g| as_named(g.as_ref()).name()).collect()
}

/// A component in an entity-component store. `Any` as a supertrait enables downcasting after
/// upcasting to `dyn Any`. (`Any` implies `'static`.)
pub trait Component: Any {
    fn tick(&mut self);
}

#[derive(Debug, PartialEq)]
pub struct Position {
    pub x: i32,
}
impl Component for Position {
    fn tick(&mut self) {
        self.x += 1;
    }
}

#[derive(Debug, PartialEq)]
pub struct Health {
    pub hp: u32,
}
impl Component for Health {
    fn tick(&mut self) {
        self.hp = self.hp.saturating_sub(10);
    }
}

#[derive(Default)]
pub struct Entity {
    components: Vec<Box<dyn Component>>,
}

impl Entity {
    pub fn new() -> Self {
        Self::default()
    }

    /// Builder-style add.
    pub fn with(mut self, c: impl Component) -> Self {
        self.components.push(Box::new(c));
        self
    }

    pub fn tick_all(&mut self) {
        for c in &mut self.components {
            c.tick(); // dynamic dispatch
        }
    }

    /// First component of concrete type `T`.
    pub fn get<T: Component>(&self) -> Option<&T> {
        self.components.iter().find_map(|c| {
            let any: &dyn Any = c.as_ref(); // upcast &dyn Component -> &dyn Any
            any.downcast_ref::<T>() // compares TypeId, then casts the data pointer
        })
    }

    pub fn get_mut<T: Component>(&mut self) -> Option<&mut T> {
        self.components.iter_mut().find_map(|c| {
            let any: &mut dyn Any = c.as_mut();
            any.downcast_mut::<T>()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_overridden_greet() {
        assert_eq!(Robot { id: 7 }.greet(), "Hello from robot-7");
        assert_eq!(Person { first: "Ada".into() }.greet(), "Hi, I'm Ada!");
    }

    #[test]
    fn blanket_describe_for_any_debug() {
        assert_eq!(42.describe(), "<42>");
        assert_eq!("hi".describe(), "<\"hi\">");
        assert_eq!(vec![1, 2].describe(), "<[1, 2]>");
        assert_eq!(Position { x: 1 }.describe(), "<Position { x: 1 }>");
        let s: &str = "unsized";
        assert_eq!(s.describe(), "<\"unsized\">");
    }

    #[test]
    fn upcast_ref_and_box() {
        let p = Person { first: "Grace".into() };
        let g: &dyn Greeter = &p;
        assert_eq!(as_named(g).name(), "Grace");
        let b: Box<dyn Greeter> = Box::new(Robot { id: 1 });
        let n: Box<dyn Named> = into_named(b);
        assert_eq!(n.name(), "robot-1");
    }

    #[test]
    fn names_through_upcast() {
        let gs: Vec<Box<dyn Greeter>> =
            vec![Box::new(Robot { id: 2 }), Box::new(Person { first: "Lin".into() })];
        assert_eq!(all_names(&gs), ["robot-2", "Lin"]);
    }

    #[test]
    fn entity_downcasting() {
        let e = Entity::new().with(Position { x: 0 }).with(Health { hp: 25 });
        assert_eq!(e.get::<Position>(), Some(&Position { x: 0 }));
        assert_eq!(e.get::<Health>(), Some(&Health { hp: 25 }));
        let empty = Entity::new();
        assert_eq!(empty.get::<Health>(), None);
    }

    #[test]
    fn entity_tick_and_get_mut() {
        let mut e = Entity::new().with(Health { hp: 25 }).with(Position { x: 5 });
        e.tick_all();
        e.tick_all();
        e.tick_all();
        assert_eq!(e.get::<Health>(), Some(&Health { hp: 0 }));
        assert_eq!(e.get::<Position>().map(|p| p.x), Some(8));
        e.get_mut::<Position>().unwrap().x = 100;
        assert_eq!(e.get::<Position>().map(|p| p.x), Some(100));
    }
}
