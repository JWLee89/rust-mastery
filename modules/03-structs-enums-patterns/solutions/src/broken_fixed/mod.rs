//! Fixed versions of `broken/bNN_*.rs`, one submodule each, with the *why* in comments.
//! Try each broken file yourself first:
//! `rustc --edition 2024 --crate-type lib broken/b01_non_exhaustive_match.rs`

/// b01 (E0004). `match` must cover every value. Handle the new variant
/// explicitly. A `_ =>` arm would also compile, but then the *next* variant
/// added would silently fall into it — exactly the bug exhaustiveness checking
/// exists to prevent.
pub mod b01 {
    pub enum Payment {
        Pending,
        Paid { cents: u64 },
        Failed { reason: String },
        Refunded { cents: u64 },
    }

    pub fn label(p: &Payment) -> String {
        match p {
            Payment::Pending => "pending".to_string(),
            Payment::Paid { cents } => format!("paid {cents}c"),
            Payment::Failed { reason } => format!("failed: {reason}"),
            Payment::Refunded { cents } => format!("refunded {cents}c"),
        }
    }
}

/// b02 (E0507 + E0515 + E0308). `match *self` matches the *place* `*self`
/// (type `Doc`, not `&Doc`), so the default binding mode is "move", and
/// `Titled(t)` tries to move the String out of a borrow. Match on `self`
/// (a `&Doc`) instead: default binding modes make `t: &String`.
/// `into_title` promises to consume: take `self` by value and move the String out.
pub mod b02 {
    pub enum Doc {
        Titled(String),
        Untitled,
    }

    impl Doc {
        pub fn title(&self) -> &str {
            match self {
                Doc::Titled(t) => t, // t: &String, coerces to &str
                Doc::Untitled => "(untitled)",
            }
        }

        pub fn into_title(self) -> Option<String> {
            match self {
                Doc::Titled(t) => Some(t), // moved out of the owned Doc: no clone
                Doc::Untitled => None,
            }
        }
    }
}

/// b03 (E0072). An `Expr` containing an `Expr` inline would need
/// `size = 8 + size` bytes — no finite solution. `Box<Expr>` is one pointer
/// (8 bytes), so the size becomes finite: the recursion goes through the heap.
pub mod b03 {
    pub enum Expr {
        Num(i64),
        Neg(Box<Expr>),
        Add(Box<Expr>, Box<Expr>),
    }

    pub fn eval(e: &Expr) -> i64 {
        match e {
            Expr::Num(n) => *n,
            // `inner: &Box<Expr>`; `eval(inner)` works via deref coercion.
            Expr::Neg(inner) => -eval(inner),
            Expr::Add(a, b) => eval(a) + eval(b),
        }
    }
}

/// b04 (E0005). `let` requires an irrefutable pattern; `Some(word)` can fail.
pub mod b04 {
    /// Fix 1: let-else — the else branch must diverge.
    pub fn first_word_len(s: &str) -> usize {
        let Some(word) = s.split_whitespace().next() else {
            return 0;
        };
        word.len()
    }

    /// Fix 2: combinators.
    pub fn first_word_len_combinator(s: &str) -> usize {
        s.split_whitespace().next().map_or(0, str::len)
    }
}

/// b05 (edition 2024 pattern rule). Matching `&Option<String>` with `Some(..)`
/// already binds by reference; the explicit `ref` is redundant and now an
/// error. In `bump`, `(mut a, _)` against `&mut (u32, u32)` *reset* the binding
/// mode to move in edition 2021, so `a` was a `u32` copy and `a += 1` changed
/// nothing — a silent bug. Edition 2024 rejects it.
pub mod b05 {
    pub fn name_len(v: &Option<String>) -> usize {
        match v {
            Some(s) => s.len(),
            None => 0,
        }
    }

    pub fn bump(pair: &mut (u32, u32)) {
        let (a, _) = pair; // a: &mut u32 (default binding mode `ref mut`)
        *a += 1;
        // or simply: pair.0 += 1;
    }
}

/// b06 (E0308). A let-else `else` block must have type `!` (never returns
/// normally). `None` is a value, not divergence: write `return None`.
pub mod b06 {
    // clippy::question_mark points out that `let-else { return None }` is just
    // `?` — see the one-liner below. Allowed here to show the let-else fix.
    #[allow(clippy::question_mark)]
    pub fn parse_port(s: &str) -> Option<u16> {
        let Some(rest) = s.strip_prefix("port=") else {
            return None;
        };
        rest.parse().ok()
    }
    // Even shorter: `s.strip_prefix("port=")?.parse().ok()`
}

