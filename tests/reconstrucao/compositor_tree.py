"""AET-250. App layers of one transaction and of one image, in the real compositor."""
import unittest

from .display_mount import turn
from .selecao import ROOT
from .presentation_turn import SCREEN


def counted(path, text):
    """Counters in front of the first statement, and inside each walk of all layers."""
    def enter(name, counter):
        nonlocal text
        at = text.index("{\n", text.index(f"fn {name}(")) + 2
        text = f"{text[:at]}crate::{counter}.fetch_add(1, crate::Relaxed);\n{text[at:]}"
    if path.endswith("scene/layers.rs"):
        enter("has_children", "WALKS")
        # Every full walk of the scene for the tree, wherever it is.
        at = text.index("fn app_tree(")
        end = text.index("fn drawn(")
        part = text[at:end]
        assert part.count(".layers\n            .iter()") == 1
        part = part.replace(".layers\n            .iter()",
                            ".layers\n            .iter().inspect({ crate::PROJECTIONS.fetch_add(1, crate::Relaxed); |_| {} })")
        text = text[:at] + part + text[end:]
        enter("app_tree", "WRITES")
        enter("collect_detached", "MEMORY")
        enter("app_layer", "RIGHTS")
    elif path.endswith("window_authority.rs"):
        text += "impl WindowAuthority<'_> { pub(super) fn scene_mut(&mut self) -> &mut scene::Scene { &mut self.scene } }\n"
    return text


VIEWS = SCREEN + r'''
use scene::{Creation, LayerId, Update, BUFFER_STATE, CONTAINER};
use crate::WRITES;
use crate::subsystems::android::display::scene_wire::app_layers::Content;
fn hang(k: &mut Kit, parent: LayerId, flags: u32) -> LayerId {
    k.sf.windows.scene_mut().create_child(UID, PID, Creation { name: "v".into(), flags,
        parent: Some(parent), metadata: BTreeMap::new() }).unwrap()
}
fn placed(k: &mut Kit, id: LayerId, update: Update) -> bool {
    let display = k.display;
    k.sf.windows.scene_mut().apply(PID, vec![(id, update)], display).unwrap()
}
'''


