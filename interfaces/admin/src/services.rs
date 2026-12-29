//! Binder services of one session: what was published and what was used.
//!
//! The broker writes the first offer of each name, the first lookup and the
//! first transaction of each code per client (`binder-offer`,
//! `binder-interest` and `binder-first`). They prove use, not volume: later
//! calls of the same code are not recorded (see AET-165).
use crate::{
    journal::clean,
    sessions::{BROKER_LOGS, FileVersion, Frames, Session, broker_lines, optional_version, session_dir},
    windows::{self, Presentation, Scene},
};
use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

/// What one session recorded beyond its journal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Focus {
    pub id: String,
    pub path: PathBuf,
    pub services: Services,
    pub ownership: Option<Ownership>,
    /// Absent when no compositor narrated the session.
    pub scene: Option<Scene>,
    pub presentation: Option<Presentation>,
    pub lifecycle: Vec<(String, String)>,
}

/// Identity of every optional input, independent of the journal's size limit.
/// Absence is cacheable, unlike a refused file or a failed observation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FocusVersion([Option<FileVersion>; FOCUS_FILES.len()]);

/// Watch even absent names so new files invalidate the same observation.
pub const FOCUS_FILES: [&str; 5] = [
    BROKER_LOGS[0],
    BROKER_LOGS[1],
    "preview.stdout",
    "activity-probe.stdout",
    "regime.json",
];

impl FocusVersion {
    pub fn probe(session: &Session) -> io::Result<Self> {
        let dir = session_dir(session)?;
        let mut versions = [None; FOCUS_FILES.len()];
        for (slot, name) in versions.iter_mut().zip(FOCUS_FILES) {
            *slot = optional_version(&dir.join(name))?;
        }
        Ok(Self(versions))
    }

    /// Never publish a replacement discovered between probing and opening.
    /// A final sweep also catches appends and renames during another read.
    pub fn read(self, session: &Session) -> io::Result<Focus> {
        self.read_inputs(session, None)
    }

    /// Graphics draws the window facts and intervals together. Read the
    /// same bytes for both while keeping the Inspector free of frame work.
    pub fn read_with_frames(self, session: &Session) -> io::Result<(Focus, Frames)> {
        let mut frames = Frames::default();
        let focus = self.read_inputs(session, Some(&mut frames))?;
        Ok((focus, frames))
    }

