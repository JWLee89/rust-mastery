//! # ex13 — Bytecode compiler + stack VM (capstone 4, stage 4)
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** compile the AST (ex11) to a flat `Vec<Op>` and execute it on a stack machine.
//! It must produce exactly the same results and errors as the tree-walker (ex12) for every
//! program that only uses defined variables. Why bother? A tree-walker chases a `Box` pointer
//! per node and re-dispatches on the node shape every time; bytecode is a dense array walked
//! by one `match` in a loop: typically several times faster, and the design every serious
//! interpreter (CPython, Lua, the JVM, WebAssembly engines) uses.
//!
//! Compilation scheme (follow it exactly; one test checks the bytecode of a tiny program):
//!
//! ```text
//!   Int n / Bool b       Push(value)
//!   -e / !e              <e> Neg / Not
//!   a OP b (strict)      <a> <b> Binary(OP)
//!   a && b               <a> JumpIfFalse(F) <b> AssertBool Jump(END) F: Push(false) END:
//!   a || b               <a> JumpIfFalse(R) Push(true) Jump(END) R: <b> AssertBool END:
//!   if c {t} else {e}    <c> JumpIfFalse(ELSE) <t> Jump(END) ELSE: <e> END:
//!   body (block/program) <stmts...> <result> PopLocals(n)   (only if n > 0 locals declared)
//!   let x = e;           <e> DefineLocal               (pops into the locals array)
//!   x = e;               <e> SetLocal(slot)
//!   e;                   <e> Pop
//!   x                    GetLocal(slot)
//! ```
//!
//! Jump targets are **absolute** indices into `code`. Emit a placeholder (`Jump(usize::MAX)`),
//! remember its index, and **patch** it once the target is known.
//!
//! Locals live in a separate `Vec<Value>` (not the operand stack), so a slot number is simply
//! "how many locals are visible at this point". The compiler resolves names to slots at
//! compile time, so an undefined variable is a **compile-time** error here, even in a branch
//! that would never run (the tree-walker only fails if it actually evaluates it). This
//! static/dynamic difference is a real language-design decision.
//!
//! ```text
//!   let a = 2; let b = a * 10; b - a
//!
//!   0 Push(Int(2))     stack: [2]          locals: []
//!   1 DefineLocal      stack: []           locals: [2]
//!   2 GetLocal(0)      stack: [2]
//!   3 Push(Int(10))    stack: [2, 10]
//!   4 Binary(Mul)      stack: [20]
//!   5 DefineLocal      stack: []           locals: [2, 20]
//!   6 GetLocal(1)      stack: [20]
//!   7 GetLocal(0)      stack: [20, 2]
//!   8 Binary(Sub)      stack: [18]
//!   9 PopLocals(2)     stack: [18]         locals: []
//! ```
//!
//! **Concepts:** compile-time name resolution, backpatching, a dispatch loop, reusing the
//! ex12 operator semantics (`apply_binary`/`apply_unary`) so both back ends agree by
//! construction, differential testing (same program, two engines, same answer).
//!
//! **Hints (progressive):**
//! 1. `Compiler { code: Vec<Op>, scopes: Vec<String> }` where `scopes` is the list of visible
//!    local names; `resolve(name)` = `rposition`.
//! 2. `fn emit(&mut self, op) -> usize` returns the index (needed for patching).
//! 3. VM: `let mut ip = 0; while ip < code.len() { let op = code[ip]; ip += 1; match op {..} }`.
//!    `Op` is `Copy`, so reading it out of the slice is free.
//!
//! **Run:** `cargo test -p m15-exercises ex13`

use crate::ex11_pratt_parser::{BinOp, Body, Expr, Stmt, UnOp, parse_program};
use crate::ex12_evaluator::{EvalError, Value, apply_binary, apply_unary, boolean};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Push(Value),
    Neg,
    Not,
    /// Any strict binary operator (never `And`/`Or`).
    Binary(BinOp),
    /// Pops a value; errors unless it is a bool; pushes it back.
    AssertBool,
    /// Pops a value (must be bool); jumps if it is `false`.
    JumpIfFalse(usize),
    Jump(usize),
    Pop,
    DefineLocal,
    GetLocal(usize),
    SetLocal(usize),
    PopLocals(usize),
}

