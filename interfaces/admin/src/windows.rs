//! Windows, layers and buffers of one session, from the compositor's log and
//! the presenter's receipts.
//!
//! SurfaceFlinger narrates its scene in the SystemServer regime. In the
//! regimes that compose directly only the presenter and the app write, so the
//! scene is absent there. Absent is not an empty scene.
use crate::{journal::clean, sessions::Session};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

pub(crate) const LIMIT: u64 = 32 << 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layer {
    pub id: u32,
    pub name: String,
    pub parent: Option<u32>,
    pub z: Option<i64>,
    pub position: Option<(f64, f64)>,
    /// Left, top, right, bottom. A negative right means no crop.
    pub crop: Option<[i64; 4]>,
    pub alpha: Option<f64>,
    pub hidden: bool,
    /// Hidden by the session's own policy, not by the app.
    pub by_policy: bool,
    pub destroyed: bool,
    pub extent: Option<(u32, u32)>,
    pub queued: usize,
    pub accepted: usize,
    pub presented: usize,
    pub released: usize,
    /// Replaced by a newer buffer before the compositor used them.
    pub superseded: usize,
}
impl Layer {
    /// Name without the `#id` suffix.
    pub fn title(&self) -> &str {
        self.name.rsplit_once('#').map_or(&self.name, |(n, _)| n)
    }
    /// A window of an app, not a container of the display hierarchy.
    pub fn is_window(&self) -> bool {
        self.title().contains('/') || self.queued > 0
    }
    /// Buffers handed over and neither presented nor superseded yet.
    pub fn pending(&self) -> usize {
        self.queued.saturating_sub(self.presented + self.superseded)
    }
    /// Activity of an `ActivityRecord{…}` layer, as `package/.Name`.
    pub fn activity(&self) -> Option<&str> {
        let t = self.name.strip_prefix("ActivityRecord{")?;
        t.split(['#', '}'])
            .next()?
            .split(' ')
            .find(|w| w.contains('/'))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Created,
    Destroyed,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub layers: Vec<Layer>,
    /// Activities in the order their records were created and destroyed.
    pub history: Vec<(Move, String)>,
    pub rejected: usize,
    /// Last number of windows able to receive input.
    pub input: Option<u32>,
}

/// Value after `key`, up to the next space.
fn value<'a>(l: &'a str, key: &str) -> Option<&'a str> {
    let rest = &l[l.find(key)? + key.len()..];
    Some(rest.split(' ').next().unwrap_or(rest))
}
fn number<T: std::str::FromStr>(l: &str, key: &str) -> Option<T> {
    value(l, key)?.parse().ok()
}
/// `[1, 2.5]` after `key`.
fn list<const N: usize>(l: &str, key: &str) -> Option<[f64; N]> {
    let rest = l[l.find(key)? + key.len()..].strip_prefix('[')?;
    let v: Vec<f64> = rest[..rest.find(']')?]
        .split(',')
        .map(|n| n.trim().parse().ok())
        .collect::<Option<_>>()?;
    v.try_into().ok()
}
fn extent(text: &str) -> Option<(u32, u32)> {
    let (w, h) = text.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

impl Scene {
    pub fn read(session: &Session) -> Option<Self> {
        let mut s = Self::default();
        for f in crate::sessions::BROKER_LOGS {
            s.file(&session.path.join(f));
        }
        (!s.layers.is_empty()).then_some(s)
    }
    fn file(&mut self, path: &Path) {
        if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            return;
        }
        let Ok(f) = File::open(path) else { return };
        let _ = crate::sessions::broker_lines(f, |line| self.record(line));
    }
    pub(crate) fn record(&mut self, line: &[u8]) {
        if line.starts_with(b"surfaceflinger: ") {
            self.line(&String::from_utf8_lossy(line));
        }
    }
    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        text.lines().for_each(|l| s.line(l));
        s
    }
    fn named(&mut self, l: &str) -> Option<&mut Layer> {
        // The compositor escapes quotes inside a name.
        let (name, _) = l.split_once('"')?.1.rsplit_once('"')?;
        let id: u32 = name.rsplit_once('#')?.1.parse().ok()?;
        let name = clean(name);
        let layer = self.layer(id)?;
        layer.name = name;
        Some(layer)
    }
    fn layer(&mut self, id: u32) -> Option<&mut Layer> {
        let at = match self.layers.iter().rposition(|x| x.id == id) {
            Some(n) => n,
            None if self.layers.len() < 4096 => {
                self.layers.push(Layer {
                    id,
                    ..Default::default()
                });
                self.layers.len() - 1
            }
            None => return None,
        };
        self.layers.get_mut(at)
    }
    fn line(&mut self, l: &str) {
        let Some(l) = l.trim_end().strip_prefix("surfaceflinger: ") else {
            return;
        };
        let verb = l.split(' ').next().unwrap_or("");
        match verb {
            "created" if l.starts_with("created layer ") => {
                let parent =
                    value(l, " parent=Some(").and_then(|p| p.strip_suffix(')')?.parse().ok());
                let Some(x) = self.named(l) else { return };
                x.parent = parent;
                x.destroyed = false;
                let activity = x.activity().map(String::from);
                self.history.extend(activity.map(|a| (Move::Created, a)));
            }
            "updated" => {
                let (z, alpha) = (number(l, " z="), number(l, " alpha="));
                let (position, crop) = (list::<2>(l, " position="), list::<4>(l, " crop="));
                let hidden = value(l, " hidden=") == Some("true");
                let policy = value(l, " hidden_by_policy=") == Some("true");
                let Some(x) = self.named(l) else { return };
                (x.z, x.alpha, x.hidden, x.by_policy) = (z, alpha, hidden, policy);
                x.position = position.map(|[a, b]| (a, b));
                x.crop = crop.map(|c| c.map(|v| v as i64));
            }
            "destroyed" => {
                let Some(x) = self.named(l) else { return };
                x.destroyed = true;
                let activity = x.activity().map(String::from);
                self.history.extend(activity.map(|a| (Move::Destroyed, a)));
            }
            "input" => self.input = number(l, "windows=").or(self.input),
            "layer" if l.contains(" rejected with status") => self.rejected += 1,
            "queued" | "accepted" | "canvas" | "presented" | "released" | "dropped" => {
                let size = value(l, " extent=").and_then(extent);
                let Some(x) = number(l, " layer=").and_then(|id| self.layer(id)) else {
                    return;
                };
                match verb {
                    "queued" => x.queued += 1,
                    "accepted" => x.accepted += 1,
                    "presented" => x.presented += 1,
                    "released" => x.released += 1,
                    "dropped" => x.superseded += 1,
                    _ => x.extent = size.or(x.extent),
                }
            }
            _ => (),
        }
    }
    /// Depth-first order with the depth of each layer. A layer whose parent
    /// was never announced is a root, and a cycle cannot loop.
    pub fn tree(&self, all: bool) -> Vec<(usize, &Layer)> {
        let shown = |x: &&Layer| all || !x.destroyed;
        let known = |id: u32| self.layers.iter().any(|x| x.id == id);
        let mut stack: Vec<(usize, &Layer)> = self
            .layers
            .iter()
            .filter(shown)
            .filter(|x| x.parent.is_none_or(|p| !known(p)))
            .map(|x| (0, x))
            .collect();
        stack.reverse();
        let mut out: Vec<(usize, &Layer)> = Vec::new();
        while let Some((depth, x)) = stack.pop() {
            if out.iter().any(|(_, o)| o.id == x.id) {
                continue;
            }
            out.push((depth, x));
            let mut children: Vec<_> = self
                .layers
                .iter()
                .filter(shown)
                .filter(|c| c.parent == Some(x.id))
                .collect();
            children.sort_by_key(|c| std::cmp::Reverse((c.z, c.id)));
            stack.extend(children.into_iter().map(|c| (depth + 1, c)));
        }
        out
    }
}

