"""R165-COST3/4. Count transitions in private probes without timing or changing the product."""
import json
import unittest
from unittest.mock import patch

from . import health_cost, suspend_broker
from .broker_wire import APP, append_helper
from .constant_modules import pilot
from .unix_retire import module


def once(source, old, new):
    if source.count(old) != 1:
        raise AssertionError(f"ambiguous or missing probe point: {old}")
    return source.replace(old, new)


def health_program():
    source = health_cost.instrument(False)
    # Observe completed ownership changes before teardown, on both paths.
    for point in ("self.callbacks.push(handle);", "self.trim();"):
        source = health_cost.insert_after(source, point, """
        STORAGE.with_borrow_mut(|v| v.push((self.callbacks.len(), self.callbacks.capacity())));""")
    release = "self.callbacks = Vec::new();"
    source = once(source, release, "if !RETAIN.get() { " + release + " }")
    return source + health_cost.HARNESS[:health_cost.HARNESS.index("fn exercise(")] + HEALTH


HEALTH = r"""
thread_local! {
    static RETAIN:Cell<bool> = const {Cell::new(false)};
    static STORAGE:RefCell<Vec<(usize,usize)>> = RefCell::default();
}

fn residue(storage:&[(usize,usize)]) -> Option<usize> {
    storage.iter().find(|&&(len,cap)| len==0 && cap!=0).map(|s|s.1)
}

fn growth(storage:&[(usize,usize)], start:usize) -> usize {
    let mut prior=start;
    let mut count=0;
    for &(_,capacity) in storage {
        count+=usize::from(capacity>prior);
        prior=capacity;
    }
    count
}

fn cycle(service:&mut impl Service, n:u32, death:bool) -> (Work,Vec<(usize,usize)>) {
    for id in 1..=n {
        assert_eq!(call(service,REGISTER_CALLBACK,Some(id)),0);
    }
    assert_eq!(call(service,REGISTER_CALLBACK,Some(n)),0);
    for id in 1..=n {
        if death { service.died(id.into()); }
        else { assert_eq!(call(service,UNREGISTER_CALLBACK,Some(id)),0); }
    }
    let work=WORK.with(RefCell::take);
    let storage=STORAGE.with(RefCell::take);
    let ids=(1..=n).collect::<Vec<_>>();
    assert_eq!(work.watches,ids);
    assert_eq!(work.released,(1..=n).map(|id|(id,death)).collect::<Vec<_>>());
    assert_eq!(work.calls.iter().map(|c|c.0).collect::<Vec<_>>(),
               (1..=n).chain([n]).collect::<Vec<_>>());
    assert_eq!((work.reads,work.acquired,work.dropped),(n as usize+1,1,1));
    let n=n as usize;
    assert_eq!(storage.iter().map(|s|s.0).collect::<Vec<_>>(),
               (1..=n).chain((0..n).rev()).collect::<Vec<_>>());
    let peak=storage[n-1].1;
    assert!(peak>=n);
    assert!(storage[n..2*n-1].iter().all(|s| s.1==peak));
    (work,storage)
}

fn main() {
    for n in [1u32,2,17] {
        let mut direct=Health::new(&Clients);
        RETAIN.set(false);
        SAMPLES.set(0);
        let baseline=[cycle(&mut direct,n,false),cycle(&mut direct,n,true)];
        assert_eq!(SAMPLES.get(),0);
        let mut reference=None;
        for retain in [false,true] {
            RETAIN.set(retain);
            SAMPLES.set(0);
            let mut journal=Journal::default();
            let mut rows=Vec::new();
            let mut owner=Observed::new(Health::new(&Clients),|s|{
                rows.push((s.generation,s.consumers,s.resources));
                emit(&mut journal,s,rows.len() as u64,42).unwrap();
            });
            let mut expected=vec![(0u64,0usize,0usize)];
            let mut grows=[0;2];
            for (i,(work,storage)) in baseline.iter().enumerate() {
                let initial=owner.health.callbacks.capacity();
                let (observed,actual)=cycle(&mut owner,n,i==1);
                grows[i]=growth(&actual,initial);
                assert_eq!(work,&observed);
                assert_eq!(residue(storage),None);
                if retain {
                    assert_eq!(residue(&actual),Some(actual[n as usize-1].1));
                } else {
                    assert_eq!(storage,&actual);
                    assert_eq!(residue(&actual),None);
                }
                let n=n as usize;
                for count in (1..=n).chain((0..n).rev()) {
                    expected.push((i as u64+1,count,usize::from(count>0)));
                }
            }
            let idle=owner.health.callbacks.capacity();
            assert_eq!(rows,expected);
            assert_eq!(SAMPLES.get(),expected.len()+2);
            assert_eq!(journal.writes,expected.len());
            assert!(grows[0]>0);
            assert_eq!(grows[1],if retain {0} else {grows[0]});
            println!("health n={n} retain={retain} growth={grows:?} samples={} writes={} bytes={} peak_slots={} idle_slots={}",
                SAMPLES.get(),journal.writes,journal.bytes.len(),baseline[0].1[n as usize-1].1,
                idle);
            if let Some(bytes)=reference.take() {
                assert_eq!(journal.bytes,bytes);
            } else { reference=Some(journal.bytes); }
        }
    }
}
"""