struct Compiler {
    code: Vec<Op>,
    locals: Vec<String>,
}

impl Compiler {
    fn emit(&mut self, op: Op) -> usize {
        self.code.push(op);
        self.code.len() - 1
    }

    /// Points the jump at `at` to the next instruction to be emitted.
    fn patch(&mut self, at: usize) {
        let target = self.code.len();
        match &mut self.code[at] {
            Op::Jump(t) | Op::JumpIfFalse(t) => *t = target,
            other => unreachable!("patching a non-jump {other:?}"),
        }
    }

    fn resolve(&self, name: &str) -> Result<usize, EvalError> {
        self.locals
            .iter()
            .rposition(|n| n == name)
            .ok_or_else(|| EvalError::UndefinedVariable(name.to_owned()))
    }

    fn expr(&mut self, e: &Expr) -> Result<(), EvalError> {
        match e {
            Expr::Int(n) => {
                self.emit(Op::Push(Value::Int(*n)));
            }
            Expr::Bool(b) => {
                self.emit(Op::Push(Value::Bool(*b)));
            }
            Expr::Var(name) => {
                let slot = self.resolve(name)?;
                self.emit(Op::GetLocal(slot));
            }
            Expr::Unary { op, rhs } => {
                self.expr(rhs)?;
                self.emit(match op {
                    UnOp::Neg => Op::Neg,
                    UnOp::Not => Op::Not,
                });
            }
            Expr::Binary {
                op: BinOp::And,
                lhs,
                rhs,
            } => {
                self.expr(lhs)?;
                let to_false = self.emit(Op::JumpIfFalse(usize::MAX));
                self.expr(rhs)?;
                self.emit(Op::AssertBool);
                let to_end = self.emit(Op::Jump(usize::MAX));
                self.patch(to_false);
                self.emit(Op::Push(Value::Bool(false)));
                self.patch(to_end);
            }
            Expr::Binary {
                op: BinOp::Or,
                lhs,
                rhs,
            } => {
                self.expr(lhs)?;
                let to_rhs = self.emit(Op::JumpIfFalse(usize::MAX));
                self.emit(Op::Push(Value::Bool(true)));
                let to_end = self.emit(Op::Jump(usize::MAX));
                self.patch(to_rhs);
                self.expr(rhs)?;
                self.emit(Op::AssertBool);
                self.patch(to_end);
            }
            Expr::Binary { op, lhs, rhs } => {
                self.expr(lhs)?;
                self.expr(rhs)?;
                self.emit(Op::Binary(*op));
            }
            Expr::If { cond, then, else_ } => {
                self.expr(cond)?;
                let to_else = self.emit(Op::JumpIfFalse(usize::MAX));
                self.expr(then)?;
                let to_end = self.emit(Op::Jump(usize::MAX));
                self.patch(to_else);
                self.expr(else_)?;
                self.patch(to_end);
            }
            Expr::Block(body) => self.body(body)?,
        }
        Ok(())
    }

    fn body(&mut self, body: &Body) -> Result<(), EvalError> {
        let mark = self.locals.len();
        for stmt in &body.stmts {
            match stmt {
                Stmt::Let { name, value } => {
                    // Compile the value BEFORE declaring the name: in `let x = x + 1;` the
                    // right-hand `x` refers to the previous binding.
                    self.expr(value)?;
                    self.emit(Op::DefineLocal);
                    self.locals.push(name.clone());
                }
                Stmt::Assign { name, value } => {
                    self.expr(value)?;
                    let slot = self.resolve(name)?;
                    self.emit(Op::SetLocal(slot));
                }
                Stmt::Expr(e) => {
                    self.expr(e)?;
                    self.emit(Op::Pop);
                }
            }
        }
        self.expr(&body.result)?;
        let declared = self.locals.len() - mark;
        if declared > 0 {
            self.emit(Op::PopLocals(declared));
            self.locals.truncate(mark);
        }
        Ok(())
    }
}

/// Compiles a parsed program to bytecode.
pub fn compile(program: &Body) -> Result<Vec<Op>, EvalError> {
    let mut c = Compiler {
        code: Vec::new(),
        locals: Vec::new(),
    };
    c.body(program)?;
    Ok(c.code)
}

