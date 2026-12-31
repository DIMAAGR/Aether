"""Mount the production compositor turn with inert platform edges, no window or guest.

Scene, authority, focus, input wire, presentation, submission and the host's pure
state machine are the real files. Binder, descriptors and surfaces are counters."""
from pathlib import Path
import re
import subprocess
import tempfile

from .selecao import ROOT
from .constant_modules import CORE
from .binder_export import local_binder

ANDROID = ROOT / "src/subsystems/android"
DISPLAY = ANDROID / "display"
HUB = ROOT / "src/platforms/macos/iosurface_hub"
WINDOW = ROOT / "src/platforms/macos/window"


def between(text, start, stop):
    at = text.index(start)
    return text[at:text.index(stop, at)]


def block(text, start):
    """One item or method, up to the closing brace at its own indentation."""
    at = text.index(start)
    line = text.rfind("\n", 0, at) + 1
    margin = re.match(" *", text[line:])[0]
    return text[line:text.index("\n" + margin + "}", at) + len(margin) + 2]


PLATFORMS = r'''
pub mod process {
    pub enum Clock { Monotonic }
    pub fn clock_ns(_: Clock) -> std::io::Result<i64> {
        Ok(1_000_000_000 + crate::TIME.fetch_add(1000, crate::Relaxed) as i64)
    }
    pub fn entropy(b: &mut [u8]) -> std::io::Result<()> { b.fill(7); Ok(()) }
}
pub mod fd_events {
    use std::os::fd::BorrowedFd;
    pub struct Interest<'a> { pub fd: BorrowedFd<'a>, pub read: bool, pub write: bool }
    pub struct Ready { pub read: bool, pub hangup: bool, pub error: bool, pub invalid: bool }
    pub fn poll_one(_: Interest, _: Option<std::time::Duration>) -> std::io::Result<Ready> {
        Ok(Ready { read: false, hangup: false, error: false, invalid: false })
    }
}
pub mod packet_stream {
    use std::{cell::RefCell, io, os::fd::{AsFd, BorrowedFd}, rc::Rc};
    pub struct PacketStream(pub Rc<RefCell<Vec<Vec<u8>>>>, pub std::fs::File);
    pub struct Packet { pub size: usize, pub count: usize }
    impl AsFd for PacketStream { fn as_fd(&self) -> BorrowedFd<'_> { self.1.as_fd() } }
    impl PacketStream {
        pub fn receive(&self, _: &mut [u8], _: bool) -> io::Result<Option<Packet>> {
            Err(io::ErrorKind::WouldBlock.into())
        }
        pub fn send(&self, b: &[u8]) -> io::Result<usize> {
            self.0.borrow_mut().push(b.to_owned()); Ok(b.len())
        }
    }
}
pub mod unix_rights {
    // One marker byte, as sendmsg writes. The right itself is only counted.
    use std::{fs::File, io::{self, Write}, os::{fd::BorrowedFd, unix::net::UnixStream}};
    fn mark(fd: BorrowedFd<'_>, kind: u8, n: usize) -> io::Result<()> {
        crate::RIGHTS.fetch_add(n, crate::Relaxed);
        UnixStream::from(fd.try_clone_to_owned()?).write_all(&[kind])
    }
    pub fn send_marked_file(fd: BorrowedFd<'_>, _: &File) -> io::Result<()> { mark(fd, 1, 1) }
    pub fn send_modal_files(fd: BorrowedFd<'_>, _: &File, _: &File) -> io::Result<()> { mark(fd, 3, 2) }
}
pub mod memory { pub mod file {
    use std::{fs::File, io, os::unix::fs::FileExt};
    pub fn readonly_shm(_: &File, _: u64) -> io::Result<bool> { Ok(true) }
    pub struct Pixels(File, Vec<u32>);
    impl Pixels {
        pub fn source(f: &File, _: u64) -> io::Result<Self> { Ok(Self(f.try_clone()?, Vec::new())) }
        pub fn canvas(f: &File, bytes: u64) -> io::Result<Self> {
            Ok(Self(f.try_clone()?, vec![0; bytes as usize / 4]))
        }
        pub fn read(&self, at: usize, out: &mut [u32]) {
            for (i, word) in out.iter_mut().enumerate() {
                let mut b = [0; 4];
                let _ = self.0.read_at(&mut b, ((at + i) * 4) as u64);
                *word = u32::from_ne_bytes(b);
            }
        }
        pub fn pixels(&mut self) -> &mut [u32] { &mut self.1 }
    }
    pub fn shared_memory(_: u64, reader: bool) -> io::Result<(File, Option<File>)> {
        crate::MEMORY.fetch_add(1, crate::Relaxed);
        let f = File::open("/dev/null")?;
        let r = reader.then(|| f.try_clone()).transpose()?;
        Ok((f, r))
    }
} }
'''

