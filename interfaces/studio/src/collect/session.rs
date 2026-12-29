//! Resolve selections against the current visible snapshot, including watch sources.
use super::*;

/// Session a page shows when the person has not chosen one: live first, then
/// the newest with an application.
pub fn default<'a>(all: &'a [Session], chosen: Option<&str>) -> Option<&'a Session> {
    let live = || all.iter().filter(|s| s.is_live());
    chosen
        .and_then(|id| all.iter().find(|s| s.id.starts_with(id)))
        .or_else(|| live().find(|s| !s.package.is_empty()))
        .or_else(|| live().next())
        .or_else(|| all.iter().find(|s| !s.package.is_empty()))
        .or_else(|| all.first())
}

/// A capture may name an abbreviated session. Views opened from a record
/// already know its source, even when the person has paused the log stream.
#[derive(Clone, Debug, PartialEq)]
pub enum SessionChoice {
    Query(String),
    /// The performance chart alone requests presentation receipts.
    FrameChart(Option<String>),
    Exact { id: String, path: PathBuf },
    Unavailable,
}

impl SessionChoice {
    pub fn from_session(s: &Session) -> Self {
        Self::Exact { id: s.id.clone(), path: s.path.clone() }
    }

    /// Resolve a capture once, after the collector has published sessions.
    /// A full ID wins over any longer spelling. Reject ambiguous origins.
    pub fn pin(&mut self, all: &[Session]) {
        let Self::Query(id) = self else { return };
        if all.is_empty() {
            return;
        }
        let mut full = all.iter().filter(|s| s.id == *id);
        let found = if id.is_empty() {
            None
        } else if let Some(s) = full.next() {
            full.next().is_none().then_some(s)
        } else {
            let mut prefix = all.iter().filter(|s| s.id.starts_with(id.as_str()));
            prefix.next().filter(|_| prefix.next().is_none())
        };
        *self = found.map(Self::from_session).unwrap_or(Self::Unavailable);
    }

    pub(super) fn id(&self) -> Option<&str> {
        match self {
            Self::Exact { id, .. } | Self::Query(id) => Some(id),
            Self::FrameChart(choice) => choice.as_deref(),
            Self::Unavailable => None,
        }
    }
}

pub fn inspector<'a>(all: &'a [Session], chosen: Option<&SessionChoice>) -> Option<&'a Session> {
    match chosen {
        None => default(all, None),
        Some(SessionChoice::Exact { id, path }) =>
            all.iter().find(|s| s.id == *id && s.path == *path),
        Some(SessionChoice::Query(_) | SessionChoice::FrameChart(_) | SessionChoice::Unavailable) => None,
    }
}

impl Collector {
    /// Refresh the selected chart after the session list has enforced
    /// visibility. A preview-only event must not clone the session tree.
    pub(super) fn preview_change(&mut self, want: &Want, first: bool) -> Option<Change> {
        let selected = match (&want.page, &want.session) {
            (Page::Performance, Some(SessionChoice::FrameChart(choice))) => {
                default(&self.sessions.items, choice.as_deref())
            }
            _ => None,
        };
        let clear = || Box::new(|d: &mut Data| d.frames = None) as Change;
        let Some(s) = selected else {
            let previous = self.preview.take();
            return (previous.is_some() || first).then(clear);
        };
        let Ok(version) = sessions::PreviewVersion::probe(s) else {
            self.preview = None;
            return Some(clear());
        };
        let same = self.preview.as_ref().is_some_and(|cached| {
            cached.epoch == want.epoch && cached.version == version
                && cached.id == s.id && cached.path == s.path
        });
        if !same {
            let Ok(frames) = version.read(s) else {
                self.preview = None;
                return Some(clear());
            };
            self.preview = Some(Preview {
                epoch: want.epoch,
                version,
                id: s.id.clone(),
                path: s.path.clone(),
                frames: Arc::new(frames),
            });
        } else if !first {
            return None;
        }
        let cached = self.preview.as_ref()?;
        let sample = (cached.id.clone(), cached.path.clone(), cached.frames.clone());
        Some(Box::new(move |d| d.frames = Some(sample)))
    }

