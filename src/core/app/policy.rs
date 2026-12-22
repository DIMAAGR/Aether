//! Who may install, run or debug an app, and where (AET-083). A decision is a
//! value: the caller states the facts, and nothing here starts, writes or
//! remembers anything. A permission is not isolation. The host limits of the
//! workers are the same in every mode (ADR 010).
use crate::platforms::private_files as files;
use crate::shared::codecs::json::Json;
use std::{fmt, fs::File, io};

pub const FILE: &str = "policy.json";
const LIMIT: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The person who uses the Mac opens what they installed.
    Consumer,
    /// The person tries a build outside the installation.
    Developer,
    /// A script does the same, under a declaration written beforehand.
    Automation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A fixture of Aether or an exact APK reviewed by the maintainer.
    Registered,
    /// Authenticated in this session, within the static profile (ADR 094).
    External,
    /// Outside the profile that may enter a worker.
    Unadmitted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signature {
    Verified,
    /// A valid JAR signature alone. It names no Android signer.
    Legacy,
    Invalid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Install,
    Run,
    /// `authorized`: the key of the tool was granted to this environment.
    Debug {
        authorized: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Container,
    Named,
    Disposable,
}

#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub mode: Mode,
    pub origin: Origin,
    pub signature: Signature,
    pub debuggable: bool,
    pub operation: Operation,
    pub place: Place,
    /// Automation only: the declaration covers this app and environment.
    pub declared: bool,
}

/// Why it was refused, and what makes it possible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Denial {
    pub reason: &'static str,
    pub remedy: &'static str,
}

impl fmt::Display for Denial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}. {}", self.reason, self.remedy)
    }
}

impl From<Denial> for io::Error {
    fn from(denial: Denial) -> Self {
        Self::new(io::ErrorKind::PermissionDenied, denial.to_string())
    }
}

/// The first rule that refuses answers. The rules about the APK come first:
/// no mode and no declaration changes them.
pub fn decide(request: &Request) -> Result<(), Denial> {
    let deny = |reason, remedy| Err(Denial { reason, remedy });
    let executes = request.operation != Operation::Install;
    if request.signature == Signature::Invalid {
        return deny(
            "a assinatura do APK não confere",
            "Obtenha o arquivo de novo na origem",
        );
    }
    if executes && request.signature == Signature::Legacy {
        return deny(
            "o APK só tem assinatura v1, que não identifica o signatário",
            "Use um APK assinado com v2 ou v3",
        );
    }
    if executes && request.origin == Origin::Unadmitted {
        return deny(
            "o APK está fora do perfil de execução",
            "Veja as incompatibilidades com aether install --preflight <apk>",
        );
    }
    if request.place == Place::Container {
        if request.debuggable {
            return deny(
                "um build de debug não entra na instalação de uso final",
                "Instale o build de release, ou abra este com aether run <apk> --env <nome>",
            );
        }
        match request.mode {
            Mode::Consumer => (),
            Mode::Developer => {
                return deny(
                    "o modo Developer não usa a instalação de uso final",
                    "Use --env <nome> ou --ephemeral",
                );
            }
            Mode::Automation => {
                return deny(
                    "a automação só usa ambientes descartáveis ou nomeados",
                    "Use --env <nome> ou --ephemeral",
                );
            }
        }
    } else if request.mode == Mode::Consumer {
        return deny(
            "o modo Consumer só abre aplicativos instalados",
            "Instale o APK com aether install <apk>",
        );
    }
    if request.mode == Mode::Automation && !request.declared {
        return deny(
            "a automação não foi autorizada para este aplicativo neste ambiente",
            "Declare o ambiente e o signatário em automation, no policy.json do Aether",
        );
    }
    if let Operation::Debug { authorized } = request.operation {
        if !request.debuggable {
            return deny(
                "o APK não é um build de debug",
                "Gere o APK com android:debuggable",
            );
        }
        if !authorized {
            return deny(
                "a chave desta ferramenta não foi autorizada para o ambiente",
                "Acrescente a chave em tools, no policy.json do Aether",
            );
        }
    }
    Ok(())
}

/// What the person wrote in `policy.json`. Absent, nothing is declared.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Declaration {
    disposable: bool,
    environments: Vec<String>,
    signers: Vec<String>,
    tools: Vec<(String, Vec<String>)>,
}

impl Declaration {
    /// `{"schema":"1.0","automation":{"disposable":true,"environments":["ci"],
    /// "signers":["<sha256>"]},"tools":{"dev":["<sha256>"]}}`. Every other
    /// name is an error, so a typing mistake never widens or hides a grant.
    fn parse(bytes: &[u8]) -> Option<Self> {
        let Json::Object(fields) = Json::parse(bytes)? else {
            return None;
        };
        let mut found = Self::default();
        let mut schema = false;
        for (name, value) in fields {
            match (name.as_str(), value) {
                ("schema", value) => schema = value.text() == Some("1.0"),
                ("automation", Json::Object(fields)) => {
                    for (name, value) in fields {
                        match (name.as_str(), value) {
                            ("disposable", Json::Bool(value)) => found.disposable = value,
                            ("environments", value) => found.environments = texts(value)?,
                            ("signers", value) => found.signers = digests(value)?,
                            _ => return None,
                        }
                    }
                }
                ("tools", Json::Object(fields)) => {
                    for (name, value) in fields {
                        found.tools.push((name, digests(value)?));
                    }
                }
                _ => return None,
            }
        }
        schema.then_some(found)
    }

    pub(crate) fn read(directory: &File) -> io::Result<Self> {
        let invalid = |reason| io::Error::new(io::ErrorKind::InvalidData, reason);
        let bytes = match files::read_object(directory, FILE.as_bytes(), LIMIT) {
            Ok((bytes, _)) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(_) => {
                return Err(invalid(
                    "policy.json recusado. Use um arquivo comum, seu, com permissão 600",
                ));
            }
        };
        Self::parse(&bytes).ok_or_else(|| invalid("policy.json inválido. Nada foi autorizado"))
    }

    /// `environment` is None for a disposable one.
    pub(crate) fn automation(&self, environment: Option<&str>, signer: &str) -> bool {
        let place = match environment {
            Some(name) => self.environments.iter().any(|known| known == name),
            None => self.disposable,
        };
        place && self.signers.iter().any(|known| known == signer)
    }

    /// The transport that authenticates a tool asks here (AET-084).
    pub fn tool(&self, environment: &str, key: &str) -> bool {
        self.tools
            .iter()
            .any(|(name, keys)| name == environment && keys.iter().any(|known| known == key))
    }
}

fn texts(value: Json) -> Option<Vec<String>> {
    let Json::Array(items) = value else {
        return None;
    };
    items
        .into_iter()
        .map(|item| match item {
            Json::String(text) => Some(text),
            _ => None,
        })
        .collect()
}

fn digests(value: Json) -> Option<Vec<String>> {
    let digest = |text: &String| {
        text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    };
    texts(value).filter(|found| found.iter().all(digest))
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
