"""Admit a Binder observation before reading the host uptime clock."""
import unittest

from .selecao import ROOT, function, pilot


class BinderUptime(unittest.TestCase):
    def test_observers(self):
        base = ROOT / "src/subsystems/android/binder"
        sample = function((base / "offers.rs").read_text(), "sample")
        startup = (base / "startup.rs").read_text()
        for code in (sample, startup):
            self.assertIn("clock_ns(Clock::UptimeRaw)", code)
            self.assertNotIn("clock_time(", code)
        harness = r"""
mod platforms {
    #[cfg(feature = "keystore")]
    pub mod process {
        use std::{cell::Cell, io};
        thread_local! {
            pub static CALLS: Cell<u32> = const { Cell::new(0) };
            pub static FAIL: Cell<bool> = const { Cell::new(false) };
        }
        pub enum Clock { UptimeRaw }
        pub fn clock_ns(Clock::UptimeRaw: Clock) -> io::Result<i64> {
            CALLS.set(CALLS.get()+1);
            if FAIL.get() { return Err(io::ErrorKind::InvalidData.into()); }
            Ok(9_123_456_789)
        }
    }
}
mod android {
    pub mod activity {
        pub mod authority {
            pub const ATTACH_APPLICATION:u32=1;
            pub const FINISH_ATTACH_APPLICATION:u32=3;
            pub const ACTIVITY_MANAGER:&str="am";
        }
        pub mod bind {
            pub const BIND_APPLICATION:u32=2;
            pub const DESCRIPTOR:&str="app";
        }
        pub mod transaction { pub const SCHEDULE_TRANSACTION:u32=4; }
    }
}
#[derive(Clone, Copy)]
enum FixturePrincipal { HostedActivity(()), SystemServer, VisualProbe(()) }
mod parcel { pub struct Endpoint { pub pid:u32, pub principal:super::FixturePrincipal } }
mod wire {
    pub struct Reader<'a>(&'a [u8]);
    impl<'a> Reader<'a> {
        pub fn new(input:&'a [u8])->Self { Self(input) }
        pub fn interface(self,expected:&str)->Result<(),()> {
            (self.0 == expected.as_bytes()).then_some(()).ok_or(())
        }
    }
}
"""
        source = harness + sample + r"""
#[cfg(feature = "keystore")]
#[path="startup.rs"] mod startup;
fn main(){
    assert_eq!(sample(false),None);
    #[cfg(not(feature = "keystore"))]
    assert_eq!(sample(true),None);
    #[cfg(feature = "keystore")]
    {
        use platforms::process::{CALLS,FAIL};
        let from=parcel::Endpoint{pid:17,principal:FixturePrincipal::VisualProbe(())};
        let to=parcel::Endpoint{pid:3,principal:FixturePrincipal::SystemServer};
        let out=std::fs::File::create("marks").unwrap();
        let startup=startup::Startup::new(Some(out));
        assert!(startup.request(&from,&to,1,b"wrong").is_none());
        assert!(startup.request(&from,&to,7,b"am").is_none());
        assert_eq!(CALLS.get(),0);
        FAIL.set(true);
        assert_eq!(sample(true),None);
        assert!(startup.request(&from,&to,1,b"am").is_none());
        assert_eq!(CALLS.get(),2);
        FAIL.set(false);
        assert_eq!(sample(true),Some(9_123_456_789));
        startup.request(&from,&to,1,b"am").unwrap().commit();
        assert!(startup.request(&from,&to,1,b"am").is_none());
        assert_eq!(CALLS.get(),4);
        assert_eq!(std::fs::read_to_string("marks").unwrap(),"startup 17 attach 9123456789\n");
    }
}
"""
        pilot(source)
        pilot(source, lambda d: (d / "startup.rs").write_text(startup), features=("keystore",))
