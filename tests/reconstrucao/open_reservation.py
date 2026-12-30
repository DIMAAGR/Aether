"""Exercise the direct launcher ticket and the v2 reservation store in isolation."""
from pathlib import Path
import subprocess
import tempfile
import unittest

from .container_source import FACADE
from .selecao import ROOT


DIRECT = r"""
use std::{cell::Cell, fs::File, io, os::unix::fs::MetadataExt};
mod core {
    pub mod services { pub mod telemetry { pub use crate::activation; pub mod session {pub use crate::core::app::profile::Capture;} } }
    pub mod contracts { pub mod telemetry {
        pub struct Context { pub session: u64, pub generation: u64, pub process: u32, pub pid: u32 }
    }}
    pub mod app { pub mod profile {
        use crate::{activation::Mode, core::contracts::telemetry::Context, *};
        pub struct Capture;
        pub struct Report { pub json: Vec<u8> }
        pub fn start_above(context: Context, mode: Mode, minimum_ns: Option<u64>) -> io::Result<Capture> {
            count(&STARTS);
            assert_eq!(minimum_ns, None);
            assert_eq!(mode, Mode::Detailed);
            assert_eq!((context.generation, context.session), (3, u64::from_ne_bytes([8; 8])));
            Ok(Capture)
        }
        pub fn observe<T>(_: &Capture, _: u32, _: u32, work: impl FnOnce() -> T) -> T { work() }
        impl Capture {
            pub fn finish(self) -> io::Result<Report> {
                count(&FINISHES);
                Ok(Report { json: b"{}".to_vec() })
            }
        }
    }}
}

thread_local! {
    static MODE: Cell<&'static str> = Cell::new("");
    static DRAWS: Cell<u32> = Cell::new(0);
    static STARTS: Cell<u32> = Cell::new(0);
    static LAUNCHES: Cell<u32> = Cell::new(0);
    static FINISHES: Cell<u32> = Cell::new(0);
}
fn count(counter: &'static std::thread::LocalKey<Cell<u32>>) { counter.set(counter.get()+1); }

mod process {
    use super::*;
    pub struct Usage { pub ri_proc_start_abstime: u32 }
    pub struct Sample { pub usage: Usage }
    pub fn current_usage() -> io::Result<Sample> {
        Ok(Sample { usage: Usage { ri_proc_start_abstime: 5 } })
    }
    pub fn entropy(out: &mut [u8]) -> io::Result<()> {
        if out.len() == 16 {
            // Exercise the actual installation nonce conversion separately.
            out.fill(0);
            return Ok(());
        }
        count(&DRAWS);
        assert_eq!(out.len(), 24);
        match MODE.get() {
            "zero" | "entropy" => return Err(io::ErrorKind::Interrupted.into()),
            "empty_token" => out.fill(0),
            _ => { out[..16].fill(7); out[16..].fill(8); }
        }
        Ok(())
    }
}
/* NONCE */
/* HEX */
struct Reservation(File);
struct Lease { root: File }
struct Room { reservation: Reservation, lease: Lease }
mod catalog { pub struct Entry { pub app: u8 } }
mod private_files {
    use super::*;
    pub fn open_directory(_: &File, name: &[u8]) -> io::Result<File> {
        assert_eq!(name, b"runtime");
        File::open("runtime")
    }
    pub fn same_directory(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
        a.is_dir() && b.is_dir() && (a.dev(), a.ino(), a.uid()) == (b.dev(), b.ino(), b.uid())
    }
}
mod container {
    use super::*;
    pub struct Details { pub generation: u32, pub instance: String }
    pub struct Receipt { pub details: Option<Details> }
    pub fn checked_receipt(_: &File, app: u8) -> io::Result<Receipt> {
        assert_eq!(app, 1);
        let instance = if MODE.get() == "zero" { format!("{:032x}", random()?) }
                       else { "01".repeat(16) };
        assert!(hex_text(&instance, 32));
        Ok(Receipt { details: (MODE.get() != "legacy").then_some(Details {
            generation: 3, instance,
        }) })
    }
}
pub enum Regime { QuickCore }
enum Environment { Installed }
enum Mode { Consumer }
enum Window { Interactive(u16) }
enum LaunchLogs { Off }
fn timed<T>(name: &str, work: impl FnOnce() -> T) -> T {
    assert_eq!(name, "launch.admitted");
    work()
}
mod stages {
    pub mod routing { pub fn thread_identity() -> u32 { 1 } }
    pub fn timed_result<T, E>(name: &str, _: u64, work: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        super::timed(name, work)
    }
}
#[path = "/* PROFILE */"] mod profiling;
fn launch_request(_: &str, _: Option<()>, _: Environment, _: Mode, _: Window, _: LaunchLogs, _: Regime,
                  request: Option<&profiling::Ticket>) -> io::Result<bool> {
    let runtime = if MODE.get() == "moved" { "other" } else { "runtime" };
    let room = Room { reservation: Reservation(File::open(runtime)?),
                      lease: Lease { root: File::open("volume")? } };
    request.unwrap().admitted(&room, catalog::Entry { app: 1 }, &File::open(".")?, |token| {
        assert_eq!(token, [7; 16]);
        count(&LAUNCHES);
        if MODE.get() == "launch" { return Err(io::ErrorKind::BrokenPipe.into()); }
        Ok(true)
    })
}
fn main() -> io::Result<()> {
    use io::ErrorKind::*;
    for path in ["runtime", "other", "volume"] { std::fs::create_dir(path)?; }
    for (mode, err, draws, runs) in [
        ("ok", None, 1, 1), ("launch", Some(BrokenPipe), 1, 1),
        ("entropy", Some(Interrupted), 1, 0), ("empty_token", Some(PermissionDenied), 1, 0),
        ("legacy", Some(PermissionDenied), 0, 0), ("moved", Some(PermissionDenied), 0, 0),
        ("zero", Some(PermissionDenied), 0, 0),
    ] {
        MODE.set(mode);
        let result = profiling::launch_profiled("fixture", Regime::QuickCore, activation::Mode::Detailed);
        let observed = (result.as_ref().err().map(|e| e.kind()), DRAWS.replace(0),
                        STARTS.replace(0), LAUNCHES.replace(0), FINISHES.replace(0));
        assert_eq!(observed, (err, draws, runs, runs, runs), "{mode}");
        if err.is_none() { assert_eq!(result?, (true, b"{}".to_vec())); }
    }
    Ok(())
}
"""

