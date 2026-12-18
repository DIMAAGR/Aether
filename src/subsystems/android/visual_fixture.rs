//! Signed SDK fixtures only. App ID 10009 alone cannot distinguish these
//! private environments. The digest, package and zygote tag must agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualFixture {
    Hello,
    Counter,
    Input,
    Layout,
    /// Host isolation controls from guest native code (AET-149).
    Isolation,
}

impl VisualFixture {
    pub const ALL: [Self; 5] = [
        Self::Hello,
        Self::Counter,
        Self::Input,
        Self::Layout,
        Self::Isolation,
    ];

    pub fn package(self) -> &'static str {
        match self {
            Self::Hello => "dev.aether.probes.hello",
            Self::Counter => "dev.aether.probes.counter",
            Self::Input => "dev.aether.probes.input",
            Self::Layout => "dev.aether.probes.layout",
            Self::Isolation => "dev.aether.probes.isolation",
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

    /// Zygote's storage tag: 2 plus the fixture's row in signed.lock. The
    /// adapter derives the same value from the same file, never from names.
    pub(crate) fn tag(self) -> u64 {
        include_str!("../../../tests/fixtures/visual-probes/signed.lock")
            .lines()
            .position(|line| line.ends_with(&format!("  {}.apk", self.stem())))
            .map(|row| 2 + row as u64)
            .expect("signed visual fixture row")
    }
}

#[test]
fn signed_profiles_are_distinct() {
    for fixture in VisualFixture::ALL {
        assert_eq!(VisualFixture::from_digest(fixture.digest()), Some(fixture));
        assert_eq!(fixture.digest().len(), 64);
    }
    assert!(VisualFixture::from_digest("").is_none());
    let tags: Vec<_> = VisualFixture::ALL
        .into_iter()
        .map(VisualFixture::tag)
        .collect();
    assert_eq!(tags, [2, 3, 4, 5, 6]);
}