BINDER = r'''
pub mod wire;
const TYPE_FD: u32 = 0x6664_2a85;
pub struct Parcel { pub bytes: Vec<u8>, pub offsets: Vec<u64> }
impl Parcel { pub fn new(bytes: Vec<u8>, offsets: Vec<u64>) -> Self { Self { bytes, offsets } } }
pub mod host_service {
    use super::{Parcel, wire::Writer};
    use std::{cell::RefCell, io};
    const TYPE_BINDER: u32 = 0x7362_2a85;
    #[derive(Clone, Copy)]
    pub(crate) enum Stability { System = 0b001100 }
    #[derive(Default)]
    pub struct HostService { pub sent: RefCell<Vec<(u32, u32, Parcel)>> }
    impl HostService {
        pub fn notify_parcel(&self, h: u32, code: u32, p: Parcel) -> io::Result<()> {
            self.sent.borrow_mut().push((h, code, p)); Ok(())
        }
        pub fn watch(&self, _: u32, _: u64) -> io::Result<()> { Ok(()) }
        pub fn forget(&self, _: u32, _: u64, _: bool) -> io::Result<()> { Ok(()) }
        pub fn retain(&self, handle: u32) -> io::Result<HeldHandle<'_>> { Ok(HeldHandle(self, handle)) }
    }
    pub struct HeldHandle<'a>(&'a HostService, u32);
    impl HeldHandle<'_> { pub fn handle(&self) -> u32 { self.1 } }
'''

VSYNC = r'''
mod vsync {
    pub fn max_acquired_buffers(_: Refresh) -> i32 { 1 }
    pub struct Events;
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct Refresh;
    impl Refresh {
        pub const DEFAULT: Self = Self;
        pub const fn period(self) -> i64 { 16_666_667 }
        pub fn hz(self) -> f32 { 60. }
    }
}
'''


def hub():
    """The real names, grace table and lookup. A surface is a counted identity."""
    facade, publication, relay = ((HUB / f"{name}.rs").read_text()
                                  for name in ("mod", "publication", "relay"))
    return (r'''
use std::{collections::{HashMap, VecDeque}, fs::File, io, time::{Duration, Instant},
    sync::{Arc, Condvar, Mutex}};
'''
            + between(facade, "pub(crate) const IOSURFACE_MAGIC", "const MACH_PORT_RIGHT_RECEIVE")
            + block(facade, "#[repr(C)]\n#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\npub(crate) struct SlotMeta")
            + "\n" + between(facade, "type Key =", "impl Drop for HubState")
            + r'''
#[derive(Default)]
pub struct Ended(pub Mutex<Vec<SlotMeta>>);
pub(crate) struct Slot { meta: SlotMeta, ended: Arc<Ended> }
impl std::fmt::Debug for Slot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "Slot") }
}
impl Drop for Slot { fn drop(&mut self) { self.ended.0.lock().unwrap().push(self.meta); } }
impl Slot {
    pub(crate) fn meta(&self) -> SlotMeta { self.meta }
    pub(crate) fn pixels(&self, _: i32) -> io::Result<Arc<File>> {
        crate::MEMORY.fetch_add(1, crate::Relaxed);
        Ok(Arc::new(File::open("/dev/null")?))
    }
}
#[derive(Default)]
struct Shared { state: Mutex<HubState>, registered: Condvar }
#[derive(Default)]
pub(crate) struct IosurfaceHub { shared: Arc<Shared>, pub ended: Arc<Ended> }
impl IosurfaceHub {
    pub fn register(&self, meta: SlotMeta) {
        assert!(valid_meta(&meta));
        let slot = Arc::new(Slot { meta, ended: Arc::clone(&self.ended) });
        assert!(self.shared.state.lock().unwrap().slots.insert(key(&meta), slot).is_none());
        self.shared.registered.notify_all();
    }
    pub fn retire(&self, meta: SlotMeta) {
        self.shared.state.lock().unwrap().retired.push_back((key(&meta), Instant::now()));
    }
    pub fn elapse(&self) {
        let gone = self.shared.state.lock().unwrap().expired(Instant::now() + RETIRED_GRACE);
        drop(gone);
    }
    pub fn live(&self) -> usize { self.shared.state.lock().unwrap().slots.len() }
'''
            + block(relay, "pub(super) fn registered(").replace("pub(super) ", "")
            + "\n" + block(publication, "    pub(crate) fn resolve(") + "\n}\n"
            + block(publication, "pub(crate) fn valid_meta(") + "\n"
            + between(publication, "/// What an Android buffer says", "impl IosurfaceHub"))


