"""AET-165. Private broker plan and append-only delivery without booting Android."""
import json
import tempfile
import unittest
from pathlib import Path

from .rights_cost import probe
from .selecao import ROOT, function
from .constant_modules import pilot

APP = ROOT / "src/core/app/activity"


def append_helper():
    # The isolated probe has no enclosing activity module.
    source = (APP / "gate_trace.rs").read_text()
    return function(source, "append").replace("pub(super) fn", "fn") + "\n"


def trace_program(test):
    owner = (ROOT / "src/subsystems/android/suspend_blocker.rs").read_text()
    observation = owner.split("pub(crate) struct Observation {", 1)[1].split("}", 1)[0]
    pilot(append_helper() + r'''
use std::io::{self, Write};
#[derive(Clone,Copy)]
struct Observation {''' + observation + r'''}
fn sample(generation:u64,consumers:usize,closed:bool)->Observation {
    Observation{generation,consumers,closed,resources:usize::from(consumers!=0)}
}
#[path="''' + str(APP / "broker_trace.rs") + r'''"]
mod trace;
fn main()->io::Result<()>{
''' + test + "\nOk(())}")


class BrokerWire(unittest.TestCase):
    def test_layout(self):
        self.layout(False)

    def test_role_cost(self):
        self.layout(True)

    def layout(self, measure):
        from .allocations import FRESH_COUNTER
        path = APP / "broker_layout.rs"
        self.assertTrue(path.is_file(), "production has no closed broker layout")
        pilot(FRESH_COUNTER + 'const MEASURE:bool=' + str(measure).lower() + ';' + r'''
use std::io;
#[derive(Copy,Clone,Debug,PartialEq)]
struct AdmittedApp;
impl AdmittedApp {
    fn stem(self)->&'static str {"probe"}
    fn all()->impl Iterator<Item=Self> { [Self].into_iter() }
}
#[derive(Debug, PartialEq,Clone,Copy)]
enum Principal {
    ServiceManager,SystemServer,Apexd,Health,Lmkd,AudioServer,Gatekeeper,Keystore,
    GraphicsAllocator,VisualProbe(AdmittedApp),Shell,Netd,Vold,Installd,
}
#[path="''' + str(path) + r'''"]
mod layout;
fn main()->io::Result<()> {
    use layout::Layout;
    let basic="servicemanager,system_server,apexd,hal_health_default,lmkd,lmkd,audioserver,gatekeeperd,keystore";
    for (mode,stem,n,visual) in [("install","-",24,false),("prepare","-",26,false),
                                 ("preview","probe",29,true),("window","probe",30,true)] {
        if MEASURE {
            FRESH.store(0,Relaxed);
            let roles=layout::roles(visual.then_some(AdmittedApp));
            let cost=FRESH.load(Relaxed);
            assert_eq!(cost,1+usize::from(visual),"{mode}");
            assert_eq!(roles.len(),if visual{15}else{13});
        }
        let mut header=vec![mode.to_owned(),stem.to_owned(),"/session".into()];
        let mut fields:Vec<_>=(3..3+n).map(|i|i.to_string()).collect();
        header.append(&mut fields);
        header.push("-".into());
        let plan=Layout::parse(&header)?;
        assert_eq!(plan.fds.len(),n);
        assert!(!plan.trace);
        let middle=if visual{",hal_graphics_allocator_default,visual-probe"}else{""};
        let names=plan.roles.iter().map(|(n,_)|&**n).collect::<Vec<_>>().join(",");
        assert_eq!(names,format!("{basic}{middle},shell,netd,vold,installd"));
        assert_eq!(plan.roles[1].1,Principal::SystemServer);
        assert_eq!(plan.roles[4].1,Principal::Lmkd);
        assert_eq!(plan.roles[5].1,Principal::Lmkd);
        assert_eq!(plan.mode.tag(),mode);
        for invalid in ["1","-2","3","bad"] {
            *header.last_mut().unwrap()=invalid.into();
            assert!(Layout::parse(&header).is_err());
        }
        *header.last_mut().unwrap()="77".into();
        let plan=Layout::parse(&header)?;
        assert!(plan.trace);
        assert_eq!(plan.fds.last(),Some(&77));
        header.push("90".into());
        assert!(Layout::parse(&header).is_err());
        header.pop();
        header[1]="bad".into();
        assert!(Layout::parse(&header).is_err());
        header[1]=stem.into();
        header[4]="3".into();
        assert!(Layout::parse(&header).is_err());
        header[4]="4".into();
        header.remove(6);
        assert!(Layout::parse(&header).is_err());
    }
    Ok(())
}''')

    def test_schema(self):
        self.assertTrue((APP / "broker_trace.rs").is_file(), "missing broker trace codec")
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp) / "rows"
            trace_program(r'''
    let mut file=std::fs::File::create("''' + str(output) + r'''")?;
    for (i,event) in [sample(0,0,false),sample(1,1,false),sample(1,2,false),
        sample(1,1,false),sample(1,0,false),sample(2,1,false),sample(2,0,true)].into_iter().enumerate(){
        trace::emit(&mut file,7,12,2,i as u64+1,i as u64,event)?;
    }
    trace::emit(&mut file,u64::MAX,i32::MAX,u32::MAX,u64::MAX,u64::MAX,sample(u64::MAX,64,false))?;
    for invalid in [sample(0,1,false),sample(1,1,true),sample(1,65,false),
                    Observation{generation:2,consumers:1,resources:0,closed:false}] {
        assert!(trace::emit(&mut file,7,12,2,1,0,invalid).is_err());
    }
''')
            lines = output.read_bytes().splitlines(keepends=True)
            self.assertEqual(len(lines), 8)
            self.assertTrue(all(line.endswith(b"\n") and len(line) <= 512 for line in lines))
            states = ["dormant", "active", "active", "active", "released", "active", "closed"]
            reasons = dict(dormant="never_requested", active="live_blockers",
                           released="last_consumer_left", closed="endpoint_closed")
            for i, (state, count) in enumerate(zip(states, [0, 1, 2, 1, 0, 1, 0])):
                self.assertEqual(json.loads(lines[i]), dict(
                    event="qgk.snapshot", schema=2, gate="power.suspend.blockers",
                    pid=12, launch=7, endpoint=2, sequence=i+1, monotonic_ns=i,
                    consumers=count, generation=[0, 1, 1, 1, 1, 2, 2][i],
                    resources=int(count > 0), policy="last_consumer",
                    resource="idle_sleep_assertion", state=state, reason=reasons[state]))

    def test_loss(self):
        self.assertTrue((APP / "broker_trace.rs").is_file(), "no loss-aware output")
        trace_program(r'''
    use std::cell::Cell;
    for failure in [0,1,2,3] {
        let calls=Cell::new(0);
        let clock=Cell::new(0);
        struct Writer<'a>(&'a Cell<u32>,usize);
        impl Write for Writer<'_> {
            fn flush(&mut self)->io::Result<()>{panic!()}
            fn write(&mut self,row:&[u8])->io::Result<usize>{
                self.0.set(self.0.get()+1);
                match self.1 {
                    0=>Ok(row.len()), 1=>Ok(row.len()-1),
                    _=>Err(io::ErrorKind::Interrupted.into())
                }
            }
        }
        let live=trace::Delivery::new(9,22);
        for sequence in 1..4 {
            live.report(&mut Writer(&calls,failure),2,sequence,sample(0,0,false),||{
                clock.set(clock.get()+1);
                if failure==3{Err(io::ErrorKind::Other.into())}else{Ok(5)}
            });
        }
        assert_eq!(clock.get(),if failure==0{3}else{1});
        assert_eq!(calls.get(),[3,1,1,0][failure]);
    }
''')

    def test_handoff(self):
        domain = (APP / "binder_domain/participants.rs").read_text()
        hosted = (ROOT / "src/hosted.rs").read_text()
        self.assertIn('"session-broker"', domain)
        self.assertIn('"binder-domain"', hosted)
        self.assertIn("m03::broker(rest)", hosted)
        self.assertIn("aether::activity::session_broker(rest)", hosted)
        launch = domain.split("pub(in super::super) fn launch(", 1)[1]
        self.assertLess(launch.index("Service::prepare"), launch.index("grant_trace("))
        self.assertLess(launch.index("grant_trace("), launch.index("command.spawn()"))
        source = (ROOT / "src/platforms/macos/process/mod.rs").read_text()
        start = source.index("pub(crate) unsafe fn adopt_broker_fds")
        probe(source[start:source.index("\n}", start) + 2] + r'''
    use std::os::fd::IntoRawFd;
    let open=|append|File::options().create(true).write(true).append(append).open("sink");
    let peer=tx.into_raw_fd();
    let out=open(true)?.into_raw_fd();
    // Simulate private handles inherited across exec.
    assert!(unsafe{adopt_broker_fds(&[peer,out],true)}.is_err());
    for fd in [peer,out] {assert_eq!(unsafe{libc::fcntl(fd,libc::F_SETFD,0)},0);}
    for fds in [vec![peer,peer],vec![peer,1],vec![peer,-1]]{
        assert!(unsafe{adopt_broker_fds(&fds,true)}.is_err());
    }
    for bad in [open(false)?.into_raw_fd(), File::open("sink")?.into_raw_fd()] {
        assert_eq!(unsafe{libc::fcntl(bad,libc::F_SETFD,0)},0);
        assert!(unsafe{adopt_broker_fds(&[peer,bad],true)}.is_err());
        unsafe{libc::close(bad);}
    }
    let owned=unsafe{adopt_broker_fds(&[peer,out],true)}?;
    assert_eq!(owned.len(),2);
    for fd in [peer,out] {
        assert_ne!(unsafe{libc::fcntl(fd,libc::F_GETFD)}&libc::FD_CLOEXEC,0);
    }
    drop(owned);
    for fd in [peer,out] {
        assert_eq!(unsafe{libc::fcntl(fd,libc::F_GETFD)},-1);
    }
''')


    def test_roundtrip(self):
        from .broker_reader import BrokerReader, CASES
        mac = ROOT / "src/platforms/macos"
        owner = ROOT / "src/subsystems/android/suspend_blocker.rs"
        producer = "mod platforms {\n" + "".join(
            f'#[path={json.dumps(str(mac / (name + ".rs")))}] pub mod {name};\n'
            for name in ("core_foundation", "idle_sleep")
        ) + "}\n"
        producer += f'#[path={json.dumps(str(owner))}] mod owner;\n'
        producer += f'#[path={json.dumps(str(APP / "broker_trace.rs"))}] mod trace;\n'
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "native.jsonl"
            producer += 'const PATH:&str=' + json.dumps(str(path)) + ';\n'
            pilot(producer + append_helper() + r'''
use owner::{Observation, ObservedBlockers};
use std::{fs::File, io::{self, Write}};
fn main()->io::Result<()>{
    let output=File::options().append(true).create_new(true).open(PATH)?;
    let delivery=trace::Delivery::new(u64::MAX, std::process::id() as i32);
    let open=|ordinal| {
        let mut sequence=0;
        let file=&output;
        let sink=&delivery;
        ObservedBlockers::new(move |event|{
            sequence+=1;
            sink.report(&mut &*file,ordinal,sequence,event,||Ok(1000));
        })
    };
    let mut active=open(2);
    let idle=open(3);
    active.change(true,b"a")?;
    active.change(true,b"a")?;
    active.change(true,b"b")?;
    active.change(false,b"a")?;
    active.change(false,b"b")?;
    active.change(true,b"c")?;
    drop(active);
    drop(idle);
    Ok(())
}
''')
            raw = path.read_bytes()
            self.assertEqual(len(raw.splitlines()), 9)
            reader = CASES + "\nconst INPUT:&str=include_str!(" + json.dumps(str(path)) + ");\n"
            reader += r'''
#[test]
fn native_roundtrip() {
    let s=load(INPUT,Run::Live);
    for _ in 0..2 {
        let (tree, summary)=gates::tree_with_suspend(&s);
        let g=tree.iter().find(|g|g.definition.id==ID).unwrap();
        assert_eq!((g.state,g.activations),(State::Released,2));
        assert_eq!((summary.partial,summary.consumers,summary.resources),(false,0,0));
        assert_eq!(summary.endpoints.len(),2);
        for e in &summary.endpoints {
            assert!(e.closed && e.complete);
            assert_eq!(e.launch,u64::MAX);
            assert_eq!((e.sequence,e.generation),match e.endpoint {
                2=>(7,2),3=>(2,0),_=>panic!()
            });
        }
        let records=records::session(&s,9);
        assert_eq!(records.len(),9);
        assert!(records.iter().all(|r|r.gate()==Some(ID)));
    }
    let missing:String=INPUT.split_inclusive('\n').enumerate()
        .filter_map(|(i,row)|(i!=3).then_some(row)).collect();
    let broken=load(&missing,Run::Live);
    let (_,summary)=gates::tree_with_suspend(&broken);
    assert!(summary.partial);
    assert_eq!(summary.state,State::Unknown);
}
'''
            BrokerReader().run_case("native_roundtrip", cases=reader)
            self.assertEqual(path.read_bytes(), raw)

    def test_parent_order(self):
        hosted = (ROOT / "src/hosted.rs").read_text()
        ingress = hosted.split('"session-broker" =>', 1)[1].split('"binder-domain" =>', 1)[0]
        self.assertNotIn("follow_parent()", ingress)
        self.assertIn('"binder-domain" => match aether::execution::process::follow_parent()', hosted)
        child = (APP / "session_broker.rs").read_text().split("unsafe fn session_broker", 1)[1]
        self.assertEqual(child.count("process::follow_parent()?"), 1)
        self.assertLess(child.index("adopt_broker_fds("), child.index("follow_parent()"))
        self.assertLess(child.index("follow_parent()"), child.index("private_display("))
