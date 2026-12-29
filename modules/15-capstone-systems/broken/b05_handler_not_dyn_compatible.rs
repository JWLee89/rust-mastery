//! b05 — a router storing `Box<dyn Handler>` where `Handler` has a generic method (E0038)
//!
//! Task: make this compile, keeping a `Vec<Box<dyn Handler>>` (heterogeneous handlers).
//! Run:  rustc --edition 2024 --crate-type lib broken/b05_handler_not_dyn_compatible.rs
//!
//! Hint 1: A vtable holds ONE function pointer per method. How many versions of a generic
//!         method would it need?
//! Hint 2: Take a concrete type (`&[u8]`) instead of a type parameter.

pub trait Handler {
    fn handle<B: AsRef<[u8]>>(&self, body: B) -> String;
}

pub struct Echo;

impl Handler for Echo {
    fn handle<B: AsRef<[u8]>>(&self, body: B) -> String {
        String::from_utf8_lossy(body.as_ref()).into_owned()
    }
}

pub struct Router {
    routes: Vec<(String, Box<dyn Handler>)>,
}

impl Router {
    pub fn dispatch(&self, path: &str, body: &[u8]) -> Option<String> {
        self.routes
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, h)| h.handle(body))
    }
}
