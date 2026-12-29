//! b08 fixed. A method signature is a contract about ALL of `self`: `fn items(&self) -> &[u32]`
//! means "the result borrows `*self`", and the caller cannot see that only `items` is touched.
//! Inside the impl, access the fields directly so the checker sees two disjoint paths.

pub struct World {
    items: Vec<u32>,
    log: Vec<String>,
}

impl World {
    pub fn new(items: Vec<u32>) -> Self {
        World {
            items,
            log: Vec::new(),
        }
    }

    pub fn log(&self) -> &[String] {
        &self.log
    }

    pub fn tick(&mut self) {
        // `&self.items` and `&mut self.log`: disjoint field paths -> both allowed at once.
        for item in &self.items {
            self.log.push(format!("saw {item}"));
        }
    }

    /// Alternative when the logic lives in helpers: borrow the fields first and pass them to a
    /// free function (or associated fn) that takes exactly the parts it needs.
    pub fn tick_via_helper(&mut self) {
        fn record(items: &[u32], log: &mut Vec<String>) {
            log.extend(items.iter().map(|i| format!("saw {i}")));
        }
        record(&self.items, &mut self.log);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        let mut w = super::World::new(vec![1, 2]);
        w.tick();
        w.tick_via_helper();
        assert_eq!(w.log(), ["saw 1", "saw 2", "saw 1", "saw 2"]);
    }
}