def facade():
    source = (DISPLAY / "surface_flinger/mod.rs").read_text()
    constants = "\n".join(re.findall(r"^(?:pub\(super\) )?const \w+: .*?;$", source, re.M))
    return (r'''
mod submission;
mod query;
mod app_layers;
mod picture;
mod presentation;
use query::unlatched_stats;
use crate::core::constants::android::{
    binder::{PING, INTERFACE},
    identity::FIRST_APPLICATION_UID,
    interfaces::SURFACE_COMPOSER as LEGACY,
    parcel::{EX_BAD_PARCELABLE, EX_ILLEGAL_STATE, EX_SECURITY,
             EX_SERVICE_SPECIFIC, EX_UNSUPPORTED_OPERATION},
};
use super::{DisplayConfiguration, DisplayView, SharedSlot, scene, scene_wire, HostedWindows,
    WindowManager, window_authority::WindowAuthority};
use crate::android::{admission::AdmittedApp, visual_fixture::VisualFixture};
use crate::{platforms::process::{Clock, clock_ns}, subsystems::android::binder::{Parcel,
    host_service::{Call, HostService, push_binder}, wire::{Reader, Writer}}};
use presentation::Queue;
use std::{collections::BTreeMap, io, os::fd::AsFd, os::unix::net::UnixStream};
''' + constants + "\n" + between(source, "enum WindowSlot<'a>", "#[test]")
            + "impl Listener {\n" + block((DISPLAY / "surface_flinger/endpoint.rs").read_text(),
                                          "    pub(super) fn current(") + "\n}\n"
            + "pub fn run() { presentation::reconstrucao::run() }\n")


def display():
    source = (DISPLAY / "mod.rs").read_text()
    return (r'''
mod geometry;
mod compatibility { pub(super) const SCALES: [(i64, f32); 1] = [(1, 0.5)]; }
mod input_dispatcher;
mod input_message;
pub(super) const VIRTUAL_KEYBOARD_ID: i32 = -1;
mod scene;
mod scene_wire;
mod surface_flinger;
mod window_authority;
mod window_focus;
mod window_session { pub const TYPE_BASE_APPLICATION: i32 = 1; }
pub fn run() { surface_flinger::run() }
use std::{io, sync::{Arc, Mutex}};
pub(crate) struct VsyncReceipt(Arc<Mutex<Option<io::Result<()>>>>);
pub(crate) use crate::platforms::iosurface_hub::Slot as SharedSlot;
pub struct HostedWindows;
pub struct DisplayView { pub configuration: Option<DisplayConfiguration>, pub reads: std::cell::Cell<usize> }
impl DisplayView {
    fn configuration(&self) -> Option<DisplayConfiguration> {
        self.reads.set(self.reads.get() + 1); self.configuration
    }
}
/// Only the channel lookup of the real manager. The scene decides who may ask.
pub struct WindowManager<'a, B> {
    pub(super) connections: std::collections::BTreeMap<scene::LayerId, input_dispatcher::Connection>,
    pub(super) owner: &'a B,
}
impl<B> WindowManager<'_, B> {
    fn target_connection(&mut self, w: &scene::InputWindow) -> io::Result<&mut input_dispatcher::Connection> {
        self.connections.get_mut(&w.layer).ok_or(io::ErrorKind::PermissionDenied.into())
    }
    fn immersive(&self, _: scene::LayerId) -> bool { false }
    fn has_session(&self, _: u32, _: u32) -> bool { true }
    fn opacity(&self, _: scene::LayerId, _: u32, _: u32) -> Option<bool> { Some(true) }
}
''' + VSYNC + between(source, "/// Immutable native orientation", "/// One startup handoff"))


