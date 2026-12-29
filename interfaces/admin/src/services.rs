//! Binder services of one session: what was published and what was used.
//!
//! The broker writes the first offer of each name, the first lookup and the
//! first transaction of each code per client (`binder-offer`,
//! `binder-interest` and `binder-first`). They prove use, not volume: later
//! calls of the same code are not recorded (see AET-165).
use crate::{
    journal::clean,
    limited_file::{self, FileVersion},
    sessions::{BROKER_LOGS, Frames, Session, optional_version, session_dir},
    windows::{self, Presentation, Scene},
};
use std::{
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

/// One authority offer. The confirmation bounds when strong references
/// were gone. It cannot date ServiceManager withdrawal or client death.
#[derive(Debug)]
pub struct OfferEvidence {
    service: usize,
    pub ordinal: usize,
    pub pid: i32,
    pub offered_us: u64,
    pub confirmed_us: Option<u64>,
}

/// Published only with its companion Focus. The index refers to the
/// original Services::items order, before filtering or sorting by the UI.
#[derive(Default)]
pub struct OfferReport {
    entries: Vec<OfferEvidence>,
    verified: bool,
    partial: bool,
}

impl OfferReport {
    /// A broker file can settle before the journal. Include the admission
    /// decision in the Inspector cache even when no file size changed.
    pub fn eligible(session: &Session) -> bool {
        session.state == crate::sessions::State::Ended
            && session.regime == Some(crate::sessions::Regime::QuickCore)
            && session.failure.is_none()
            && session.events.last().is_some_and(|e| !e.journal_cut)
    }

    /// The terminal counts match the observed lines. An acknowledged
    /// coverage gap can still leave individual offers unconfirmed.
    pub fn verified(&self) -> bool {
        self.verified
    }

    pub fn partial(&self) -> bool {
        self.partial
    }

    pub fn offers(&self, service: usize) -> impl Iterator<Item = &OfferEvidence> {
        self.entries.iter().filter(move |e| e.service == service)
    }
}

// Only authority.stderr starts the offer sequence. Keep the first 1024
// service indexes, yet count every reoffer to validate the final marker.
#[derive(Default)]
struct ReleaseLog {
    report: OfferReport,
    offered: u64,
    confirmed: usize,
    previous: usize,
    last_us: u64,
    invalid: bool,
    quickcore: bool,
}

impl ReleaseLog {
    fn accept(&mut self, line: &[u8], offer: Option<(usize, i32, u64)>, services: &Services) {
        if self.invalid {
            return;
        }
        if !line.ends_with(b"\n") {
            self.invalid = true;
        } else if line.starts_with(b"binder-release") {
            // authority.stderr is the first input. No other source's
            // timestamps have entered Services::until at this point.
            self.last_us = self.last_us.max(services.until);
            self.invalid = std::str::from_utf8(&line[..line.len() - 1])
                .ok()
                .and_then(|record| self.release(record, services))
                .is_none();
        } else if line.starts_with(b"binder-offer") || offer.is_some() {
            let Some((service, pid, offered_us)) = offer else {
                self.invalid = true;
                return;
            };
            if self.previous != 0
                || self.report.partial
                || self.report.verified
                || offered_us < self.last_us.max(services.until)
            {
                self.invalid = true;
                return;
            }
            self.last_us = offered_us;
            self.offered += 1;
            if self.offered <= 1024 {
                self.report.entries.push(OfferEvidence {
                    service,
                    ordinal: self.offered as usize,
                    pid,
                    offered_us,
                    confirmed_us: None,
                });
            }
        } else if (line.starts_with(b"binder-first ") || line.starts_with(b"binder-interest "))
            && (self.previous != 0 || self.report.partial || self.report.verified)
        {
            self.invalid = true;
        }
    }

    fn release(&mut self, line: &str, services: &Services) -> Option<()> {
        if self.report.verified {
            return None;
        }
        let mut fields = line.split(' ');
        let kind = fields.next()?;
        let mut take = |key: &str| {
            let value = fields.next()?.strip_prefix(key)?;
            if matches!(key, "offers=" | "confirmed=" | "us=" | "pid=" | "offer=")
                && !canonical_prefix(value)
            {
                return None;
            }
            Some(value)
        };
        if kind == "binder-release-end" {
            if take("offers=")?.parse::<u64>().ok()? != self.offered
                || take("confirmed=")?.parse::<usize>().ok()? != self.confirmed
                || (!self.report.partial && self.offered != self.confirmed as u64)
                || fields.next().is_some()
            {
                return None;
            }
            self.report.verified = true;
            return Some(());
        }
        let us = take("us=")?.parse::<u64>().ok()?;
        if self.report.partial || us < self.last_us {
            return None;
        }
        self.last_us = us;
        if kind == "binder-release-incomplete" {
            if take("reason=")? != "unconfirmed" || fields.next().is_some() {
                return None;
            }
            self.report.partial = true;
            return Some(());
        }
        let pid = take("pid=")?.parse::<i32>().ok()?;
        let name = take("name=")?;
        let ordinal = take("offer=")?.parse::<usize>().ok()?;
        if kind != "binder-release"
            || ordinal <= self.previous
            || take("proof=")? != "unreferenced"
            || fields.next().is_some()
        {
            return None;
        }
        let event = self.report.entries.get_mut(ordinal - 1)?;
        if pid != event.pid || name != services.items.get(event.service)?.name {
            return None;
        }
        event.confirmed_us = Some(us);
        self.confirmed += 1;
        self.previous = ordinal;
        Some(())
    }
}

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
        self.read_inputs(session, None, None)
    }

    /// Graphics draws the window facts and intervals together. Read the
    /// same bytes for both while keeping the Inspector free of frame work.
    pub fn read_with_frames(self, session: &Session) -> io::Result<(Focus, Frames)> {
        let mut frames = Frames::default();
        let focus = self.read_inputs(session, Some(&mut frames), None)?;
        Ok((focus, frames))
    }

    /// Only an intact, final authority stream associates the indexed
    /// offers with this Focus. Usage remains available on older captures.
    pub fn read_with_releases(self, session: &Session) -> io::Result<(Focus, OfferReport)> {
        if !OfferReport::eligible(session) {
            return Ok((self.read(session)?, OfferReport::default()));
        }
        let mut log = ReleaseLog::default();
        let focus = self.read_inputs(session, None, Some(&mut log))?;
        let report = if log.quickcore && log.report.verified && !log.invalid {
            log.report
        } else {
            OfferReport::default()
        };
        Ok((focus, report))
    }

    fn read_inputs(
        self,
        session: &Session,
        mut frames: Option<&mut Frames>,
        mut releases: Option<&mut ReleaseLog>,
    ) -> io::Result<Focus> {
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
                    file.take(limited_file::LIMIT).read_to_end(&mut bytes)?;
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
                    let document = serde_json::from_slice::<serde_json::Value>(&bytes).ok();
                    if let Some(log) = releases.as_deref_mut() {
                        log.quickcore = bytes.len() as u64 == meta.len()
                            && document
                                .as_ref()
                                .is_some_and(|v| v["regime"] == "quickcore");
                    }
                    result.ownership = document.as_ref().and_then(Ownership::from_json);
                }
                _ => {
                    let mut source = releases
                        .as_deref_mut()
                        .filter(|_| name == "authority.stderr");
                    let complete = limited_file::broker_lines(file, meta.len(), |line| {
                        let offered = result.services.record(&mut index, line);
                        if let Some(log) = source.as_deref_mut() {
                            log.accept(line, offered, &result.services);
                        }
                        scene.record(line);
                    })?;
                    if let Some(log) = source {
                        log.invalid |= !complete;
                    }
                }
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
            if all.file(&mut index, &session.path.join(file)).is_err() {
                return Self::default();
            }
        }
        all
    }
    fn file(&mut self, index: &mut Vec<usize>, path: &Path) -> io::Result<()> {
        limited_file::broker(path, |line| {
            self.record(index, line);
        })
    }
    fn record(&mut self, index: &mut Vec<usize>, line: &[u8]) -> Option<(usize, i32, u64)> {
        if !line.starts_with(b"binder-") || line.starts_with(b"binder-release") {
            return None;
        }
        self.line(index, &String::from_utf8_lossy(line))
    }
    pub fn parse(text: &str) -> Self {
        let mut all = Self::default();
        let mut index = Vec::new();
        for l in text.lines() {
            all.line(&mut index, l);
        }
        all
    }
    fn line(&mut self, index: &mut Vec<usize>, line: &str) -> Option<(usize, i32, u64)> {
        let (name, us, pid, event) = observation(line)?;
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
            Err(_) => return None,
        };
        let s = &mut self.items[at];
        match event {
            Observation::Offer(canonical) => {
                s.offer.get_or_insert((pid, us));
                return canonical.then_some((at, pid, us));
            }
            Observation::Interest(role) => {
                if !s.lookups.iter().any(|(r, _)| r == role) {
                    s.lookups.push((role.to_owned(), us));
                }
            }
            Observation::First(role, code) => {
                match s
                    .clients
                    .iter_mut()
                    .find(|c| c.pid == pid && c.role == role)
                {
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
        None
    }
}

// Each caller parses the unsigned field immediately afterwards. Check
// only the prefix that parse() would normalize, without scanning twice.
fn canonical_prefix(value: &str) -> bool {
    value == "0" || matches!(value.as_bytes().first(), Some(b'1'..=b'9'))
}

enum Observation<'a> {
    Offer(bool),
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
    // Historical usage records can have extensions. Only exact producer
    // fields can establish the ordinal of a release witness.
    let mut canonical = kind == "binder-offer" && line.ends_with('\n');
    let mut consumed = kind.len();
    for (position, word) in words.enumerate() {
        if canonical {
            // split_ascii_whitespace also accepts tabs and repeated spaces.
            // Verify each separator and the final byte count in this pass.
            canonical = line.as_bytes().get(consumed) == Some(&b' ')
                && match position {
                    0 => word.strip_prefix("us=").is_some_and(canonical_prefix),
                    1 => word.strip_prefix("pid=").is_some_and(canonical_prefix),
                    2 => word.starts_with("name="),
                    _ => false,
                };
            consumed += 1 + word.len();
        }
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
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
    {
        return None;
    }
    let event = if kind == "binder-offer" {
        Observation::Offer(canonical && consumed + 1 == line.len())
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
