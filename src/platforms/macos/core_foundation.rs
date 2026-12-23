//! Owned CoreFoundation values.
use std::{
    ffi::{CStr, c_char, c_void},
    io, ptr,
};

const UTF8: u32 = 0x0800_0100; // kCFStringEncodingUTF8
const SINT64: isize = 4; // kCFNumberSInt64Type

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(
        allocator: *const c_void,
        text: *const c_char,
        encoding: u32,
    ) -> *const c_void;
    fn CFArrayCreate(
        allocator: *const c_void,
        values: *const *const c_void,
        count: isize,
        callbacks: *const c_void,
    ) -> *const c_void;
    // An opaque structure here. Only its address is used.
    static kCFTypeArrayCallBacks: c_void;
    fn CFRetain(value: *const c_void) -> *const c_void;
    fn CFRelease(value: *const c_void);
    fn CFGetTypeID(value: *const c_void) -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFNumberGetValue(number: *const c_void, kind: isize, value: *mut c_void) -> u8;
    fn CFBooleanGetTypeID() -> usize;
    fn CFBooleanGetValue(boolean: *const c_void) -> u8;
    #[cfg(feature = "keystore")]
    fn CFPreferencesAppSynchronize(application: *const c_void) -> u8;
    #[cfg(feature = "keystore")]
    fn CFPreferencesCopyAppValue(key: *const c_void, application: *const c_void) -> *const c_void;
    fn CFDictionaryGetTypeID() -> usize;
    fn CFDictionaryGetValue(dictionary: *const c_void, key: *const c_void) -> *const c_void;
}

/// One reference to an immutable value.
struct Owned(*const c_void);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: this owns exactly one reference to a non-null value.
        unsafe { CFRelease(self.0) }
    }
}

pub(crate) struct Text(Owned);

impl Text {
    pub(crate) fn new(text: &CStr) -> io::Result<Self> {
        // SAFETY: CF copies the terminated UTF-8 text using its default allocator.
        let value = unsafe { CFStringCreateWithCString(ptr::null(), text.as_ptr(), UTF8) };
        if value.is_null() {
            Err(io::ErrorKind::OutOfMemory.into())
        } else {
            Ok(Self(Owned(value)))
        }
    }

    pub(crate) fn as_ptr(&self) -> *const c_void {
        self.0.0
    }
}

/// A boolean that the program `application` keeps in its preferences.
#[cfg(feature = "keystore")]
pub(crate) fn preference(key: &CStr, application: &str) -> Option<bool> {
    let key = Text::new(key).ok()?;
    let application = Text::new(&std::ffi::CString::new(application).ok()?).ok()?;
    // SAFETY: both texts are live. The copied value belongs to this function,
    // and is read as a boolean only when it has that type.
    unsafe {
        CFPreferencesAppSynchronize(application.as_ptr());
        let value = CFPreferencesCopyAppValue(key.as_ptr(), application.as_ptr());
        if value.is_null() {
            return None;
        }
        let value = Owned(value);
        (CFGetTypeID(value.0) == CFBooleanGetTypeID()).then(|| CFBooleanGetValue(value.0) != 0)
    }
}

/// An array of one text.
pub(crate) struct List(Owned);

impl List {
    pub(crate) fn of(text: &Text) -> io::Result<Self> {
        let values = [text.as_ptr()];
        // SAFETY: CF copies one live value and retains it by its type.
        let list = unsafe {
            CFArrayCreate(
                ptr::null(),
                values.as_ptr(),
                1,
                ptr::addr_of!(kCFTypeArrayCallBacks),
            )
        };
        if list.is_null() {
            Err(io::ErrorKind::OutOfMemory.into())
        } else {
            Ok(Self(Owned(list)))
        }
    }

    pub(crate) fn as_ptr(&self) -> *const c_void {
        self.0.0
    }
}

pub(crate) struct Dictionary(Owned);

impl Dictionary {
    /// # Safety
    /// `value` is null or a dictionary whose reference the caller gives away.
    pub(crate) unsafe fn from_owned(value: *const c_void) -> Option<Self> {
        (!value.is_null()).then(|| Self(Owned(value)))
    }

    /// The value of `key` when it has the type `kind`. It lives as long as the
    /// dictionary.
    fn get(&self, key: &CStr, kind: usize) -> Option<*const c_void> {
        let key = Text::new(key).ok()?;
        // SAFETY: the dictionary and the key are live, and CF values have a type.
        unsafe {
            let value = CFDictionaryGetValue(self.0.0, key.as_ptr());
            (!value.is_null() && CFGetTypeID(value) == kind).then_some(value)
        }
    }

    pub(crate) fn integer(&self, key: &CStr) -> Option<i32> {
        // SAFETY: the type query takes no arguments.
        let number = self.get(key, unsafe { CFNumberGetTypeID() })?;
        let mut value = 0_i64;
        // SAFETY: the number is live and the output is a writable i64.
        let exact = unsafe { CFNumberGetValue(number, SINT64, (&raw mut value).cast()) };
        (exact != 0).then(|| i32::try_from(value).ok()).flatten()
    }

    pub(crate) fn boolean(&self, key: &CStr) -> Option<bool> {
        // SAFETY: the type query takes no arguments and the boolean is live.
        unsafe { Some(CFBooleanGetValue(self.get(key, CFBooleanGetTypeID())?) != 0) }
    }

    pub(crate) fn dictionary(&self, key: &CStr) -> Option<Self> {
        // SAFETY: the type query takes no arguments. The live value outlives
        // its parent through the reference taken here.
        unsafe {
            let value = self.get(key, CFDictionaryGetTypeID())?;
            Self::from_owned(CFRetain(value))
        }
    }
}