/// b07 (E0382). `if let Some(nick) = user.nickname` matches the *place*
/// `user.nickname` by value, moving the String out (a partial move of `user`).
/// Borrow instead.
pub mod b07 {
    pub struct User {
        pub name: String,
        pub nickname: Option<String>,
    }

    pub fn greeting(user: User) -> (String, User) {
        let greet = if let Some(nick) = &user.nickname {
            format!("hey {nick}")
        } else {
            format!("hello {}", user.name)
        };
        (greet, user)
        // Alternative: `match user.nickname.as_deref() { Some(n) => .., None => .. }`
    }
}

/// b08 (E0277). `?` converts the *error* type via `From`, but there is no
/// conversion from "Option's None" to `String`. Make the Option a Result first.
pub mod b08 {
    pub fn second_number(csv: &str) -> Result<u32, String> {
        let field = csv
            .split(',')
            .nth(1)
            .ok_or_else(|| "missing second field".to_string())?;
        field.trim().parse::<u32>().map_err(|e| e.to_string())
    }
}

/// b09 (E0063). Every field must be initialised. Struct update syntax fills
/// the rest from a base value; with `Default`, new fields need no edits here.
pub mod b09 {
    pub struct Config {
        pub name: String,
        pub verbose: bool,
        pub retries: u32,
        pub timeout_ms: u64,
    }

    impl Default for Config {
        fn default() -> Self {
            Self {
                name: "app".to_string(),
                verbose: true,
                retries: 3,
                timeout_ms: 5_000,
            }
        }
    }

    pub fn quiet() -> Config {
        Config {
            verbose: false,
            ..Default::default()
        }
    }
}

/// b10 (E0532, E0769, E0164, E0618). Patterns mirror how a variant is
/// *declared*: tuple variants `V(a)`, struct variants `V { field }`, unit
/// variants `V`. A unit variant is a constant, not a function: `Shape::Point`.
pub mod b10 {
    pub enum Shape {
        Circle(f64),
        Rect { w: f64, h: f64 },
        Point,
    }

    pub fn area(s: &Shape) -> f64 {
        match s {
            Shape::Circle(r) => std::f64::consts::PI * r * r,
            Shape::Rect { w, h } => w * h,
            Shape::Point => 0.0,
        }
    }

    pub fn unit() -> Shape {
        Shape::Point
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn b01_label() {
        use super::b01::*;
        assert_eq!(label(&Payment::Refunded { cents: 5 }), "refunded 5c");
    }

    #[test]
    fn b02_title() {
        use super::b02::*;
        assert_eq!(Doc::Titled("T".into()).title(), "T");
        assert_eq!(Doc::Untitled.title(), "(untitled)");
        assert_eq!(Doc::Titled("T".into()).into_title(), Some("T".to_string()));
    }

    #[test]
    fn b03_eval() {
        use super::b03::*;
        let e = Expr::Add(Box::new(Expr::Num(2)), Box::new(Expr::Neg(Box::new(Expr::Num(5)))));
        assert_eq!(eval(&e), -3);
    }

    #[test]
    fn b04_both_fixes() {
        use super::b04::*;
        for (s, n) in [("hello world", 5), ("", 0), ("   ", 0)] {
            assert_eq!(first_word_len(s), n);
            assert_eq!(first_word_len_combinator(s), n);
        }
    }

    #[test]
    fn b05_bump_really_bumps() {
        use super::b05::*;
        let mut p = (1, 2);
        bump(&mut p);
        assert_eq!(p, (2, 2));
        assert_eq!(name_len(&Some("abc".into())), 3);
    }

    #[test]
    fn b06_parse_port() {
        use super::b06::*;
        assert_eq!(parse_port("port=80"), Some(80));
        assert_eq!(parse_port("80"), None);
        assert_eq!(parse_port("port=x"), None);
    }

    #[test]
    fn b07_greeting_keeps_user() {
        use super::b07::*;
        let (g, u) = greeting(User { name: "Ann".into(), nickname: Some("A".into()) });
        assert_eq!(g, "hey A");
        assert_eq!(u.nickname.as_deref(), Some("A"));
    }

    #[test]
    fn b08_second_number() {
        use super::b08::*;
        assert_eq!(second_number("1, 2,3"), Ok(2));
        assert!(second_number("1").is_err());
        assert!(second_number("1,x").is_err());
    }

    #[test]
    fn b09_quiet() {
        let c = super::b09::quiet();
        assert!(!c.verbose);
        assert_eq!(c.retries, 3);
    }

    #[test]
    fn b10_area() {
        use super::b10::*;
        assert_eq!(area(&unit()), 0.0);
        assert_eq!(area(&Shape::Rect { w: 2.0, h: 3.0 }), 6.0);
    }
}
