"""Use the real display clock consumers with deterministic host results."""
import unittest

from .display_mount import block
from .selecao import ROOT, function, pilot


class DisplayClock(unittest.TestCase):
    def test_errors(self):
        root = ROOT / "src/subsystems/android/display"
        focus = (root / "input_dispatcher/focus.rs").read_text()
        renderer = root / "surface_flinger"
        metrics = (renderer / "presentation/metrics.rs").read_text()
        endpoint = (renderer / "endpoint.rs").read_text()
        cancel = block(focus, "    pub(super) fn cancel_gesture(")
        now = function(metrics, "now")
        idle = block(endpoint, "    fn idle(")
        # Extract the intact listener loop between snapshot selection and input polling.
        notifications = idle[idle.index("let mut dead = Vec::new();"):idle.index("// Publish this turn")]
        for code in (cancel, now, notifications):
            self.assertIn("clock_ns(Clock::Monotonic)", code)
        pilot(r"""
mod platforms {
    pub mod process {
        use std::{cell::Cell, io};
        thread_local! {
            pub static FAIL: Cell<bool> = const { Cell::new(true) };
            pub static CALLS: Cell<u32> = const { Cell::new(0) };
        }
        pub enum Clock { Monotonic }
        pub fn clock_ns(Clock::Monotonic: Clock) -> io::Result<i64> {
            CALLS.set(CALLS.get()+1);
            if FAIL.get() { return Err(io::ErrorKind::InvalidData.into()); }
            Ok(7_123_456_789)
        }
    }
}
mod display {
    use std::{io, time::Instant};
    use crate::platforms::process::{Clock, clock_ns, CALLS, FAIL};
    #[derive(Default)]
    struct Origin { event_time:i64, event_id:u32 }
    #[derive(Default)]
    struct Motion { origin:Origin, action:u32 }
    enum Outgoing { Motion(Motion) }
    struct Connection { active_motion:Option<Motion>, sent:u32 }
    impl Connection {
        fn dispatcher_id()->io::Result<u32>{assert!(!FAIL.get()); Ok(8)}
        fn send(&mut self, Outgoing::Motion(m):&Outgoing, _:Instant)->io::Result<()> {
            assert_eq!((m.action, m.origin.event_id, m.origin.event_time), (3,8,7_123_456_789));
            self.sent+=1;
            Ok(())
        }
""" + cancel + "\n}\n" + now + r"""
    const WINDOW_INFOS_CHANGED:u32=1;
    fn encode_update(_:(),_:&(),id:u64,timestamp:i64)->(u64,i64) { (id,timestamp) }
    struct Windows { windows:() }
    impl Windows { fn scene(&self)->&Self {self} }
    #[derive(Default)]
    struct Listener { offered:Option<u64>, sent:Option<((),(),u64)> }
    impl Listener { fn current(&self,_:(),_:&())->bool{false} }
    struct Binder(u32);
    impl Binder {
        fn notify_parcel(&mut self,_:u32,_:u32,msg:(u64,i64))->io::Result<()> {
            assert_eq!(msg,(1,7_123_456_789));
            self.0+=1;
            Ok(())
        }
    }
    struct Service {
        binder:Binder, windows:Windows, listeners:std::collections::BTreeMap<u32,Listener>,
        update_id:u64, retry_update:bool
    }
    impl Service {
        fn remove(&self,_:u32,_:bool){ panic!() }
        fn notify(&mut self) {
            let snapshot=();
""" + notifications + r"""
        }
    }
    pub fn run(){
        let mut c=Connection{active_motion:None,sent:0};
        c.cancel_gesture().unwrap();
        assert_eq!(CALLS.get(),0);
        c.active_motion=Some(Motion::default());
        assert_eq!(c.cancel_gesture().unwrap_err().kind(),io::ErrorKind::InvalidData);
        assert!(c.active_motion.is_none() && c.sent==0);
        assert_eq!(now().unwrap_err().kind(),io::ErrorKind::InvalidData);
        let mut s=Service{binder:Binder(0),windows:Windows{windows:()},listeners:Default::default(),
                          update_id:1,retry_update:false};
        s.listeners.insert(7, Listener::default());
        s.notify();
        assert!(s.retry_update && s.listeners[&7].offered.is_none() && s.listeners[&7].sent.is_none());
        assert_eq!((s.update_id,s.binder.0,CALLS.get()),(1,0,3));
        FAIL.set(false);
        s.retry_update=false;
        s.notify();
        s.notify();
        assert!(!s.retry_update);
        assert_eq!(s.listeners[&7].offered,Some(1));
        assert_eq!((s.update_id,s.binder.0,CALLS.get()),(2,1,4));
        c.active_motion=Some(Motion::default());
        c.cancel_gesture().unwrap();
        assert_eq!(c.sent,1);
        assert_eq!(now().unwrap(),7_123_456_789);
        assert_eq!(CALLS.get(),6);
    }
}
fn main(){display::run()}
""")
