//! Fixed versions of `modules/11-unsafe-and-internals/broken/*.rs`.
//!
//! Each file keeps the original's name, shows the fix, and explains WHY the original was
//! rejected. They are compiled as part of `m11-solutions`, so every fix is checked by
//! rustc and clippy.

pub mod b01_deref_raw_without_unsafe;
pub mod b02_extern_block_needs_unsafe;
pub mod b03_no_mangle_is_unsafe;
pub mod b04_unsafe_op_in_unsafe_fn;
pub mod b05_static_mut_ref;
pub mod b06_packed_field_ref;
pub mod b07_generic_transmute;
pub mod b08_raw_pointer_not_send;
pub mod b09_raw_pointer_invariance;
pub mod b10_move_out_of_drop_type;
pub mod b11_union_field_read;
pub mod b12_mutable_static_needs_sync;
