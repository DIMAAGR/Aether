"""AET-241. QuickCore defaults, worker handoff and binding order.

Use the production orchestration and real scoped threads. Stand-ins control
the image read, telemetry link, uptime and Android settings projections.
"""

import unittest

from .selecao import ROOT, pilot


def exercise(body):
    source = (ROOT / "src/core/app/activity/quickcore/settings.rs").read_text()
    begin = source.index("fn collect_image<")
    end = source.index("pub(in super::super) fn uptime_millis(", begin)
    pilot(BOUNDARIES + "\nmod owner {\nuse super::*;\nmod settings {\nuse super::*;\n"
          + source[begin:end] + "\n}\npub fn run() -> io::Result<()> {\n"
          + "use settings::{SessionSettings, read_image};\n" + body
          + "\nOk(())\n}\n}\nfn main() -> io::Result<()> { owner::run() }\n")


class QuickcoreDefaults(unittest.TestCase):
    def test_helper(self):
        exercise(r"""
let primary = std::thread::current().id();
let (manifest, pending) = read_image(|| Ok(37))?;
assert_eq!(manifest, 37);
assert_eq!(pending.unwrap()?, 42);
let events = trace();
assert_eq!(events.iter().map(|v| v.0).collect::<Vec<_>>(), ["linked", "timed", "defaults"]);
assert!(events.iter().all(|v| v.1 != primary && v.1 == events[0].1));
FAIL.store(true, SeqCst);
let (_, pending) = read_image(|| Ok(()))?;
assert_eq!(pending.unwrap().unwrap_err().kind(), ErrorKind::InvalidData);
expect(&["linked", "timed", "defaults"]);
let err = read_image(|| Err::<(), _>(ErrorKind::PermissionDenied.into())).unwrap_err();
assert_eq!(err.kind(), ErrorKind::PermissionDenied);
expect(&["linked", "timed", "defaults"]);
""")

    def test_binding(self):
        exercise(r"""
let info = ApplicationInfo(true);
let ((), pending) = read_image(|| Ok(()))?;
expect(&["linked", "timed", "defaults"]);
let bound = SessionSettings::prepare_with_defaults(tables(), &info, pending)?;
expect(&["authority", "binding", "uptime", "provider", "facades"]);
assert_eq!(bound.binding.defaults, 42);
assert!(bound.facades.0);
assert_eq!(bound.provider.0, 500);
let s = bound.provider.1;
assert_eq!((s.global, s.secure, s.system, s.config), (1, 2, 3, 4));
let primary = std::thread::current().id();
let fallback = SessionSettings::prepare(tables(), &info)?;
assert_eq!(fallback.binding.defaults, 42);
let events = trace();
assert_eq!(events.iter().map(|v| v.0).collect::<Vec<_>>(),
           ["authority", "timed", "defaults", "binding", "uptime", "provider", "facades"]);
assert!(events.iter().all(|v| v.1 == primary));
let err = SessionSettings::prepare_with_defaults(
    tables(), &info, Some(Err(ErrorKind::InvalidData.into()))).err().unwrap();
assert_eq!(err.kind(), ErrorKind::InvalidData);
expect(&["authority"]);
let err = SessionSettings::prepare_with_defaults(
    tables(), &ApplicationInfo(false), Some(Err(ErrorKind::InvalidData.into()))).err().unwrap();
assert_eq!(err.kind(), ErrorKind::PermissionDenied);
expect(&["authority"]);
FAIL.store(true, SeqCst);
let err = SessionSettings::prepare(tables(), &info).err().unwrap();
assert_eq!(err.kind(), ErrorKind::InvalidData);
expect(&["authority", "timed", "defaults"]);
""")


BOUNDARIES = r"""
use std::{io::{self, ErrorKind}, sync::{Mutex, atomic::{AtomicBool, Ordering::SeqCst}}, thread::ThreadId};
static FAIL: AtomicBool = AtomicBool::new(false);
type Event = (&'static str, ThreadId);
static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
fn mark(name: &'static str) {
    EVENTS.lock().unwrap().push((name, std::thread::current().id()));
}
fn trace() -> Vec<Event> { std::mem::take(&mut *EVENTS.lock().unwrap()) }
fn expect(expected: &[&str]) {
    assert_eq!(trace().iter().map(|e| e.0).collect::<Vec<_>>(), expected);
}
mod stages {
    pub struct Link;
    pub fn link() -> Link { Link }
    impl Link {
        pub fn run<T>(self, call: impl FnOnce() -> T) -> T { crate::mark("linked"); call() }
    }
    pub fn timed_result<T>(name: &str, bytes: u64, call: impl FnOnce() -> T) -> T {
        assert_eq!((name, bytes), ("quickcore.core_defaults", 0));
        crate::mark("timed");
        call()
    }
}
type Defaults = u32;
type ProviderInfo = i64;
struct ApplicationInfo(bool);
struct BindingSettings { has_soft_input: bool, defaults: Defaults }
struct SettingsAuthority { global: u32, secure: u32, system: u32, config: u32 }
impl SettingsAuthority {
    fn for_application(global: u32, info: &ApplicationInfo) -> io::Result<Self> {
        mark("authority");
        if !info.0 { return Err(ErrorKind::PermissionDenied.into()); }
        Ok(Self { global, secure: 0, system: 0, config: 0 })
    }
    fn binding_settings(&self, secure: &u32, system: &u32, config: &u32, defaults: &Defaults)
        -> io::Result<BindingSettings> {
        mark("binding");
        assert_eq!((self.global, *secure, *system, *config), (1, 2, 3, 4));
        Ok(BindingSettings { has_soft_input: true, defaults: *defaults })
    }
}
mod android { pub mod facades {
    pub struct Profile(pub bool);
    impl Profile {
        pub fn read(secure: &u32, global: &u32, system: &u32, soft: bool) -> Self {
            crate::mark("facades");
            assert_eq!((*secure, *global, *system), (2, 1, 3));
            Self(soft)
        }
    }
} }
mod volume {
    pub struct SettingsTables { pub global: u32, pub secure: u32, pub system: u32, pub config: u32 }
}
fn tables() -> volume::SettingsTables {
    volume::SettingsTables { global: 1, secure: 2, system: 3, config: 4 }
}
mod system_profile {
    use super::*;
    pub fn core_defaults() -> io::Result<Defaults> {
        mark("defaults");
        if FAIL.load(SeqCst) { Err(ErrorKind::InvalidData.into()) } else { Ok(42) }
    }
    pub fn settings_provider(stamp: i64) -> io::Result<ProviderInfo> { mark("provider"); Ok(stamp) }
}
fn uptime_millis() -> io::Result<i64> { mark("uptime"); Ok(500) }
"""