class CompositorTree(unittest.TestCase):
    def test_walks(self):
        """The tree is found in one walk, whatever its size, in the same order."""
        turn(VIEWS + r'''
pub fn run() {
    let binder = HostService::default();
    let mut k = Kit::new(&binder, true);
    let w = shown(&mut k);
    let s = w.surface;
    assert_eq!(during(&PROJECTIONS, || assert_eq!(k.sf.windows.scene().app_tree(s).len(), 1)), 1);
    let ids: Vec<_> = (0..6).map(|_| hang(&mut k, s, CONTAINER)).collect();
    let deep = hang(&mut k, ids[1], BUFFER_STATE);
    let side = hang(&mut k, ids[1], BUFFER_STATE);
    let z = |z, to| Update { z: Some((z, to)), hidden: Some(false), ..Default::default() };
    placed(&mut k, ids[0], z(3, None));
    placed(&mut k, ids[1], z(-2, None));
    placed(&mut k, ids[2], z(-5, None));
    placed(&mut k, ids[3], z(-1, Some(ids[1])));
    placed(&mut k, ids[4], z(-5, None));
    placed(&mut k, side, z(-1, None));
    placed(&mut k, ids[5], Update { hidden: Some(true), ..Default::default() });
    let mut order = Vec::new();
    let n = during(&PROJECTIONS, || {
        order = k.sf.windows.scene().app_tree(s).iter().map(|d| d.id).collect::<Vec<_>>();
    });
    assert_eq!(order, [ids[2], ids[4], ids[3], side, ids[1], deep, s, ids[0]]);
    // A relative loop never ends in the tree, and never hangs it either.
    placed(&mut k, deep, z(0, Some(side)));
    order = k.sf.windows.scene().app_tree(s).iter().map(|d| d.id).collect();
    assert_eq!(order, [ids[2], ids[4], ids[3], side, deep, ids[1], s, ids[0]]);
    assert_eq!(n, 1, "one walk for nine layers");
}
''', counted)

    def test_quiet(self):
        """A transaction that says again what is there mixes nothing and collects nothing."""
        turn(VIEWS + r'''
fn dirty(k: &mut Kit, id: LayerId, update: Update, content: Content) -> bool {
    let kind = k.sf.windows.scene().app_layer(id, UID).unwrap().1;
    let window = k.sf.offered.unwrap();
    let image = k.sf.pending[&window].shown.clone().unwrap();
    let tree = k.sf.windows.scene().app_tree(window);
    k.sf.app_layers.compose(window, &tree, &image).unwrap();
    assert!(!k.sf.app_layers.dirty());
    // The order of app_transaction.
    if placed(k, id, update) { k.sf.app_layers.touch(); }
    k.sf.app_layers.change(id, kind, content);
    k.sf.app_layers.dirty()
}
pub fn run() {
    let binder = HostService::default();
    let mut k = Kit::new(&binder, true);
    let w = shown(&mut k);
    let around = hang(&mut k, w.surface, CONTAINER);
    let view = hang(&mut k, around, BUFFER_STATE);
    let at = |x| Update { position: Some([x, 0.]), ..Default::default() };
    let crop = |r| Content { crop: Some([0, 0, r, 9]), ..Default::default() };
    assert!(dirty(&mut k, view, at(4.), crop(9)), "new");
    assert!(dirty(&mut k, around, at(1.), Content::default()), "new, no pixels of its own");
    let gone = MEMORY.load(Relaxed);
    let mut n = 0;
    for _ in 0..100 { n += usize::from(dirty(&mut k, view, at(4.), crop(9))); }
    let collected = MEMORY.load(Relaxed) - gone;
    assert!(dirty(&mut k, view, at(5.), crop(9)));
    assert!(dirty(&mut k, view, at(5.), crop(8)));
    assert!(dirty(&mut k, around, at(2.), Content::default()), "an ancestor moved");
    assert!(!dirty(&mut k, around, at(2.), Content::default()));
    let every: [fn() -> Content; 5] = [
        || Content { opaque: Some(true), ..Default::default() },
        || Content { backpressure: Some(true), ..Default::default() },
        || Content { ignore_destination: Some(false), ..Default::default() },
        || Content { color: Some([0.; 3]), ..Default::default() },
        || Content { destination: Some([0, 0, 9, 9]), ..Default::default() }];
    for content in every {
        assert!(dirty(&mut k, view, Update::default(), content()));
        assert!(!dirty(&mut k, view, Update::default(), content()));
    }
    // A layer whose handle is gone still leaves with its parent.
    k.sf.windows.scene_mut().release(view);
    assert!(placed(&mut k, around, Update { parent: Some(None), ..Default::default() }));
    k.sf.windows.scene_mut().release(around);
    assert!(k.sf.windows.scene().owner(around).is_none());
    assert_eq!((n, collected), (0, 0));
}
''', counted)

    def test_turn(self):
        """An image sent ahead of a receipt asks the scene for its layers once."""
        turn(VIEWS + r'''
pub fn run() {
    let binder = HostService::default();
    let mut k = Kit::new(&binder, true);
    let w = shown(&mut k);
    let view = hang(&mut k, w.surface, BUFFER_STATE);
    placed(&mut k, view, Update { hidden: Some(false), ..Default::default() });
    let kind = k.sf.windows.scene().app_layer(view, UID).unwrap().1;
    let mut picture = |k: &mut Kit, n: u32| {
        let m = meta(n, 1, FULL);
        k.hub.register(m);
        let file = named(m);
        let mut f = k.frame(w, n + 10, i64::from(n), FULL);
        f.listener = 900;
        let hub = k.hub.clone();
        k.sf.app_layers.enqueue(view, kind, f, Some(&file), None,
            |f, file| hub.resolve(file, [f.width, f.height], f.stride)).unwrap();
    };
    picture(&mut k, 1);
    k.sf.present_visible();
    let serial = k.sf.last_serial;
    assert_eq!(k.wire().len(), 37);
    k.say(READ | i64::from(serial));
    k.sf.present_visible();
    let queue = k.sf.pending.get_mut(&w.surface).unwrap();
    assert!(queue.read && queue.redraw && queue.composed);
    queue.pace.slow = u32::MAX;
    picture(&mut k, 2);
    let trees = WRITES.load(Relaxed);
    let asked = during(&WALKS, || k.sf.present_visible());
    let trees = WRITES.load(Relaxed) - trees;
    assert_eq!(k.wire().len(), 37, "sent ahead");
    let queue = &k.sf.pending[&w.surface];
    assert_eq!((queue.ahead.len(), k.sf.last_serial), (1, serial + 1));
    // Nothing else to say: the turn still asks, and sends nothing.
    assert_eq!(during(&WALKS, || k.sf.present_visible()), 1);
    assert!(k.wire().is_empty());
    assert_eq!((trees, asked), (1, 1));
}
''', counted)

    def test_transaction(self):
        """Each layer of a transaction is authorized once, for one process."""
        parcel = ROOT / "tests/fixtures/surface-transactions/surface-view-attach.parcel"
        turn(VIEWS + f'const ATTACH: &[u8] = include_bytes!("{parcel}");' + r'''
pub fn run() {
    let binder = HostService::default();
    let mut k = Kit::new(&binder, true);
    let w = shown(&mut k);
    assert_eq!(w.surface.sequence(), 2);
    let objects = [120, 632, 732, 760, 1360, 1460, 1488, 2088, 2608];
    let call = |pid, uid| Call { node: LEGACY_ROOT, code: SET_TRANSACTION_STATE, pid, uid,
        security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0", parcel: ATTACH, objects: &objects };
    let denied = |k: &mut Kit, pid, uid| k.sf.app_transaction(&call(pid, uid), None, None)
        .unwrap_err().kind() == io::ErrorKind::PermissionDenied;
    assert!(denied(&mut k, 0, UID), "no layer yet");
    let bounds = hang(&mut k, w.surface, CONTAINER);
    let container = hang(&mut k, bounds, CONTAINER);
    let blast = hang(&mut k, container, BUFFER_STATE);
    let fill = hang(&mut k, container, 0x20000);
    assert_eq!([bounds, container, blast, fill].map(LayerId::sequence), [3, 4, 5, 6]);
    assert!(denied(&mut k, PID + 1, UID), "another process");
    assert!(denied(&mut k, 0, UID + 1), "another app");
    let before = k.sf.windows.scene().app_tree(w.surface);
    let asked = during(&RIGHTS, || k.sf.app_transaction(&call(PID, UID), None, None).unwrap());
    let after = k.sf.windows.scene().app_tree(w.surface);
    assert_ne!(before, after);
    assert!(k.sf.app_layers.dirty());
    assert_eq!(asked, 4, "four layers");
}
''', counted)
