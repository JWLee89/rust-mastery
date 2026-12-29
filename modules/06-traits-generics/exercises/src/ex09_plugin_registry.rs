//! # ex09 — A plugin registry with `Box<dyn Trait>`
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** Build a registry of text-transform plugins chosen at *runtime* (by name, from config).
//! This is the textbook case for dynamic dispatch: an open set of types behind one interface,
//! stored in one collection.
//!
//! **Concepts:** dyn-compatible trait design, `Box<dyn Plugin>`, `&mut dyn` calls, default methods
//! on trait objects, `where Self: Sized` to keep a non-dispatchable helper on a dyn trait,
//! `HashMap<String, Box<dyn Plugin>>`, closures as plugins via a blanket-ish adapter struct,
//! `dyn Trait + 'static` default object lifetime.
//!
//! **Hints (progressive):**
//! 1. Keep `Plugin` dyn compatible: no generic methods, no `-> Self`, no associated consts.
//!    `boxed(self) -> Box<dyn Plugin>` returns `Self`-by-value input, so give it `where Self: Sized`.
//! 2. Store plugins in a `HashMap<String, Box<dyn Plugin>>` *plus* a `Vec<String>` for
//!    registration order (HashMap iteration order is unspecified).
//! 3. `run_pipeline` folds the input through each named plugin; an unknown name is an error.
//! 4. `FnPlugin<F>` wraps any `F: FnMut(&str) -> String + 'static` so closures can be plugins.
//!
//! **Run:** `cargo test -p m06-exercises ex09`

use std::collections::HashMap;
use std::fmt;

/// A text transformer. Dyn compatible.
pub trait Plugin {
    /// Unique name used for lookup.
    fn name(&self) -> &str;

    /// Transform input. `&mut self` so plugins may keep state (e.g. a counter).
    fn apply(&mut self, input: &str) -> String;

    /// Default method: works through the vtable too. `"<name>: <description>"`.
    fn describe(&self) -> String {
        todo!()
    }

    /// Convenience to box a concrete plugin. Not callable on `dyn Plugin` (it takes `self` by value,
    /// which needs a known size) — `where Self: Sized` excludes it from the vtable so the trait stays
    /// dyn compatible.
    fn boxed(self) -> Box<dyn Plugin>
    where
        Self: Sized + 'static,
    {
        todo!()
    }
}

pub struct Upper;
impl Plugin for Upper {
    fn name(&self) -> &str {
        todo!()
    }
    fn apply(&mut self, input: &str) -> String {
        todo!()
    }
    fn describe(&self) -> String {
        todo!()
    }
}

pub struct Reverse;
impl Plugin for Reverse {
    fn name(&self) -> &str {
        todo!()
    }
    fn apply(&mut self, input: &str) -> String {
        todo!()
    }
}

/// Stateful plugin: prefixes each output with a call counter, `"1:"`, `"2:"`, ...
#[derive(Default)]
pub struct Counter {
    calls: u32,
}
impl Plugin for Counter {
    fn name(&self) -> &str {
        todo!()
    }
    fn apply(&mut self, input: &str) -> String {
        todo!()
    }
}

/// Adapter: turn any closure into a plugin.
pub struct FnPlugin<F> {
    name: String,
    f: F,
}

impl<F> FnPlugin<F>
where
    F: FnMut(&str) -> String,
{
    pub fn new(name: impl Into<String>, f: F) -> Self {
        todo!()
    }
}

