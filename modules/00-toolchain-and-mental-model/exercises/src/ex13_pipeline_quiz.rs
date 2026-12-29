//! # ex13 — The compilation pipeline quiz  (★★)
//!
//! **Goal:** cement the README's "How Rust compiles" section. Answer from memory,
//! then check. Bonus: actually *look* at MIR and assembly
//! (`rustc --edition 2024 --crate-type lib -O --emit=mir,asm file.rs`).
//!
//! **Concepts:** AST → HIR → THIR → MIR → LLVM IR → machine code → linking;
//! which analysis runs where; `--emit`.
//!
//! **Hints:**
//! 1. Macros must be expanded before names can be resolved and code type-checked.
//! 2. The borrow checker needs a control-flow graph with explicit moves.
//! 3. Heavy optimizations (inlining, loop transforms, vectorization) are LLVM's job.
//!
//! **Run:** `cargo test -p m00-exercises ex13`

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
    todo!()
}

/// "expected `i32`, found `()`" (E0308) is produced by type checking, which runs on…
pub fn q_type_checking() -> Stage {
    todo!()
}

/// "non-exhaustive patterns" (E0004) is detected on…
pub fn q_match_exhaustiveness() -> Stage {
    todo!()
}

/// "borrow of moved value" (E0382) is detected by the borrow checker, which runs on…
pub fn q_borrow_checking() -> Stage {
    todo!()
}

/// In a debug build, the `assert(!overflow)` check for `a + b` first appears explicitly in…
pub fn q_overflow_check_inserted() -> Stage {
    todo!()
}

/// Turning `(1..=n).sum()` into a closed-form formula with no loop happens in…
pub fn q_loop_to_closed_form() -> Stage {
    todo!()
}

/// Register allocation and instruction selection happen when producing…
pub fn q_register_allocation() -> Stage {
    todo!()
}

/// "undefined symbol" errors appear during…
pub fn q_undefined_symbol() -> Stage {
    todo!()
}

/// Which edition does this workspace use? (look at the root `Cargo.toml`)
pub fn edition() -> u16 {
    todo!()
}

/// The stable flag to ask rustc for assembly output: `--emit=???`
pub fn emit_flag_for_assembly() -> &'static str {
    todo!()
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