/// Executes bytecode; the program's value is the single value left on the stack.
pub fn execute(code: &[Op]) -> Result<Value, EvalError> {
    let mut stack: Vec<Value> = Vec::with_capacity(64);
    let mut locals: Vec<Value> = Vec::new();
    let mut ip = 0;
    // A compiler bug (not a user error) if the stack underflows: panic with context.
    let pop = |stack: &mut Vec<Value>| stack.pop().expect("VM stack underflow (compiler bug)");

    while ip < code.len() {
        let op = code[ip];
        ip += 1;
        match op {
            Op::Push(v) => stack.push(v),
            Op::Neg => {
                let v = pop(&mut stack);
                stack.push(apply_unary(UnOp::Neg, v)?);
            }
            Op::Not => {
                let v = pop(&mut stack);
                stack.push(apply_unary(UnOp::Not, v)?);
            }
            Op::Binary(bop) => {
                let r = pop(&mut stack); // right operand is on top
                let l = pop(&mut stack);
                stack.push(apply_binary(bop, l, r)?);
            }
            Op::AssertBool => {
                let v = pop(&mut stack);
                boolean(v)?;
                stack.push(v);
            }
            Op::JumpIfFalse(target) => {
                if !boolean(pop(&mut stack))? {
                    ip = target;
                }
            }
            Op::Jump(target) => ip = target,
            Op::Pop => {
                pop(&mut stack);
            }
            Op::DefineLocal => {
                let v = pop(&mut stack);
                locals.push(v);
            }
            Op::GetLocal(slot) => stack.push(locals[slot]),
            Op::SetLocal(slot) => locals[slot] = pop(&mut stack),
            Op::PopLocals(n) => locals.truncate(locals.len() - n),
        }
    }
    debug_assert_eq!(stack.len(), 1, "a program leaves exactly one value");
    Ok(pop(&mut stack))
}

/// Parse + compile + execute.
pub fn run_vm(src: &str) -> Result<Value, EvalError> {
    let program = parse_program(src)?;
    let code = compile(&program)?;
    execute(&code)
}

