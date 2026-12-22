//! C-ABI shim for the public `cJSON.h` API (default configuration) on top of the safe Rust core.
//!
//! Empty until the first family is translated: it exports no symbol yet, so `abi_check.sh`, the shim differential,
//! interop and the threaded check are reported as NOT RUN by `verify_target.sh` (never as a pass).
//!
//! Every `unsafe` block will carry a `// SAFETY:` comment.

pub use cjson_core as core;
