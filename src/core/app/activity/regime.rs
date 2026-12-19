//! AET-169 B4: the execution regime of a hosted session. The composition
//! chooses it once; subsystems and authorities never see it. A regime that
//! this build cannot compose is refused, never replaced by another one.
use std::io;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Regime {
    /// The original SystemServer answers every name it publishes today.
    #[default]
    SystemServer,
    /// SystemServer plus responsibilities transferred to Aether authorities.
    Hybrid,
    /// Aether authorities only, without the original SystemServer.
    QuickCore,
}

impl Regime {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "systemserver" => Some(Self::SystemServer),
            "hybrid" => Some(Self::Hybrid),
            "quickcore" => Some(Self::QuickCore),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::SystemServer => "systemserver",
            Self::Hybrid => "hybrid",
            Self::QuickCore => "quickcore",
        }
    }

    /// Hybrid and QuickCore are composed by AET-169 groups G11 and G12.
    pub(super) fn composable(self) -> io::Result<()> {
        match self {
            Self::SystemServer => Ok(()),
            other => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "regime {} ainda não é composto por este build (AET-169 G11/G12)",
                    other.name()
                ),
            )),
        }
    }

    /// The session manifest: who answers by default, what was transferred,
    /// eliminated or is unavailable. Entries name rows of the AET-169 B2
    /// matrix, so performance results separate less work from missing work.
    pub(super) fn manifest(self) -> String {
        let (owner, transferred, eliminated, unavailable): (_, &[&str], &[&str], &[&str]) =
            match self {
                Self::SystemServer => ("system_server", &[], &[], &[]),
                Self::Hybrid | Self::QuickCore => ("-", &[], &[], &[]),
            };
        let list = |items: &[&str]| {
            items
                .iter()
                .map(|item| format!("\"{item}\""))
                .collect::<Vec<_>>()
                .join(",")
        };
        format!(
            "{{\"regime\":\"{}\",\"default_owner\":\"{owner}\",\"transferred\":[{}],\"eliminated\":[{}],\"unavailable\":[{}],\"matrix\":\"tasks/evidencias/169/matriz-b2.tsv\"}}\n",
            self.name(),
            list(transferred),
            list(eliminated),
            list(unavailable)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_only_the_reference_is_composable() {
        for regime in [Regime::SystemServer, Regime::Hybrid, Regime::QuickCore] {
            assert_eq!(Regime::parse(regime.name()), Some(regime));
        }
        assert_eq!(Regime::parse("SystemServer"), None);
        assert_eq!(Regime::default(), Regime::SystemServer);
        assert!(Regime::SystemServer.composable().is_ok());
        for regime in [Regime::Hybrid, Regime::QuickCore] {
            let error = regime.composable().unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        }
    }

    #[test]
    fn reference_manifest_names_its_owner() {
        let manifest = Regime::SystemServer.manifest();
        assert!(
            manifest
                .starts_with("{\"regime\":\"systemserver\",\"default_owner\":\"system_server\"")
        );
        assert!(manifest.contains("\"transferred\":[]"));
    }
}
