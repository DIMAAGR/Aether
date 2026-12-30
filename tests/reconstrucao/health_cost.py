"""R165-09 local operation counts. No wall clock, host power or live journal."""
import unittest

from .selecao import ROOT, function
from .constant_modules import pilot


def insert_after(source, anchor, line):
    if source.count(anchor) != 1:
        raise AssertionError(f"missing or ambiguous probe point: {anchor}")
    return source.replace(anchor, anchor + "\n        " + line)


def instrument(extra):
    android = ROOT / "src/subsystems/android"
    service = (android / "health/mod.rs").read_text()
    observer = (android / "health/inspection.rs").read_text()
    fixture = (android / "health/reconstrucao_health.rs").read_text()
    power = (ROOT / "src/platforms/macos/power_source.rs").read_text()
    trace = (ROOT / "src/core/app/activity/gate_trace.rs").read_text()

    # Omit only process setup and registration. Both paths use the real
    # Service implementations, including death handling, dispatch and trim.
    owner = (service[service.index("const DESCRIPTOR:"):service.index("// A handle names")]
             + service[service.index("struct Health<"):service.index("/// Register with")]
             + service[service.index("impl<P: Peers> Service"):service.index("#[cfg(test)]\nmod tests")])
    observer = (observer[:observer.index("/// Only the tracing worker")]
                + observer[observer.index("pub(super) struct Observed"):])
    anchor = "    fn sample<P>(health: &Health<'_, P>, generation: u64) -> Self {"
    observer = insert_after(observer, anchor, "SAMPLES.set(SAMPLES.get()+1);")
    if extra:
        observer = insert_after(observer, "        observe(last);",
                                "let _ = Observation::sample(&health, 0);")
    # A helper shared by sibling tests lives at the isolated probe's root.
    call = function(fixture, "call").removeprefix("pub(super) ")
    return (
        "mod platforms { pub mod power_source {\n"
        + power[power.index("#[derive(Clone, Debug, Default, PartialEq)]"):power.index("impl PowerSource")]
        + "}}\nmod subsystems { pub mod android { pub mod binder {\n"
        + "pub(crate) use crate::core::constants::android::binder::TYPE_FD;"
        + "\npub mod wire {\n" + (android / "binder/wire.rs").read_text()
        + "\n}}}}\nmod info {\n" + (android / "health/info.rs").read_text()
        + "\n}\nmod inspection {\n" + observer + "\n}\n"
        + owner + call + "\n" + function(trace, "append").replace("pub(super) fn", "fn") + "\n" + function(trace, "emit")
    )


