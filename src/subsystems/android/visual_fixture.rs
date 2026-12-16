//! Signed SDK fixtures only. App ID 10009 alone cannot distinguish these
//! private environments. The digest, package and zygote tag must agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualFixture {
    Hello,
    Counter,
    Input,
    Layout,
}

impl VisualFixture {
    pub const ALL: [Self; 4] = [Self::Hello, Self::Counter, Self::Input, Self::Layout];

    pub fn package(self) -> &'static str {
        match self {
            Self::Hello => "dev.aether.probes.hello",
            Self::Counter => "dev.aether.probes.counter",
            Self::Input => "dev.aether.probes.input",
            Self::Layout => "dev.aether.probes.layout",
        }
    }

    pub fn stem(self) -> &'static str {
        self.package().strip_prefix("dev.aether.probes.").unwrap()
    }

    pub fn from_digest(hash: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|variant| variant.digest() == hash)
    }

    pub fn digest(self) -> &'static str {
        include_str!("../../../tests/fixtures/visual-probes/signed.lock")
            .lines()
            .filter_map(|line| line.split_once("  "))
            .find_map(|(digest, file)| {
                (file.strip_suffix(".apk") == Some(self.stem())).then_some(digest)
            })
            .expect("signed visual fixture digest")
    }

    pub(crate) fn tag(self) -> u64 {
        match self {
            Self::Hello => 2,
            Self::Counter => 3,
            Self::Input => 4,
            Self::Layout => 5,
        }
    }
}

#[test]
fn signed_profiles_are_distinct() {
    for fixture in VisualFixture::ALL {
        assert_eq!(VisualFixture::from_digest(fixture.digest()), Some(fixture));
        assert_eq!(fixture.digest().len(), 64);
    }
    assert!(VisualFixture::from_digest("").is_none());
}
