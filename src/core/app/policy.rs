//! File boundary for policy.json. Only the private reader distinguishes an
//! absent declaration from one the current user may not trust.
pub use crate::core::domain::admission::{
    Denial, Mode, Operation, Origin, Place, Request, Signature, decide,
};
pub use crate::core::services::configuration::Declaration;
use crate::platforms::private_files as files;
use std::{fs::File, io};

pub const FILE: &str = "policy.json";

/// Keep private path details out of the user-facing diagnostic, while
/// allowing local diagnostics to distinguish permission errors from I/O.
#[derive(Debug)]
struct RefusedDeclaration(io::Error);

impl std::fmt::Display for RefusedDeclaration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("policy.json recusado. Use um arquivo comum, seu, com permissão 600")
    }
}

impl std::error::Error for RefusedDeclaration {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

impl From<Denial> for io::Error {
    fn from(denial: Denial) -> Self {
        Self::new(io::ErrorKind::PermissionDenied, denial.to_string())
    }
}

impl Declaration {
    pub(crate) fn read(directory: &File) -> io::Result<Self> {
        let bytes = match files::read_object(directory, FILE.as_bytes(), Self::LIMIT) {
            Ok((bytes, _)) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => {
                return Err(io::Error::new(io::ErrorKind::InvalidData, RefusedDeclaration(e)));
            }
        };
        Self::parse(&bytes).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "policy.json inválido. Nada foi autorizado",
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODES: [Mode; 3] = [Mode::Consumer, Mode::Developer, Mode::Automation];
    const ORIGINS: [Origin; 3] = [Origin::Registered, Origin::External, Origin::Unadmitted];
    const SIGNATURES: [Signature; 3] = [Signature::Verified, Signature::Legacy, Signature::Invalid];
    const OPERATIONS: [Operation; 4] = [
        Operation::Install,
        Operation::Run,
        Operation::Debug { authorized: true },
        Operation::Debug { authorized: false },
    ];
    const PLACES: [Place; 3] = [Place::Container, Place::Named, Place::Disposable];

    /// Every combination of the facts.
    fn all() -> Vec<Request> {
        let mut found = Vec::new();
        for mode in MODES {
            for origin in ORIGINS {
                for signature in SIGNATURES {
                    for operation in OPERATIONS {
                        for place in PLACES {
                            for bits in 0..4 {
                                found.push(Request {
                                    mode,
                                    origin,
                                    signature,
                                    debuggable: bits & 1 != 0,
                                    operation,
                                    place,
                                    declared: bits & 2 != 0,
                                });
                            }
                        }
                    }
                }
            }
        }
        found
    }

    #[test]
    fn the_whole_table_matches_the_contract() {
        let mut allowed = 0;
        for request in all() {
            let Request {
                mode,
                origin,
                signature,
                debuggable,
                operation,
                place,
                declared,
            } = request;
            // Written apart from the implementation, from the text of the task.
            let apk = match operation {
                Operation::Install => signature != Signature::Invalid,
                _ => signature == Signature::Verified && origin != Origin::Unadmitted,
            };
            let somewhere = match mode {
                Mode::Consumer => place == Place::Container && !debuggable,
                Mode::Developer => place != Place::Container,
                Mode::Automation => place != Place::Container && declared,
            };
            let tool = match operation {
                Operation::Debug { authorized } => authorized && debuggable,
                _ => true,
            };
            let expected = apk && somewhere && tool;
            match decide(&request) {
                Ok(()) => assert!(expected, "allowed {request:?}"),
                Err(denial) => {
                    assert!(!expected, "refused {request:?}");
                    assert!(!denial.reason.is_empty() && !denial.remedy.is_empty());
                }
            }
            allowed += usize::from(expected);
        }
        assert_eq!((all().len(), allowed), (1296, 124));
    }

    #[test]
    fn no_declaration_changes_what_a_consumer_may_run() {
        for request in all().into_iter().filter(|r| r.mode == Mode::Consumer) {
            let other = Request {
                declared: !request.declared,
                ..request
            };
            assert_eq!(decide(&request), decide(&other));
            if request.origin == Origin::Unadmitted && request.operation == Operation::Run {
                assert!(decide(&request).is_err());
            }
        }
    }

    #[test]
    fn a_declaration_is_exact() {
        let (one, two) = ("a".repeat(64), "b".repeat(64));
        let text = format!(
            r#"{{"schema":"1.0","automation":{{"environments":["ci"],"signers":["{one}"]}},"tools":{{"dev":["{two}"]}}}}"#
        );
        let found = Declaration::parse(text.as_bytes()).unwrap();
        assert!(found.automation(Some("ci"), &one));
        assert!(!found.automation(Some("ci"), &two));
        assert!(!found.automation(Some("dev"), &one));
        assert!(!found.automation(None, &one));
        assert!(found.tool("dev", &two));
        assert!(!found.tool("ci", &two) && !found.tool("dev", &one));
        assert!(!Declaration::default().automation(None, &one));
        for bad in [
            "",
            "{}",
            r#"{"schema":"2.0"}"#,
            r#"{"schema":"1.0","automatio":{}}"#,
            r#"{"schema":"1.0","automation":{"disposable":"true"}}"#,
            r#"{"schema":"1.0","automation":{"signers":["*"]}}"#,
            r#"{"schema":"1.0","automation":{"environments":"ci"}}"#,
            r#"{"schema":"1.0","tools":{"dev":[""]}}"#,
        ] {
            assert_eq!(Declaration::parse(bad.as_bytes()), None, "{bad}");
        }
    }

    #[test]
    fn a_file_others_can_write_authorizes_nothing() -> io::Result<()> {
        use std::{fs, os::unix::fs::PermissionsExt};
        let path = std::env::temp_dir().join(format!("aet-policy-{}", std::process::id()));
        fs::create_dir(&path)?;
        let directory = File::open(&path)?;
        assert_eq!(Declaration::read(&directory)?, Declaration::default());
        let file = path.join(FILE);
        fs::write(
            &file,
            r#"{"schema":"1.0","automation":{"disposable":true}}"#,
        )?;
        fs::set_permissions(&file, PermissionsExt::from_mode(0o600))?;
        assert!(Declaration::read(&directory)?.disposable);
        fs::set_permissions(&file, PermissionsExt::from_mode(0o620))?;
        assert!(Declaration::read(&directory).is_err());
        fs::remove_file(&file)?;
        std::os::unix::fs::symlink("other", &file)?;
        assert!(Declaration::read(&directory).is_err());
        fs::remove_dir_all(path)
    }
}
