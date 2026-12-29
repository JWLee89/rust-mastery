//! Solution: ex13 — The compilation pipeline quiz.
//!
//! ```text
//! source ─lex/parse─▶ AST ─macro expansion, name resolution─▶ (lowering) HIR
//!   HIR ─type check, trait solving─▶ THIR ─pattern exhaustiveness, unsafety check─▶ MIR
//!   MIR ─borrow check, const eval, MIR opts, monomorphization─▶ LLVM IR
//!   LLVM IR ─LLVM optimizations (inlining, vectorization...)─▶ machine code (.o)
//!   object files + std + deps ─linker─▶ executable
//! ```

/// A stage (or intermediate representation) of the rustc pipeline.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Stage {
    Ast,
    Hir,
    Thir,
    Mir,
    LlvmIr,
    MachineCode,
    Linking,
}

/// `println!` is turned into ordinary code during macro expansion. On which representation?
pub fn q_macro_expansion() -> Stage {
    Stage::Ast
}

/// "expected `i32`, found `()`" (E0308) is produced by type checking, which runs on…
pub fn q_type_checking() -> Stage {
    Stage::Hir
}

/// "non-exhaustive patterns" (E0004) is detected on…
pub fn q_match_exhaustiveness() -> Stage {
    Stage::Thir
}

/// "borrow of moved value" (E0382) is detected by the borrow checker, which runs on…
pub fn q_borrow_checking() -> Stage {
    // MIR is a control-flow graph with explicit moves, drops and basic blocks —
    // exactly what flow-sensitive analysis ("is `s` still initialized HERE?") needs.
    Stage::Mir
}

/// In a debug build, the `assert(!overflow)` check for `a + b` first appears explicitly in…
pub fn q_overflow_check_inserted() -> Stage {
    // Visible in `--emit=mir` as `AddWithOverflow` + `assert(...)`.
    Stage::Mir
}

/// Turning `(1..=n).sum()` into a closed-form formula with no loop happens in…
pub fn q_loop_to_closed_form() -> Stage {
    Stage::LlvmIr
}

/// Register allocation and instruction selection happen when producing…
pub fn q_register_allocation() -> Stage {
    Stage::MachineCode
}

/// "undefined symbol" errors appear during…
pub fn q_undefined_symbol() -> Stage {
    Stage::Linking
}

/// Which edition does this workspace use?
pub fn edition() -> u16 {
    2024
}

/// The stable flag to ask rustc for assembly output: `--emit=???`
pub fn emit_flag_for_assembly() -> &'static str {
    "asm"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_end() {
        assert_eq!(q_macro_expansion(), Stage::Ast);
        assert_eq!(q_type_checking(), Stage::Hir);
        assert_eq!(q_match_exhaustiveness(), Stage::Thir);
    }

    #[test]
    fn middle() {
        assert_eq!(q_borrow_checking(), Stage::Mir);
        assert_eq!(q_overflow_check_inserted(), Stage::Mir);
    }

    #[test]
    fn back_end() {
        assert_eq!(q_loop_to_closed_form(), Stage::LlvmIr);
        assert_eq!(q_register_allocation(), Stage::MachineCode);
        assert_eq!(q_undefined_symbol(), Stage::Linking);
    }

    #[test]
    fn workflow_facts() {
        assert_eq!(edition(), 2024);
        assert_eq!(emit_flag_for_assembly(), "asm");
    }
}
