//! Exceções e tipos serializados por android.os.Parcel.

pub(crate) const EX_SECURITY: i32 = -1;
pub(crate) const EX_BAD_PARCELABLE: i32 = -2;
pub(crate) const EX_ILLEGAL_ARGUMENT: i32 = -3;
pub(crate) const EX_NULL_POINTER: i32 = -4;
pub(crate) const EX_ILLEGAL_STATE: i32 = -5;
pub(crate) const EX_UNSUPPORTED_OPERATION: i32 = -7;
pub(crate) const EX_SERVICE_SPECIFIC: i32 = -8;
pub(crate) const EX_PARCELABLE: i32 = -9;

pub(crate) const VAL_STRING: i32 = 0;
pub(crate) const VAL_INTEGER: i32 = 1;
pub(crate) const VAL_NULL: i32 = -1;
pub(crate) const VAL_MAP: i32 = 2;
pub(crate) const VAL_BUNDLE: i32 = 3;
pub(crate) const VAL_PARCELABLE: i32 = 4;
pub(crate) const VAL_LONG: i32 = 6;
pub(crate) const VAL_FLOAT: i32 = 7;
pub(crate) const VAL_BOOLEAN: i32 = 9;
pub(crate) const VAL_CHARSEQUENCE: i32 = 10;
pub(crate) const VAL_LIST: i32 = 11;
pub(crate) const VAL_SPARSEARRAY: i32 = 12;
pub(crate) const VAL_BYTEARRAY: i32 = 13;
pub(crate) const VAL_STRINGARRAY: i32 = 14;
pub(crate) const VAL_IBINDER: i32 = 15;
pub(crate) const VAL_PARCELABLEARRAY: i32 = 16;
pub(crate) const VAL_OBJECTARRAY: i32 = 17;
pub(crate) const VAL_INTARRAY: i32 = 18;
pub(crate) const VAL_SERIALIZABLE: i32 = 21;

pub(crate) const INTENT_CLASS: &str = "android.content.Intent";
pub(crate) const ACCOUNT_CLASS: &str = "android.accounts.Account";

pub(crate) const BITMAP_CLASS: &str = "android.graphics.Bitmap";

/// Shared fields of AudioAttributes.writeToParcel in audio and channel requests.
pub(crate) const AUDIO_ATTRIBUTES_FLATTEN_TAGS: i32 = 1;
pub(crate) const AUDIO_ATTRIBUTES_NULL_BUNDLE: i32 = -1977;