    fn clear_focus(&mut self) -> Change {
        self.focus = Default::default();
        self.focus_frames = None;
        self.focus_report = None;
        Box::new(|d| {
            d.offer_report = Arc::default();
            d.focus = Arc::default();
            d.frames = None;
        })
    }

    pub(super) fn focus(&mut self, want: &Want) -> Option<Change> {
        let first = self.first(Feed::Focus, want);
        let Some(s) = self.focus_session(want) else {
            // Forget stale services when an explicit target leaves the list.
            if !first && self.focus.1.id.is_empty() {
                return None;
            }
            return Some(self.clear_focus());
        };
        let chart = want.page == Page::Graphics;
        let eligible = !chart && aether_admin::services::OfferReport::eligible(s);
        let version = FocusVersion::probe(s).ok();
        let same = version.is_some()
            && self.focus.0 == version.map(|v| (want.epoch, v))
            && self.focus.1.id == s.id
            && self.focus.1.path == s.path
            && if chart {
                self.focus_frames.is_some()
            } else {
                self.focus_report.as_ref().is_some_and(|(old, _)| *old == eligible)
            };
        if same && !first {
            return None;
        }
        if !same {
            let loaded = version.and_then(|v| {
                if chart {
                    v.read_with_frames(s)
                        .ok()
                        .map(|(focus, frames)| (v, focus, Some(Arc::new(frames)), None))
                } else {
                    v.read_with_releases(s)
                        .ok()
                        .map(|(focus, report)| (v, focus, None, Some((eligible, Arc::new(report)))))
                }
            });
            let Some((stamp, value, frames, report)) = loaded else {
                // A refused or unstable sample cannot authorize stale data.
                // watched() requests a bounded retry even for an ended session.
                return Some(self.clear_focus());
            };
            self.focus_frames = frames;
            self.focus_report = report;
            self.focus = (Some((want.epoch, stamp)), Arc::new(value));
        }
        let methods = self
            .methods
            .get_or_insert_with(|| Arc::new(Methods::load()))
            .clone();
        let focus = self.focus.1.clone();
        let frames = self.focus_frames.clone();
        let report = self.focus_report.as_ref().map(|(_, r)| r.clone());
        Some(Box::new(move |d| {
            d.offer_report = report.unwrap_or_default();
            d.frames = frames.map(|f| (focus.id.clone(), focus.path.clone(), f));
            d.focus = focus;
            d.methods = methods;
        }))
    }

    /// Both the reader and its wakeups must resolve links against the visible
    /// snapshot, even if a paused page still knows a directory that left it.
    pub(super) fn log_sources<T>(&self, scope: &Scope, read: impl FnOnce(&[&Session], &[&str]) -> T) -> T {
        match scope {
            Scope::Any => {
                let picked: Vec<_> = self.sessions.items.iter().take(2).collect();
                let names: Vec<_> = self.names.iter().take(2).map(String::as_str).collect();
                read(&picked, &names)
            }
            Scope::Session(id) => {
                let picked: Vec<_> = self.sessions.items.iter().filter(|s| &s.id == id).collect();
                read(&picked, &[])
            }
            Scope::Exact { id, path } => {
                let picked = self.sessions.items.iter()
                    .find(|s| s.id == *id && s.path == *path);
                read(picked.as_slice(), &[])
            }
            Scope::Batch(name) => read(&[], &[name]),
        }
    }

    pub(super) fn focus_session(&self, want: &Want) -> Option<&Session> {
        let requested = want.session.as_ref();
        if want.page == Page::Qgk {
            inspector(&self.sessions.items, requested)
        } else {
            default(&self.sessions.items, requested.and_then(SessionChoice::id))
        }
    }
}
