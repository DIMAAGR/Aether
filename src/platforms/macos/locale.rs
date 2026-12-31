/// Parse the complete input under a private C numeric locale. A successful
/// conversion may yield a nonfinite value. Callers decide which values to admit.
pub(crate) fn parse_c_double(value: &str) -> Option<f64> {
    let input = std::ffi::CString::new(value).ok()?;
    let mut end = std::ptr::null_mut();
    unsafe extern "C" {
        fn strtod_l(
            input: *const libc::c_char,
            end: *mut *mut libc::c_char,
            locale: libc::locale_t,
        ) -> libc::c_double;
    }
    // SAFETY: this call owns the locale until freelocale. The NUL-terminated
    // input stays alive, end is writable, and errno belongs to this thread.
    let (parsed, error) = unsafe {
        let locale = libc::newlocale(libc::LC_NUMERIC_MASK, c"C".as_ptr(), std::ptr::null_mut());
        if locale.is_null() {
            return None;
        }
        *libc::__error() = 0;
        let parsed = strtod_l(input.as_ptr(), &mut end, locale);
        let error = *libc::__error();
        libc::freelocale(locale);
        (parsed, error)
    };
    (error == 0
        && end != input.as_ptr().cast_mut()
        && end == input.as_ptr().wrapping_add(value.len()).cast_mut())
    .then_some(parsed)
}

#[cfg(test)]
mod tests {
    use crate::platforms::locale::parse_c_double;

    #[test]
    fn c_double_requires_full_input_and_preserves_special_values() {
        for input in ["", " ", "\0", "1\0.5", "1 ", "1x", "1,5", "1e9999", "1e-9999"] {
            assert_eq!(parse_c_double(input), None, "{input:?}");
        }
        // A previous range error must not affect a valid conversion.
        assert_eq!(parse_c_double(" +1.5"), Some(1.5));
        assert_eq!(parse_c_double("0x1.8p+1"), Some(3.0));
        assert_eq!(parse_c_double("-0").unwrap().to_bits(), (-0.0f64).to_bits());
        assert!(parse_c_double("NaN").unwrap().is_nan());
        assert_eq!(parse_c_double("inf"), Some(f64::INFINITY));
        assert_eq!(parse_c_double("-Infinity"), Some(f64::NEG_INFINITY));
    }
}
