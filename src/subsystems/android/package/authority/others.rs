//! What the authority says of the other installed apps that the caller sees
//! (AET-200). The composition decides which ones those are, and gives each
//! one here before the question that names it is answered.
use super::*;
use crate::shared::algorithms::digest::sha256_hex;

const GET_NAME_FOR_UID: u32 = 21;
const CHECK_SIGNATURES: u32 = 17;
const CHECK_UID_SIGNATURES: u32 = 18;
const HAS_SIGNING_CERTIFICATE: u32 = 169;
const HAS_UID_SIGNING_CERTIFICATE: u32 = 170;
/// Answered by [`PackageAuthority::identity`].
pub(super) const IDENTITY: [u32; 5] = [
    GET_NAME_FOR_UID,
    CHECK_SIGNATURES,
    CHECK_UID_SIGNATURES,
    HAS_SIGNING_CERTIFICATE,
    HAS_UID_SIGNING_CERTIFICATE,
];
/// `PackageManager.SIGNATURE_*`.
const MATCH: i32 = 0;
const NO_MATCH: i32 = -3;
const UNKNOWN_PACKAGE: i32 = -4;
pub(crate) const PLATFORM: &str = "android";

/// Another app that the caller sees, with the UID it has in this session.
pub(crate) struct Other {
    pub(crate) installed: Installed,
    /// As it was when the caller first asked for this app.
    pub(crate) requested: Vec<(String, i32)>,
}

/// Who a question is about, besides the caller.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Subject {
    Name(String),
    Uid(u32),
    Authority(String),
}

/// The package a question names, as the caller sees it.
enum Named<'a> {
    App(&'a Installed),
    Platform,
    Absent,
}

