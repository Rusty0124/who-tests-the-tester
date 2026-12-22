//! The cJSON DOM: `struct cJSON` as an owned tree.
//!
//! The C keeps children in a doubly linked list (`child`, `next`, `prev`); here they are a `Vec` in the same order.
//! `cJSON_Delete` is `Drop`. Strings are byte vectors: the C ones are NUL-terminated `char *`, and a consumer that
//! needs C semantics (the shim, the harness dump) reads them up to the first NUL, as `strlen` does.

/// `cJSON_Invalid`
pub const INVALID: i32 = 0;
/// `cJSON_False`
pub const FALSE: i32 = 1 << 0;
/// `cJSON_True`
pub const TRUE: i32 = 1 << 1;
/// `cJSON_NULL`
pub const NULL: i32 = 1 << 2;
/// `cJSON_Number`
pub const NUMBER: i32 = 1 << 3;
/// `cJSON_String`
pub const STRING: i32 = 1 << 4;
/// `cJSON_Array`
pub const ARRAY: i32 = 1 << 5;
/// `cJSON_Object`
pub const OBJECT: i32 = 1 << 6;
/// `cJSON_Raw`
pub const RAW: i32 = 1 << 7;
/// `cJSON_IsReference`
pub const IS_REFERENCE: i32 = 256;
/// `cJSON_StringIsConst`
pub const STRING_IS_CONST: i32 = 512;

/// `struct cJSON`.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// `type`: one of the type constants, possibly or-ed with `IS_REFERENCE` / `STRING_IS_CONST`
    pub item_type: i32,
    /// `string`: the key when this item is an object member
    pub string: Option<Vec<u8>>,
    /// `valuestring`
    pub valuestring: Option<Vec<u8>>,
    /// `valueint`
    pub valueint: i32,
    /// `valuedouble`
    pub valuedouble: f64,
    /// `child` and its `next` chain
    pub children: Vec<Item>,
}

/// `cJSON_New_Item`: a zeroed item (the C `memset`s the allocation to 0). The C can fail on allocation; Rust aborts
/// on out-of-memory instead, so the `NULL` path does not exist here.
pub fn new_item() -> Item {
    Item {
        item_type: INVALID,
        string: None,
        valuestring: None,
        valueint: 0,
        valuedouble: 0.0,
        children: Vec::new(),
    }
}
