//! The signed SDK fixtures, for instrument-only behaviour: the Counter text
//! audit, the Input panel and the TextClassifier omission. Their identity,
//! digest, signer and zygote tag are rows of the admission registry
//! (`admission::AdmittedApp`), like any admitted app.
use crate::core::constants::android::probe as probe_ids;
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
            Self::Hello => probe_ids::HELLO,
            Self::Counter => probe_ids::COUNTER,
            Self::Input => probe_ids::INPUT,
            Self::Layout => probe_ids::LAYOUT,
            Self::Isolation => probe_ids::ISOLATION,
            Self::Media => probe_ids::MEDIA,
        }
    }

    pub fn stem(self) -> &'static str {
        self.package().strip_prefix("dev.aether.probes.").unwrap()
    }
}
