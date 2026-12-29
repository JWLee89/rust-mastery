// Make it compile: type-erase any value into a `Box<dyn Any>`.
// Run: rustc --edition 2024 --crate-type lib broken/b10_any_static.rs
// Expected error: E0310 (the parameter type `T` may not live long enough)
// Goal: add the bound `Any` requires and be able to say why `Any` cannot support borrowed data.

use std::any::Any;

pub fn erase<T>(value: T) -> Box<dyn Any> {
    Box::new(value)
}
