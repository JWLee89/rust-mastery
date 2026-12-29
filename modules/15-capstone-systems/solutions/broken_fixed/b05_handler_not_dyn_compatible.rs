//! b05 fixed. A trait object's vtable has one function pointer per method. A generic method
//! `handle<B>` is not one function but a family, one per `B`, monomorphized at each call
//! site; no finite vtable can hold them, so the trait is not dyn compatible (E0038).
//! Taking `&[u8]` makes `handle` a single function.
//!
//! Alternatives: keep the generic method but add `where Self: Sized` to it (then it simply is
//! not callable on `dyn Handler`), or use closures: `Box<dyn Fn(&[u8]) -> String + Send + Sync>`.

pub trait Handler {
    fn handle(&self, body: &[u8]) -> String;
}

pub struct Echo;

impl Handler for Echo {
    fn handle(&self, body: &[u8]) -> String {
        String::from_utf8_lossy(body).into_owned()
    }
}

#[derive(Default)]
pub struct Router {
    routes: Vec<(String, Box<dyn Handler>)>,
}

impl Router {
    pub fn add(&mut self, path: &str, h: impl Handler + 'static) {
        self.routes.push((path.to_owned(), Box::new(h)));
    }

    pub fn dispatch(&self, path: &str, body: &[u8]) -> Option<String> {
        self.routes
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, h)| h.handle(body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatches() {
        let mut r = Router::default();
        r.add("/echo", Echo);
        assert_eq!(r.dispatch("/echo", b"hi").as_deref(), Some("hi"));
        assert_eq!(r.dispatch("/nope", b"hi"), None);
    }
}
