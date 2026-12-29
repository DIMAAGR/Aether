//! Keep the existing signer comparisons independent of storage and
//! process lifetime.
use super::*;

impl From<ExitStatus> for SignatureStatus {
    fn from(status: ExitStatus) -> Self {
        match status.code() {
            Some(0) => Self::Verified,
            Some(3) => Self::Rejected,
            _ => Self::Unavailable,
        }
    }
}

impl Scheme {
    /// The version that Android keeps of an installed app, which has none of
    /// its own for the block of v3.1.
    pub(crate) fn installed(self) -> Self {
        match self {
            Self::V31 => Self::V3,
            other => other,
        }
    }
}

impl fmt::Display for Scheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::V2 => "v2",
            Self::V3 => "v3",
            Self::V31 => "v3.1",
        })
    }
}

impl<'a> Signers<'a> {
    fn same(self, other: Self) -> bool {
        let sorted = |signers: &[String]| {
            let mut signers = signers.to_vec();
            signers.sort_unstable();
            signers
        };
        !self.current.is_empty() && sorted(self.current) == sorted(other.current)
    }

    /// `hasCertificate`: the current one has every right.
    fn has(self, certificate: &str, flags: u32) -> bool {
        let past = self.lineage.split_last().map_or(&[][..], |(_, past)| past);
        let [current] = self.current else {
            return false;
        };
        current == certificate
            || (past.iter()).any(|(old, may)| old == certificate && may & flags == flags)
    }

    /// `checkCapability`: whether these still give it to who signs `other`.
    pub(crate) fn allow(self, other: Self, flags: u32) -> bool {
        match other.current {
            [signer] => self.has(signer, flags),
            _ => self.same(other),
        }
    }

    /// `verifySignatures`, for an update of what `installed` signed.
    pub(crate) fn may_update(self, installed: Self) -> bool {
        self.allow(installed, INSTALLED_DATA) || installed.allow(self, ROLLBACK)
    }

    /// `hasCommonSignerWithCapability`, as a signature permission asks it of
    /// the app that declares it.
    pub(crate) fn shares(self, other: Self, flags: u32) -> bool {
        let ([current], [_]) = (self.current, other.current) else {
            return self.same(other);
        };
        let theirs = |certificate: &str| other.has(certificate, 0);
        theirs(current) || (self.lineage.iter()).any(|(c, may)| may & flags == flags && theirs(c))
    }

    /// `hasSignatureCapability`, as an authenticator asks it of a caller.
    pub(crate) fn serves(self, client: Self, flags: u32) -> bool {
        self.allow(client, flags) || client.allow(self, 0)
    }
}
