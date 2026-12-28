//! Admission depends only on the supplied facts. Keep the first denial
//! stable across the CLI, named environments and automated openings.
use std::fmt;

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
