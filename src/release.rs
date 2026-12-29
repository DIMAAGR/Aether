//! Formatting shared by both independently compiled terminal clients.
pub(crate) fn valid(value: &str) -> bool {
    let Some((version, build)) = value.split_once('+') else {
        return false;
    };
    // Both clients require canonical decimal fields. Parsing alone allows
    // a leading plus and redundant zeroes, which change the displayed ID.
    let number = |part: &str| {
        part == "0" || (!part.starts_with(['+', '0']) && part.parse::<u64>().is_ok())
    };
    let mut fields = version.split('.');
    (0..3).all(|_| fields.next().is_some_and(number))
        && fields.next().is_none()
        && build != "0"
        && number(build)
}

pub(crate) fn label(value: &str) -> String {
    assert!(valid(value), "invalid Aether release identifier");
    let (version, build) = value.split_once('+').unwrap();
    format!("{version} (build {build})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_identity() {
        assert!(valid(env!("CARGO_PKG_VERSION")));
        assert_eq!(label("1.12.0+42"), "1.12.0 (build 42)");
        for bad in [
            "1.0.0",
            "1.2+3",
            "0.6.0+0",
            "1.0.0+01",
            "1.2.3+4\n",
            "1.0.0+1+2",
        ] {
            assert!(!valid(bad));
        }
    }
}
