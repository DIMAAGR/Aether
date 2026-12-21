//! Binder services of one session: what was published and what was used.
//!
//! The broker writes the first offer of each name, the first lookup and the
//! first transaction of each code per client (`binder-offer`,
//! `binder-interest` and `binder-first`). They prove use, not volume: later
//! calls of the same code are not recorded (see AET-165).
use crate::{journal::clean, sessions::Session};
use std::{
    fs::File,
    io::{BufRead, BufReader, Read},
    path::Path,
};

/// Files where the broker of each regime writes.
const FILES: [&str; 2] = ["authority.stderr", "manager.stderr"];
const LIMIT: u64 = 32 << 20;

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
        for file in FILES {
            all.file(&session.path.join(file));
        }
        all
    }
    fn file(&mut self, path: &Path) {
        if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            return;
        }
        let Ok(file) = File::open(path) else { return };
        let mut input = BufReader::new(file.take(LIMIT));
        let mut line = Vec::new();
        while input.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            if line.starts_with(b"binder-") {
                self.line(&String::from_utf8_lossy(&line));
            }
            line.clear();
        }
    }
    pub fn parse(text: &str) -> Self {
        let mut all = Self::default();
        text.lines().for_each(|l| all.line(l));
        all
    }
    fn line(&mut self, l: &str) {
        let mut words = l.split_ascii_whitespace();
        let Some(kind) = words.next() else { return };
        let (mut us, mut pid, mut role, mut name, mut code) = (None, None, "", "", None);
        for w in words {
            match w.split_once('=') {
                Some(("us", v)) => us = v.parse::<u64>().ok(),
                Some(("pid", v)) => pid = v.parse::<i32>().ok(),
                Some(("role", v)) => role = v,
                Some(("name", v)) => name = v,
                Some(("code", v)) => code = v.parse::<u32>().ok(),
                _ => (),
            }
        }
        let (Some(us), Some(pid), false) = (us, pid, name.is_empty()) else {
            return;
        };
        self.until = self.until.max(us);
        let name = clean(name);
        let at = match self.items.iter().position(|s| s.name == name) {
            Some(n) => n,
            None if self.items.len() < 1024 => {
                self.items.push(Service {
                    name,
                    offer: None,
                    clients: vec![],
                    lookups: vec![],
                });
                self.items.len() - 1
            }
            None => return,
        };
        let s = &mut self.items[at];
        match kind {
            "binder-offer" => {
                s.offer.get_or_insert((pid, us));
            }
            "binder-interest" => {
                if !s.lookups.iter().any(|(r, _)| r == role) {
                    s.lookups.push((clean(role), us));
                }
            }
            "binder-first" => {
                let Some(code) = code else { return };
                match s
                    .clients
                    .iter_mut()
                    .find(|c| c.pid == pid && c.role == role)
                {
                    Some(c) if !c.codes.contains(&code) => c.codes.push(code),
                    Some(_) => (),
                    None => s.clients.push(Client {
                        pid,
                        role: clean(role),
                        first: us,
                        codes: vec![code],
                    }),
                }
            }
            _ => (),
        }
    }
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
        let v = crate::journal::json(&session.path.join("regime.json"));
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
