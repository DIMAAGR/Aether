"""R249-POWER. Count typed property lookups and check the actual HealthInfo writer."""
import unittest

from .selecao import ROOT, function
from .constant_modules import pilot


def check(body):
    source = (ROOT / "src/platforms/macos/power_source.rs").read_text()
    android = ROOT / "src/subsystems/android"
    info = (android / "health/info.rs").read_text()
    wire = (android / "binder/wire.rs").read_text()
    data = source[source.index("#[derive(Clone, Debug, Default, PartialEq)]"):source.index("impl PowerSource")]
    read = source[source.index("    fn from_properties"):source.index("\nfn percent")]
    writer = wire[wire.index("#[derive(Default)]\npub(crate) struct Writer"):wire.index("#[cfg(test)]")]
    pilot(r'''
use std::{cell::RefCell, ffi::CStr};

#[derive(Default)]
struct Dictionary {
    charging: Option<bool>,
    current: Option<i32>,
    maximum: Option<i32>,
    time: Option<i32>,
    reads: RefCell<Vec<&'static CStr>>,
}

impl Dictionary {
    fn dictionary(&self, key: &CStr) -> Option<Self> {
        assert_eq!(key, c"AdapterDetails");
        None
    }

    fn boolean(&self, key: &CStr) -> Option<bool> {
        match key.to_bytes() {
            b"ExternalConnected" | b"BatteryInstalled" => Some(true),
            b"FullyCharged" => Some(false),
            b"IsCharging" => self.charging,
            _ => panic!("unexpected boolean {key:?}"),
        }
    }

    fn integer(&self, key: &'static CStr) -> Option<i32> {
        self.reads.borrow_mut().push(key);
        match key.to_bytes() {
            b"CurrentCapacity" => self.current,
            b"MaxCapacity" => self.maximum,
            b"Voltage" => Some(11000),
            b"Amperage" => Some(-45),
            b"CycleCount" => Some(9),
            b"TimeRemaining" => self.time,
            _ => panic!("unexpected integer {key:?}"),
        }
    }

    fn count(&self, key: &CStr) -> usize {
        self.reads.borrow().iter().filter(|&&item| item==key).count()
    }
}

mod platforms {pub mod power_source {
    use super::super::Dictionary;
''' + next(line for line in source.splitlines() if line.startswith("const NO_ESTIMATE:")) + "\n"
          + data + "\nimpl PowerSource {\n" + read.replace("    fn from_properties", "    pub(crate) fn from_properties")
          + function(source, "percent") + "\n}}\n"
          + "mod subsystems {pub mod android {pub mod binder {pub mod wire {\n"
          + "\n".join(line for line in wire.splitlines() if "use crate::core::constants::android::binder::TYPE_HANDLE;" in line or "const INTERFACE_HEADER:" in line)
          + "\n" + writer + "\n}}}}\nmod info {\n" + info + r'''
}
use platforms::power_source::PowerSource;
use subsystems::android::binder::wire::Writer;

// Independent golden parcel, including presence, byte size, padded UTF-16
// empty string and i64 time. None and Some(0) share a wire level only.
fn verify(d: &Dictionary, level: Option<i32>, minutes: Option<i32>) {
    let source=PowerSource::from_properties(d);
    let b=source.battery.as_ref().unwrap();
    assert_eq!((b.percent,b.minutes_to_full),(level,minutes));
    let mut out=Writer::default();
    info::write_info(&source,&mut out);
    let status=if d.charging==Some(true) {2} else {4};
    let seconds=minutes.map_or(-1,|v|i64::from(v)*60);
    let words:[i32;30]=[
        1,116, 1,0,0,0,0,0,status,1,1,level.unwrap_or(0),11000,0,-45000,9,0,0,
        0,0,0,0,0,-1,seconds as i32,(seconds>>32) as i32,0,0,0,0
    ];
    assert_eq!(out.bytes,words.into_iter().flat_map(i32::to_le_bytes).collect::<Vec<_>>());
    for key in [c"CurrentCapacity",c"Voltage",c"Amperage",c"CycleCount"] {
        assert_eq!(d.count(key),1,"{key:?}");
    }
}
fn main() {
''' + body + "\n}")


class PowerSource(unittest.TestCase):
    def test_capacity_requires_current(self):
        check(r'''
    let mut calls=vec![];
    for (current,maximum,level) in [
        (None,Some(100),None),(Some(25),None,None),(Some(25),Some(0),None),
        (Some(25),Some(50),Some(50)),(Some(0),Some(50),Some(0)),
        (Some(-1),Some(100),Some(0)),(Some(110),Some(100),Some(100))
    ] {
        let d=Dictionary{current,maximum,charging:Some(true),time:Some(2),..Default::default()};
        verify(&d,level,Some(2));
        assert_eq!(d.count(c"TimeRemaining"),1);
        calls.push(d.count(c"MaxCapacity"));
    }
    eprintln!("MaxCapacity {calls:?}");
    assert_eq!(calls,[0,1,1,1,1,1,1]);
''')

    def test_estimate_requires_charging(self):
        check(r'''
    let mut calls=vec![];
    for (charging,time,minutes) in [
        (None,Some(5),None),(Some(false),Some(5),None),
        (Some(true),None,None),(Some(true),Some(-1),None),
        (Some(true),Some(0),Some(0)),(Some(true),Some(65534),Some(65534)),
        (Some(true),Some(65535),None),(Some(true),Some(65536),None)
    ] {
        let d=Dictionary{charging,time,current:Some(1),maximum:Some(4),..Default::default()};
        verify(&d,Some(25),minutes);
        assert_eq!(d.count(c"MaxCapacity"),1);
        calls.push(d.count(c"TimeRemaining"));
    }
    eprintln!("TimeRemaining {calls:?}");
    assert_eq!(calls,[0,0,1,1,1,1,1,1]);
''')