// Alternative approaches:
// - Register VMs (Lua 5, Dalvik) encode operands in the instruction (`ADD r1, r2, r3`) and
//   need fewer instructions than stack VMs, at the cost of a register allocator.
// - Constant folding / peephole passes over `Vec<Op>` (e.g. `Push(2) Push(3) Binary(Add)` →
//   `Push(5)`) are an easy next step; differential tests keep them honest.
// - Encoding ops as bytes (`Vec<u8>` + operands) shrinks code size; the enum here is 16 bytes
//   per op: `Value` is 16 bytes (8-byte payload + tag) and rustc stores `Op`'s own
//   discriminant in the unused values of `Value`'s tag byte (a "niche"), so `Op` adds nothing.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ex12_evaluator::run as run_tree;

    fn i(n: i64) -> Value {
        Value::Int(n)
    }

    #[test]
    fn exact_bytecode_for_simple_program() {
        let program = parse_program("let a = 2; let b = a * 10; b - a").unwrap();
        assert_eq!(
            compile(&program).unwrap(),
            vec![
                Op::Push(i(2)),
                Op::DefineLocal,
                Op::GetLocal(0),
                Op::Push(i(10)),
                Op::Binary(BinOp::Mul),
                Op::DefineLocal,
                Op::GetLocal(1),
                Op::GetLocal(0),
                Op::Binary(BinOp::Sub),
                Op::PopLocals(2),
            ]
        );
    }

    #[test]
    fn exact_bytecode_for_if() {
        let program = parse_program("if true { 1 } else { 2 }").unwrap();
        assert_eq!(
            compile(&program).unwrap(),
            vec![
                Op::Push(Value::Bool(true)),
                Op::JumpIfFalse(4),
                Op::Push(i(1)),
                Op::Jump(5),
                Op::Push(i(2)),
            ]
        );
    }

    #[test]
    fn exact_bytecode_for_and() {
        let program = parse_program("true && false").unwrap();
        assert_eq!(
            compile(&program).unwrap(),
            vec![
                Op::Push(Value::Bool(true)),
                Op::JumpIfFalse(5),
                Op::Push(Value::Bool(false)),
                Op::AssertBool,
                Op::Jump(6),
                Op::Push(Value::Bool(false)),
            ]
        );
    }

    #[test]
    fn runs_programs() {
        assert_eq!(run_vm("1 + 2 * 3"), Ok(i(7)));
        assert_eq!(run_vm("let x = 1; let x = x + 10; x"), Ok(i(11)));
        assert_eq!(run_vm("let x = 1; { x = 5; 0 }; x"), Ok(i(5)));
        assert_eq!(run_vm("let x = 1; { let x = 2; x = 3; 0 }; x"), Ok(i(1)));
        assert_eq!(
            run_vm("let n = 10; if n > 5 { n * 2 } else { n }"),
            Ok(i(20))
        );
        assert_eq!(run_vm("1 + { let t = 4; t * t } + 1"), Ok(i(18)));
    }

    #[test]
    fn short_circuit_in_vm() {
        assert_eq!(run_vm("false && 1 / 0 == 0"), Ok(Value::Bool(false)));
        assert_eq!(run_vm("true || 1 / 0 == 0"), Ok(Value::Bool(true)));
        assert_eq!(run_vm("false || true"), Ok(Value::Bool(true)));
        assert_eq!(
            run_vm("true && 1"),
            Err(EvalError::TypeError("expected bool, found int".into()))
        );
        assert_eq!(
            run_vm("false || 1"),
            Err(EvalError::TypeError("expected bool, found int".into()))
        );
    }

    #[test]
    fn undefined_variables_are_compile_errors() {
        assert_eq!(run_vm("y"), Err(EvalError::UndefinedVariable("y".into())));
        assert_eq!(
            run_vm("y = 1; 0"),
            Err(EvalError::UndefinedVariable("y".into()))
        );
        assert_eq!(
            run_vm("{ let z = 1; z }; z"),
            Err(EvalError::UndefinedVariable("z".into()))
        );
        // Static vs dynamic: the tree-walker never evaluates the dead branch, the compiler
        // still has to resolve every name in it.
        let dead = "if true { 1 } else { ghost }";
        assert_eq!(run_tree(dead), Ok(i(1)));
        assert_eq!(
            run_vm(dead),
            Err(EvalError::UndefinedVariable("ghost".into()))
        );
    }

    #[test]
    fn runtime_errors_match_tree_walker() {
        for src in [
            "1 / 0",
            "2 ^ -1",
            "9223372036854775807 + 1",
            "!3",
            "1 == false",
            "if 0 { 1 } else { 2 }",
        ] {
            assert_eq!(run_vm(src), run_tree(src), "{src}");
            assert!(run_vm(src).is_err());
        }
    }

    #[test]
    fn differential_against_tree_walker() {
        let programs = [
            "2 ^ 3 ^ 2",
            "-2 ^ 2",
            "-7 / 2 + -7 % 3",
            "let a = 3; let b = 4; a * a + b * b == 25",
            "let x = 0; x = x + 1; x = x * 7; x = x - 2; x",
            "let f = 1; let n = 5; f = f * n; n = n - 1; f = f * n; n = n - 1; f = f * n; f",
            "if 1 < 2 && 2 < 3 || false { 100 } else { 200 }",
            "let n = 15; if n % 15 == 0 { 3 } else if n % 5 == 0 { 2 } else { 1 }",
            "let a = 1; let b = { let a = 10; let c = { let a = 100; a + 1 }; a + c }; a + b",
            "!(1 > 2) && !false",
            "let x = 5; { let y = x * 2; x = y + 1; y } + x",
            "1 < 2 == true",
            "true != (3 >= 3)",
        ];
        for src in programs {
            let tree = run_tree(src);
            assert!(tree.is_ok(), "{src}: {tree:?}");
            assert_eq!(run_vm(src), tree, "{src}");
        }
    }

    #[test]
    fn op_is_small_and_copy() {
        fn assert_copy<T: Copy>() {}
        assert_copy::<Op>();
        // 16 bytes on current rustc thanks to the niche; layout of plain enums is not a
        // language guarantee, so only assert a loose bound.
        assert!(std::mem::size_of::<Op>() <= 24);
    }
}
