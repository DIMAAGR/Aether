"""AET-250. Two pictures of one slot across resize, focus loss and Close, in the real turn."""
import unittest

from .display_mount import turn


HOST = r'''
use crate::window::state::{Action, Event as Seen, Now, State};
const SMALL: [i32; 2] = [600, 800];
const NOW: Now = Now { at: 100., visible: true, asleep: false, locked: false, key: true, refresh: 1. / 60. };
const KEY: i64 = 97;
const DOWN: i64 = 4 << 32 | KEY;
const UP: i64 = 5 << 32 | KEY;
const GPU: i64 = 1 << 61;
/// The real state machine of the window, fed with what the Core wrote.
struct Host { state: State, pictures: BTreeMap<i64, (u32, u32)> }
impl Host {
    fn new() -> Self { Self { state: State::new(Some(FULL), false, 99.), pictures: BTreeMap::new() } }
    fn step(&mut self, k: &mut Kit, event: Seen) -> Vec<Action> {
        let actions = self.state.step(event, NOW);
        for a in &actions {
            assert!(!matches!(a, Action::End { well: false }), "host ended");
            if let Action::Send(m) = a { k.say(*m); }
        }
        actions
    }
    /// Offers of whole pictures: number and the slot and generation they name.
    fn read(&mut self, k: &mut Kit) -> Vec<i64> {
        let bytes = k.wire();
        let mut out = Vec::new();
        for p in bytes.chunks(37) {
            assert_eq!((p.len(), p[0]), (37, 5));
            assert_eq!(p[1..5], PID.to_le_bytes());
            let wire = i64::from_le_bytes(p[5..13].try_into().unwrap());
            let word = |at: usize| u32::from_le_bytes(p[at..at + 4].try_into().unwrap());
            let number = wire & 0xffff_ffff;
            let size = [(wire >> 48 & 0x1fff) as i32, (wire >> 32 & 0xffff) as i32];
            self.pictures.insert(number, (word(21), word(25)));
            let actions = self.step(k, Seen::Image { number, size, shared: true });
            assert!(actions.contains(&Action::Draw(number)));
            self.step(k, Seen::Drawn { number, done: true });
            out.push(number);
        }
        out
    }
    fn gpu(&mut self, k: &mut Kit, number: i64) { self.step(k, Seen::Gpu { number, success: true }); }
    fn shown(&mut self, k: &mut Kit, number: i64) -> Vec<Action> {
        self.step(k, Seen::Display { number, at: 100. })
    }
}
fn turns(k: &mut Kit, n: usize) { for _ in 0..n { k.sf.present_visible(); } }
/// Slot 1 is on the screen, and slot 0 of generation 1 waits for it. The app
/// has already drawn generation 2 of slot 0, in the size asked by a resize.
fn cycles(k: &mut Kit) -> (AppWindow, Sent, Host) {
    let mut host = Host::new();
    let (w, sent) = k.open(1, FULL, None);
    k.focus(None, w);
    k.hub.register(meta(1, 1, FULL));
    k.hub.register(meta(0, 1, FULL));
    let (a, b) = (named(meta(1, 1, FULL)), named(meta(0, 1, FULL)));
    k.submit(w, k.frame(w, 1, 1, FULL), Some(&a)).unwrap();
    turns(k, 1);
    assert_eq!(host.read(k), [1]);
    host.gpu(k, 1);
    host.shown(k, 1);
    turns(k, 2);
    assert_eq!(k.told()[..5], [7, 0, 0, 0, PID as u8]);
    host.step(k, Seen::Input(DOWN as u64));
    turns(k, 1);
    assert_eq!(input(&sent), [(3, 1), (0, 0)]);
    host.step(k, Seen::Fit { size: SMALL, half: false });
    turns(k, 2);
    let told = k.told();
    assert_eq!((told.len(), told[0]), (13, 8), "one resize");
    k.submit(w, k.frame(w, 2, 2, FULL), Some(&b)).unwrap();
    turns(k, 1);
    assert_eq!(host.read(k), [2]);
    // The producer renames the slot while its first picture is on its way.
    k.hub.retire(meta(0, 1, FULL));
    k.hub.register(meta(0, 2, SMALL));
    let c = named(meta(0, 2, SMALL));
    k.submit(w, k.frame(w, 3, 3, SMALL), Some(&c)).unwrap();
    turns(k, 2);
    assert!(host.read(k).is_empty(), "the next picture waits for the old receipt");
    k.hub.elapse();
    assert_eq!(k.hub.live(), 2);
    assert!(k.hub.ended.0.lock().unwrap().is_empty(), "the frame on its way holds its picture");
    assert_eq!(host.pictures, BTreeMap::from([(1, (1, 1)), (2, (0, 1))]));
    (w, sent, host)
}
fn ended(k: &Kit) -> Vec<(u32, u32)> {
    k.hub.ended.0.lock().unwrap().iter().map(|m| (m.slot, m.generation)).collect()
}
'''


