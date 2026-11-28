#[allow(
    clippy::missing_safety_doc,
    non_upper_case_globals,
    non_camel_case_types,
    unsafe_op_in_unsafe_fn
)]
mod ffi {
    include!(concat!(env!("OUT_DIR"), "/ubus.rs"));
}

pub use ffi::*;
