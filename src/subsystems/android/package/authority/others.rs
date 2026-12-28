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
    /// All installed packages visible to the caller (`getInstalledPackages` /
    /// `getInstalledApplications`).
    All,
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
        GET_PROPERTY => {
            request.string()?;
            vec![Subject::Name(request.string()?)]
        }
        RESOLVE_CONTENT_PROVIDER => vec![Subject::Authority(request.string()?)],
        GET_INSTALLED_PACKAGES | GET_INSTALLED_APPLICATIONS => vec![Subject::All],
        RESOLVE_SERVICE | QUERY_INTENT_SERVICES if request.i32()? == 1 => {
            let intent = Intent::read(&mut request)?;
            (intent.component.map(|(package, _)| package))
                .or(intent.package)
                .map(Subject::Name)
                .into_iter()
                .collect()
        }
        QUERY_INTENT_ACTIVITIES if request.i32()? == 1 => {
            let intent = Intent::read_activity(&mut request)?;
            intent.package.map(Subject::Name).into_iter().collect()
        }
        _ => Vec::new(),
    })
}

/// `PackageManager` flags of the lists alone.
pub(super) const MATCH_FACTORY_ONLY: i64 = 0x20_0000;
pub(super) const MATCH_APEX: i64 = 0x4000_0000;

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
            Subject::All => false,
        };
        subjects.retain(|subject| {
            !matches!(subject, Subject::Name(name) if name != PLATFORM
                && SYSTEM_PACKAGE_NAMES.contains(&name.as_str()))
                && !self.everyone().any(|package| known(package, subject))
        });
        subjects
    }

    pub(crate) fn admit(&mut self, other: Other) {
        if let Some(existing) = self
            .others
            .iter_mut()
            .find(|item| item.installed.manifest.package == other.installed.manifest.package)
        {
            *existing = other;
        } else {
            self.others.push(other);
        }
    }

    /// `IPackageManager.getInstalledPackages` (`36`) and
    /// `getInstalledApplications` (`39`), returning a `ParceledListSlice`
    /// restricted to the caller's own package and the installed apps admitted
    /// under Android package visibility (`Neighbors::visible_packages`).
    pub(super) fn installed_list(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let flags = request.i64().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        if user != 0 {
            return Err(unanswered(format!("installed list for user {user}")));
        }
        let flags = own_user_only(call.uid, user, flags, self.store)?;
        let own = (self.packages.iter())
            .find(|p| p.state.app_id as u32 == call.uid)
            .ok_or_else(|| unanswered(format!("installed list for uid {}", call.uid)))?;
        let refused = |error: io::Error| unanswered(error.to_string());
        let now = (self.uptime_millis)().map_err(refused)?;
        if call.code == GET_INSTALLED_APPLICATIONS {
            if flags & !app_info::ANSWERED_FLAGS != 0 {
                return Err(unanswered(format!("installed applications flags {flags:#x}")));
            }
            let mut apps = vec![own.application_info(flags, now).map_err(refused)?];
            for other in &self.others {
                match other.installed.application_info(flags, now) {
                    Ok(app) => apps.push(app),
                    Err(error) => eprintln!(
                        "package-authority: skipped {} in getInstalledApplications: {error}",
                        other.installed.manifest.package
                    ),
                }
            }
            reply.i32(1).i32(apps.len() as i32);
            if !apps.is_empty() {
                reply.string("android.content.pm.ApplicationInfo");
            }
            for app in &apps {
                reply.i32(1);
                app.write_to(reply);
            }
            return Ok(());
        }
        // `ComputerEngine.getInstalledPackagesBody`: the factory version of the
        // system packages, and APEX packages too. No app installed here was in
        // the system image, and the modules of the image are not listed yet.
        let only_system = flags & MATCH_FACTORY_ONLY != 0;
        if flags & MATCH_APEX != 0 {
            eprintln!("package-authority: APEX packages left out of getInstalledPackages");
        }
        let flags = flags & !(MATCH_FACTORY_ONLY | MATCH_APEX);
        if flags & !(app_info::ANSWERED_FLAGS | app_info::PARTS) != 0 {
            return Err(unanswered(format!("installed packages flags {flags:#x}")));
        }
        let build_pkg = |pkg: &Installed, requested: &[(String, i32)]| -> io::Result<_> {
            let mut info = pkg.package_info(flags & !app_info::PARTS, now)?;
            let effective = pkg.signing.as_ref().map(|signing| {
                super::super::microg::effective_signing(
                    self.microg_compat_enabled,
                    &pkg.manifest.package,
                    signing,
                )
            });
            app_info::complete(
                &mut info,
                &pkg.manifest,
                effective.as_ref(),
                requested,
                self.low_ram,
                flags,
            )?;
            Ok(info)
        };
        let mut infos = vec![build_pkg(own, &self.requested).map_err(refused)?];
        for other in &self.others {
            match build_pkg(&other.installed, &other.requested) {
                Ok(info) => infos.push(info),
                Err(error) => eprintln!(
                    "package-authority: skipped {} in getInstalledPackages: {error}",
                    other.installed.manifest.package
                ),
            }
        }
        if only_system {
            infos.retain(|info| {
                (info.application_info.as_ref())
                    .is_some_and(|app| app.flags & app_info::FLAG_SYSTEM != 0)
            });
        }
        reply.i32(1).i32(infos.len() as i32);
        if !infos.is_empty() {
            reply.string("android.content.pm.PackageInfo");
        }
        for info in &infos {
            reply.i32(1);
            info.write_to(reply);
        }
        Ok(())
    }

    pub(super) fn everyone(&self) -> impl Iterator<Item = &Installed> {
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
                        // Any certificate that signed it before counts too.
                        let signing = package.signing.as_ref();
                        let before = |same: &dyn Fn(&[u8]) -> bool| {
                            signing.is_some_and(|s| s.past.iter().any(|(cert, _)| same(cert)))
                        };
                        match kind {
                            0 => {
                                own == wanted
                                    || before(&|cert| cert == wanted)
                                    || (self.microg_compat_enabled
                                        && super::super::microg::may_report_google_signature(
                                            true,
                                            &package.manifest.package,
                                            &sha256_hex(&own),
                                        )
                                        && wanted == super::super::microg::GOOGLE_SIGNER_DER)
                            }
                            1 => {
                                let real_hex = sha256_hex(&own);
                                let wanted_hex = hex(wanted);
                                real_hex == wanted_hex
                                    || before(&|cert| sha256_hex(cert) == wanted_hex)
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
                // From before rotation, for who still expects those answers.
                let [first, second] = [one, two].map(|app| app.signing.as_ref().map(|s| s.oldest()));
                if certificate(one)? == certificate(two)? || first == second {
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
            past: Vec::new(),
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

        // Official microG Companion (com.android.vending) follows the approved
        // ADR 104 amendment only with the pinned microG signer; any other signer
        // claiming com.android.vending is refused.
        let mut fake_vending = captured_packages().packages.remove(0);
        fake_vending.manifest.package = microg::COMPANION_PACKAGE.into();
        fake_vending.state.app_id = OTHER as i32 + 2;
        fake_vending.signing = signed(b"not-official-companion");
        authority.admit(Other {
            installed: fake_vending,
            requested: Vec::new(),
        });
        assert_eq!(has_google(&mut authority, microg::COMPANION_PACKAGE), (0, 0));
        let sig_vending = word(&ask(&mut authority, CHECK_SIGNATURES, |w| {
            w.string(NAME).string(microg::COMPANION_PACKAGE).i32(0);
        }));
        assert_eq!(sig_vending, (0, NO_MATCH));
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
    fn the_launch_entry_of_an_app_that_is_seen_is_found() {
        use super::super::super::{ACTION_MAIN, CATEGORY_LAUNCHER};
        use crate::android::intent::Intent;
        let mut authority = authority();
        let query = |name: &str| {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).i32(1);
            Intent {
                action: Some(ACTION_MAIN.into()),
                package: Some(name.into()),
                categories: vec![CATEGORY_LAUNCHER.into()],
                content_user_hint: -2,
                ..Default::default()
            }
            .write(&mut w);
            w.i32(-1).i64(0).i32(0);
            w.bytes
        };
        let call = |parcel| Call {
            node: NODE,
            pid: 2,
            security_context: b"",
            code: QUERY_INTENT_ACTIVITIES,
            uid: OWN,
            parcel,
            objects: &[],
        };
        let hidden = query("dev.hidden");
        let stranger = authority.unknown(&call(&hidden));
        assert_eq!(stranger, [Subject::Name("dev.hidden".into())]);
        let reply = authority.answer(&call(&hidden)).bytes.clone();
        assert_eq!(word(&reply), (0, 1));
        assert_eq!(reply[8..], [0; 4]);
        let seen = query(NAME);
        assert!(authority.unknown(&call(&seen)).is_empty());
        let reply = authority.answer(&call(&seen)).bytes.clone();
        assert_eq!(reply[8..12], [1, 0, 0, 0]);
        assert!((reply.windows(NAME.len())).any(|part| part == NAME.as_bytes()));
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

    #[test]
    fn installed_lists_return_visible_packages_and_deduplicate_admits() {
        let mut authority = authority();
        let dup = captured_packages().packages.remove(0);
        let mut other = dup;
        other.manifest.package = NAME.into();
        other.state.app_id = OTHER as i32;
        other.signing = signed(b"other");
        authority.admit(Other {
            installed: other,
            requested: Vec::new(),
        });
        assert_eq!(authority.others.len(), 1);

        let apps = ask(&mut authority, GET_INSTALLED_APPLICATIONS, |w| {
            w.i64(app_info::GET_META_DATA).i32(0);
        });
        let mut r = Reader::new(&apps);
        assert_eq!(r.i32().unwrap(), 0); // EX_NONE
        assert_eq!(r.i32().unwrap(), 1); // non-null ParceledListSlice
        assert_eq!(r.i32().unwrap(), 2); // own + 1 admitted visible other
        assert_eq!(r.string().unwrap(), "android.content.pm.ApplicationInfo");

        let pkgs = ask(&mut authority, GET_INSTALLED_PACKAGES, |w| {
            w.i64(0).i32(0);
        });
        let mut r = Reader::new(&pkgs);
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 1);
        assert_eq!(r.i32().unwrap(), 2);
        assert_eq!(r.string().unwrap(), "android.content.pm.PackageInfo");

        // Only the factory version of system packages, and nobody is one.
        let factory = ask(&mut authority, GET_INSTALLED_PACKAGES, |w| {
            w.i64(MATCH_FACTORY_ONLY | MATCH_APEX).i32(0);
        });
        let mut r = Reader::new(&factory);
        assert_eq!([0; 3].map(|_: i32| r.i32().unwrap()), [0, 1, 0]);

        // For one app: APEX packages too says the same, the factory one nothing.
        let mut one = |flags| {
            ask(&mut authority, GET_PACKAGE_INFO, |w| {
                w.string(NAME).i64(flags).i32(0);
            })
        };
        assert_eq!(one(MATCH_APEX), one(0));
        assert_eq!(one(MATCH_FACTORY_ONLY), [0; 8]);

        // Every user is a privileged question.
        for code in [GET_INSTALLED_PACKAGES, GET_INSTALLED_APPLICATIONS] {
            let any_user = ask(&mut authority, code, |w| {
                w.i64(0x40_0000).i32(0);
            });
            assert_eq!(word(&any_user).0, EX_SECURITY);
        }

        // Non-zero user is refused.
        let bad_user = ask(&mut authority, GET_INSTALLED_APPLICATIONS, |w| {
            w.i64(0).i32(10);
        });
        assert_eq!(word(&bad_user).0, EX_UNSUPPORTED_OPERATION);
    }

    #[test]
    fn service_with_visible_to_instant_apps_is_accepted() {
        use crate::android::package::{
            axml::{Attribute, Value},
            manifest::ServiceDeclaration,
        };
        let mut authority = authority();
        let pkg = &mut authority.packages[0];
        let class = format!("{}.InstantSvc", pkg.manifest.package);
        pkg.manifest.services += 1;
        pkg.manifest.declared.service_names.push(class.clone());
        pkg.manifest
            .declared
            .private_services
            .push(ServiceDeclaration {
                attributes: vec![
                    Attribute {
                        namespace: Some("http://schemas.android.com/apk/res/android".into()),
                        name: "name".into(),
                        resource_id: Some(0x0101_0003),
                        value: Value::Str(class.clone()),
                    },
                    Attribute {
                        namespace: Some("http://schemas.android.com/apk/res/android".into()),
                        name: "exported".into(),
                        resource_id: Some(0x0101_0010),
                        value: Value::Bool(false),
                    },
                    Attribute {
                        namespace: Some("http://schemas.android.com/apk/res/android".into()),
                        name: "visibleToInstantApps".into(),
                        resource_id: Some(0x0101_0531),
                        value: Value::Bool(true),
                    },
                ],
                metadata: Vec::new(),
                filters: Vec::new(),
            });
        let app = pkg.application_info(0, 0).unwrap();
        let svc = app_info::service_info(&pkg.manifest, app, &class, 0).unwrap();
        assert!(svc.is_some());
    }

    #[test]
    fn microg_compat_kind0_and_get_package_info_only_apply_when_enabled() {
        use super::super::super::microg;
        let mut authority = authority();
        let has_raw = |auth: &mut PackageAuthority, name: &str| {
            word(&ask(auth, HAS_SIGNING_CERTIFICATE, |w| {
                w.string(name).i32(microg::GOOGLE_SIGNER_DER.len() as i32);
                w.bytes.extend_from_slice(microg::GOOGLE_SIGNER_DER);
                w.bytes.resize(w.bytes.len().next_multiple_of(4), 0);
                w.i32(0); // CERT_INPUT_RAW_X509
            }))
        };
        // Even with microg_compat_enabled = true, an unverified package or
        // non-microG signer must never match GOOGLE_SIGNER_DER.
        authority.microg_compat_enabled = true;
        assert_eq!(has_raw(&mut authority, NAME), (0, 0));
        let mut fake_gms = captured_packages().packages.remove(0);
        fake_gms.manifest.package = microg::GMS_PACKAGE.into();
        fake_gms.state.app_id = OTHER as i32 + 1;
        fake_gms.signing = signed(b"impostor-gms");
        authority.admit(Other {
            installed: fake_gms,
            requested: Vec::new(),
        });
        assert_eq!(has_raw(&mut authority, microg::GMS_PACKAGE), (0, 0));
        // CHECK_SIGNATURES always uses real signatures (SIGNATURE_NO_MATCH = -3).
        let checked = word(&ask(&mut authority, CHECK_SIGNATURES, |w| {
            w.string(NAME).string(microg::GMS_PACKAGE).i32(0);
        }));
        assert_eq!(checked, (0, -3));
    }
}