STORE = r"""
use activation::{Binding, Mode, Ops, Stamp, Store, Target};
use std::{cell::Cell, fs::{self, File}, io::{self, Write}, os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt}};
thread_local! {
    static EVENTS: Cell<Vec<&'static str>> = Cell::new(Vec::new());
}
fn event(name: &'static str) {
    let mut events = EVENTS.take();
    events.push(name);
    EVENTS.set(events);
}
fn main() -> io::Result<()> {
    fs::set_permissions(".", fs::Permissions::from_mode(0o700))?;
    let root = File::open(".")?;
    let meta = root.metadata()?;
    let admin = Binding { owner: meta.uid(), volume: (meta.dev(), meta.ino()), instance: [5; 16],
                          generation: 3, session: None };
    let invalid = Binding { instance: [0; 16], ..admin };
    let current = Cell::new(admin);
    let store = Store {
        root: &root,
        authorize: &|| { event("auth"); Ok(current.get()) },
        clock: &|| { event("clock"); Ok(Stamp { boot: [1; 16], continuous_ns: 9, realtime_ns: 11 }) },
        ops: Ops {
            open_lock: |_, name| {
                assert_eq!(name, b"profile.lock");
                File::options().read(true).write(true).create(true).mode(0o600).open("profile.lock")
            },
            // The probe observes order, not contention between processes.
            lock: |_| { event("lock"); Ok(()) },
            read: |_, name, limit| {
                assert_eq!((name, limit), (b"profile.once".as_slice(), 90));
                event("read");
                Ok((fs::read("profile.once")?, 0))
            },
            publish: |_, name, bytes, replace| {
                assert_eq!(name, b"profile.once");
                assert!(!replace);
                event("publish");
                File::options().write(true).create_new(true).mode(0o600).open("profile.once")?.write_all(bytes)?;
                Ok(0)
            },
            remove: |_, name| {
                assert_eq!(name, b"profile.once");
                event("remove");
                fs::remove_file("profile.once")
            },
        },
    };
    let denied = Some(io::ErrorKind::PermissionDenied);
    let arm = || store.arm(Target::Next, Mode::Detailed);
    arm()?;
    assert_eq!(EVENTS.take(), ["lock", "auth", "read", "clock", "publish"]);
    let mut record = fs::read("profile.once")?;
    assert_eq!(record.len(), 90);
    assert_eq!(&record[2..18], &[0; 16]);
    assert_eq!(&record[38..54], &[5; 16]);
    assert_eq!(arm().unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    for session in [None, Some([0; 16])] {
        current.set(Binding { session, ..admin });
        assert_eq!(store.consume(Target::Next).err().map(|e| e.kind()), denied);
        assert_eq!(fs::read("profile.once")?, record);
    }
    current.set(Binding { session: Some([8; 16]), ..admin });
    assert_eq!(store.consume(Target::Next)?, Some(Mode::Detailed));
    assert_eq!(store.consume(Target::Next)?, None);
    store.arm(Target::Session([8; 16]), Mode::Aggregate)?;
    assert_eq!(store.consume(Target::Next)?, None);
    assert_eq!(store.consume(Target::Session([8; 16]))?, Some(Mode::Aggregate));
    // A v2 record written by an earlier owner using a zero installation
    // can still be inspected and cleared by that same authority.
    current.set(invalid);
    record[38..54].fill(0);
    File::options().write(true).create_new(true).mode(0o600).open("profile.once")?.write_all(&record)?;
    assert_eq!(store.pending()?, Some(Mode::Detailed));
    assert_eq!(store.consume(Target::Next).err().map(|e| e.kind()), denied);
    store.cancel()?;
    assert!(!std::path::Path::new("profile.once").try_exists()?);
    EVENTS.take();
    for binding in [Binding { generation: 0, ..admin }, invalid] {
        current.set(binding);
        let status = arm().err().map(|e| e.kind());
        assert_eq!((status, EVENTS.take()), (denied, vec!["lock", "auth"]));
        assert!(!std::path::Path::new("profile.once").try_exists()?);
    }
    Ok(())
}
"""


