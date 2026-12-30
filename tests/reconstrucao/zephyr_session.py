"""Zephyr lifecycle contracts. No library loading, graphics driver or visible window."""
import unittest

from .account_choice import part
from .selecao import ROOT, pilot


SRC = ROOT / "src"
Z = SRC / "subsystems/zephyr"
MIXER = SRC / "subsystems/android/display/surface_flinger/app_layers/mixer"


def run(body, *, intercept=False):
    lifecycle = f'#[path="{Z}/lifecycle.rs"] pub mod lifecycle;'
    if intercept:
        source = (Z / "lifecycle.rs").read_text()
        source = source.replace("use std::sync::atomic::{AtomicU8, Ordering};",
                                "use crate::Interposed as AtomicU8; use std::sync::atomic::Ordering;")
        lifecycle = "pub mod lifecycle {\n" + source + "\n}"
    graphics = (SRC / "core/app/graphics.rs").read_text()
    pilot(COMMON + f"""
mod core {{
    pub mod constants {{
        #[path="{SRC}/core/constants/units/mod.rs"] pub mod units;
        pub mod android {{ #[path="{SRC}/core/constants/android/memory.rs"] pub mod memory; }}
    }}
    pub mod contracts {{ #[path="{SRC}/core/contracts/graphics.rs"] pub mod graphics; }}
    pub mod app {{pub mod graphics {{
        use super::super::contracts::graphics::*;
        use crate::subsystems::zephyr::runtime::*;
        fn presenter_backend()->std::io::Result<PresenterBackend>{{
            crate::PRESENTER.fetch_add(1,crate::SeqCst);
            Ok(PresenterBackend::SwiftAppKit)
        }}
""" + part(graphics, "pub fn session_for_pressure", "#[cfg(test)]") + """
    }}
}
mod subsystems {pub mod zephyr {
""" + lifecycle + f"""
    #[path="{Z}/runtime.rs"] pub mod runtime;
    #[path="{Z}/compositor.rs"] pub mod compositor;
}}}}
use crate::core::contracts::graphics::*;
use subsystems::zephyr::{{runtime::*,lifecycle::*,compositor::Compositor}};
""" + body)


COMMON = r"""
use std::{io,sync::{Arc,atomic::{AtomicUsize,Ordering::SeqCst}},time::{Instant,Duration}};
static PRESSURE:AtomicUsize=AtomicUsize::new(0);
static PRESENTER:AtomicUsize=AtomicUsize::new(0);
mod platforms {pub mod memory_pressure{
    pub enum PressureLevel{Normal,Warning,Critical}
    impl PressureLevel{
        pub fn current()->std::io::Result<Self>{
            crate::PRESSURE.fetch_add(1,crate::SeqCst);
            Ok(Self::Critical)
        }
    }
}}
"""


