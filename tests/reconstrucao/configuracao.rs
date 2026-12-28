//! Standalone AET-246 probes. The fixture replaces only the private file
//! transport. It never opens a user's policy or reads display preferences.
#![allow(dead_code, unused_imports)]

#[path = "../../src/core"]
mod core {
    pub mod domain;
    pub mod services;
    #[test]
    fn preferences_reject_corruption_without_changing_grammar() {
        use contracts::graphics::GraphicsEngine::{self, Legacy, Zephyr};
        use services::configuration::{PreferenceError, preference};
        let engine = |input: Option<&[u8]>| preference(input, 16, Legacy, GraphicsEngine::parse);
        assert_eq!(engine(None), Ok(Legacy));
        assert_eq!(engine(Some(b"  ZEPHYR        ")), Ok(Zephyr));
        assert_eq!(
            engine(Some(b"  ZEPHYR         ")),
            Err(PreferenceError::TooLong {
                limit: 16,
                actual: 17
            })
        );
        assert_eq!(engine(Some(b"zephy")), Err(PreferenceError::InvalidValue));
        assert_eq!(engine(Some(b"")), Err(PreferenceError::InvalidValue));
        assert!(matches!(
            engine(Some(&[0xc3])),
            Err(PreferenceError::Encoding(_))
        ));
        let exact = |s: &str| (s == "9:16").then_some(true);
        assert_eq!(
            preference(Some(b"9:16 "), 8, false, exact),
            Err(PreferenceError::InvalidValue)
        );
        assert_eq!(preference(Some(b"9:16"), 8, false, exact), Ok(true));
    }
    pub mod app {
        pub mod policy;
    }
    pub mod contracts {
        pub mod graphics;
    }
}
#[path = "../../src/shared"]
mod shared {
    pub mod codecs {
        pub mod json;
    }
}

mod platforms {
    pub mod private_files {
        use std::{cell::RefCell, fs::File, io};
        thread_local! {
            pub static INPUT: RefCell<io::Result<Vec<u8>>> = RefCell::new(Err(io::ErrorKind::NotFound.into()));
        }

        pub fn read_object(_: &File, key: &[u8], limit: usize) -> io::Result<(Vec<u8>, u64)> {
            assert_eq!(key, b"policy.json");
            assert_eq!(limit, 16384);
            INPUT
                .replace(Err(io::ErrorKind::NotFound.into()))
                .map(|bytes| (bytes, 0))
        }
    }
}

#[test]
fn display_uses_one_decoder() {
    let src = include_str!("../../src/core/app/display.rs");
    assert_eq!(src.matches("std::str::from_utf8").count(), 0);
    assert_eq!(src.matches("configuration::preference(").count(), 1);
    assert_eq!(src.matches("private_files::read_object(").count(), 1);
}

#[test]
fn declaration_is_bounded_even_without_a_filesystem() {
    use core::app::policy::Declaration;
    use platforms::private_files::INPUT;
    use std::{fs::File, io::ErrorKind};
    let dir = File::open(".").unwrap();
    let signer = "3".repeat(64);
    let mut bytes = format!(r#"{{"schema":"1.0","automation":{{"environments":["ci"],"signers":["{signer}"]}},"tools":{{"dev":["{signer}"]}}}}"#).into_bytes();
    bytes.resize(16384, b' ');
    INPUT.set(Ok(bytes.clone()));
    let grant = Declaration::read(&dir).unwrap();
    assert!(grant.automation(Some("ci"), &signer));
    assert!(!grant.automation(Some("CI"), &signer));
    assert!(grant.tool("dev", &signer));
    assert!(!grant.tool("ci", &signer));
    INPUT.set(Err(ErrorKind::NotFound.into()));
    assert_eq!(Declaration::read(&dir).unwrap(), Declaration::default());
    INPUT.set(Err(ErrorKind::PermissionDenied.into()));
    assert_eq!(
        Declaration::read(&dir).unwrap_err().kind(),
        ErrorKind::InvalidData
    );
    for invalid in [
        br#"{"schema":"2.0"}"#.as_slice(),
        br#"{"schema":"1.0","schema":"1.0"}"#,
        b"{",
    ] {
        INPUT.set(Ok(invalid.to_vec()));
        assert_eq!(
            Declaration::read(&dir).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
    }
    // Unlike the real private reader, this injected transport deliberately
    // exceeds the limit. A pure decoder must still reject that input.
    bytes.push(b' ');
    INPUT.set(Ok(bytes));
    assert_eq!(
        Declaration::read(&dir).err().map(|e| e.kind()),
        Some(ErrorKind::InvalidData)
    );
}

#[test]
fn decision_table_has_no_file_dependency() {
    use core::app::policy::*;
    let mut totals = (0, 0);
    for mode in [Mode::Consumer, Mode::Developer, Mode::Automation] {
        for origin in [Origin::Registered, Origin::External, Origin::Unadmitted] {
            for signature in [Signature::Invalid, Signature::Verified, Signature::Legacy] {
                for operation in [
                    Operation::Install,
                    Operation::Run,
                    Operation::Debug { authorized: true },
                    Operation::Debug { authorized: false },
                ] {
                    for place in [Place::Container, Place::Named, Place::Disposable] {
                        for declared in [false, true] {
                            for debuggable in [false, true] {
                                let result = decide(&Request {
                                    mode,
                                    origin,
                                    signature,
                                    operation,
                                    place,
                                    declared,
                                    debuggable,
                                });
                                totals.0 += 1;
                                totals.1 += usize::from(result.is_ok());
                                if signature == Signature::Invalid {
                                    assert_eq!(
                                        result.unwrap_err().reason,
                                        "a assinatura do APK não confere"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(totals, (1296, 124));
    assert!(include_str!("../../src/core/app/policy.rs").contains("domain::admission"));
}

#[test]
fn refused_policy_keeps_the_private_reader_cause() {
    use core::app::policy::Declaration;
    use platforms::private_files::INPUT;
    use std::{error::Error, fs::File, io};
    INPUT.set(Err(io::ErrorKind::PermissionDenied.into()));
    let cause = Declaration::read(&File::open(".").unwrap()).unwrap_err();
    assert_eq!(cause.kind(), io::ErrorKind::InvalidData);
    assert_eq!(
        cause.to_string(),
        "policy.json recusado. Use um arquivo comum, seu, com permissão 600"
    );
    let reader = cause
        .get_ref()
        .and_then(|e| e.source())
        .and_then(|e| e.downcast_ref::<io::Error>());
    assert_eq!(
        reader.map(|e| e.kind()),
        Some(io::ErrorKind::PermissionDenied)
    );
}