ROOT_SOURCE = r'''
#![allow(dead_code, unused_imports, unused_variables, private_interfaces, unfulfilled_lint_expectations)]
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
#[global_allocator]
static ALLOCATOR: Counter = Counter;
static FRESH: AtomicUsize = AtomicUsize::new(0);
static TIME: AtomicUsize = AtomicUsize::new(1);
static RIGHTS: AtomicUsize = AtomicUsize::new(0);
static MEMORY: AtomicUsize = AtomicUsize::new(0);
static WALKS: AtomicUsize = AtomicUsize::new(0);
static PROJECTIONS: AtomicUsize = AtomicUsize::new(0);
static WRITES: AtomicUsize = AtomicUsize::new(0);
fn counted<T>(x: &mut T) -> &mut T { WRITES.fetch_add(1, Relaxed); x }
struct Counter;
// SAFETY: every call is forwarded unchanged to System, which owns the block.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { FRESH.fetch_add(1, Relaxed); unsafe { System.alloc(l) } }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { unsafe { System.realloc(p, l, n) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
}
mod platforms;
mod window { pub(crate) mod pacing; pub(crate) mod state; }
mod subsystems { pub mod android {
    pub mod binder;
    pub mod display;
    pub mod visual_fixture;
    pub mod admission {
        pub struct AdmittedApp(pub &'static str);
        impl AdmittedApp {
            pub fn package(&self) -> &str { self.0 }
            pub fn is(&self, _: super::visual_fixture::VisualFixture) -> bool { false }
            pub fn visual_package(_: &str) -> bool { true }
        }
    }
    pub mod graphics_allocator {
        GRAPHIC_BUFFER_DECLARATION
        pub const RGB_565: i32 = 4;
        pub const USAGES: i64 = 0xb33;
        pub fn pixel_bytes(f: i32) -> Option<u64> { matches!(f, 1 | 2).then_some(4) }
        pub fn authorized_producer(uid: u32, _: &[u8]) -> bool { uid == 10009 }
    }
} }
use subsystems::android;
fn main() { android::display::run() }
'''

