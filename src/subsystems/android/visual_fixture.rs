//! The signed SDK fixtures, for instrument-only behaviour: the Counter text
//! audit, the Input panel and the TextClassifier omission. Their identity,
//! digest, signer and zygote tag are rows of the admission registry
//! (`admission::AdmittedApp`), like any admitted app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VisualFixture {
    Hello,
    Counter,
    Input,
    Layout,
    /// Host isolation controls from guest native code (AET-149).
    Isolation,
    /// The MediaPlayer contract and the Binder JNI helpers (AET-153).
    Media,
}

impl VisualFixture {
    pub const ALL: [Self; 6] = [
        Self::Hello,
        Self::Counter,
        Self::Input,
        Self::Layout,
        Self::Isolation,
        Self::Media,
    ];

    pub fn package(self) -> &'static str {
        match self {
            Self::Hello => "dev.aether.probes.hello",
            Self::Counter => "dev.aether.probes.counter",
            Self::Input => "dev.aether.probes.input",
            Self::Layout => "dev.aether.probes.layout",
            Self::Isolation => "dev.aether.probes.isolation",
            Self::Media => "dev.aether.probes.media",
        }
    }

    pub fn stem(self) -> &'static str {
        self.package().strip_prefix("dev.aether.probes.").unwrap()
    }
}