impl<F> Plugin for FnPlugin<F>
where
    F: FnMut(&str) -> String,
{
    fn name(&self) -> &str {
        todo!()
    }
    fn apply(&mut self, input: &str) -> String {
        todo!()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum RegistryError {
    Duplicate(String),
    Unknown(String),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}
impl std::error::Error for RegistryError {}

/// `Box<dyn Plugin>` here means `Box<dyn Plugin + 'static>`: the plugins may not borrow
/// short-lived data. That's the default object lifetime for a `Box<dyn Trait>`.
#[derive(Default)]
pub struct Registry {
    plugins: HashMap<String, Box<dyn Plugin>>,
    order: Vec<String>,
}

impl Registry {
    pub fn new() -> Self {
        todo!()
    }

    /// Register a plugin. Rejects duplicate names (the existing plugin is kept).
    pub fn register(&mut self, plugin: Box<dyn Plugin>) -> Result<(), RegistryError> {
        todo!()
    }

    pub fn len(&self) -> usize {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// Names in registration order.
    pub fn names(&self) -> Vec<&str> {
        todo!()
    }

    /// Run a single plugin by name.
    pub fn run(&mut self, name: &str, input: &str) -> Result<String, RegistryError> {
        todo!()
    }

    /// Feed `input` through each named plugin in turn. Validates all names *before* running any
    /// plugin, so a typo doesn't leave stateful plugins half-advanced.
    pub fn run_pipeline(&mut self, names: &[&str], input: &str) -> Result<String, RegistryError> {
        todo!()
    }

    /// `describe()` of every plugin, in registration order.
    pub fn describe_all(&self) -> Vec<String> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reg() -> Registry {
        let mut r = Registry::new();
        r.register(Box::new(Upper)).unwrap();
        r.register(Reverse.boxed()).unwrap();
        r.register(Counter::default().boxed()).unwrap();
        r
    }

    #[test]
    fn register_and_names_keep_order() {
        let r = reg();
        assert_eq!(r.len(), 3);
        assert!(!r.is_empty());
        assert_eq!(r.names(), ["upper", "reverse", "counter"]);
    }

    #[test]
    fn duplicate_is_rejected_and_original_kept() {
        let mut r = reg();
        let dup = FnPlugin::new("upper", |s: &str| s.to_string());
        assert_eq!(r.register(dup.boxed()), Err(RegistryError::Duplicate("upper".into())));
        assert_eq!(r.len(), 3);
        assert_eq!(r.run("upper", "hi").unwrap(), "HI");
    }

    #[test]
    fn run_single_and_unknown() {
        let mut r = reg();
        assert_eq!(r.run("reverse", "abc"), Ok("cba".into()));
        assert_eq!(r.run("nope", "x"), Err(RegistryError::Unknown("nope".into())));
    }

    #[test]
    fn stateful_plugin_keeps_state_across_calls() {
        let mut r = reg();
        assert_eq!(r.run("counter", "a").unwrap(), "1:a");
        assert_eq!(r.run("counter", "b").unwrap(), "2:b");
    }

    #[test]
    fn pipeline_applies_in_order() {
        let mut r = reg();
        assert_eq!(r.run_pipeline(&["upper", "reverse"], "abc").unwrap(), "CBA");
        assert_eq!(r.run_pipeline(&["reverse", "counter"], "ab").unwrap(), "1:ba");
        assert_eq!(r.run_pipeline(&[], "same").unwrap(), "same");
    }

    #[test]
    fn pipeline_validates_before_running() {
        let mut r = reg();
        let err = r.run_pipeline(&["counter", "missing"], "x").unwrap_err();
        assert_eq!(err, RegistryError::Unknown("missing".into()));
        // counter must not have been advanced by the failed pipeline
        assert_eq!(r.run("counter", "y").unwrap(), "1:y");
    }

    #[test]
    fn closures_as_plugins_capture_state() {
        let mut r = Registry::new();
        let suffix = String::from("!");
        r.register(FnPlugin::new("bang", move |s: &str| format!("{s}{suffix}")).boxed())
            .unwrap();
        let mut n = 0;
        r.register(
            FnPlugin::new("nth", move |s: &str| {
                n += 1;
                format!("{s}#{n}")
            })
            .boxed(),
        )
        .unwrap();
        assert_eq!(r.run_pipeline(&["bang", "nth", "nth"], "go").unwrap(), "go!#1#2");
    }

    #[test]
    fn describe_uses_default_or_override() {
        let r = reg();
        assert_eq!(
            r.describe_all(),
            ["upper: uppercases text", "reverse: (no description)", "counter: (no description)"]
        );
    }

    #[test]
    fn error_display() {
        assert_eq!(RegistryError::Unknown("x".into()).to_string(), "no plugin named 'x'");
        assert_eq!(
            RegistryError::Duplicate("y".into()).to_string(),
            "plugin 'y' already registered"
        );
    }
}
