//! Live usage of the workers a session published.
//!
//! The observer holds the counters of one sample to derive rates. It exists
//! only while an interface shows a live session.
use crate::{host, sessions::Session};
use std::{
    collections::{HashMap, VecDeque},
    time::Instant,
};

const POINTS: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub name: String,
    pub pid: i32,
    /// Needs two samples.
    pub cpu: Option<f32>,
    pub usage: host::Usage,
    pub descriptors: usize,
    pub threads: Vec<host::Thread>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    /// Busiest first.
    pub processes: Vec<Process>,
    /// Percent of one core, one value per sample.
    pub cpu: VecDeque<f32>,
    /// Bytes per second.
    pub io: f64,
}
impl Live {
    pub fn now(&self) -> Option<f32> {
        self.cpu.back().copied()
    }
    pub fn footprint(&self) -> u64 {
        self.processes.iter().map(|p| p.usage.footprint).sum()
    }
    pub fn resident(&self) -> u64 {
        self.processes.iter().map(|p| p.usage.resident).sum()
    }
    pub fn threads(&self) -> u32 {
        self.processes.iter().map(|p| p.usage.threads).sum()
    }
    pub fn descriptors(&self) -> usize {
        self.processes.iter().map(|p| p.descriptors).sum()
    }
}

#[derive(Default)]
pub struct Meter {
    previous: HashMap<(i32, u64), (u64, u64, Instant)>,
    /// By session. Ended sessions leave on the next sample.
    pub usage: HashMap<String, Live>,
}
impl Meter {
    /// Threads are listed only for the processes the interface opened.
    pub fn sample<'a>(&mut self, live: impl IntoIterator<Item = &'a Session>, threads: &[i32]) {
        let now = Instant::now();
        let mut seen = HashMap::new();
        let mut all = HashMap::new();
        for s in live {
            let mut live = self.usage.remove(&s.id).unwrap_or_default();
            live.processes.clear();
            live.io = 0.;
            for w in s.running() {
                if !host::alive(w.pid, w.start) {
                    continue;
                }
                let Some(u) = host::usage(w.pid) else {
                    continue;
                };
                // A PID can be recycled between alive and usage, or between samples.
                if u.start != w.start {
                    continue;
                }
                let identity = (w.pid, w.start);
                let disk = u.disk_read + u.disk_write;
                let mut cpu = None;
                if let Some((before, bytes, at)) = self.previous.get(&identity) {
                    let span = now.duration_since(*at).as_secs_f64().max(0.05);
                    cpu = Some((u.cpu_ns.saturating_sub(*before) as f64 / 1e7 / span) as f32);
                    live.io += disk.saturating_sub(*bytes) as f64 / span;
                }
                seen.insert(identity, (u.cpu_ns, disk, now));
                live.processes.push(Process {
                    name: w.name.clone(),
                    pid: w.pid,
                    cpu,
                    descriptors: host::descriptors(w.pid),
                    threads: if threads.contains(&w.pid) {
                        host::threads(w.pid)
                    } else {
                        vec![]
                    },
                    usage: u,
                });
            }
            live.processes.sort_by(|a, b| {
                let load = |p: &Process| p.cpu.unwrap_or(0.);
                load(b).total_cmp(&load(a)).then(a.pid.cmp(&b.pid))
            });
            if live.processes.iter().any(|p| p.cpu.is_some()) {
                live.cpu
                    .push_back(live.processes.iter().filter_map(|p| p.cpu).sum());
            }
            if live.cpu.len() > POINTS {
                live.cpu.pop_front();
            }
            all.insert(s.id.clone(), live);
        }
        self.previous = seen;
        self.usage = all;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::{State, Worker};
    #[test]
    fn rates_need_two_samples_and_the_same_process() {
        let pid = std::process::id() as i32;
        let worker = |start| Worker {
            name: "own".into(),
            pid,
            start,
            started: 0.,
            ended: None,
            code: None,
            last: None,
        };
        let mut s = Session {
            id: "a".into(),
            state: State::Live,
            workers: vec![worker(host::usage(pid).unwrap().start), worker(1)],
            ..Default::default()
        };
        let mut m = Meter::default();
        m.sample([&s], &[]);
        // The second worker reuses the PID with another start time.
        assert_eq!(m.usage["a"].processes.len(), 1);
        assert_eq!(m.usage["a"].now(), None);
        m.sample([&s], &[pid]);
        assert!(m.usage["a"].now().is_some() && m.usage["a"].footprint() > 0);
        assert!(!m.usage["a"].processes[0].threads.is_empty());
        s.id = "b".into();
        m.sample([&s], &[]);
        assert!(!m.usage.contains_key("a"));
        m.sample([], &[]);
        assert!(m.usage.is_empty());
    }
}
