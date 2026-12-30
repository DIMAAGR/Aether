//! Transações de IContentProvider e exceções de DatabaseUtils (Android 15 r1).

pub(crate) const QUERY: u32 = 1;
pub(crate) const GET_TYPE: u32 = 2;
pub(crate) const DELETE: u32 = 4;
pub(crate) const UPDATE: u32 = 10;
pub(crate) const OPEN_FILE: u32 = 14;
pub(crate) const OPEN_ASSET_FILE: u32 = 15;
pub(crate) const CALL: u32 = 21;
pub(crate) const GET_STREAM_TYPES: u32 = 22;
pub(crate) const OPEN_TYPED_ASSET_FILE: u32 = 23;
pub(crate) const CREATE_CANCELLATION_SIGNAL: u32 = 24;
pub(crate) const CANONICALIZE: u32 = 25;
pub(crate) const UNCANONICALIZE: u32 = 26;
pub(crate) const CHECK_URI_PERMISSION: u32 = 28;
pub(crate) const GET_TYPE_ASYNC: u32 = 29;

pub(crate) const DB_FILE_NOT_FOUND: i32 = 1;
pub(crate) const DB_ILLEGAL_ARGUMENT: i32 = 2;
pub(crate) const DB_UNSUPPORTED_OPERATION: i32 = 3;
pub(crate) const DB_SQLITE: i32 = 9;