/// How the presenter's record ends.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum End {
    /// The window is open or the record stops without a word.
    #[default]
    Open,
    Revoked,
    Failed(String),
}

/// Something that happened to a window, in the order it was written.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub text: String,
    pub warn: bool,
    /// Uptime seconds of the last receipt before it. The line has no time.
    pub after: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub number: u32,
    pub source: String,
    pub extent: Option<(u32, u32)>,
}

/// Host side of the presentation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Presentation {
    pub windows: Vec<Window>,
    pub scale: Option<f64>,
    pub focused: Option<bool>,
    pub visible: Option<bool>,
    /// Last size requested by the host and last size the app answered with.
    pub requested: Option<(u32, u32)>,
    pub answered: Option<(u32, u32)>,
    pub resizes: usize,
    pub presented: usize,
    /// Receipts of the panel, which include repeated frames.
    pub panel: usize,
    pub dropped: usize,
    /// Dropped while the window was covered, when no one could see it.
    pub occluded: usize,
    pub locked: bool,
    pub first_frame_ms: Option<f64>,
    pub renderer_ms: Option<f64>,
    pub window_ms: Option<f64>,
    pub map_ms: Option<f64>,
    pub receipt_ms: Option<f64>,
    pub notes: Vec<Note>,
    pub end: End,
    /// Milliseconds from receiving an input event to sending it to the app.
    /// Only a build with input tracing writes them.
    pub input: Vec<f64>,
}