HARNESS = r"""
use std::{cell::{Cell,RefCell}, io::{self,Write}};
use platforms::power_source::PowerSource;
use subsystems::android::binder::wire::{Reader,Writer};
use inspection::{Observation,Observed};
use info::write_info;
use crate::core::constants::android::binder::{INTERFACE, PING};
use crate::core::constants::android::parcel::{EX_BAD_PARCELABLE, EX_ILLEGAL_ARGUMENT, EX_SECURITY, EX_SERVICE_SPECIFIC, EX_UNSUPPORTED_OPERATION};

struct Call<'a> {
    node:u64, pid:i32, security_context:&'a [u8], code:u32, uid:u32,
    parcel:&'a [u8], objects:&'a [u64],
}
struct Parcel { bytes:Vec<u8> }
impl Parcel { fn new(bytes:Vec<u8>, _:Vec<u64>) -> Self { Self { bytes } } }
enum HostEvent<'a> { Readable(&'a Notification) }
trait Service {
    fn answer(&mut self, call:&Call<'_>) -> Parcel;
    fn died(&mut self, cookie:u64);
    fn event_source(&mut self) -> io::Result<Option<HostEvent<'_>>>;
}

#[derive(Debug, PartialEq, Default)]
struct Work {
    reads:usize, acquired:usize, dropped:usize,
    watches:Vec<u32>, released:Vec<(u32,bool)>, calls:Vec<(u32,Vec<u8>)>,
}
thread_local! {
    static WORK:RefCell<Work> = RefCell::default();
    static SAMPLES:Cell<usize> = const {Cell::new(0)};
}
impl PowerSource {
    fn read() -> io::Result<Self> {
        WORK.with_borrow_mut(|w| w.reads += 1);
        Ok(Self::default())
    }
}
struct Notification;
fn watch_power() -> io::Result<Notification> {
    WORK.with_borrow_mut(|w| w.acquired += 1);
    Ok(Notification)
}
impl Notification {
    fn consume(&self) -> io::Result<()> { panic!("unexpected power poll") }
    fn as_fd(&self) -> &Self { self }
}
impl Drop for Notification {
    fn drop(&mut self) { WORK.with_borrow_mut(|w| w.dropped += 1); }
}
struct Clients;
impl Peers for Clients {
    fn watch(&self, h:u32) -> io::Result<()> {
        WORK.with_borrow_mut(|w| w.watches.push(h));
        Ok(())
    }
    fn forget(&self, h:u32, died:bool) -> io::Result<()> {
        WORK.with_borrow_mut(|w| w.released.push((h,died)));
        Ok(())
    }
    fn changed(&self, h:u32, bytes:Vec<u8>) -> io::Result<()> {
        WORK.with_borrow_mut(|w| w.calls.push((h,bytes)));
        Ok(())
    }
}

#[derive(Default)]
struct Journal { writes:usize, bytes:Vec<u8> }
impl Write for Journal {
    fn write(&mut self, bytes:&[u8]) -> io::Result<usize> {
        self.writes += 1;
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

fn exercise(service:&mut impl Service) -> Work {
    assert_eq!(call(service, REGISTER_CALLBACK, Some(7)), 0);
    assert_eq!(call(service, REGISTER_CALLBACK, Some(8)), 0);
    service.died(7);
    service.died(7);
    service.died(8);
    assert_eq!(call(service, REGISTER_CALLBACK, Some(9)), 0);
    assert_eq!(call(service, UNREGISTER_CALLBACK, Some(9)), 0);
    // Take before dropping the service. Teardown cannot mask a missed release.
    let work = WORK.with(RefCell::take);
    assert_eq!((work.reads,work.acquired,work.dropped),(3,2,2));
    assert_eq!(work.watches,[7,8,9]);
    assert_eq!(work.released,[(7,true),(8,true),(9,false)]);
    assert_eq!(work.calls.iter().map(|c| c.0).collect::<Vec<_>>(),[7,8,9]);
    work
}

// Fixed budget for this script, including the suppressed duplicate death.
// The negative control must be rejected specifically for one extra sample.
fn check_samples(count:usize) -> Result<(),usize> {
    if count == 8 { Ok(()) } else { Err(count) }
}

fn main() {
    let mut out = Journal::default();
    let direct = exercise(&mut Health::new(&Clients));
    assert_eq!((SAMPLES.get(),out.writes,out.bytes.len()),(0,0,0));
    let mut at = 7;
    let observed = exercise(&mut Observed::new(Health::new(&Clients), |event| {
        emit(&mut out,event,at,42).unwrap();
        at += 1;
    }));
    assert_eq!(direct, observed);
    assert_eq!((at,out.writes),(14,7));
    assert_eq!(out.bytes,include_bytes!("health.jsonl").as_slice());
    println!("samples={} writes={} bytes={}",SAMPLES.get(),out.writes,out.bytes.len());
    assert_eq!(check_samples(SAMPLES.get()), EXPECTED);
}
"""


def run(extra):
    golden = ROOT / "tests/reconstrucao/fixtures/health.jsonl"
    expected = "Err(9)" if extra else "Ok(())"
    pilot(instrument(extra) + HARNESS + f"\nconst EXPECTED:Result<(),usize> = {expected};",
          lambda directory: (directory / "health.jsonl").write_bytes(golden.read_bytes()))


class HealthCost(unittest.TestCase):
    def test_owner_parity(self):
        run(False)

    def test_extra_sample_rejected(self):
        run(True)
