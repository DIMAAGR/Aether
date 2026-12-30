"""AET-250. Work of one turn or transaction of the compositor, counted in the real one."""
import unittest

from .display_mount import turn


def counted(path, text):
    """Only counters are added, in front of the first statement or of each write."""
    def enter(name, counter):
        nonlocal text
        at = text.index("{\n", text.index(f"fn {name}(")) + 2
        text = f"{text[:at]}crate::{counter}.fetch_add(1, crate::Relaxed);\n{text[at:]}"
    if path.endswith("scene/channels.rs"):
        enter("input_windows", "PROJECTIONS")
    elif path.endswith("scene/layers.rs"):
        enter("has_other_surface", "WALKS")
    elif path.endswith("scene_wire/app_layers.rs") or path.endswith("scene_wire/app_layers/mod.rs"):
        if "fn first_target(" in text:
            enter("first_target", "WALKS")
    elif path.endswith("presentation/metrics.rs"):
        text = text.replace("endpoint.write_all(", "crate::counted(endpoint).write_all(")
    elif path.endswith("window_authority.rs"):
        text += "impl WindowAuthority<'_> { pub(super) fn scene_mut(&mut self) -> &mut scene::Scene { &mut self.scene } }\n"
    return text


SCREEN = r'''
fn shown(k: &mut Kit) -> AppWindow {
    let (w, _) = k.open(1, FULL, None);
    k.focus(None, w);
    k.submit(w, k.frame(w, 1, 1, FULL), Some(&File::open("/dev/null").unwrap())).unwrap();
    k.sf.present_visible();
    assert_eq!(k.wire().len(), 13);
    k.say(1);
    k.sf.present_visible();
    k.sf.present_visible();
    w
}
fn during<T>(count: &std::sync::atomic::AtomicUsize, f: impl FnOnce() -> T) -> usize {
    let from = count.load(Relaxed);
    f();
    count.load(Relaxed) - from
}
'''


