//! # Exercise 14 — Expression tree evaluator (enum + `Box`) (★★★)
//!
//! **Goal:** the classic algebraic-data-type program. An arithmetic expression
//! is a *tree*: a number, a variable, or an operator applied to sub-trees.
//! Represent it as a recursive enum (recursion through `Box`), then write
//! recursive functions over it: evaluate with checked arithmetic, measure,
//! pretty-print with minimal parentheses, and simplify.
//!
//! **Concepts:** recursive enums, `Box<T>` for indirection, matching through
//! `Box` (auto-deref in method calls; `&**b` / `b.as_ref()` when you need the
//! inner `&Expr`), consuming vs borrowing recursion, `Result` + `?` inside
//! recursion, checked integer arithmetic, operator precedence.
//!
//! ```text
//!     (x + 2) * -3          Mul
//!                          /   \
//!                        Add    Neg
//!                       /   \     \
//!                    Var(x) Num(2) Num(3)
//! ```
//!
//! **Rules**
//! * `eval`: integer arithmetic on `i64`. Division truncates toward zero.
//!   Errors: `DivByZero`, `Overflow` (any overflowing op, including `-i64::MIN`
//!   and `i64::MIN / -1`), `UnknownVar(name)`. Variables are looked up in `env`.
//! * `to_infix`: minimal parentheses. Precedence: `Neg` > `Mul`/`Div` >
//!   `Add`/`Sub`. Operators are left-associative, so a *right* child of `-` or
//!   `/` with the *same* precedence needs parentheses: `a - (b - c)`, but
//!   `a - b - c` for `(a - b) - c`. Same-precedence right children of `+`/`*`
//!   also get parentheses (keep it simple and faithful to the tree). Negation
//!   prints as `-x`, and `-(a + b)` when its operand is a binary op. Binary
//!   operators have spaces around them.
//! * `simplify` (bottom-up, one pass): fold constants when evaluation succeeds
//!   (leave the node alone if it would error); `e + 0`, `0 + e`, `e - 0`,
//!   `e * 1`, `1 * e`, `e / 1` -> `e`; `e * 0`, `0 * e` -> `0`; `--e` -> `e`.
//!
//! **Hints (progressive):**
//! 1. `Expr::add(a, b)` etc. are given — use them in tests and in `simplify`.
//! 2. In `eval`, a helper `fn bin(&self, a, b, env, op: fn(i64, i64) -> Option<i64>)`
//!    keeps the four arms to one line each. `i64::checked_add` has exactly the
//!    type `fn(i64, i64) -> Option<i64>`.
//! 3. `simplify(self)` consumes the tree: `Expr::Add(a, b) => match ((*a).simplify(), (*b).simplify()) { .. }`.
//!    Moving out of a `Box` with `*a` is allowed (Box is special).
//! 4. For `to_infix`, give every node a precedence number and write a helper
//!    `fn child(e: &Expr, min_prec: u8) -> String` that parenthesises when
//!    `e.prec() < min_prec`.
//!
//! **Run:** `cargo test -p m03-exercises ex14`

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Num(i64),
    Var(String),
    Neg(Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Div(Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvalError {
    DivByZero,
    Overflow,
    UnknownVar(String),
}

// Given: small constructors so tests and code read like math.
impl Expr {
    pub fn num(n: i64) -> Expr {
        Expr::Num(n)
    }
    pub fn var(name: &str) -> Expr {
        Expr::Var(name.to_string())
    }
    #[allow(clippy::should_implement_trait)] // `neg`/`add`/... would be std::ops in Module 06
    pub fn neg(e: Expr) -> Expr {
        Expr::Neg(Box::new(e))
    }
    #[allow(clippy::should_implement_trait)]
    pub fn add(a: Expr, b: Expr) -> Expr {
        Expr::Add(Box::new(a), Box::new(b))
    }
    #[allow(clippy::should_implement_trait)]
    pub fn sub(a: Expr, b: Expr) -> Expr {
        Expr::Sub(Box::new(a), Box::new(b))
    }
    #[allow(clippy::should_implement_trait)]
    pub fn mul(a: Expr, b: Expr) -> Expr {
        Expr::Mul(Box::new(a), Box::new(b))
    }
    #[allow(clippy::should_implement_trait)]
    pub fn div(a: Expr, b: Expr) -> Expr {
        Expr::Div(Box::new(a), Box::new(b))
    }
}

impl Expr {
    /// Evaluate with variables from `env` (first matching name wins).
    pub fn eval(&self, env: &[(&str, i64)]) -> Result<i64, EvalError> {
        use Expr::*;
        match self {
            Num(n) => Ok(*n),
            Var(name) => env
                .iter()
                .find(|(k, _)| k == name)
                .map(|&(_, v)| v)
                .ok_or_else(|| EvalError::UnknownVar(name.clone())),
            // `e` is `&Box<Expr>`; method calls auto-deref through the Box.
            Neg(e) => e.eval(env)?.checked_neg().ok_or(EvalError::Overflow),
            Add(a, b) => bin(a, b, env, i64::checked_add),
            Sub(a, b) => bin(a, b, env, i64::checked_sub),
            Mul(a, b) => bin(a, b, env, i64::checked_mul),
            Div(a, b) => {
                let (x, y) = (a.eval(env)?, b.eval(env)?);
                if y == 0 {
                    return Err(EvalError::DivByZero);
                }
                // checked_div only fails here for i64::MIN / -1.
                x.checked_div(y).ok_or(EvalError::Overflow)
            }
        }
    }

    /// Number of nodes in the tree.
    pub fn count_nodes(&self) -> usize {
        use Expr::*;
        match self {
            Num(_) | Var(_) => 1,
            Neg(e) => 1 + e.count_nodes(),
            // One or-pattern for all four binary variants: they bind the same
            // names with the same types, so this is allowed.
            Add(a, b) | Sub(a, b) | Mul(a, b) | Div(a, b) => 1 + a.count_nodes() + b.count_nodes(),
        }
    }

    /// Height of the tree: a leaf has depth 1.
    pub fn depth(&self) -> usize {
        use Expr::*;
        match self {
            Num(_) | Var(_) => 1,
            Neg(e) => 1 + e.depth(),
            Add(a, b) | Sub(a, b) | Mul(a, b) | Div(a, b) => 1 + a.depth().max(b.depth()),
        }
    }

    fn prec(&self) -> u8 {
        match self {
            Expr::Add(..) | Expr::Sub(..) => 1,
            Expr::Mul(..) | Expr::Div(..) => 2,
            Expr::Neg(_) => 3,
            Expr::Num(_) | Expr::Var(_) => 4,
        }
    }

    /// Infix with minimal parentheses (see module docs for the rules).
    pub fn to_infix(&self) -> String {
        use Expr::*;
        // Left child may have equal precedence (left-assoc); right child must
        // be strictly higher, otherwise it needs parentheses.
        let binary = |a: &Expr, op: &str, b: &Expr| {
            let p = self.prec();
            format!("{} {op} {}", child(a, p), child(b, p + 1))
        };
        match self {
            // A negative literal prints as "-5" naturally.
            Num(n) => n.to_string(),
            Var(v) => v.clone(),
            Neg(e) => format!("-{}", child(e, 3)),
            Add(a, b) => binary(a, "+", b),
            Sub(a, b) => binary(a, "-", b),
            Mul(a, b) => binary(a, "*", b),
            Div(a, b) => binary(a, "/", b),
        }
    }

    /// One bottom-up simplification pass (see module docs).
    pub fn simplify(self) -> Expr {
        use Expr::*;
        // Simplify children first, then look at the rebuilt node.
        let node = match self {
            Num(_) | Var(_) => return self,
            // `*e` moves the Expr out of the Box (only Box allows this).
            Neg(e) => match (*e).simplify() {
                Neg(inner) => return *inner, // --e => e
                other => Expr::neg(other),
            },
            Add(a, b) => match ((*a).simplify(), (*b).simplify()) {
                (Num(0), e) | (e, Num(0)) => return e,
                (a, b) => Expr::add(a, b),
            },
            Sub(a, b) => match ((*a).simplify(), (*b).simplify()) {
                (e, Num(0)) => return e,
                (a, b) => Expr::sub(a, b),
            },
            Mul(a, b) => match ((*a).simplify(), (*b).simplify()) {
                // Arms are tried top to bottom: the absorbing rule (`* 0`) goes
                // first so `x * 0` never reaches the identity arm.
                (Num(0), _) | (_, Num(0)) => return Num(0),
                (Num(1), e) | (e, Num(1)) => return e,
                (a, b) => Expr::mul(a, b),
            },
            Div(a, b) => match ((*a).simplify(), (*b).simplify()) {
                (e, Num(1)) => return e,
                (a, b) => Expr::div(a, b),
            },
        };
        // Constant folding: if the rebuilt node has no variables, evaluating
        // it with an empty env succeeds — unless it would divide by zero or
        // overflow, in which case we keep the tree so the error surfaces later.
        match node.eval(&[]) {
            Ok(n) => Num(n),
            Err(_) => node,
        }
    }
}

fn bin(
    a: &Expr,
    b: &Expr,
    env: &[(&str, i64)],
    op: fn(i64, i64) -> Option<i64>,
) -> Result<i64, EvalError> {
    op(a.eval(env)?, b.eval(env)?).ok_or(EvalError::Overflow)
}

fn child(e: &Expr, min_prec: u8) -> String {
    if e.prec() < min_prec {
        format!("({})", e.to_infix())
    } else {
        e.to_infix()
    }
}

// Alternative approaches:
// * Arena representation: store nodes in a Vec<Node> and refer to children by
//   index (u32). Fewer allocations, better cache locality, trivially Clone —
//   the layout compilers and ECS engines use. See Module 08/13.
// * `Rc<Expr>` children allow sharing sub-trees (DAGs) — Module 08.

#[cfg(test)]
mod tests {
    use super::*;
    use Expr as E;

    fn sample() -> Expr {
        // (x + 2) * -3
        E::mul(E::add(E::var("x"), E::num(2)), E::neg(E::num(3)))
    }

    #[test]
    fn eval_basic() {
        assert_eq!(sample().eval(&[("x", 5)]), Ok(-21));
        assert_eq!(E::num(7).eval(&[]), Ok(7));
        assert_eq!(E::div(E::num(7), E::num(2)).eval(&[]), Ok(3));
        assert_eq!(E::div(E::num(-7), E::num(2)).eval(&[]), Ok(-3)); // toward zero
        assert_eq!(E::sub(E::num(1), E::num(10)).eval(&[]), Ok(-9));
    }

    #[test]
    fn eval_env_first_match_wins() {
        let e = E::add(E::var("a"), E::var("b"));
        assert_eq!(e.eval(&[("a", 1), ("b", 2), ("a", 100)]), Ok(3));
    }

    #[test]
    fn eval_errors() {
        assert_eq!(sample().eval(&[]), Err(EvalError::UnknownVar("x".into())));
        assert_eq!(
            E::div(E::num(1), E::sub(E::num(2), E::num(2))).eval(&[]),
            Err(EvalError::DivByZero)
        );
        assert_eq!(
            E::add(E::num(i64::MAX), E::num(1)).eval(&[]),
            Err(EvalError::Overflow)
        );
        assert_eq!(E::neg(E::num(i64::MIN)).eval(&[]), Err(EvalError::Overflow));
        assert_eq!(
            E::div(E::num(i64::MIN), E::num(-1)).eval(&[]),
            Err(EvalError::Overflow)
        );
        assert_eq!(
            E::mul(E::num(i64::MAX), E::num(2)).eval(&[]),
            Err(EvalError::Overflow)
        );
    }

    #[test]
    fn count_and_depth() {
        assert_eq!(sample().count_nodes(), 6);
        assert_eq!(sample().depth(), 3);
        assert_eq!(E::num(1).count_nodes(), 1);
        assert_eq!(E::num(1).depth(), 1);
        assert_eq!(E::neg(E::neg(E::neg(E::var("x")))).depth(), 4);
    }

    #[test]
    fn infix_minimal_parens() {
        assert_eq!(sample().to_infix(), "(x + 2) * -3");
        let abc = |f: fn(Expr, Expr) -> Expr, g: fn(Expr, Expr) -> Expr, right: bool| {
            if right {
                f(E::var("a"), g(E::var("b"), E::var("c")))
            } else {
                f(g(E::var("a"), E::var("b")), E::var("c"))
            }
        };
        assert_eq!(abc(E::sub, E::sub, false).to_infix(), "a - b - c");
        assert_eq!(abc(E::sub, E::sub, true).to_infix(), "a - (b - c)");
        assert_eq!(abc(E::add, E::mul, true).to_infix(), "a + b * c");
        assert_eq!(abc(E::mul, E::add, false).to_infix(), "(a + b) * c");
        assert_eq!(abc(E::div, E::mul, true).to_infix(), "a / (b * c)");
        assert_eq!(abc(E::mul, E::div, false).to_infix(), "a / b * c");
    }

    #[test]
    fn infix_negation() {
        assert_eq!(E::neg(E::var("x")).to_infix(), "-x");
        assert_eq!(E::neg(E::add(E::var("x"), E::num(1))).to_infix(), "-(x + 1)");
        assert_eq!(E::neg(E::neg(E::var("x"))).to_infix(), "--x");
        assert_eq!(E::mul(E::neg(E::var("a")), E::var("b")).to_infix(), "-a * b");
        assert_eq!(E::num(-4).to_infix(), "-4");
    }

    #[test]
    fn simplify_identities() {
        let x = || E::var("x");
        assert_eq!(E::add(x(), E::num(0)).simplify(), x());
        assert_eq!(E::add(E::num(0), x()).simplify(), x());
        assert_eq!(E::sub(x(), E::num(0)).simplify(), x());
        assert_eq!(E::mul(E::num(1), x()).simplify(), x());
        assert_eq!(E::mul(x(), E::num(0)).simplify(), E::num(0));
        assert_eq!(E::div(x(), E::num(1)).simplify(), x());
        assert_eq!(E::neg(E::neg(x())).simplify(), x());
        // 0 - x is NOT x
        assert_eq!(
            E::sub(E::num(0), x()).simplify(),
            E::sub(E::num(0), x())
        );
    }

    #[test]
    fn simplify_folds_constants_bottom_up() {
        // (2 * 3) + (x * (4 - 3))  =>  6 + x
        let e = E::add(
            E::mul(E::num(2), E::num(3)),
            E::mul(E::var("x"), E::sub(E::num(4), E::num(3))),
        );
        assert_eq!(e.simplify(), E::add(E::num(6), E::var("x")));
        assert_eq!(E::neg(E::num(5)).simplify(), E::num(-5));
    }

    #[test]
    fn simplify_keeps_erroring_subtrees() {
        let bad = E::div(E::num(1), E::num(0));
        assert_eq!(bad.clone().simplify(), bad);
        let of = E::add(E::num(i64::MAX), E::num(1));
        assert_eq!(of.clone().simplify(), of);
    }

    #[test]
    fn simplify_preserves_value() {
        let e = E::sub(
            E::mul(E::add(E::var("x"), E::num(0)), E::num(1)),
            E::neg(E::neg(E::div(E::var("y"), E::num(1)))),
        );
        let env = [("x", 9), ("y", 4)];
        let before = e.eval(&env);
        let s = e.simplify();
        assert_eq!(s.eval(&env), before);
        assert_eq!(s, E::sub(E::var("x"), E::var("y")));
    }
}