class ZephyrSession(unittest.TestCase):
    def test_demand(self):
        angle = (SRC / "core/app/activity/binder_domain/direct/angle.rs").read_text()
        stream = (SRC / "platforms/macos/unix_stream.rs").read_text()
        peek = part(stream, "pub(crate) fn first_byte(", "\n}\n") + "\n}\n"
        run(r"""
use std::{io::{Read,Write},os::{fd::AsRawFd,unix::net::UnixStream}};
mod unix_stream {
    use super::*;
    mod libc{
        use std::ffi::c_void;
        // Darwin sys/socket.h. The production adapter calls recv on our socket pair.
        pub const MSG_PEEK:i32=2;
        unsafe extern "C" {pub fn recv(fd:i32,buf:*mut c_void,n:usize,flags:i32)->isize;}
    }
""" + peek + "}\n" + part(angle, "fn requested(", "/// The linked programs")
            + "fn probe(socket:UnixStream)->io::Result<Option<GraphicsSession>>{\n"
            + part(angle, "    let want_angle =", "    let cache_enabled =") + r"""
    Ok(Some(session))
}
fn main(){
    let (tx,rx)=UnixStream::pair().unwrap();drop(tx);
    assert!(probe(rx).unwrap().is_none());
    let (mut tx,rx)=UnixStream::pair().unwrap();tx.write_all(b"X").unwrap();
    assert_eq!(probe(rx).unwrap_err().kind(),io::ErrorKind::InvalidData);
    let inactive=(PRESSURE.load(SeqCst),PRESENTER.load(SeqCst));
    let (mut tx,rx)=UnixStream::pair().unwrap();
    let mut witness=rx.try_clone().unwrap();tx.write_all(b"DX").unwrap();
    let session=probe(rx).unwrap().unwrap();
    assert_eq!(session.descriptor().backend,GraphicsBackend::AngleMetal);
    assert_eq!(session.descriptor().capabilities.shader_cache_bytes_limit,0);
    let mut bytes=[0;2];witness.read_exact(&mut bytes).unwrap();assert_eq!(&bytes,b"DX");
    assert_eq!(inactive,(0,0));
    assert_eq!((PRESSURE.load(SeqCst),PRESENTER.load(SeqCst)),(1,1));
}
""")

    def test_terminal(self):
        run(r"""
use std::sync::{Barrier,atomic::{AtomicU8,Ordering}};
// Linearize release after the old read or just before a conditional update.
// The operation itself is still the standard library's real atomic.
#[derive(Debug)]
struct Interposed(AtomicU8);
static ARMED:AtomicUsize=AtomicUsize::new(0);
impl Interposed{
    const fn new(v:u8)->Self{Self(AtomicU8::new(v))}
    fn interrupt(&self){
        if ARMED.swap(0,SeqCst)==1{self.store(LifecycleState::Released as u8,Ordering::Release);}
    }
    fn load(&self,o:Ordering)->u8{let v=self.0.load(o);self.interrupt();v}
    fn store(&self,v:u8,o:Ordering){self.0.store(v,o)}
    fn compare_exchange(&self,c:u8,v:u8,ok:Ordering,fail:Ordering)->Result<u8,u8>{
        self.interrupt();self.0.compare_exchange(c,v,ok,fail)
    }
}
fn main(){
    let gate=InitGate::new();
    assert!(gate.finish_init(false).is_err());
    let wins=AtomicUsize::new(0);
    let barrier=Barrier::new(8);
    std::thread::scope(|s|{
        for _ in 0..8{s.spawn(||{
            barrier.wait();
            if gate.try_begin_init().unwrap(){wins.fetch_add(1,SeqCst);}
        });}
    });
    assert_eq!(wins.load(SeqCst),1);
    gate.finish_init(false).unwrap();
    assert!(gate.try_begin_init().unwrap());gate.finish_init(true).unwrap();
    assert!(!gate.try_begin_init().unwrap());gate.release();assert!(gate.try_begin_init().is_err());
    for ok in [true,false]{
        let g=InitGate::new();assert!(g.try_begin_init().unwrap());
        ARMED.store(1,SeqCst);
        let result=g.finish_init(ok);
        let after=g.try_begin_init();
        println!("{ok} {result:?} {after:?}");
        assert_eq!(result.unwrap_err().from,LifecycleState::Released);
        assert_eq!(after.unwrap_err().from,LifecycleState::Released);
    }
}
""", intercept=True)

    def test_release(self):
        run(r"""
fn main(){
    use GraphicsComponent::*;
    use LifecycleState::*;
    let mut s=GraphicsSession::new(GraphicsBackend::AngleMetal,PresenterBackend::SwiftAppKit,DEFAULT_BUDGET);
    s.begin_init().unwrap();
    for c in [AngleProvider,ShaderCache,BufferPool]{
        s.transition_component(c,Initializing).unwrap();s.transition_component(c,Active).unwrap();
    }
    s.activate().unwrap();s.transition_component(ShaderCache,Released).unwrap();
    let result=s.release();
    println!("{result:?} {:?}",s.component_state(BufferPool));
    assert!(result.is_ok());
    assert_eq!(s.state(),Released);
    for c in [AngleProvider,ShaderCache,BufferPool]{assert_eq!(s.component_state(c),Released);}
    assert!(s.transition_component(Diagnostics,Initializing).is_err());
    assert_eq!(s.component_state(Diagnostics),Dormant);
    assert!(s.release().is_err());
}
""")

    def test_budget(self):
        run(r"""
fn main(){
    for backend in [GraphicsBackend::Software,GraphicsBackend::AngleMetal]{
        for limit in [0,24<<20,64<<20,128<<20]{
            let budget=ResourceBudget{max_buffer_bytes:limit,..DEFAULT_BUDGET};
            let mut s=GraphicsSession::new(backend,PresenterBackend::SwiftAppKit,budget);
            for level in [MemoryPressure::Normal,MemoryPressure::Critical,MemoryPressure::Warning,
                          MemoryPressure::Critical,MemoryPressure::Normal]{
                s.apply_pressure(level);
                let d=s.descriptor();
                assert_eq!(d.budget.max_buffer_bytes,limit);
                assert_eq!(d.capabilities.max_buffer_bytes,limit.min(64<<20));
                if level==MemoryPressure::Normal{assert_eq!(d.budget,budget);}
                if backend==GraphicsBackend::Software||level==MemoryPressure::Critical{
                    assert_eq!(d.capabilities.shader_cache_bytes_limit,0);
                }
            }
        }
    }
}
""")

    def test_opened(self):
        run(r"""
fn main(){
    use subsystems::zephyr::compositor::Path;
    use MemoryPressure::{Normal,Critical};
    let mut c=Compositor::default();
    let now=Instant::now();
    assert!(c.opened(Duration::ZERO).is_err());
    let cold=c.choose(now,Normal).unwrap();
    let mut warm=Compositor::default();
    warm.mixed_in_memory(Duration::from_millis(45));
    assert_eq!(warm.choose(now,Normal).unwrap(),Path::Open);
    warm.opened(Duration::from_millis(10)).unwrap();
    assert_eq!(warm.choose(now,Critical).unwrap(),Path::Memory);
    let delayed=warm.opened(Duration::ZERO);
    println!("{cold:?} {delayed:?}");
    assert_eq!(cold,Path::Memory);
    assert!(delayed.is_err());
    assert_eq!(warm.state(),LifecycleState::Suspended);
    assert_eq!(warm.choose(now,Normal).unwrap(),Path::Memory);
    warm.mixed_in_memory(Duration::from_millis(15));
    assert_eq!(warm.choose(now,Normal).unwrap(),Path::Gpu);
}
""")
# A real join and a controlled provider, with no GPU calls.
    def test_prepare_error(self):
        owner = part((MIXER / "mod.rs").read_text(), "pub(super) struct Mixing", "impl Mixing")
        methods = part((MIXER / "composition.rs").read_text(), "impl Mixing", "    pub(super) fn suspend")
        owner += methods.replace("pub(in super::super)", "pub(super)")
        run(r"""
mod mixer{
use super::*;
use crate::subsystems::zephyr::compositor::Path;
use std::thread::JoinHandle;
static MODE:AtomicUsize=AtomicUsize::new(0);
fn current_pressure()->MemoryPressure{MemoryPressure::Normal}
use crate::core::constants::android::memory::MIXER_TEXTURE_BYTES;
struct IosurfaceHub;
struct Slot;
struct Item<'a>(&'a str);
struct Mixer;
impl Mixer{
    fn new(_:Arc<IosurfaceHub>,_:Gpu)->Self{Self}
    fn mix(&mut self,_:&[Item<'_>],_:[i32;2])->io::Result<Arc<Slot>>{Ok(Arc::new(Slot))}
}
#[derive(Clone)]
struct Prepared;
impl Prepared{fn gpu(&self,_:u64)->io::Result<Gpu>{Ok(Gpu)}}
struct Gpu;
impl Gpu{
    fn prepare()->io::Result<Prepared>{
        match MODE.load(SeqCst){
            1=>Err(io::ErrorKind::PermissionDenied.into()),
            2=>panic!("synthetic preparation failure"),
            _=>Ok(Prepared),
        }
    }
}
mod thread{
    use super::*;
    pub struct Builder;
    impl Builder{
        pub fn new()->Self{Self}
        pub fn name(self,_:String)->Self{self}
        pub fn spawn<T:Send+'static>(self,task:impl FnOnce()->T+Send+'static)->io::Result<JoinHandle<T>>{
            if MODE.load(SeqCst)==0{return Err(io::ErrorKind::WouldBlock.into());}
            std::thread::Builder::new().spawn(task)
        }
    }
}
""" + owner + r"""
    fn suspend(&mut self){self.mixer=None;}
}
fn wait(m:&Mixing){
    let end=Instant::now()+Duration::from_secs(3);
    while !m.opening.as_ref().unwrap().is_finished(){
        assert!(Instant::now()<end);std::thread::yield_now();
    }
}
pub fn exercise(){
    let mut outcomes=vec![];
    for mode in 0..3{
        MODE.store(mode,SeqCst);
        let mut m=Mixing::new(Arc::new(IosurfaceHub));
        m.policy.mixed_in_memory(Duration::from_secs(1));
        let mut tick=m.mix(&[],[1,1]);
        if mode>0{
            assert!(tick.unwrap().is_none());
            wait(&m);tick=m.mix(&[],[1,1]);
        }
        let error=tick.err().unwrap().kind();
        assert_eq!(error,[io::ErrorKind::WouldBlock,io::ErrorKind::PermissionDenied,io::ErrorKind::Other][mode]);
        assert!(m.opening.is_none()&&m.prepared.is_none()&&m.mixer.is_none());
        outcomes.push(m.policy.state());
        if m.policy.state()!=LifecycleState::Dormant{continue;}
        MODE.store(3,SeqCst);
        assert!(m.mix(&[],[1,1]).unwrap().is_none());assert!(m.opening.is_none());
        m.policy.mixed_in_memory(Duration::from_millis(45));
        assert!(m.mix(&[],[1,1]).unwrap().is_none());wait(&m);
        assert!(m.mix(&[],[1,1]).unwrap().is_some());
        assert!(m.opening.is_none()&&m.prepared.is_some());
    }
    assert_eq!(outcomes,[LifecycleState::Dormant;3]);
}
}
fn main(){mixer::exercise()}
""")
