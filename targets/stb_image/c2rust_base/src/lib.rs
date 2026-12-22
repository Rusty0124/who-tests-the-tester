//! Baseline only: raw `c2rust transpile` output of stb_image.h (default configuration except -DSTBI_NO_SIMD, because
//! c2rust cannot translate the SSE2 intrinsics). Never part of the core; used for metrics, speed and as a second subject.
#![allow(dead_code, mutable_transmutes, non_camel_case_types, non_snake_case, non_upper_case_globals, unused_assignments, unused_mut, unused_variables, unsafe_op_in_unsafe_fn, static_mut_refs, clippy::all)]
#![feature(extern_types, thread_local)]
pub mod stbi;
