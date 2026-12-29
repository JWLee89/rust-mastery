//! # ex11 — higher-ranked trait bounds: `for<'a> Fn(&'a str) -> &'a str`
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** accept, store, return and compose callables that must work for EVERY lifetime the
//! caller picks — including lifetimes of locals that don't exist yet when the bound is written.
//!
//! **Concepts:** `for<'a>` (higher-ranked) bounds; elided `Fn(&str) -> &str` already means
//! `for<'a> Fn(&'a str) -> &'a str`; `for<'a> fn(..)` pointers; `Box<dyn for<'a> Fn(..)>`;
//! closure signature inference from an expected bound; why a closure in a `let` can't return
//! its input (see `broken/b12_closure_returns_ref.rs`).
//!
//! **Hints:**
//! 1. `call_on_local` creates a `String` INSIDE the function and passes `&local` to `f`. No
//!    lifetime parameter of `call_on_local` can name that region -> you need `for<'a>`.
//! 2. `str::trim` is itself a `for<'a> fn(&'a str) -> &'a str`.
//! 3. A closure passed directly to a function/`Box::new` whose expected type has the bound gets
//!    the higher-ranked signature; a closure stored in a plain `let` first does not.
//!
//! **Run:** `cargo test -p m07-exercises ex11`

/// Apply `f` to each item. `Fn(&str) -> usize` is sugar for `for<'a> Fn(&'a str) -> usize`.
pub fn apply_all<F>(items: &[String], f: F) -> Vec<usize>
where
    F: Fn(&str) -> usize,
{
    items.iter().map(|s| f(s)).collect()
}

/// Call `f` on a String that lives only inside this function; return an owned copy of the result.
pub fn call_on_local<F>(f: F) -> String
where
    F: for<'a> Fn(&'a str) -> &'a str,
{
    let local = String::from("  hello, world  ");
    f(&local).to_owned()
}

/// Apply a borrowing transform to each item; results borrow from `items`.
pub fn transform_all<'s, F>(items: &'s [String], f: F) -> Vec<&'s str>
where
    F: for<'a> Fn(&'a str) -> &'a str,
{
    items.iter().map(|s| f(s)).collect()
}

/// A plain function pointer (8 bytes, no captures) that works for every lifetime.
pub fn trimmer() -> for<'a> fn(&'a str) -> &'a str {
    str::trim
}

/// Compose two borrowing transforms: `g(f(s))`.
pub fn compose<F, G>(f: F, g: G) -> impl for<'a> Fn(&'a str) -> &'a str
where
    F: for<'a> Fn(&'a str) -> &'a str,
    G: for<'a> Fn(&'a str) -> &'a str,
{
    // The expected return bound tells rustc the closure is higher-ranked; inference works.
    move |s| g(f(s))
}

/// One type-erased borrowing stage. Written out in full; `Box<dyn Fn(&str) -> &str>` means
/// exactly the same thing (and both mean `+ 'static`: the default object lifetime for `Box`).
/// A type alias also keeps `clippy::type_complexity` quiet on the field below.
pub type Stage = Box<dyn for<'a> Fn(&'a str) -> &'a str>;

/// A pipeline of type-erased borrowing stages.
#[derive(Default)]
pub struct Pipeline {
    stages: Vec<Stage>,
}

impl Pipeline {
    pub fn new() -> Self {
        Self::default()
    }

    /// Builder-style: `Pipeline::new().stage(str::trim).stage(|s| ...)`.
    pub fn stage<F>(mut self, f: F) -> Self
    where
        F: for<'a> Fn(&'a str) -> &'a str + 'static,
    {
        self.stages.push(Box::new(f));
        self
    }

    /// Run every stage in order. The output borrows from `input`, not from `self`.
    pub fn run<'s>(&self, input: &'s str) -> &'s str {
        self.stages.iter().fold(input, |acc, stage| stage(acc))
    }
}

/// Strip one pair of surrounding brackets `[..]` if present.
pub fn strip_brackets(s: &str) -> &str {
    s.strip_prefix('[')
        .and_then(|r| r.strip_suffix(']'))
        .unwrap_or(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_all_lengths() {
        let items = vec!["a".to_string(), "abc".to_string(), String::new()];
        assert_eq!(apply_all(&items, str::len), [1, 3, 0]);
        assert_eq!(apply_all(&items, |s| s.matches('a').count()), [1, 1, 0]);
    }

    #[test]
    fn call_on_local_with_fn_item_and_closure() {
        assert_eq!(call_on_local(str::trim), "hello, world");
        assert_eq!(
            call_on_local(|s| s.trim().split(',').next().unwrap_or("")),
            "hello"
        );
        assert_eq!(call_on_local(|s| s), "  hello, world  ");
    }

    #[test]
    fn transform_all_borrows_items() {
        let items = vec![" x ".to_string(), "[y]".to_string()];
        let out = transform_all(&items, |s| strip_brackets(s.trim()));
        assert_eq!(out, ["x", "y"]);
        assert_eq!(out[1].as_ptr(), items[1][1..].as_ptr());
    }

    #[test]
    fn trimmer_is_a_fn_pointer() {
        let t = trimmer();
        assert_eq!(t("  a  "), "a");
        assert_eq!(size_of_val(&t), size_of::<usize>());
    }

    #[test]
    fn compose_two() {
        let both = compose(str::trim, strip_brackets);
        assert_eq!(both("  [inner]  "), "inner");
        assert_eq!(both("plain"), "plain");
        let local = String::from(" [z] ");
        assert_eq!(both(&local), "z");
    }

    #[test]
    fn pipeline_runs_in_order() {
        let p = Pipeline::new()
            .stage(str::trim)
            .stage(strip_brackets)
            .stage(|s| s.split(':').next().unwrap_or(s));
        assert_eq!(p.run("  [key:value]  "), "key");
        assert_eq!(Pipeline::new().run("unchanged"), "unchanged");
    }

    #[test]
    fn pipeline_output_outlives_pipeline() {
        let input = String::from(" [a] ");
        let out;
        {
            let p = Pipeline::new().stage(str::trim).stage(strip_brackets);
            out = p.run(&input);
        }
        assert_eq!(out, "a");
    }

    #[test]
    fn strip_brackets_cases() {
        assert_eq!(strip_brackets("[a]"), "a");
        assert_eq!(strip_brackets("[a"), "[a");
        assert_eq!(strip_brackets("[]"), "");
        assert_eq!(strip_brackets("[[a]]"), "[a]");
    }
}