    fn read_inputs(self, session: &Session, mut frames: Option<&mut Frames>) -> io::Result<Focus> {
        let mut result = Focus {
            id: session.id.clone(),
            path: session.path.clone(),
            ..Focus::default()
        };
        let mut scene = Scene::default();
        let mut index = Vec::new();
        for (name, version) in FOCUS_FILES.into_iter().zip(self.0) {
            let Some(version) = version else { continue };
            let path = session.path.join(name);
            let (file, meta) = version.open(&path)?;
            match name {
                "preview.stdout" => {
                    let mut bytes = Vec::new();
                    file.take(windows::LIMIT).read_to_end(&mut bytes)?;
                    result.presentation = Presentation::from_bytes(&bytes);
                    if let Some(out) = frames.take()
                        && meta.len() == bytes.len() as u64
                    {
                        *out = Frames::from_bytes(&bytes);
                    }
                }
                "activity-probe.stdout" => {
                    let (steps, status) = windows::lifecycle_file(file);
                    status?;
                    result.lifecycle = steps;
                }
                "regime.json" => {
                    let mut bytes = Vec::new();
                    file.take(2_000_000).read_to_end(&mut bytes)?;
                    result.ownership = serde_json::from_slice(&bytes)
                        .ok()
                        .as_ref()
                        .and_then(Ownership::from_json);
                }
                _ => broker_lines(file, |line| {
                    result.services.record(&mut index, line);
                    scene.record(line);
                })?,
            }
        }
        if Self::probe(session)? != self {
            return Err(io::ErrorKind::InvalidData.into());
        }
        result.scene = (!scene.layers.is_empty()).then_some(scene);
        Ok(result)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Client {
    pub pid: i32,
    pub role: String,
    /// Microseconds of the broker clock.
    pub first: u64,
    /// Transaction codes in the order they first appeared.
    pub codes: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Use {
    /// A client called it.
    Used,
    /// Looked up and never called.
    Consulted,
    /// Published with no client in this session.
    Unused,
    /// Looked up while nobody offered it.
    Missing,
}
impl Use {
    pub const ALL: [Self; 4] = [Self::Used, Self::Consulted, Self::Unused, Self::Missing];
    pub fn name(self) -> &'static str {
        match self {
            Self::Used => "Used",
            Self::Consulted => "Looked up only",
            Self::Unused => "Never used",
            Self::Missing => "Not offered",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    pub name: String,
    /// Process that published it and when.
    pub offer: Option<(i32, u64)>,
    pub clients: Vec<Client>,
    /// Client roles that looked it up, with the time of the first lookup.
    pub lookups: Vec<(String, u64)>,
}
impl Service {
    pub fn usage(&self) -> Use {
        match (self.offer, self.clients.is_empty(), self.lookups.is_empty()) {
            (_, false, _) => Use::Used,
            (None, true, _) => Use::Missing,
            (_, true, false) => Use::Consulted,
            _ => Use::Unused,
        }
    }
    /// Time the service stood published before its first client.
    pub fn idle(&self) -> Option<u64> {
        let first = self.clients.iter().map(|c| c.first).min()?;
        first.checked_sub(self.offer?.1)
    }
    pub fn codes(&self) -> usize {
        self.clients.iter().map(|c| c.codes.len()).sum()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Services {
    pub items: Vec<Service>,
    /// Last broker time seen, the span the counts refer to.
    pub until: u64,
}
impl Services {
    pub fn count(&self, usage: Use) -> usize {
        self.items.iter().filter(|s| s.usage() == usage).count()
    }
    pub fn published(&self) -> usize {
        self.items.iter().filter(|s| s.offer.is_some()).count()
    }
    pub fn read(session: &Session) -> Self {
        let mut all = Self::default();
        let mut index = Vec::new();
        for file in BROKER_LOGS {
            all.file(&mut index, &session.path.join(file));
        }
        all
    }
    fn file(&mut self, index: &mut Vec<usize>, path: &Path) {
        if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            return;
        }
        let Ok(file) = File::open(path) else { return };
        let _ = broker_lines(file, |line| self.record(index, line));
    }
    fn record(&mut self, index: &mut Vec<usize>, line: &[u8]) {
        if line.starts_with(b"binder-") {
            self.line(index, &String::from_utf8_lossy(line));
        }
    }
    pub fn parse(text: &str) -> Self {
        let mut all = Self::default();
        let mut index = Vec::new();
        text.lines().for_each(|l| all.line(&mut index, l));
        all
    }
    fn line(&mut self, index: &mut Vec<usize>, line: &str) {
        let Some((name, us, pid, event)) = observation(line) else {
            return;
        };
        self.until = self.until.max(us);
        // Only positions are sorted. The public vector retains arrival order
        // and owns each name once, across both broker logs.
        let at = match index.binary_search_by(|&i| self.items[i].name.as_str().cmp(name)) {
            Ok(position) => index[position],
            Err(position) if self.items.len() < 1024 => {
                let at = self.items.len();
                self.items.push(Service {
                    name: name.to_owned(),
                    offer: None,
                    clients: vec![],
                    lookups: vec![],
                });
                index.insert(position, at);
                at
            }
            Err(_) => return,
        };
        let s = &mut self.items[at];
        match event {
            Observation::Offer => {
                s.offer.get_or_insert((pid, us));
            }
            Observation::Interest(role) => {
                if !s.lookups.iter().any(|(r, _)| r == role) {
                    s.lookups.push((role.to_owned(), us));
                }
            }
            Observation::First(role, code) => {
                match s.clients.iter_mut().find(|c| c.pid == pid && c.role == role) {
                    Some(c) if !c.codes.contains(&code) => c.codes.push(code),
                    Some(_) => (),
                    None => s.clients.push(Client {
                        pid,
                        role: role.to_owned(),
                        first: us,
                        codes: vec![code],
                    }),
                }
            }
        }
    }
}

enum Observation<'a> {
    Offer,
    Interest(&'a str),
    First(&'a str, u32),
}

// Roles include android:ui. A cleaned or truncated identity would no longer
// equal the token used for deduplication. Ordinary ASCII needs no allocation.
fn valid_role(role: &str) -> bool {
    !role.is_empty()
        && ((role.len() <= 1024 && role.bytes().all(|b| b.is_ascii_graphic()))
            || clean(role) == role)
}

/// Only complete, recognized observations can affect the clock, capacity
/// or usage. A future event with a name is not evidence of a missing service.
fn observation(line: &str) -> Option<(&str, u64, i32, Observation<'_>)> {
    let mut words = line.split_ascii_whitespace();
    let kind = words.next()?;
    if !matches!(kind, "binder-offer" | "binder-interest" | "binder-first") {
        return None;
    }
    let (mut us, mut pid, mut role, mut name, mut code) = (None, None, None, None, None);
    for word in words {
        let (slot, value) = match word.split_once('=') {
            Some(("us", v)) => (&mut us, v),
            Some(("pid", v)) => (&mut pid, v),
            Some(("role", v)) => (&mut role, v),
            Some(("name", v)) => (&mut name, v),
            Some(("code", v)) => (&mut code, v),
            _ => continue,
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    let us = us?.parse().ok()?;
    let pid = pid?.parse().ok()?;
    let name = name?;
    // The broker limits a service name to 127 ASCII bytes. A validated
    // name can be compared by borrowing the line through the whole lookup.
    if pid <= 0
        || name.is_empty()
        || name.len() > 127
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
    {
        return None;
    }
    let event = if kind == "binder-offer" {
        Observation::Offer
    } else {
        let role = role?;
        if !valid_role(role) {
            return None;
        }
        match (kind, code?.parse().ok()?) {
            ("binder-interest", 1 | 2) => Observation::Interest(role),
            ("binder-first", code) => Observation::First(role, code),
            _ => return None,
        }
    };
    Some((name, us, pid, event))
}

/// Who the regime says answers each responsibility (`regime.json`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ownership {
    pub default_owner: String,
    /// Moved to an Aether authority in the hybrid regime.
    pub transferred: Vec<String>,
    pub eliminated: Vec<String>,
    pub unavailable: Vec<String>,
    /// Answered for the contracts that were proven and refused for the rest.
    pub partial: Vec<String>,
    /// Names published only so that a client can look them up.
    pub facades: Vec<String>,
    pub reasons: Vec<(String, String)>,
}
impl Ownership {
    pub fn read(session: &Session) -> Option<Self> {
        Self::from_json(&crate::journal::json(&session.path.join("regime.json")))
    }
    fn from_json(v: &serde_json::Value) -> Option<Self> {
        v["regime"].as_str()?;
        let list = |key: &str| -> Vec<String> {
            v[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(clean))
                .collect()
        };
        Some(Self {
            default_owner: v["default_owner"].as_str().map(clean).unwrap_or_default(),
            transferred: list("transferred"),
            eliminated: list("eliminated"),
            unavailable: list("unavailable"),
            partial: list("partial"),
            facades: list("facade_offers"),
            reasons: v["reasons"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, x)| Some((clean(k), clean(x.as_str()?))))
                .collect(),
        })
    }
}

/// Names of transaction codes, from the counts recorded with the AIDL of the
/// pinned image. A code outside those counts stays a number.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Methods(std::collections::HashMap<(&'static str, u32), String>);

const INTERFACES: [(&str, &str); 11] = [
    ("android.app.IActivityManager", "activity"),
    ("android.app.IActivityTaskManager", "activity_task"),
    ("android.content.pm.IPackageManager", "package"),
    ("android.hardware.display.IDisplayManager", "display"),
    ("android.net.IConnectivityManager", "connectivity"),
    ("android.os.INetworkManagementService", "network_management"),
    ("android.os.IUserManager", "user"),
    ("android.view.IWindowManager", "window"),
    (
        "android.view.accessibility.IAccessibilityManager",
        "accessibility",
    ),
    (
        "com.android.internal.app.IVoiceInteractionManagerService",
        "voiceinteraction",
    ),
    (
        "com.android.internal.view.IInputMethodManager",
        "input_method",
    ),
];

impl Methods {
    pub fn load() -> Self {
        let mut all = Self::default();
        for e in std::fs::read_dir("tasks/evidencias/169")
            .into_iter()
            .flatten()
            .flatten()
        {
            if e.file_name()
                .to_str()
                .is_some_and(|n| n.starts_with("binder-count-") && n.ends_with(".tsv"))
            {
                all.add(&crate::journal::read(&e.path()));
            }
        }
        all
    }
    fn add(&mut self, text: &str) {
        for l in text.lines() {
            let c: Vec<_> = l.split('\t').collect();
            let [_, _, _, interface, code, method, ..] = c[..] else {
                continue;
            };
            if let (Some((_, service)), Ok(code), true) = (
                INTERFACES.iter().find(|(i, _)| *i == interface),
                code.parse(),
                method != "-",
            ) {
                self.0.insert((service, code), clean(method));
            }
        }
    }
    pub fn name(&self, service: &str, code: u32) -> String {
        // Reserved codes every Binder node answers.
        match code {
            0x5f4e_5446 => return "interface descriptor".into(),
            0x5f50_4e47 => return "ping".into(),
            0x5f44_4d50 => return "dump".into(),
            _ => (),
        }
        INTERFACES
            .iter()
            .find(|(_, s)| *s == service)
            .and_then(|(_, s)| self.0.get(&(*s, code)))
            .cloned()
            .unwrap_or_else(|| format!("code {code}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const LOG: &str = "binder-offer us=10 pid=1 name=activity\n\
        binder-offer us=11 pid=1 name=clipboard\n\
        binder-offer us=12 pid=1 name=package\n\
        binder-interest us=20 pid=7 role=org.a.b name=package code=2\n\
        binder-interest us=21 pid=7 role=org.a.b name=power code=1\n\
        noise\nbinder-first us=x pid=7 role=org.a.b name=activity code=1\n\
        binder-first us=40 pid=7 role=org.a.b name=activity code=25 since_offer_us=30\n\
        binder-first us=41 pid=7 role=org.a.b name=activity code=25 since_offer_us=31\n\
        binder-first us=42 pid=7 role=org.a.b name=activity code=30 since_offer_us=32\n";
    #[test]
    fn publication_and_use_are_different_facts() {
        let s = Services::parse(LOG);
        let usage = |n: &str| s.items.iter().find(|s| s.name == n).unwrap().usage();
        assert_eq!(usage("activity"), Use::Used);
        assert_eq!(usage("clipboard"), Use::Unused);
        assert_eq!(usage("package"), Use::Consulted);
        assert_eq!(usage("power"), Use::Missing);
        assert_eq!((s.published(), s.until), (3, 42));
        let a = &s.items[0];
        assert_eq!((a.idle(), a.codes()), (Some(30), 2));
        assert_eq!(Services::parse("").count(Use::Used), 0);
    }
    #[test]
    fn a_code_without_evidence_stays_a_number() {
        let mut m = Methods::default();
        m.add("tipo\tr\td\tinterface\tcodigo\tmetodo\ncall\ta\ts\tandroid.app.IActivityManager\t25\tattachApplication\t0\t1\ncall\ta\ts\tandroid.app.IActivityManager\t99\t-\t0\t1\n");
        assert_eq!(m.name("activity", 25), "attachApplication");
        assert_eq!(m.name("activity", 99), "code 99");
        assert_eq!(m.name("window", 25), "code 25");
        assert_eq!(m.name("any", 0x5f50_4e47), "ping");
    }
}