def broker_program():
    # Reuse the real endpoint extraction; intercept only the handoff to rustc.
    with patch.object(suspend_broker, "pilot") as build:
        suspend_broker.run(SUSPEND)
        build.assert_called_once()
        source, = build.call_args.args
    owner = suspend_broker.ANDROID / "suspend_blocker.rs"
    code = health_cost.insert_after(owner.read_text(), "let count = self.owner.names.len();",
        "if count > 0 && count == self.consumers && crate::EXTRA.load(std::sync::atomic::Ordering::SeqCst) { self.publish(false); }")
    source = once(source, f"#[path={json.dumps(str(owner))}] pub mod suspend_blocker;",
                  "pub mod suspend_blocker {\n" + code + "\n}")
    source = once(source, "LIVE.fetch_add", "CREATED.fetch_add(1,SeqCst);LIVE.fetch_add")
    source = once(source, "LIVE.fetch_sub", "RELEASED.fetch_add(1,SeqCst);LIVE.fetch_sub")
    policy = (suspend_broker.ANDROID / "binder/policy/access.rs").read_text().replace(
        "pub(in super::super)", "pub(super)")
    section = suspend_broker.section
    methods = (section(policy, "pub(super) struct Policy", "    pub(super) fn context_manager")
               + section(policy, "    pub(super) fn suspend_blocker", "    pub(super) fn change_keystore_user")
               + section(policy, "    fn query(", "/// Check the property access"))
    helper = (append_helper() + f"#[path={json.dumps(str(APP / 'broker_trace.rs'))}] mod trace;\n"
              + "use crate::core::constants::android::identity::SYSTEM_UID;\n" + methods + POLICY)
    source = once(source, "struct Authority{members:Members}", helper)
    source = once(source, "mod platforms {pub mod idle_sleep {",
                  "mod platforms {" + module() + "pub mod idle_sleep {")
    source = once(source, section(source, "    fn authorize_suspend_blocker(", "\n}"), """
    fn authorize_suspend_blocker(&self,role:FixturePrincipal)->io::Result<()>{
        CHECKS.fetch_add(1,SeqCst);
        assert!(self.policy.lock().unwrap().suspend_blocker(role)?);
        Ok(())
    }""")
    source = once(source, "let authority=Authority{members:Members};", """
    let (channel,mut peer)=UnixStream::pair().unwrap();
    peer.write_all(&[1;12]).unwrap();
    peer.shutdown(Shutdown::Write).unwrap();
    let authority=Authority{members:Members,policy:Mutex::new(Policy::new(channel).unwrap())};""")
    source = once(source, "    (result,answer)", """
    drop(authority);
    check_queries(peer);
    (result,answer)""")
    journal = section(health_cost.HARNESS, "#[derive(Default)]\nstruct Journal", "fn exercise(")
    return source + journal + """
static CREATED:AtomicUsize=AtomicUsize::new(0);
static RELEASED:AtomicUsize=AtomicUsize::new(0);
static EXTRA:AtomicBool=AtomicBool::new(false);
"""