# What a driver inside presentation needs to open real windows and submit frames.
KIT = r'''
use super::*;
use crate::platforms::{iosurface_hub::{IosurfaceHub, SlotMeta, IOSURFACE_MAGIC}, packet_stream::PacketStream};
use crate::subsystems::android::display::{input_dispatcher::Connection, window_authority::AppWindow, scene};
use crate::{FRESH, MEMORY, PROJECTIONS, RIGHTS, Relaxed, WALKS};
use std::{cell::RefCell, rc::Rc};
type Sent = Rc<RefCell<Vec<Vec<u8>>>>;
const UID: u32 = 10009;
const PID: u32 = 84;
const PACKAGE: &str = "dev.aether.synthetic";
const FULL: [i32; 2] = [1080, 2400];
fn sink(w: AppWindow, extent: [i32; 2], dialog: Option<scene::Dialog>) -> scene::InputSink {
    scene::InputSink { uid: UID, pid: PID, name: "w".into(), config: 0, scale: 1.,
        endpoint: scene::Endpoint::Channel(scene::Channel { flags: 0, extent, panel: dialog.is_some(),
            dialog, home_application: false, managed_popup: None, occlusion: 0, package: PACKAGE.into(),
            handles: [0; 3], application: "a".into(), crop: w.container }) }
}
fn channel() -> (Sent, Connection) {
    let sent = Sent::default();
    (sent.clone(), Connection::new(PacketStream(sent, File::open("/dev/null").unwrap())))
}
struct Kit<'a> { sf: SurfaceFlinger<'a>, host: UnixStream, events: UnixStream, hub: Arc<IosurfaceHub>,
    display: DisplayConfiguration }
impl<'a> Kit<'a> {
    fn new(binder: &'a HostService, preview: bool) -> Self {
        let display = DisplayConfiguration::new(FULL[0] as u32, FULL[1] as u32, 420).unwrap();
        let (endpoint, host) = UnixStream::pair().unwrap();
        let (input, events) = UnixStream::pair().unwrap();
        for s in [&endpoint, &host, &events] { s.set_nonblocking(true).unwrap(); }
        let hub = Arc::new(IosurfaceHub::default());
        let now = std::time::Instant::now();
        let sf = SurfaceFlinger { binder, panel: Default::default(), app_layers: Default::default(),
            interactive_schedule: preview,
            preview: preview.then_some((AdmittedApp(PACKAGE), endpoint, Some(input))),
            offered: None, draining: None, finishing: false, wanted: None, half_density: false,
            picture: Default::default(), last_serial: 0, announced: false, disconnect: None,
            retry_update: false, iosurface: Some(hub.clone()),
            display: DisplayView { configuration: Some(display), reads: Default::default() },
            events: BTreeMap::new(), listeners: BTreeMap::new(), tunnel_listeners: BTreeMap::new(),
            global_shadow: None, windows: WindowAuthority::new(!preview), pending: BTreeMap::new(),
            input_owner: None, input_revoked: false, next_connection: 9,
            managed: Some(WindowSlot::Ready(Box::new(WindowManager {
                connections: BTreeMap::new(), owner: binder }))),
            next_listener: 1, update_id: 1, sf_created: now, sf_first_received: None, sf_first_sent: None };
        Self { sf, host, events, hub, display }
    }
    fn open(&mut self, kind: i32, extent: [i32; 2], over: Option<scene::LayerId>) -> (AppWindow, Sent) {
        let w = self.sf.windows.open_app_window("w", kind, UID, PID, 1., self.display).unwrap();
        let dialog = over.map(|base| scene::Dialog { base, origin: [5, 7], frame_origin: [5, 7], dim: 0.4,
            managed_pose: None, overlay: None });
        self.sf.windows.show_app_window(w, sink(w, extent, dialog), self.display).unwrap();
        let (sent, connection) = channel();
        let Some(WindowSlot::Ready(m)) = &mut self.sf.managed else { panic!() };
        m.connections.insert(w.surface, connection);
        (w, sent)
    }
    fn connection(&mut self, id: scene::LayerId) -> &mut Connection {
        let Some(WindowSlot::Ready(m)) = &mut self.sf.managed else { panic!() };
        m.connections.get_mut(&id).unwrap()
    }
    fn focus(&mut self, from: Option<AppWindow>, to: AppWindow) {
        self.sf.windows.focus_app_window(to, || Ok(())).unwrap();
        if let Some(from) = from { self.connection(from.surface).focus(false).unwrap(); }
        self.connection(to.surface).initial_focus().unwrap();
    }
    fn frame(&self, w: AppWindow, buffer: u32, number: i64, [width, height]: [i32; 2]) -> Frame {
        Frame { listener: w.surface.sequence() as u32 + 100, callbacks: vec![(number, 1), (number, 0)],
            width, height, stride: (width + 3) & !3, format: 2, dataspace: 0,
            buffer: u64::from(PID) << 32 | u64::from(buffer), generation: 3, producer_id: 5, number,
            crop: [0; 4], destination: [0, 0, width, height], slot: None }
    }
    fn submit(&mut self, w: AppWindow, frame: Frame, file: Option<&File>) -> io::Result<()> {
        self.sf.accept_frame(w.surface, UID, frame, file, None)
    }
    /// Everything that went to the presenter since the last look.
    fn wire(&mut self) -> Vec<u8> { drain(&mut self.host) }
    fn told(&mut self) -> Vec<u8> { drain(&mut self.events) }
    fn say(&mut self, message: i64) { self.host.write_all(&message.to_le_bytes()).unwrap(); }
}
fn drain(s: &mut UnixStream) -> Vec<u8> {
    let mut out = Vec::new();
    match s.read_to_end(&mut out) {
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {} Ok(_) => {} Err(e) => panic!("{e}"),
    }
    out
}
fn meta(slot: u32, generation: u32, [w, h]: [i32; 2]) -> SlotMeta {
    SlotMeta { token: 77, slot, generation, width: w as u32, height: h as u32,
        bytes_per_row: w as u32 * 4, opaque: 1 }
}
static NAMED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// An Android buffer whose bytes only name a picture.
fn named(m: SlotMeta) -> File {
    let path = format!("buffer.{}", NAMED.fetch_add(1, Relaxed));
    let mut b = Vec::new();
    b.extend(IOSURFACE_MAGIC.to_le_bytes()); b.extend(m.token.to_le_bytes());
    for v in [m.slot, m.generation, m.width, m.height] { b.extend(v.to_le_bytes()); }
    std::fs::write(&path, b).unwrap();
    File::open(path).unwrap()
}
/// (kind, action or focus) of the input packets an app got.
fn input(sent: &Sent) -> Vec<(u8, u8)> {
    sent.borrow().iter().map(|b| (b[0], if b[0] < 2 { b[68] } else { b[12] })).collect()
}
/// (listener, producer buffer id, frame number) of each buffer given back.
fn returned(binder: &HostService) -> Vec<(u32, u32, i64)> {
    binder.sent.borrow().iter().filter(|(_, code, _)| *code == 2).map(|(l, _, p)| {
        let mut r = Reader::new(&p.bytes);
        r.interface("android.gui.ITransactionComposerListener").unwrap();
        assert_eq!(r.i32().unwrap(), 1);
        let (buffer, number) = (r.i64().unwrap(), r.i64().unwrap());
        assert_eq!((buffer >> 32) as u32, PID);
        (*l, buffer as u32, number)
    }).collect()
}
'''


