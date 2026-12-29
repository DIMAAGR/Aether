//! What a provider asks of the system about the app that calls it: whose
//! package it is and what it may do (AET-200).
use super::*;
use crate::android::facades::{APP_OPS_NODE, PERMISSION_CHECKER, PERMISSION_CHECKER_NODE};

const APP_OPS: &str = "com.android.internal.app.IAppOpsService";
const CHECK_PACKAGE: u32 = 15;
const CHECK_PERMISSION: u32 = 1;
/// `PermissionChecker.PERMISSION_GRANTED` and `PERMISSION_HARD_DENIED`.
const GRANTED: i32 = 0;
const HARD_DENIED: i32 = 2;
/// How many apps may stand behind one another in a request.
const MAX_CHAIN: usize = 8;

/// The UIDs of an `AttributionSourceState` and of those behind it.
fn chain(
    request: &mut Reader<'_>,
    uids: &mut [u32; MAX_CHAIN],
    count: &mut usize,
) -> io::Result<()> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let before = request.remaining();
    let size = usize::try_from(request.i32()?).map_err(|_| invalid())?;
    let _pid = request.i32()?;
    let uid = u32::try_from(request.i32()?).map_err(|_| invalid())?;
    *uids.get_mut(*count).ok_or_else(invalid)? = uid;
    *count += 1;
    let _device = request.i32()?;
    let _package = request.nullable_string()?;
    let _tag = request.nullable_string()?;
    // The token names the source to who made it. It decides nothing here.
    request.nullable_binder_token()?;
    for _ in 0..request.i32()?.max(0) {
        request.nullable_string()?;
    }
    for _ in 0..request.i32()?.max(0) {
        if request.i32()? != 0 {
            chain(request, uids, count)?;
        }
    }
    if before - request.remaining() != size {
        return Err(invalid());
    }
    Ok(())
}

impl<A: App> ActivityAuthority<'_, A> {
    /// The answer that needs the other apps, if this is such a call.
    pub(in super::super) fn identity_call(&mut self, call: &Call<'_>) -> Option<Parcel> {
        let answer = match (call.node, call.code) {
            (APP_OPS_NODE, CHECK_PACKAGE) => self.package_of_another(call).map(|()| 0),
            (PERMISSION_CHECKER_NODE, CHECK_PERMISSION) => Some(
                self.check_chain(call)
                    .inspect_err(|error| eprintln!("permission checker: {error}"))
                    .unwrap_or(HARD_DENIED),
            ),
            _ => None,
        }?;
        let mut reply = Writer::default();
        reply.i32(0).i32(answer);
        Some(Parcel::new(reply.bytes, Vec::new()))
    }

    /// Bring the other apps that a question names to who answers it. One that
    /// this app does not see stays unknown, and is answered as absent.
    pub(in super::super) fn find_packages(&mut self, call: &Call<'_>) {
        let start = &mut self.start;
        let (Some(packages), Some(others)) = (&mut start.packages, &mut start.others) else {
            return;
        };
        for subject in packages.unknown(call) {
            if subject == Subject::All {
                match others.visible_packages() {
                    Ok(names) => {
                        for name in names {
                            match others.installed(&name) {
                                Ok(Some(other)) => packages.admit(other),
                                Ok(None) => {}
                                Err(error) => {
                                    eprintln!("package-authority: another app {name}: {error}")
                                }
                            }
                        }
                    }
                    Err(error) => eprintln!("package-authority: visible packages: {error}"),
                }
                continue;
            }
            let found = match subject {
                Subject::Name(name) => Ok(Some(name)),
                Subject::Uid(uid) => Ok(others.package(uid)),
                Subject::Authority(authority) => (others.provider(&authority, &|_| false))
                    .map(|found| found.map(|found| found.package)),
                Subject::All => unreachable!(),
            };
            let other = found.and_then(|name| match name {
                Some(name) => others.installed(&name),
                None => Ok(None),
            });
            match other {
                Ok(Some(other)) => packages.admit(other),
                Ok(None) => {}
                Err(error) => eprintln!("package-authority: another app: {error}"),
            }
        }
    }

    /// `AppOpsService.checkPackage` for the app that called this one. Any
    /// other question goes to the service of the session.
    fn package_of_another(&self, call: &Call<'_>) -> Option<()> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(APP_OPS).ok()?;
        let uid = u32::try_from(request.i32().ok()?).ok()?;
        let name = request.string().ok()?;
        let known = self.start.others.as_ref()?.package(uid)?;
        (self.session_client(call) && request.is_empty() && known == name).then_some(())
    }

    /// `PermissionCheckerService.checkPermission`: everybody in the chain
    /// has to hold it, and what gives its own data is not asked.
    fn check_chain(&mut self, call: &Call<'_>) -> io::Result<i32> {
        if !self.session_client(call) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(PERMISSION_CHECKER)?;
        let permission = request.string()?;
        if request.i32()? != 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // Decode the complete bounded chain before refreshing permissions.
        let mut uids = [0; MAX_CHAIN];
        let mut count = 0;
        chain(&mut request, &mut uids, &mut count)?;
        let _message = request.nullable_string()?;
        let _delivery = request.i32()?;
        let _starts = request.i32()?;
        let from_source = request.i32()? != 0;
        let _op = request.i32()?;
        if !request.is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.refresh_for(&permission);
        for &uid in uids[..count].iter().skip(from_source.into()) {
            let granted = if uid == self.start.uid {
                (self.start.permissions)
                    .check(Some(&permission), uid, 0, uid)
                    .is_ok_and(|answer| answer == crate::android::permissions::PERMISSION_GRANTED)
            } else {
                (self.start.others.as_mut())
                    .is_some_and(|others| others.admits(uid, Some(&permission)))
            };
            if !granted {
                return Ok(HARD_DENIED);
            }
        }
        Ok(GRANTED)
    }
}