POLICY = r"""
use std::{io::ErrorKind,time::Duration};
struct Authority{members:Members,policy:Mutex<Policy>}
impl FixturePrincipal {
    fn uid(self)->u32{ assert!(matches!(self,Self::SystemServer)); 1000 }
    fn context(self)->&'static str{"u:r:system_server:s0"}
}
fn check_queries(mut peer:UnixStream) {
    for _ in 0..4 {
        for access in ["u:object_r:hal_system_suspend_service:s0 service_manager find",
                       "u:r:system_suspend:s0 binder call","u:r:system_suspend:s0 binder transfer"] {
            let mut len=[0;2];
            peer.read_exact(&mut len).unwrap();
            let mut payload=vec![0;u16::from_le_bytes(len) as usize];
            peer.read_exact(&mut payload).unwrap();
            assert_eq!(payload,format!("u:r:system_server:s0 {access}").as_bytes());
        }
    }
    assert_eq!(peer.read(&mut [0]).unwrap(),0);
}
"""


SUSPEND = r"""
    // A, duplicate A, B, release A and B, lockout, enable twice, EOF.
    let input=[42,0,0,0,15,1,65,15,1,65,15,1,66,16,1,65,16,1,66,17,0,18,0,18,0];
    let expected=[(0,0,0,false),(1,1,1,false),(1,2,1,false),(1,1,1,false),
                  (1,0,0,false),(2,1,1,false),(2,0,0,false),(2,0,0,true)];
    for (enabled,extra) in [(false,false),(true,false),(true,true)] {
        EXTRA.store(extra,SeqCst);
        let journal=Mutex::new(Journal::default());
        let clocks=AtomicUsize::new(0);
        let delivery=trace::Delivery::new(7,42);
        let record:&Observer=&|index,seq,event|{
            observer(index,seq,event);
            delivery.report(&mut *journal.lock().unwrap(),index,seq,event,
                            ||Ok(clocks.fetch_add(1,SeqCst) as i64));
        };
        let (result,acks)=execute(2,SystemServer,enabled.then_some(record),&input,false);
        result.unwrap();
        assert_eq!(acks,[0;8]);
        assert_eq!(CHECKS.swap(0,SeqCst),4);
        assert_eq!(CREATED.swap(0,SeqCst),2);
        assert_eq!(RELEASED.swap(0,SeqCst),2);
        assert_eq!(LIVE.load(SeqCst),0);
        let rows=std::mem::take(&mut *rows.lock().unwrap());
        let journal=journal.into_inner().unwrap();
        assert_eq!(clocks.load(SeqCst),rows.len());
        assert_eq!(journal.writes,rows.len());
        assert_eq!(journal.bytes.iter().filter(|&&b| b==b'\n').count(),rows.len());
        println!("suspend enabled={enabled} extra={extra} acks=8 queries=12 writes={} bytes={}",
                 journal.writes,journal.bytes.len());
        if !enabled {
            assert!(rows.is_empty() && journal.bytes.is_empty());
            continue;
        }
        let mut actual=Vec::new();
        for (i,(endpoint,seq,g,c,r,closed,live)) in rows.into_iter().enumerate() {
            assert_eq!((endpoint,seq,live),(3,i as u64+1,r));
            actual.push((g,c,r,closed));
        }
        let discrepancy=(actual!=expected).then_some(actual.len());
        if extra {
            assert_eq!(discrepancy,Some(9));
            assert_eq!(actual.remove(2),expected[1]);
        } else {
            assert_eq!(discrepancy,None);
        }
        assert_eq!(actual,expected);
    }
"""


class ObservationControls(unittest.TestCase):
    def test_health_reactivation(self):
        pilot(health_program())

    def test_suspend_accounting(self):
        pilot(broker_program())