def turn(body, edit=lambda path, text: text):
    """Compile and run one driver. `edit` may add counters to a copied source."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)

        def put(name, text):
            path = root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)

        def copy(source, name):
            paths = sorted(source.rglob("*.rs")) if source.is_dir() else [source]
            for path in paths:
                inner = path.relative_to(source) if source.is_dir() else ""
                text = edit(path.relative_to(ROOT).as_posix(), path.read_text())
                # The driver sits below presentation. Only the reach of names changes.
                text = text.replace("pub(super)", "pub(crate)") if name == "window/state" else text
                put(Path(name) / inner, text)

        allocator = (ANDROID / "graphics_allocator.rs").read_text()
        magic = next(line for line in allocator.splitlines()
                     if line.startswith("pub(crate) const GRAPHIC_BUFFER_MAGIC:"))
        put("main.rs", ROOT_SOURCE.replace("GRAPHIC_BUFFER_DECLARATION", magic) + CORE)
        put("platforms.rs", PLATFORMS + "pub mod iosurface_hub {\n" + hub() + "\n}\n")
        copy(WINDOW / "pacing.rs", "window/pacing.rs")
        copy(WINDOW / "state", "window/state")
        android = "subsystems/android/"
        contract = (ANDROID / "binder/host_service/contract.rs").read_text()
        put(android + "binder/mod.rs", BINDER + block(contract, "pub(crate) fn push_binder(")
            + block(contract, "pub(crate) fn push_stable_binder(")
            + local_binder(contract)
            + "\n" + block(contract, "pub(crate) struct Call<'a>") + "\n}\n")
        copy(ANDROID / "binder/wire.rs", android + "binder/wire.rs")
        copy(ANDROID / "visual_fixture.rs", android + "visual_fixture.rs")
        put(android + "display/mod.rs", display())
        for name in ("geometry.rs", "input_dispatcher", "input_message", "scene", "scene_wire",
                     "scene_wire.rs", "window_authority.rs", "window_focus.rs"):
            copy(DISPLAY / name, android + "display/" + name)
        flinger = "surface_flinger/"
        for name in ("submission.rs", "query.rs", "app_layers", "picture.rs", "presentation"):
            copy(DISPLAY / flinger / name, android + "display/" + flinger + name)
        put(android + "display/" + flinger + "mod.rs", facade())
        presentation = DISPLAY / flinger / "presentation.rs"
        put(android + "display/" + flinger + "presentation.rs",
            presentation.read_text() + "\npub mod reconstrucao;\n")
        put(android + "display/" + flinger + "presentation/reconstrucao.rs", KIT + body)
        subprocess.run(["rustc", "--edition", "2024", "-Awarnings", "--cfg", 'feature="keystore"',
                        "main.rs", "-o", "pilot"], check=True, cwd=root)
        done = subprocess.run(["./pilot"], cwd=root, capture_output=True, text=True)
        if done.returncode:
            raise AssertionError(done.stdout[-2000:] + done.stderr[-4000:])
        return done.stdout
