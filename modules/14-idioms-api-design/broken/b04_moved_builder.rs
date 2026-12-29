// Make it compile: an owned (consuming) builder is used as if it were a `&mut` builder.
//
// Run: rustc --edition 2024 --crate-type lib broken/b04_moved_builder.rs
// Expected error: E0382 "use of moved value: `builder`"
//
// Two valid fixes: (a) keep the owned builder and re-bind (`builder = builder.retries(3);`) or
// chain; (b) change the builder to `&mut self -> &mut Self`. Pick (a) here; the README explains
// when (b) is the better design.

#[derive(Debug, Default)]
pub struct Config {
    pub retries: u32,
    pub verbose: bool,
}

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
        Config { retries: self.retries, verbose: self.verbose }
    }
}

pub fn make(debug: bool) -> Config {
    let builder = ConfigBuilder::default();
    builder.retries(3);
    if debug {
        builder.verbose(true);
    }
    builder.build()
}