/// What a request names. One that is not well formed names nothing, and is
/// refused by the answer.
fn named(call: &Call<'_>) -> io::Result<Vec<Subject>> {
    use crate::android::intent::Intent;
    let mut request = Reader::with_objects(call.parcel, call.objects);
    request.interface(DESCRIPTOR)?;
    let uid = |request: &mut Reader<'_>| Ok::<_, io::Error>(Subject::Uid(request.i32()? as u32));
    Ok(match call.code {
        GET_ACTIVITY_INFO | GET_RECEIVER_INFO | GET_SERVICE_INFO | GET_PROVIDER_INFO => {
            request.i32()?;
            vec![Subject::Name(request.string()?)]
        }
        CHECK_SIGNATURES => vec![
            Subject::Name(request.string()?),
            Subject::Name(request.string()?),
        ],
        code if NAMED.contains(&code)
            || matches!(
                code,
                GET_PACKAGE_INFO | GET_APPLICATION_INFO | HAS_SIGNING_CERTIFICATE
            ) =>
        {
            vec![Subject::Name(request.string()?)]
        }
        CHECK_UID_SIGNATURES => vec![uid(&mut request)?, uid(&mut request)?],
        GET_PACKAGES_FOR_UID | GET_NAME_FOR_UID | HAS_UID_SIGNING_CERTIFICATE => {
            vec![uid(&mut request)?]
        }
        RESOLVE_CONTENT_PROVIDER => vec![Subject::Authority(request.string()?)],
        RESOLVE_SERVICE | QUERY_INTENT_SERVICES if request.i32()? == 1 => {
            let intent = Intent::read(&mut request)?;
            (intent.component.map(|(package, _)| package))
                .or(intent.package)
                .map(Subject::Name)
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    })
}

impl PackageAuthority {
    /// The apps to look for before `call` is answered.
    pub(crate) fn unknown(&self, call: &Call<'_>) -> Vec<Subject> {
        let mut subjects = named(call).unwrap_or_default();
        let known = |package: &Installed, subject: &Subject| match subject {
            Subject::Name(name) => package.manifest.package == *name,
            Subject::Uid(uid) => package.state.app_id as u32 == *uid,
            Subject::Authority(authority) => {
                app_info::provider_class(&package.manifest, authority).is_ok_and(|c| c.is_some())
            }
        };
        subjects.retain(|subject| {
            !matches!(subject, Subject::Name(name) if name != PLATFORM
                && SYSTEM_PACKAGE_NAMES.contains(&name.as_str()))
                && !self.everyone().any(|package| known(package, subject))
        });
        subjects
    }

    pub(crate) fn admit(&mut self, other: Other) {
        self.others.push(other);
    }

    fn everyone(&self) -> impl Iterator<Item = &Installed> {
        (self.packages.iter()).chain(self.others.iter().map(|other| &other.installed))
    }

    pub(super) fn other(&self, uid: u32, name: &str) -> Option<&Other> {
        (self.others.iter())
            .find(|other| other.installed.manifest.package == name)
            .filter(|_| self.packages.iter().any(|p| p.state.app_id as u32 == uid))
    }

    /// The caller's own package, or another one that it sees.
    pub(super) fn seen(&self, uid: u32, name: &str) -> Result<&Installed, Refusal> {
        match self.other(uid, name) {
            Some(other) => Ok(&other.installed),
            None => self.own(uid, name),
        }
    }

    fn named_app(&self, uid: u32, name: &str) -> Result<Named<'_>, Refusal> {
        if self.absent(uid, name) {
            return Ok(Named::Absent);
        }
        if name == PLATFORM {
            return Ok(Named::Platform);
        }
        self.seen(uid, name).map(Named::App)
    }

    /// An app that this session does not know may be one of the system.
    fn app_of(&self, caller: u32, uid: u32) -> Result<Named<'_>, Refusal> {
        const SYSTEM_UID: u32 = 1000;
        if uid == SYSTEM_UID {
            return Ok(Named::Platform);
        }
        (self.everyone())
            .find(|package| package.state.app_id as u32 == uid)
            .filter(|_| caller >= FIRST_APPLICATION_UID)
            .map(Named::App)
            .ok_or_else(|| unanswered(format!("uid {uid}")))
    }

    /// Whose certificate a package or a UID has.
    pub(super) fn identity(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let certificate = |package: &Installed| {
            (package.signing.as_ref())
                .map(|signing| signing.certificate.clone())
                .ok_or_else(|| unanswered("an unread signature"))
        };
        let (one, two) = match call.code {
            GET_NAME_FOR_UID => {
                let uid = request.i32().map_err(malformed)? as u32;
                finish(request)?;
                let Named::App(package) = self.app_of(call.uid, uid)? else {
                    return Err(unanswered(format!("the name of uid {uid}")));
                };
                reply.string(&package.manifest.package);
                return Ok(());
            }
            HAS_SIGNING_CERTIFICATE | HAS_UID_SIGNING_CERTIFICATE => {
                let package = if call.code == HAS_SIGNING_CERTIFICATE {
                    let name = request.string().map_err(malformed)?;
                    self.named_app(call.uid, &name)?
                } else {
                    let uid = request.i32().map_err(malformed)? as u32;
                    self.app_of(call.uid, uid)?
                };
                let length = usize::try_from(request.i32().map_err(malformed)?)
                    .map_err(|_| Refusal::Exception(EX_NULL_POINTER, "certificate".into()))?;
                let wanted = request.take(length).map_err(malformed)?;
                let kind = request.i32().map_err(malformed)?;
                finish(request)?;
                let has = match package {
                    Named::Absent => false,
                    Named::Platform => return Err(unanswered("the platform certificate")),
                    Named::App(package) => {
                        let own = certificate(package)?;
                        match kind {
                            0 => own == wanted,
                            1 => {
                                let real_hex = sha256_hex(&own);
                                let wanted_hex = hex(wanted);
                                real_hex == wanted_hex
                                    || (self.microg_compat_enabled
                                        && super::super::microg::may_report_google_signature(
                                            true,
                                            &package.manifest.package,
                                            &real_hex,
                                        )
                                        && wanted_hex
                                            == super::super::microg::GOOGLE_SIGNER_SHA256)
                            }
                            _ => false,
                        }
                    }
                };
                reply.i32(i32::from(has));
                return Ok(());
            }
            CHECK_SIGNATURES => {
                let one = request.string().map_err(malformed)?;
                let two = request.string().map_err(malformed)?;
                if request.i32().map_err(malformed)? != 0 {
                    return Err(unanswered("another user"));
                }
                (
                    self.named_app(call.uid, &one)?,
                    self.named_app(call.uid, &two)?,
                )
            }
            _ => {
                let one = request.i32().map_err(malformed)? as u32;
                let two = request.i32().map_err(malformed)? as u32;
                (self.app_of(call.uid, one)?, self.app_of(call.uid, two)?)
            }
        };
        finish(request)?;
        reply.i32(match (one, two) {
            (Named::Absent, _) | (_, Named::Absent) => UNKNOWN_PACKAGE,
            (Named::Platform, Named::Platform) => MATCH,
            // Admission takes no app that has the key of the platform.
            (Named::Platform, _) | (_, Named::Platform) => NO_MATCH,
            (Named::App(one), Named::App(two)) => {
                if certificate(one)? == certificate(two)? {
                    MATCH
                } else {
                    NO_MATCH
                }
            }
        });
        Ok(())
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: u32 = 10_009;
    const OTHER: u32 = 10_100;
    const NAME: &str = "dev.other";

    fn signed(certificate: &[u8]) -> Option<parcel_info::SigningInfo> {
        Some(parcel_info::SigningInfo {
            scheme: 3,
            certificate: certificate.to_vec(),
        })
    }

    /// The captured app, and a copy of it with another name, key and UID.
    fn authority() -> PackageAuthority {
        let mut authority = captured_packages();
        authority.single_app_image = true;
        authority.packages[0].signing = signed(b"own");
        let mut installed = captured_packages().packages.remove(0);
        installed.manifest.package = NAME.into();
        installed.state.app_id = OTHER as i32;
        installed.signing = signed(b"other");
        authority.admit(Other {
            installed,
            requested: vec![("dev.other.USE".into(), 3)],
        });
        authority
    }

    fn ask(authority: &mut PackageAuthority, code: u32, body: impl Fn(&mut Writer)) -> Vec<u8> {
        let mut w = Writer::default();
        w.interface(DESCRIPTOR);
        body(&mut w);
        let call = Call {
            node: NODE,
            pid: 2,
            security_context: b"",
            code,
            uid: OWN,
            parcel: &w.bytes,
            objects: &[],
        };
        authority.answer(&call).bytes.clone()
    }

    fn word(reply: &[u8]) -> (i32, i32) {
        let word = |at: usize| i32::from_le_bytes(reply[at..at + 4].try_into().unwrap());
        (word(0), word(4))
    }

    #[test]
    fn microg_compat_never_spoofs_unverified_packages_or_check_signatures() {
        use super::super::super::microg;
        let mut authority = authority();
        authority.microg_compat_enabled = true;
        let google_digest: Vec<u8> = (microg::GOOGLE_SIGNER_SHA256.as_bytes().chunks(2))
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        let has_google = |auth: &mut PackageAuthority, name: &str| {
            word(&ask(auth, HAS_SIGNING_CERTIFICATE, |w| {
                w.string(name).i32(google_digest.len() as i32);
                w.bytes.extend_from_slice(&google_digest);
                w.bytes.resize(w.bytes.len().next_multiple_of(4), 0);
                w.i32(1);
            }))
        };
        assert_eq!(has_google(&mut authority, NAME), (0, 0));

        // Even a package claiming com.google.android.gms with a non-microG cert is refused.
        let mut fake_gms = captured_packages().packages.remove(0);
        fake_gms.manifest.package = microg::GMS_PACKAGE.into();
        fake_gms.state.app_id = OTHER as i32 + 1;
        fake_gms.signing = signed(b"not-official-microg");
        authority.admit(Other {
            installed: fake_gms,
            requested: Vec::new(),
        });
        assert_eq!(has_google(&mut authority, microg::GMS_PACKAGE), (0, 0));
        // CHECK_SIGNATURES always compares real certificates.
        let sig = word(&ask(&mut authority, CHECK_SIGNATURES, |w| {
            w.string(NAME).string(microg::GMS_PACKAGE).i32(0);
        }));
        assert_eq!(sig, (0, NO_MATCH));
    }

    #[test]
    fn an_app_that_is_seen_has_its_own_uid_and_certificate() {
        let mut authority = authority();
        let own = authority.packages[0].manifest.package.clone();
        let uid = ask(&mut authority, GET_PACKAGE_UID, |w| {
            w.string(NAME).i64(0).i32(0);
        });
        assert_eq!(word(&uid), (0, OTHER as i32));
        let mut signatures = |one: &str, two: &str| {
            word(&ask(&mut authority, CHECK_SIGNATURES, |w| {
                w.string(one).string(two).i32(0);
            }))
        };
        assert_eq!(signatures(&own, NAME), (0, NO_MATCH));
        assert_eq!(signatures(NAME, NAME), (0, MATCH));
        assert_eq!(signatures(NAME, "dev.hidden"), (0, UNKNOWN_PACKAGE));
        assert_eq!(signatures(&own, PLATFORM), (0, NO_MATCH));
        let mut has = |name: &str, certificate: &[u8], kind: i32| {
            word(&ask(&mut authority, HAS_SIGNING_CERTIFICATE, |w| {
                w.string(name).i32(certificate.len() as i32);
                w.bytes.extend_from_slice(certificate);
                w.bytes.resize(w.bytes.len().next_multiple_of(4), 0);
                w.i32(kind);
            }))
        };
        let digest: Vec<u8> = (sha256_hex(b"other").as_bytes().chunks(2))
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        assert_eq!(has(NAME, b"other", 0), (0, 1));
        assert_eq!(has(NAME, &digest, 1), (0, 1));
        assert_eq!(has(NAME, b"own", 0), (0, 0));
        assert_eq!(has("dev.hidden", b"other", 0), (0, 0));
        // Neither the app nor a component of an absent package is found.
        let hidden = ask(&mut authority, GET_APPLICATION_INFO, |w| {
            w.string("dev.hidden").i64(0).i32(0);
        });
        assert_eq!(word(&hidden), (0, 0));
        for code in [GET_ACTIVITY_INFO, GET_SERVICE_INFO, GET_PROVIDER_INFO] {
            let hidden = ask(&mut authority, code, |w| {
                w.i32(1).string("dev.hidden").string("dev.hidden.Main");
                w.i64(0).i32(0);
            });
            assert_eq!(word(&hidden), (0, 0));
        }
        let info = ask(&mut authority, GET_PACKAGE_INFO, |w| {
            // GET_SIGNING_CERTIFICATES and GET_PERMISSIONS.
            w.string(NAME).i64(0x0800_1000).i32(0);
        });
        assert_eq!(word(&info), (0, 1));
        assert!(info.windows(5).any(|part| part == b"other"));
    }

    #[test]
    fn only_a_stranger_is_looked_for_and_nobody_changes_another_app() {
        let mut authority = authority();
        let own = authority.packages[0].manifest.package.clone();
        let wanted = |authority: &PackageAuthority, name: &str| {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).string(name).i64(0).i32(0);
            authority.unknown(&Call {
                node: NODE,
                pid: 2,
                security_context: b"",
                code: GET_PACKAGE_INFO,
                uid: OWN,
                parcel: &w.bytes,
                objects: &[],
            })
        };
        for known in [NAME, own.as_str()] {
            assert_eq!(wanted(&authority, known), []);
        }
        // The platform is described only for who asks, as any other package.
        assert_eq!(
            wanted(&authority, PLATFORM),
            [Subject::Name(PLATFORM.into())]
        );
        assert_eq!(
            wanted(&authority, "dev.hidden"),
            [Subject::Name("dev.hidden".into())]
        );
        let set = ask(&mut authority, SET_COMPONENT_ENABLED_SETTING, |w| {
            w.i32(1).string(NAME).string("dev.other.Main").i32(2);
            w.i32(DONT_KILL_APP).i32(0).string(NAME);
        });
        assert_eq!(word(&set).0, EX_SECURITY);
        let install = ask(&mut authority, CAN_REQUEST_PACKAGE_INSTALLS, |w| {
            w.string(NAME).i32(0);
        });
        assert_eq!(word(&install).0, EX_SECURITY);
    }
}