class OpenReservation(unittest.TestCase):
    def pilot(self, body):
        visual = ROOT / "src/core/app/activity/visual"
        activation = ROOT / "src/core/services/telemetry/activation.rs"
        storage = ROOT / "src/core/contracts/profile_storage.rs"
        module = f'#[path="{storage}"] pub mod profile_storage;'
        if body == DIRECT:
            body = body.replace("pub mod contracts {", "pub mod contracts {" + module)
            container = FACADE.read_text()
            admission = (ROOT / "src/subsystems/android/admission/digest.rs").read_text()
            random = container[container.index("fn random()"):].split("\n}", 1)[0] + "\n}"
            hex_fn = admission[admission.index("fn hex_text("):].split("\n}", 1)[0] + "\n}"
            body = (body.replace("/* NONCE */", random).replace("/* HEX */", hex_fn)
                    .replace("/* PROFILE */", str(visual / "profiling.rs")))
        else:
            body = "mod core { pub mod contracts {" + module + "}}" + body
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            source, binary = directory / "probe.rs", directory / "probe"
            source.write_text('#![allow(dead_code)]\n' + f'#[path = "{activation}"] pub mod activation;\n' + body)
            subprocess.run(["rustc", "--edition=2024", source, "-o", binary], check=True)
            subprocess.run([binary], cwd=directory, timeout=10, check=True)

    def test_direct_identity(self):
        self.pilot(DIRECT)

    def test_next_identity(self):
        self.pilot(STORE)
