// FIXED. Each consuming setter takes `self` by value and returns the updated builder. Calling
// `builder.retries(3);` moved `builder` into the call and dropped the returned value, so the next
// use was a use-after-move (E0382). Re-bind the result. (A `#[must_use]` on the builder type
// would also have warned about the discarded value.)
//
// When conditionals dominate, a `&mut self -> &mut Self` builder avoids the re-binding dance;
// see `ex09::QueryBuilder`.

#[derive(Debug, Default)]
pub struct Config {
    pub retries: u32,
    pub verbose: bool,
}

#[must_use = "builders do nothing until you call .build()"]
#[derive(Debug, Default)]
pub struct ConfigBuilder {
    retries: u32,
    verbose: bool,
}

impl ConfigBuilder {
    pub fn retries(mut self, n: u32) -> Self {
        self.retries = n;
        self
    }
    pub fn verbose(mut self, v: bool) -> Self {
        self.verbose = v;
        self
    }
    pub fn build(self) -> Config {
        Config {
            retries: self.retries,
            verbose: self.verbose,
        }
    }
}

pub fn make(debug: bool) -> Config {
    let mut builder = ConfigBuilder::default().retries(3);
    if debug {
        builder = builder.verbose(true);
    }
    builder.build()
}

// Even simpler here: the setter takes the bool, so no branch is needed at all.
pub fn make_chained(debug: bool) -> Config {
    ConfigBuilder::default().retries(3).verbose(debug).build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_forms_agree() {
        for d in [true, false] {
            let (a, b) = (make(d), make_chained(d));
            assert_eq!((a.retries, a.verbose), (b.retries, b.verbose));
            assert_eq!((a.retries, a.verbose), (3, d));
        }
    }
}
