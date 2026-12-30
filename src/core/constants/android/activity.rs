pub(crate) const NEW_TASK: i32 = 0x1000_0000;
pub(crate) const SINGLE_TOP: i32 = 0x2000_0000;
pub(crate) const CLEAR_TASK: i32 = 0x8000;
pub(crate) const CLEAR_TOP: i32 = 0x0400_0000;
pub(crate) const NO_USER_ACTION: i32 = 0x0004_0000;
pub(crate) const PROCESS_STATE_TOP: i32 = 2;
pub(crate) const RESULT_OK: i32 = -1;
pub(crate) const BIND_AUTO_CREATE: i64 = 1;

/// NEW_DOCUMENT ocupa o mesmo bit que CLEAR_WHEN_TASK_RESET.
pub(crate) const NEW_DOCUMENT: i32 = 0x0008_0000;
pub(crate) const NO_ANIMATION: i32 = 0x0001_0000;
pub(crate) const RESET_TASK_IF_NEEDED: i32 = 0x0020_0000;
pub(crate) const EXCLUDE_FROM_RECENTS: i32 = 0x0080_0000;
pub(crate) const REORDER_TO_FRONT: i32 = 0x0002_0000;
pub(crate) const MULTIPLE_TASK: i32 = 0x0800_0000;
