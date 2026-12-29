//! A regime selects the owner of Android services. Its name and choice
//! of SystemServer are independent of launch, configuration and UI.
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

    /// The managed adapter is itself a SystemServer launcher. Never enter it
    /// for a QuickCore opening, including a disposable APK's provisioning.
    pub(in crate::core) fn uses_system_server(self) -> bool {
        matches!(self, Self::SystemServer | Self::Hybrid)
    }
}