class PresentationTurn(unittest.TestCase):
    def test_headless(self):
        """Without a presenter a turn reads no display, opens nothing and allocates nothing."""
        turn(SCREEN + r'''
pub fn run() {
    let binder = HostService::default();
    let mut k = Kit::new(&binder, false);
    for queued in [false, true] {
        if queued {
            // A drawing admitted before keeps its buffer. It is not shown.
            let (w, _) = k.open(1, FULL, None);
            k.submit(w, k.frame(w, 1, 1, FULL), Some(&File::open("/dev/null").unwrap())).unwrap();
        }
        let reads = k.sf.display.reads.get();
        let work = [&FRESH, &MEMORY, &RIGHTS].map(|c| c.load(Relaxed));
        for _ in 0..100 { k.sf.present_visible(); }
        assert_eq!([&FRESH, &MEMORY, &RIGHTS].map(|c| c.load(Relaxed)), work);
        assert_eq!(k.sf.display.reads.get(), reads);
        assert_eq!(k.sf.pending.len(), usize::from(queued));
        assert_eq!((k.sf.offered, k.sf.draining, k.sf.retry_update), (None, None, false));
        assert!(binder.sent.borrow().is_empty());
        assert!(k.wire().is_empty() && k.told().is_empty());
        if !queued { assert!(k.sf.windows.scene().windows.is_empty()); }
    }
}
''', counted)

    def test_projection(self):
        """A transaction that moves nothing keeps the published windows without a new projection."""
        turn(SCREEN + r'''
use scene::Update;
const WMS: u32 = 0;
pub fn run() {
    let binder = HostService::default();
    let mut k = Kit::new(&binder, true);
    let w = shown(&mut k);
    let (other, _) = k.open(1, FULL, None);
    let display = k.display;
    macro_rules! apply { ($update:expr, $display:expr) => {
        during(&PROJECTIONS, || k.sf.windows.apply(&binder, WMS, $display,
            vec![(w.surface, $update)], None, false).unwrap()) } }
    apply!(Update::default(), display);
    let windows = k.sf.windows.scene().windows.clone();
    let mut n = 0;
    for _ in 0..100 { n += apply!(Update::default(), display); }
    n += apply!(Update { alpha: Some(1.), hidden: Some(false), ..Default::default() }, display);
    assert!(Arc::ptr_eq(&windows, &k.sf.windows.scene().windows));
    assert_eq!(n, 0, "nothing moved");
    // Every other input of the projection still asks for a new one.
    assert_eq!(apply!(Update { alpha: Some(0.5), ..Default::default() }, display), 1);
    assert_eq!(k.sf.windows.scene().windows.iter().find(|x| x.layer == w.surface).unwrap().alpha, 0.5);
    let mut wide = display;
    wide.width -= 80;
    assert_eq!(apply!(Update::default(), wide), 1);
    let at = |k: &Kit| k.sf.windows.scene().windows.iter().find(|x| x.layer == w.surface).unwrap().region;
    assert_eq!(at(&k)[2], FULL[0] - 80);
    assert_eq!(apply!(Update::default(), display), 1);
    assert_eq!(at(&k)[2], FULL[0]);
    assert_eq!(apply!(Update::default(), display), 0);
    k.sf.windows.scene_mut().release(other.surface);
    assert_eq!(apply!(Update::default(), display), 1);
    k.sf.windows.retire_producer(w.surface);
    assert_eq!(apply!(Update::default(), display), 1);
    assert_eq!(at(&k), [0; 4], "a dead producer takes no input");
    // Bad values and a foreign owner are refused before anything is reused.
    for (pid, x) in [(WMS, f32::NAN), (WMS + 1, 1.)] {
        assert!(k.sf.windows.apply(&binder, pid, display,
            vec![(w.surface, Update { alpha: Some(x), ..Default::default() })], None, false).is_err());
    }
}
''', counted)

    def test_plain(self):
        """Only a slow screen asks whether the next frame may go before the receipt."""
        turn(SCREEN + r'''
pub fn run() {
    let binder = HostService::default();
    let mut k = Kit::new(&binder, true);
    let w = shown(&mut k);
    assert_eq!(during(&WALKS, || for _ in 0..100 { k.sf.present_visible(); }), 0);
    k.sf.pending.get_mut(&w.surface).unwrap().pace.slow = u32::MAX;
    assert_eq!(during(&WALKS, || for _ in 0..100 { k.sf.present_visible(); }), 100);
}
''', counted)

    def test_target(self):
        """A cached drawing looks for app layers once, and is refused the same way."""
        turn(SCREEN + r'''
pub fn run() {
    let binder = HostService::default();
    let mut k = Kit::new(&binder, true);
    shown(&mut k);
    let mut w = Writer::default();
    w.interface(LEGACY).i32(1);
    let mut call = Call { node: LEGACY_ROOT, code: SET_TRANSACTION_STATE, pid: 0, uid: UID,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0", parcel: &w.bytes, objects: &[0; 6] };
    assert_eq!(during(&WALKS, || assert_eq!(k.sf.apply_transaction(&call), Err(-1))), 1);
    assert_eq!(during(&WALKS, || assert!(k.sf.submit(&call, None, None).is_err())), 1);
    // The direct entry still checks its caller before it reads anything.
    call.pid = PID;
    assert_eq!(during(&WALKS, || assert_eq!(k.sf.submit(&call, None, None).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied)), 0);
}
''', counted)

    def test_writes(self):
        """Each offer reaches the presenter in one write after its right, with the same bytes."""
        turn(SCREEN + r'''
pub fn run() {
    let binder = HostService::default();
    let mut k = Kit::new(&binder, true);
    let (w, _) = k.open(1, FULL, None);
    let file = Arc::new(File::open("/dev/null").unwrap());
    let image = Image::new(&k.frame(w, 1, 1, [600, 800]), &file);
    let mut end = k.sf.preview.take().unwrap().1;
    let wire = 1i64 << 61 | 600 << 48 | 800 << 32 | 9;
    let mut bytes = vec![1];
    bytes.extend(PID.to_le_bytes());
    bytes.extend(wire.to_le_bytes());
    assert_eq!(during(&crate::WRITES, || show(&mut end, &image, PID, 9).unwrap()), 1);
    assert_eq!(k.wire(), bytes);
    let mut bytes = vec![4];
    bytes.extend(PID.to_le_bytes());
    bytes.extend((1i64 << 32 | 16 << 16 | 9).to_le_bytes());
    assert_eq!(during(&crate::WRITES, || shape(&mut end, PID, [16, 9]).unwrap()), 1);
    assert_eq!(k.wire(), bytes);
}
''', counted)
