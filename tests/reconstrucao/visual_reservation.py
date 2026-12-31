"""AET-241. Exercise the reservation front with controlled admission and dispatch."""
import unittest

from .selecao import ROOT, function, pilot


class VisualReservation(unittest.TestCase):
    def check_routes(self, features):
        source = (ROOT / "src/core/app/activity/visual/reservation.rs").read_text()
        methods = "\n".join(function(source, name) for name in (
            "resolve_installed", "resolve_locked", "open",
        ))
        pilot(FIXTURE + methods + CHECKS, features=features)

    def test_default(self):
        self.check_routes(())

    def test_telemetry(self):
        self.check_routes(("telemetry",))


FIXTURE = r"""
use std::io::{self, ErrorKind};
use std::cell::Cell;
thread_local! {
    static STEP: Cell<u8> = const { Cell::new(0) };
    static FAIL: Cell<u8> = const { Cell::new(0) };
}
fn step(n: u8) -> io::Result<()> {
    assert_eq!(STEP.replace(n), n - 1);
    if FAIL.get() == n { Err(ErrorKind::PermissionDenied.into()) } else { Ok(()) }
}
const SOURCE_LIMIT: u64 = 37;
#[derive(Clone, Copy)]
struct AdmittedApp(u8);
impl AdmittedApp {
    fn package(self) -> &'static str { assert_eq!(self.0, 7); "dev.sample" }
    fn stem(self) -> &'static str { assert_eq!(self.0, 7); "archive" }
}
fn installed(app: AdmittedApp) -> io::Result<u8> {
    assert_eq!(app.0, 7);
    step(1)?;
    Ok(19)
}
struct Reservation(u8);
mod volume {
    pub struct Lease { pub root: u8 }
    pub type SettingsTables = u8;
}
struct Room { reservation: Reservation, lease: volume::Lease }
impl Room {
    fn open(dir: &u8) -> io::Result<Self> {
        assert_eq!(*dir, 19);
        step(2)?;
        Ok(Self { reservation: Reservation(23), lease: volume::Lease { root: 29 } })
    }
}
mod visual_request {
    use super::*;
    pub fn verified_code(root: &u8, app: AdmittedApp) -> io::Result<()> {
        assert_eq!((*root, app.0), (29, 7));
        step(3)
    }
}
mod pending {
    use super::*;
    pub fn reject_pending(dir: &u8) -> io::Result<()> {
        assert_eq!(*dir, 23);
        step(4)
    }
}
mod private_files {
    use super::*;
    pub fn read_object(dir: &u8, name: &[u8], limit: usize) -> io::Result<(Vec<u8>, ())> {
        assert_eq!((*dir, limit), (23, 37));
        assert_eq!(name, b"archive.apk");
        step(5)?;
        Ok((vec![0, 255], ()))
    }
}
mod catalog {
    use super::*;
    pub struct Entry { pub component: &'static str }
    impl Entry {
        pub fn resolve(dir: &u8, root: &u8, app: AdmittedApp, data: &[u8]) -> io::Result<Self> {
            assert_eq!((*dir, *root, app.0), (23, 29, 7));
            assert_eq!(data, [0, 255]);
            step(6)?;
            Ok(Self { component: ".Main" })
        }
    }
}
struct Opening(bool);
mod reservation {
    use super::*;
    fn open_with_preverified(
        room: &Room, app: AdmittedApp, fresh: Option<u8>, proof: Option<()>, opening: Opening,
        #[cfg(feature = "telemetry")] request: Option<()>,
    ) -> io::Result<bool> {
        assert_eq!((room.reservation.0, room.lease.root, app.0), (23, 29, 7));
        assert_eq!(fresh, opening.0.then_some(31));
        assert!(proof.is_none());
        #[cfg(feature = "telemetry")]
        assert!(request.is_none());
        step(1)?;
        Ok(opening.0)
    }
"""

CHECKS = r"""
}
fn main() {
    let app = AdmittedApp(7);
    for failure in 0..=6 {
        STEP.set(0);
        FAIL.set(failure);
        let result = reservation::resolve_installed(app);
        if failure == 0 {
            assert_eq!(result.unwrap(), "dev.sample/.Main");
            assert_eq!(STEP.get(), 6);
        } else {
            assert_eq!(result.unwrap_err().kind(), ErrorKind::PermissionDenied);
            assert_eq!(STEP.get(), failure);
        }
    }
    let room = Room { reservation: Reservation(23), lease: volume::Lease { root: 29 } };
    for fresh in [None, Some(31)] {
        for failure in [0, 1] {
            STEP.set(0);
            FAIL.set(failure);
            let result = reservation::open(&room, app, fresh, Opening(fresh.is_some()));
            if failure == 0 { assert_eq!(result.unwrap(), fresh.is_some()); }
            else { assert_eq!(result.unwrap_err().kind(), ErrorKind::PermissionDenied); }
            assert_eq!(STEP.get(), 1);
        }
    }
}
"""
