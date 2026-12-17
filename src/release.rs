//! Formatting shared by both independently compiled terminal clients.
pub(crate) fn valid(value: &str) -> bool {
    let Some((version, build)) = value.split_once('+') else {
        return false;
    };
    let number = |part: &str| part.parse::<u64>().is_ok_and(|n| n.to_string() == part);
    version.split('.').count() == 3
        && version.split('.').all(number)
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