impl Presentation {
    /// Nothing when the session never opened a presenter.
    pub fn read(session: &Session) -> Option<Self> {
        let f = File::open(session.path.join("preview.stdout")).ok()?;
        Self::from_file(f).ok().flatten()
    }
    pub(crate) fn from_file(f: File) -> io::Result<Option<Self>> {
        let mut bytes = Vec::new();
        f.take(LIMIT).read_to_end(&mut bytes)?;
        Ok(Self::from_bytes(&bytes))
    }
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        (!bytes.is_empty()).then(|| Self::parse(&String::from_utf8_lossy(bytes)))
    }
    pub fn parse(text: &str) -> Self {
        let mut p = Self::default();
        let mut at = None;
        for l in text.lines() {
            let mut note = |text: String, warn| {
                if p.notes.len() < 512 {
                    p.notes.push(Note {
                        text,
                        warn,
                        after: at,
                    });
                }
            };
            if l.starts_with("presented=") {
                p.presented += 1;
                at = number(l, " time=").or(at);
            } else if l.starts_with("panel receipt=") {
                p.panel += 1;
                at = number(l, " time=").or(at);
            } else if l.starts_with("drawable dropped") {
                p.dropped += 1;
                p.occluded += usize::from(l.ends_with("occluded"));
            } else if let Some(r) = l.strip_prefix("window=") {
                let (n, r) = r.split_once(' ').unwrap_or((r, ""));
                p.windows.push(Window {
                    number: n.parse().unwrap_or(0),
                    source: value(r, "source=").map(clean).unwrap_or_default(),
                    extent: r.rsplit_once('=').and_then(|(_, e)| extent(e)),
                });
                let size = r.rsplit_once('=').map_or("", |(_, e)| e);
                note(
                    format!("Window {} opened at {}", clean(n), clean(size)),
                    false,
                );
            } else if let Some(state) = l.strip_prefix("window focus ") {
                p.focused = Some(state == "acquired");
                note(format!("Focus {}", clean(state)), false);
            } else if l == "window visible again" {
                p.visible = Some(true);
                note("Visible again".into(), false);
            } else if let Some(s) = l.strip_prefix("window backing scale=") {
                p.scale = s.parse().ok();
            } else if let Some(size) = l.strip_prefix("resize requested=") {
                p.requested = extent(size);
                p.resizes += 1;
                note(format!("Size {} requested", clean(size)), false);
            } else if l.starts_with("resize presented=") {
                p.answered = value(l, "resize presented=").and_then(extent);
                note(
                    format!("Size {} shown", clean(value(l, "presented=").unwrap_or(""))),
                    false,
                );
            } else if l.starts_with("window_hidden_ms=") {
                p.visible = Some(false);
            } else if l.starts_with("screen_locked=1") {
                p.locked = true;
                note("The screen was locked".into(), true);
            } else if l.starts_with("close ") {
                note(sentence(l), false);
            } else if l == "revoked" {
                p.end = End::Revoked;
            } else if let Some(r) = l.strip_prefix("presentation failed or revoked at ") {
                p.end = End::Failed(format!("at frame {}", clean(r)));
                note(sentence(l), true);
            } else if l.starts_with("pointer ") {
                if let (Some(a), Some(b)) = (
                    number::<u64>(l, " received_ns="),
                    number::<u64>(l, " sent_ns="),
                ) && b >= a
                    && p.input.len() < 65536
                {
                    p.input.push((b - a) as f64 / 1e6);
                }
            } else if l.starts_with("displayed=") {
                p.map_ms = number(l, "mean_map_ms=");
                p.receipt_ms = number(l, "mean_receipt_to_display_ms=");
            } else if l.starts_with("first_frame_ms=") {
                p.first_frame_ms = number(l, "first_frame_ms=");
            } else if l.starts_with("renderer_prepare_ms=") {
                p.renderer_ms = number(l, "renderer_prepare_ms=");
            } else if l.starts_with("window_prepare_ms=") {
                p.window_ms = number(l, "window_prepare_ms=");
            }
        }
        p
    }
}

