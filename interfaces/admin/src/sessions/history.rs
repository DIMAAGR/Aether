//! Discover candidates and reuse stable, closed sessions. Visibility is
//! decided by the current host scan before reading a new row's attachments.
use super::{Details, FileVersion, JOURNAL, Journal, Session, State, open, owned, recent};
use crate::{
    journal::ROOT,
    runs::{self, Run},
};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect()
}

fn named(p: &Path, prefix: &str) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with(prefix))
}

/// Candidate directories, newest first. Only directory entries are read.
pub fn discover(with_batches: bool) -> Vec<PathBuf> {
    let root = Path::new(ROOT);
    let mut found = Vec::new();
    for dir in subdirs(root) {
        if named(&dir, "activity-") {
            let scratch = dir.extension().is_some_and(|e| e == "scratch");
            found.push(if scratch { dir.join("session") } else { dir });
        }
    }
    if with_batches {
        for suite in subdirs(&root.join("suites")) {
            for batch in subdirs(&suite) {
                for case in subdirs(&batch) {
                    found.extend(subdirs(&case).into_iter().filter(|d| named(d, "activity-")));
                }
            }
        }
    }
    let mut dated: Vec<_> = found
        .into_iter()
        .filter_map(|p| {
            let meta = p.join(JOURNAL).symlink_metadata().ok()?;
            FileVersion::eligible(&meta).then_some(())?;
            Some((meta.created().ok()?, p))
        })
        .collect();
    dated.sort_by(|a, b| b.cmp(a));
    dated.into_iter().map(|(_, p)| p).collect()
}

/// Directories of runs that started and have no journal yet. Watching them
/// is how an interface notices the first event.
pub fn opening() -> Vec<PathBuf> {
    subdirs(Path::new(ROOT))
        .into_iter()
        .filter(|d| named(d, "activity-") && d.extension().is_some_and(|e| e == "scratch"))
        .filter(|d| d.metadata().and_then(|m| m.modified()).is_ok_and(recent))
        .flat_map(|d| [d.join("session"), d])
        .filter(|d| d.is_dir() && !d.join(JOURNAL).exists())
        .collect()
}

#[derive(Clone, Copy)]
pub struct Scan(pub fn() -> Vec<Run>);
impl Default for Scan {
    fn default() -> Self {
        Self(runs::list)
    }
}

/// Parsed sessions, reused while the journal has not changed.
#[derive(Default)]
pub struct Sessions {
    // The visible items own the event vectors. Only a finished, retained
    // journal can be reused without another liveness and ownership check.
    cache: HashMap<PathBuf, (FileVersion, usize, Details)>,
    dirs: Vec<PathBuf>,
    /// Lists the runs of the host. Tests replace it, because another checkout
    /// may be running an app at the same time.
    pub scan: Scan,
    pub items: Vec<Session>,
    /// Runs in progress, with or without a session that can be read.
    pub runs: Vec<Run>,
}

impl Sessions {
    /// Returns whether anything visible changed.
    pub fn refresh(&mut self, limit: usize) -> bool {
        self.dirs = discover(true);
        self.dirs.truncate(limit);
        self.read(None)
    }
    /// The same without looking for new directories, for a timer. A file
    /// event announces those, and walking every batch costs more than the rest.
    pub fn beat(&mut self, limit: usize) -> bool {
        if self.dirs.is_empty() || self.unread().any(|r| !r.private) {
            return self.refresh(limit);
        }
        self.read(Some(limit))
    }
    fn read(&mut self, rediscover: Option<usize>) -> bool {
        // Probe before moving any rows. The same observation detects a
        // missing journal on a timer and supplies its cache key on a hit.
        let journals: Vec<_> = self.dirs.iter().map(|dir| Journal::probe(dir)).collect();
        if let Some(limit) = rediscover
            && journals.iter().any(Option::is_none)
        {
            return self.refresh(limit);
        }
        let mut items = Vec::with_capacity(self.dirs.len());
        let mut seen = HashMap::with_capacity(self.cache.len());
        let runs = (self.scan.0)();
        let mut changed = runs != self.runs;
        for (dir, journal) in self.dirs.iter().zip(journals) {
            let Some(journal) = journal else {
                continue;
            };
            let version = journal.version;
            if let Some((path, (prior, index, mut details))) = self.cache.remove_entry(dir)
                && prior == version
                && let Some(s) = self.items.get_mut(index)
                && s.path == path
                && s.state == State::Ended
            {
                // Insertion or removal can move an otherwise unchanged row.
                // A cache entry is consumed once. Keep old indexes stable
                // until all remaining rows have been compared.
                changed |= index != items.len();
                changed |= details.refresh(s);
                seen.insert(path, (version, items.len(), details));
                items.push(std::mem::take(s));
                continue;
            }
            let Some((s, mut details)) = Session::from_journal(dir, journal) else {
                continue;
            };
            // Resolve private ownership before opening any ancillary file.
            let Some(mut s) = owned(s, &runs) else {
                continue;
            };
            details.refresh(&mut s);
            if !changed {
                changed = self.items.get(items.len()) != Some(&s);
            }
            if s.state == State::Ended && !open(dir) {
                seen.insert(dir.clone(), (version, items.len(), details));
            }
            items.push(s);
        }
        self.cache = seen;
        changed |= items.len() != self.items.len();
        self.items = items;
        self.runs = runs;
        changed
    }
    /// Runs that no readable session describes: just started, private or
    /// waiting for the first event.
    pub fn unread(&self) -> impl Iterator<Item = &Run> {
        self.runs
            .iter()
            .filter(|r| !self.live().any(|s| s.workers.iter().any(|w| r.owns(w))))
    }
    /// Run that owns a live session.
    pub fn run(&self, s: &Session) -> Option<&Run> {
        self.runs
            .iter()
            .find(|r| s.is_live() && s.workers.iter().any(|w| r.owns(w)))
    }
    pub fn live(&self) -> impl Iterator<Item = &Session> {
        self.items.iter().filter(|s| s.is_live())
    }
}