class PresentationCycles(unittest.TestCase):
    def test_generations(self):
        """The late receipt frees the first picture's place, never its pixels or its successor's."""
        turn(HOST + r'''
pub fn run() {
    for stale in [false, true] {
        let binder = HostService::default();
        let mut k = Kit::new(&binder, true);
        let (w, sent, mut host) = cycles(&mut k);
        host.gpu(&mut k, 2);
        host.shown(&mut k, 2);
        turns(&mut k, 3);
        assert_eq!(host.read(&mut k), [3]);
        assert_eq!(host.pictures[&3], (0, 2));
        let queue = &k.sf.pending[&w.surface];
        assert_eq!((queue.serial, queue.previous.unwrap().1), (3, 2));
        assert_eq!(ended(&k), [(0, 1)], "confirmed, and no longer the last image offered");
        assert_eq!(returned(&binder).iter().map(|r| r.2).collect::<Vec<_>>(), [1]);
        if stale {
            // The receipt of generation 1 comes again for the same slot.
            k.say(2);
            turns(&mut k, 2);
            assert!(k.sf.preview.is_none(), "a replay ends the presentation");
            let queue = &k.sf.pending[&w.surface];
            assert_eq!((queue.serial, queue.previous.unwrap().1, queue.frames.len()), (3, 2, 1));
            assert_eq!(queue.frames[0].0.slot.as_ref().unwrap().meta().generation, 2);
            assert_eq!(returned(&binder).iter().map(|r| r.2).collect::<Vec<_>>(), [1]);
            assert_eq!(input(&sent), [(3, 1), (0, 0)]);
            continue;
        }
        host.gpu(&mut k, 3);
        host.shown(&mut k, 3);
        turns(&mut k, 3);
        assert_eq!(k.sf.pending[&w.surface].displayed, SMALL);
        assert_eq!(ended(&k), [(0, 1)], "its successor stays");
        // The key is still held by the same window after the resize.
        host.step(&mut k, Seen::Input(UP as u64));
        turns(&mut k, 1);
        assert_eq!(input(&sent), [(3, 1), (0, 0), (0, 1)]);
        assert_eq!(host.step(&mut k, Seen::Close)[0], Action::StopInput);
        turns(&mut k, 4);
        let told = k.told();
        assert_eq!((told.len(), &told[..5]), (13, &[9, 0, 0, 0, PID as u8][..]), "one Close");
        assert_eq!(returned(&binder).iter().map(|r| r.2).collect::<Vec<_>>(), [1, 2]);
        k.sf.retire(w.surface, false);
        k.hub.retire(meta(0, 2, SMALL));
        k.hub.elapse();
        assert_eq!(ended(&k), [(0, 1), (0, 2)], "each picture ends once");
    }
}
''')

    def test_close(self):
        """keyUp and Close pass while the first receipt is late. Both identities then drain once."""
        turn(HOST + r'''
pub fn run() {
    let binder = HostService::default();
    let mut k = Kit::new(&binder, true);
    let (w, sent, mut host) = cycles(&mut k);
    host.step(&mut k, Seen::Input(UP as u64));
    // After StopInput the host has no more input for this window.
    assert_eq!(host.step(&mut k, Seen::Close)[0], Action::StopInput);
    assert!(host.step(&mut k, Seen::Input(UP as u64)).is_empty());
    assert!(host.step(&mut k, Seen::Close).is_empty());
    turns(&mut k, 1);
    assert_eq!(input(&sent), [(3, 1), (0, 0), (0, 1)]);
    k.connection(w.surface).focus(false).unwrap();
    k.sf.windows.cancel_focus();
    turns(&mut k, 3);
    assert!(k.told().is_empty(), "Close waits for the picture on its way");
    assert_eq!(returned(&binder).len(), 0);
    host.gpu(&mut k, 2);
    host.shown(&mut k, 2);
    turns(&mut k, 4);
    assert!(host.read(&mut k).is_empty(), "nothing new on a closing window");
    let told = k.told();
    assert_eq!((told.len(), told[0]), (13, 9));
    let mut back = returned(&binder);
    back.sort();
    assert_eq!(back.iter().map(|r| (r.1, r.2)).collect::<Vec<_>>(), [(1, 1), (3, 3)]);
    assert_eq!(ended(&k), [], "generation 1 is on the screen until the window goes");
    assert_eq!(input(&sent), [(3, 1), (0, 0), (0, 1), (3, 0)]);
    k.say(2);
    turns(&mut k, 2);
    assert!(k.sf.preview.is_none());
    assert_eq!(returned(&binder).len(), 2);
    k.sf.retire(w.surface, false);
    assert_eq!(ended(&k), [(0, 1)]);
    assert_eq!(k.told(), []);
}
''')

    def test_terminal(self):
        """The end of a gesture belongs to the window that got its start."""
        turn(HOST + r'''
const AT: i64 = 0x4000_4000;
pub fn run() {
    let binder = HostService::default();
    let mut k = Kit::new(&binder, true);
    let mut host = Host::new();
    let (w, base) = k.open(1, FULL, None);
    k.focus(None, w);
    k.hub.register(meta(0, 1, FULL));
    let a = named(meta(0, 1, FULL));
    k.submit(w, k.frame(w, 1, 1, FULL), Some(&a)).unwrap();
    turns(&mut k, 1);
    host.read(&mut k);
    host.gpu(&mut k, 1);
    host.shown(&mut k, 1);
    turns(&mut k, 2);
    host.step(&mut k, Seen::Input(AT as u64));
    turns(&mut k, 1);
    assert_eq!(input(&base), [(3, 1), (1, 0)]);
    // The window under the finger opens another one, which takes the focus.
    let (_, sent) = k.open(2, SMALL, Some(w.surface));
    let dialog = k.sf.windows.scene().windows[0].layer;
    let top = AppWindow { surface: dialog, container: dialog };
    k.focus(Some(w), top);
    assert_eq!(input(&base), [(3, 1), (1, 0), (1, 3), (3, 0)], "one cancel, then the focus");
    let c = File::open("/dev/null").unwrap();
    let mut f = k.frame(top, 9, 1, SMALL);
    f.format = 1;
    k.submit(top, f, Some(&c)).unwrap();
    turns(&mut k, 1);
    // Up before the dialog is on the screen, and again after its receipt.
    host.step(&mut k, Seen::Input((1 << 32 | AT) as u64));
    turns(&mut k, 1);
    let wire = k.wire();
    let at = wire.len() - 48;
    let number = i64::from_le_bytes(wire[at + 4..at + 12].try_into().unwrap());
    k.say(number);
    turns(&mut k, 2);
    assert_eq!(input(&sent), [(3, 1)]);
    for action in [2, 1] {
        host.step(&mut k, Seen::Input((action << 32 | AT) as u64));
        turns(&mut k, 1);
    }
    assert_eq!(input(&sent), [(3, 1)], "no end without a start");
    // A gesture of its own arrives whole, and each end once.
    for action in [0, 2, 1, 1] {
        host.step(&mut k, Seen::Input((action << 32 | AT) as u64));
        turns(&mut k, 1);
    }
    assert_eq!(input(&sent), [(3, 1), (1, 0), (1, 2), (1, 1)]);
    assert_eq!(input(&base).len(), 4);
}
''')

    STACK = r'''
const AT: i64 = 0x4000_4000;
/// Answer one step of the panel. Its message names the receipt.
fn answer_panel(k: &mut Kit) -> bool {
    let bytes = k.wire();
    if bytes.is_empty() { return false; }
    let receipt = i64::from_le_bytes(bytes[5..13].try_into().unwrap());
    let modal = receipt & 1 << 61 != 0;
    assert_eq!(bytes.len(), if modal { 49 } else { 37 }, "one step at a time");
    k.say(receipt);
    turns(k, 1);
    true
}
fn say(k: &mut Kit, message: i64) { k.say(i64::MIN | message); turns(k, 1); }
fn dialog(k: &mut Kit, base: AppWindow, buffer: u32) -> (AppWindow, Sent) {
    let (top, sent) = k.open(2, SMALL, Some(base.surface));
    let mut f = k.frame(top, buffer, 1, SMALL);
    f.format = 1;
    k.submit(top, f, Some(&File::open("/dev/null").unwrap())).unwrap();
    (top, sent)
}
/// A base, a dialog with the focus and another dialog that takes it.
fn stacked<'a>(binder: &'a HostService, begin: i64) -> (Kit<'a>, Sent, Sent) {
    let mut k = Kit::new(binder, true);
    let mut host = Host::new();
    let (w, _) = k.open(1, FULL, None);
    k.focus(None, w);
    k.hub.register(meta(0, 1, FULL));
    let a = named(meta(0, 1, FULL));
    k.submit(w, k.frame(w, 1, 1, FULL), Some(&a)).unwrap();
    turns(&mut k, 1);
    host.read(&mut k);
    host.gpu(&mut k, 1);
    host.shown(&mut k, 1);
    turns(&mut k, 2);
    let (first, one) = dialog(&mut k, w, 8);
    k.focus(Some(w), first);
    turns(&mut k, 1);
    assert!(answer_panel(&mut k));
    say(&mut k, begin);
    assert_eq!(input(&one).len(), 2, "the first dialog got the start");
    let (second, two) = dialog(&mut k, w, 9);
    k.focus(Some(first), second);
    turns(&mut k, 1);
    (k, one, two)
}
'''

    def test_stacked(self):
        """A second dialog opens under the finger. It never gets the end of that gesture."""
        turn(HOST + self.STACK + r'''
pub fn run() {
    let binder = HostService::default();
    let (mut k, one, two) = stacked(&binder, AT);
    assert!(answer_panel(&mut k));
    for action in [2, 1] { say(&mut k, action << 32 | AT); }
    assert_eq!(input(&one), [(3, 1), (1, 0), (1, 3), (3, 0)]);
    assert_eq!(input(&two), [(3, 1)], "no end without a start");
    for action in [0, 2, 1, 1] { say(&mut k, action << 32 | AT); }
    assert_eq!(input(&two), [(3, 1), (1, 0), (1, 2), (1, 1)]);
}
''')

    def test_refused(self):
        """An end refused while the second dialog opens leaves nothing held for its first input."""
        turn(HOST + self.STACK + r'''
pub fn run() {
    for (down, up, kind) in [(AT, 1 << 32 | AT, 1), (4 << 32 | 97, 5 << 32 | 97, 0)] {
        let binder = HostService::default();
        let (mut k, _, two) = stacked(&binder, down);
        // Its picture is on the way: this end belongs to nobody any more.
        say(&mut k, up);
        assert_eq!(input(&two), [(3, 1)]);
        assert!(answer_panel(&mut k));
        for m in [down, up] { say(&mut k, m); }
        assert_eq!(input(&two), [(3, 1), (kind, 0), (kind, 1)], "the first tap counts");
    }
}
''')