fn sentence(l: &str) -> String {
    let l = clean(l);
    let mut c = l.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// Lifecycle lines the app worker writes in every regime.
pub fn lifecycle(session: &Session) -> Vec<(String, String)> {
    let Ok(f) = File::open(session.path.join("activity-probe.stdout")) else {
        return vec![];
    };
    lifecycle_file(f).0
}

/// The standalone reader accepts a prefix on I/O failure. A cached sample
/// must retain the failure and retry instead of publishing a partial result.
pub(crate) fn lifecycle_file(f: File) -> (Vec<(String, String)>, io::Result<()>) {
    let mut bytes = Vec::new();
    let status = f.take(4 << 20).read_to_end(&mut bytes).map(|_| ());
    (steps(&String::from_utf8_lossy(&bytes)), status)
}
fn steps(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.strip_prefix("visual: "))
        .filter_map(|l| {
            let (step, rest) = l.split_once(' ')?;
            ["observing", "resumed", "paused", "stopped", "destroyed"]
                .contains(&step)
                .then(|| (sentence(step), clean(rest)))
        })
        .take(256)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCENE: &str = r#"surfaceflinger: created layer "Display#1" parent=None flags=0x80004 metadata=0
surfaceflinger: created layer "Task=7#2" parent=Some(1) flags=0x80004 metadata=0
surfaceflinger: created layer "ActivityRecord{64 u0 org.a.math/.activities.Splash#47" parent=Some(2) flags=0x4 metadata=0
surfaceflinger: created layer "a1 org.a.math/org.a.math.Main#50" parent=Some(47) flags=0x4 metadata=0
surfaceflinger: updated layer "a1 org.a.math/org.a.math.Main#50" position=[3.0, 4.5] z=2 crop=[0, 0, 1080, 2400] alpha=1 hidden=false hidden_by_policy=true
surfaceflinger: queued layer=50 number=1 id=9
surfaceflinger: queued layer=50 number=2 id=10
surfaceflinger: queued layer=50 number=3 id=11
surfaceflinger: accepted layer=50 generation=1 pid=4 frame=1 format=1 stride=1 acquire=NO_FENCE
surfaceflinger: canvas layer=50 frame=1 buffer=9 extent=1080x2400
surfaceflinger: presented layer=50 frame=1 buffer=9 previous=None
surfaceflinger: dropped layer=50 frame=2 buffer=10 superseded=3
surfaceflinger: layer transaction rejected with status -1
surfaceflinger: input windows=1
surfaceflinger: destroyed layer "ActivityRecord{64 u0 org.a.math/.activities.Splash#47"
"#;
    #[test]
    fn the_scene_keeps_hierarchy_geometry_and_buffers() {
        let s = Scene::parse(SCENE);
        assert_eq!((s.layers.len(), s.rejected, s.input), (4, 1, Some(1)));
        let w = &s.layers[3];
        assert_eq!(
            (w.position, w.crop),
            (Some((3., 4.5)), Some([0, 0, 1080, 2400]))
        );
        assert_eq!(
            (w.queued, w.presented, w.superseded, w.pending()),
            (3, 1, 1, 1)
        );
        assert!(w.is_window() && w.by_policy && !w.hidden);
        assert_eq!(w.extent, Some((1080, 2400)));
        assert_eq!(
            s.history,
            [
                (Move::Created, "org.a.math/.activities.Splash".to_string()),
                (Move::Destroyed, "org.a.math/.activities.Splash".to_string()),
            ]
        );
        let tree: Vec<_> = s.tree(true).iter().map(|(d, l)| (*d, l.id)).collect();
        assert_eq!(tree, [(0, 1), (1, 2), (2, 47), (3, 50)]);
        assert!(!s.tree(false).iter().any(|(_, l)| l.id == 47));
        assert_eq!(
            Scene::parse("noise\nsurfaceflinger: created layer broken\n").layers,
            []
        );
    }
    #[test]
    fn a_cycle_of_parents_ends() {
        let s = Scene::parse(
            "surfaceflinger: created layer \"a#1\" parent=Some(2) x\nsurfaceflinger: created layer \"b#2\" parent=Some(1) x\nsurfaceflinger: created layer \"c#3\" parent=None x\n",
        );
        assert_eq!(s.tree(true).len(), 1);
    }
    #[test]
    fn the_presenter_tells_state_size_and_end() {
        let p = Presentation::parse(
            "renderer_prepare_ms=12.5\nwindow backing scale=2.0\nwindow=1 source=APK RGBX=1080x2400\nwindow focus acquired\nfirst_frame_ms=50\npresented=1 time=10.5\npanel receipt=8 alpha=1.0 time=10.6\ndrawable dropped frame=3 occluded\ndrawable dropped frame=4\nresize requested=1070x2400\nresize presented=1070x2400 frame=5\npointer id=1 action=0 received_ns=1000000 mapped_ns=1 sent_ns=3000000\nwindow focus lost\nrevoked\n",
        );
        assert_eq!(
            p.windows,
            [Window {
                number: 1,
                source: "APK".into(),
                extent: Some((1080, 2400))
            }]
        );
        assert_eq!(
            (p.scale, p.focused, p.end.clone()),
            (Some(2.), Some(false), End::Revoked)
        );
        assert_eq!((p.presented, p.panel, p.dropped, p.occluded), (1, 1, 2, 1));
        assert_eq!(
            (p.requested, p.answered),
            (Some((1070, 2400)), Some((1070, 2400)))
        );
        assert_eq!(p.input, [2.]);
        assert_eq!(
            (
                p.notes.first().unwrap().after,
                p.notes.last().unwrap().after
            ),
            (None, Some(10.6))
        );
        assert!(matches!(
            Presentation::parse("presentation failed or revoked at 9\n").end,
            End::Failed(_)
        ));
        assert_eq!(Presentation::parse("presented=1 time=1\n").map_ms, None);
    }
    #[test]
    fn lifecycle_reads_only_known_steps() {
        assert_eq!(
            steps(
                "visual: observing org.a.b\nvisual: window layout 1x2\nvisual: destroyed finishing org.a.b\n"
            ),
            [
                ("Observing".into(), "org.a.b".into()),
                ("Destroyed".into(), "finishing org.a.b".into())
            ]
        );
    }
}
