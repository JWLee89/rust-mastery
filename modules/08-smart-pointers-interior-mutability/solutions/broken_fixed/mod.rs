//! Fixed versions of `modules/08-smart-pointers-interior-mutability/broken/*.rs`.
//!
//! Each file keeps the original's name, shows the fix, and explains WHY the original was rejected.
//! They are compiled as part of `m08-solutions`, so every fix is checked by rustc and clippy.

pub mod b01_recursive_type;
pub mod b02_mutate_through_rc;
pub mod b03_rc_to_thread;
pub mod b04_cell_get_string;
pub mod b05_static_refcell;
pub mod b06_move_out_of_rc;
pub mod b07_ref_escapes_guard;
pub mod b08_destructure_drop_type;
pub mod b09_list_push_moves_head;
pub mod b10_weak_is_not_a_pointer;
pub mod b11_explicit_drop_call;
pub mod b12_box_dyn_clone;
