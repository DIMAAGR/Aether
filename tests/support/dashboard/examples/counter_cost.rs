//! Offline report for completed M06 journals. No worker or APK is launched.
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    io::{self, BufRead},
    path::{Path, PathBuf},
};
const BAD: io::ErrorKind = io::ErrorKind::InvalidData;
const STEPS: [&str; 10] = [
    "session.prepare",
    "managed.spawn",
    "package.offers.observed",
    "shell.spawn",
    "package.binder.acquired",
    "storage.dispatch.available",
    "direct.request",
    "user.unlock.observed",
    "activity.spawn",
    "core.visual.attached",
];
fn journal(path: &Path) -> io::Result<Vec<Value>> {
    if path.canonicalize()? != path || !path.is_file() {
        return Err(BAD.into());
    }
    fs::read_to_string(path)?
        .lines()
        .map(|s| serde_json::from_str(s).map_err(Into::into))
        .collect()
}
fn marker(events: &[Value], name: &str) -> io::Result<u64> {
    let mut rows = events.iter().filter(|e| e["event"] == name);
    let time = rows
        .next()
        .and_then(|e| e["monotonic_ns"].as_u64())
        .ok_or(BAD)?;
    if rows.next().is_some() {
        return Err(BAD.into());
    }
    Ok(time)
}
const PREFLIGHT: [&str; 5] = [
    "audio.start.wait",
    "audio.start.observed",
    "audio.start.checked",
    "storage.dispatch.wait",
    "storage.dispatch.observed",
];
fn timeline(events: &[Value], first: u64) -> io::Result<Value> {
    let times = STEPS
        .map(|s| marker(events, s))
        .into_iter()
        .collect::<io::Result<Vec<_>>>()?;
    let mut detail = None;
    if events
        .iter()
        .any(|e| PREFLIGHT.iter().any(|name| e["event"] == *name))
    {
        let mut last = times[4];
        let mut parts = Vec::new();
        for name in PREFLIGHT.into_iter().chain(["storage.dispatch.available"]) {
            let now = marker(events, name)?;
            parts.push(now.checked_sub(last).ok_or(BAD)?);
            last = now;
        }
        detail = Some(json!({
            "before_audio_ns":parts[0],
            "audio_wait_ns":parts[1],
            "audio_check_ns":parts[2],
            "before_storage_ns":parts[3],
            "storage_wait_ns":parts[4],
            "alarm_check_ns":parts[5]
        }));
    }
    let mut previous = first;
    let mut spans = Vec::new();
    for t in times {
        spans.push(t.checked_sub(previous).ok_or(BAD)?);
        previous = t;
    }
    let mut intervals = json!({
        "prefix_ns":spans[0],
        "server_ns":spans[1],
        "offers_ns":spans[2],
        "shell_ns":spans[3],
        "binder_ns":spans[4],
        "storage_ns":spans[5],
        "dispatch_ns":spans[6],
        "unlock_ns":spans[7],
        "spawn_ns":spans[8],
        "attach_ns":spans[9],
        "total_ns":previous-first
    });
    if let Some(detail) = detail {
        intervals["storage_detail"] = detail;
    }
    Ok(intervals)
}
const SETUP: [&str; 8] = [
    "session.prepare",
    "managed.spawn",
    "package.offers.observed",
    "storage.dispatch.available",
    "direct.request",
    "user.setup",
    "user.login.committed",
    "session.readiness.withdrawn",
];
fn setup_cost(trace: &[Value], next: u64) -> io::Result<Value> {
    let mut end = next;
    let mut costs = serde_json::Map::new();
    for name in SETUP.into_iter().rev() {
        let at = marker(trace, name)?;
        costs.insert(name.to_owned(), json!(end.checked_sub(at).ok_or(BAD)?));
        end = at;
    }
    Ok(Value::Object(costs))
}

// Android can change the displayed timezone during boot. Keep only
// explicitly reported durations, separate from the host monotonic timeline.
fn service_time(text: &str, times: &mut serde_json::Map<String, Value>) -> io::Result<()> {
    let Some((name, ms)) = text
        .split_once(" V SystemServerTiming: ")
        .and_then(|(_, msg)| msg.split_once(" took to complete: "))
    else {
        return Ok(());
    };
    if matches!(
        name,
        "InitBeforeStartServices"
            | "StartActivityManager"
            | "StartPackageManagerService"
            | "SetSystemProcess"
    ) {
        let n = ms
            .strip_suffix("ms")
            .ok_or(BAD)?
            .parse::<u64>()
            .map_err(|_| BAD)?;
        if times.contains_key(name) {
            return Err(BAD.into());
        }
        times.insert(name.to_owned(), json!(n));
    }
    Ok(())
}
fn offers(reader: impl BufRead, events: &[Value]) -> io::Result<Option<Value>> {
    let mut result = None;
    for line in reader.split(b'\n') {
        let line = line?;
        if !line.starts_with(b"package-offers-ns") {
            continue;
        }
        if result.is_some() {
            return Err(BAD.into());
        }
        let row = std::str::from_utf8(&line).map_err(|_| BAD)?;
        let mut fields = row
            .strip_prefix("package-offers-ns ")
            .ok_or(BAD)?
            .split(' ');
        let mut number = || fields.next().ok_or(BAD)?.parse::<u64>().map_err(|_| BAD);
        let (package, activity, signal) = (number()?, number()?, number()?);
        if fields.next().is_some() {
            return Err(BAD.into());
        }
        let start = marker(events, "managed.spawn")?;
        let end = marker(events, "package.offers.observed")?;
        let first = package.min(activity);
        let last = package.max(activity);
        result = Some(json!({
            "first": if package <= activity {"package"} else {"activity"},
            "to_first_ns":first.checked_sub(start).ok_or(BAD)?,
            "between_ns":last-first,
            "to_signal_ns":signal.checked_sub(last).ok_or(BAD)?,
            "to_observer_ns":end.checked_sub(signal).ok_or(BAD)?
        }));
    }
    Ok(result)
}
fn counts(path: &Path) -> io::Result<Value> {
    if path.canonicalize()? != path || !path.is_file() {
        return Err(BAD.into());
    }
    let (mut mapped, mut rejected, mut missing) = (0, 0, 0);
    let mut health = Vec::new();
    let mut times = serde_json::Map::new();
    for line in io::BufReader::new(fs::File::open(path)?).split(b'\n') {
        let line = line?;
        let text = String::from_utf8_lossy(&line);
        service_time(&text, &mut times)?;
        mapped += usize::from(text.contains("recovery-index: mapped shared bytes=32768"));
        rejected += usize::from(
            text.contains("SQLiteLog: (5386)")
                && text.contains("mmap(/data/system/recoverablekeystore.db-shm)"),
        );
        missing += usize::from(
            text.contains("KeyStoreAuthorization:")
                && text.contains("NullPointerException")
                && text.contains("IKeystoreAuthorization.onDeviceUnlocked"),
        );
        if let Some(t) = text
            .split_once(" SystemServerTiming: HealthConnectManagerService took to complete: ")
            .and_then(|(_, t)| t.strip_suffix("ms"))
        {
            health.push(t.parse::<u64>().map_err(|_| BAD)?);
        }
    }
    Ok(
        json!({"mapped":mapped,"index_errors":rejected,"null_authorization":missing,"health_start_ms":health,"android_ms":times}),
    )
}
fn sessions(root: &Path, stdout: &str, temporary: bool) -> io::Result<Vec<PathBuf>> {
    let work = root.ancestors().nth(4).ok_or(BAD)?;
    let mut seen = BTreeSet::new();
    let mut paths = Vec::new();
    for path in stdout.lines().filter_map(|s| s.strip_prefix("evidência ")) {
        let name = Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or(BAD)?;
        let id = name.strip_prefix("activity-").ok_or(BAD)?;
        let dir = root.join(name);
        if work.join(name).as_os_str() != path
            || !dir.is_dir()
            || id.len() != 32
            || !id.bytes().all(|b| b.is_ascii_hexdigit())
            || !seen.insert(name)
            || dir.canonicalize()? != dir
        {
            return Err(BAD.into());
        }
        paths.push(dir);
    }
    if !(if temporary { 3..=5 } else { 1..=1 }).contains(&paths.len()) {
        return Err(BAD.into());
    }
    Ok(paths)
}

fn phase(trace: &[Value], index: usize, n: usize) -> io::Result<&'static str> {
    if index + 1 == n {
        return Ok("visual");
    }
    if trace
        .iter()
        .any(|e| e["event"] == "activity.spawn" || e["event"] == "core.visual.dispatch")
    {
        return Err(BAD.into());
    }
    if index == 0 {
        marker(trace, "install.media_metrics.disabled")?;
        return Ok("install");
    }
    if marker(trace, "user.setup")? > marker(trace, "user.login.committed")? {
        return Err(BAD.into());
    }
    Ok("setup")
}
fn report(batch: &Path) -> io::Result<()> {
    let batch = batch.canonicalize()?;
    let id = batch.file_name().and_then(|n| n.to_str()).ok_or(BAD)?;
    let events = journal(&batch.join("events.jsonl"))?;
    if !events.last().is_some_and(|e| e["done"] == true) {
        return Err(BAD.into());
    }
    for case in ["v6-public", "v6-temporary"] {
        let Some(row) = events.iter().rev().find(|e| e["name"] == case) else {
            continue;
        };
        let mut out = json!({"batch":id,"case":case,"status":row["status"]});
        if row["status"] == "APPROVED" {
            let dir = batch.join(case);
            if dir.canonicalize()? != dir || fs::read_to_string(dir.join("exit.txt"))?.trim() != "0"
            {
                return Err(BAD.into());
            }
            let paths = sessions(
                &dir,
                &fs::read_to_string(dir.join("stdout.log"))?,
                case == "v6-temporary",
            )?;
            let n = paths.len();
            let mut start = None;
            let mut prior = None;
            let mut setup: Option<Vec<Value>> = None;
            let mut stats: Vec<Value> = Vec::new();
            for (i, p) in paths.iter().enumerate() {
                let trace = journal(&p.join("activation.jsonl"))?;
                let at = marker(&trace, "session.prepare")?;
                if prior.is_some_and(|t| t >= at) {
                    return Err(BAD.into());
                }
                if let Some(t) = prior {
                    stats[i - 1]["until_next_ns"] = json!(at - t);
                    if let Some(previous) = setup.take() {
                        stats[i - 1]["setup_ns"] = setup_cost(&previous, at)?;
                    }
                }
                prior = Some(at);
                let first = *start.get_or_insert(at);
                let mut sample = counts(&p.join("managed.stderr"))?;
                sample["phase"] = json!(phase(&trace, i, n)?);
                if sample["phase"] != "install" {
                    let path = p.join("authority.stderr");
                    if path.canonicalize()? != path || !path.is_file() {
                        return Err(BAD.into());
                    }
                    if let Some(detail) = offers(io::BufReader::new(fs::File::open(path)?), &trace)?
                    {
                        sample["offers"] = detail;
                    }
                }
                sample["settings_changes"] = json!(
                    trace
                        .iter()
                        .filter(|e| e["event"]
                            .as_str()
                            .is_some_and(|s| s.starts_with("user.settings.")))
                        .count()
                );
                stats.push(sample);
                if i + 1 == n {
                    out["intervals"] = timeline(&trace, first)?;
                } else if stats[i]["phase"] == "setup" {
                    setup = Some(trace);
                }
            }
            out["sessions"] = json!(stats);
        } else if row["status"] != "FAILED" && row["status"] != "BLOCKED" {
            return Err(BAD.into());
        }
        println!("{out}");
    }
    Ok(())
}
fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1).peekable();
    if args.peek().is_none() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    for arg in args {
        report(Path::new(&arg))?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn producer_order_and_clock_boundaries() {
        let trace = [
            json!({"event":"managed.spawn","monotonic_ns":10}),
            json!({"event":"package.offers.observed","monotonic_ns":20}),
        ];
        let parse = |s: &str| offers(s.as_bytes(), &trace);
        assert!(parse("old log").unwrap().is_none());
        for (times, first) in [("11 14 16", "package"), ("14 11 16", "activity")] {
            let v = parse(&format!("package-offers-ns {times}"))
                .unwrap()
                .unwrap();
            assert_eq!(
                v,
                json!({"first":first,"to_first_ns":1,"between_ns":3,"to_signal_ns":2,"to_observer_ns":4})
            );
        }
        for row in [
            "9 12 13",
            "12 15 14",
            "11 12 21",
            "11 12",
            "11 12 13 14",
            "11 12 13\npackage-offers-ns 11 12 13",
        ] {
            assert!(parse(&format!("package-offers-ns {row}")).is_err());
        }
    }
    #[test]
    fn setup_ends_at_next_session() {
        let mut events: Vec<_> = SETUP
            .iter()
            .enumerate()
            .map(|(i, s)| json!({"event":s,"monotonic_ns":10+i}))
            .collect();
        let costs = setup_cost(&events, 20).unwrap();
        assert_eq!(costs["session.readiness.withdrawn"], 3);
        assert_eq!(
            costs
                .as_object()
                .unwrap()
                .values()
                .map(|v| v.as_u64().unwrap())
                .sum::<u64>(),
            10
        );
        assert!(setup_cost(&events, 16).is_err());
        events.push(events[2].clone());
        assert!(setup_cost(&events, 20).is_err());
        events.pop();
        events[2]["monotonic_ns"] = json!(14);
        assert!(setup_cost(&events, 20).is_err());
        events.remove(2);
        assert!(setup_cost(&events, 20).is_err());
    }
    #[test]
    fn duration_requires_unique_milliseconds() {
        let mut times = serde_json::Map::new();
        let line = "15:57 V SystemServerTiming: StartActivityManager took to complete: 607ms";
        service_time("unrelated", &mut times).unwrap();
        assert!(times.is_empty());
        assert!(service_time(line.trim_end_matches("ms"), &mut times).is_err());
        service_time(line, &mut times).unwrap();
        assert_eq!(times["StartActivityManager"], 607);
        assert!(service_time(line, &mut times).is_err());
    }
    #[test]
    fn disjoint_intervals_only() {
        let mut events: Vec<_> = STEPS
            .iter()
            .enumerate()
            .map(|(i, s)| json!({"event":s,"monotonic_ns":10+i}))
            .collect();
        let spans = timeline(&events, 2).unwrap();
        assert_eq!(spans["prefix_ns"], 8);
        assert_eq!(spans["total_ns"], 17);
        assert_eq!(
            spans
                .as_object()
                .unwrap()
                .iter()
                .filter(|(key, _)| *key != "total_ns")
                .map(|(_, n)| n.as_u64().unwrap())
                .sum::<u64>(),
            17
        );
        let mut reversed = events.clone();
        reversed[4]["monotonic_ns"] = json!(12);
        assert!(timeline(&reversed, 2).is_err());
        assert!(timeline(&events, 11).is_err());
        events.push(events[1].clone());
        assert!(timeline(&events, 2).is_err());
        events.pop();
        events.pop();
        assert!(timeline(&events, 2).is_err());
    }
    #[test]
    fn complete_or_historical_preflight() {
        let mut events: Vec<_> = STEPS
            .iter()
            .enumerate()
            .map(|(i, s)| json!({"event":s,"monotonic_ns":10*i}))
            .collect();
        assert!(
            timeline(&events, 0)
                .unwrap()
                .get("storage_detail")
                .is_none()
        );
        for (i, name) in PREFLIGHT.iter().enumerate() {
            events.push(json!({"event":name,"monotonic_ns":41+i}));
            if i < 4 {
                assert!(timeline(&events, 0).is_err());
            }
        }
        let row = timeline(&events, 0).unwrap();
        assert_eq!(
            row["storage_detail"]
                .as_object()
                .unwrap()
                .values()
                .map(|v| v.as_u64().unwrap())
                .sum::<u64>(),
            row["storage_ns"]
        );
        events.push(events[10].clone());
        assert!(timeline(&events, 0).is_err());
        events.pop();
        events[12]["monotonic_ns"] = json!(51);
        assert!(timeline(&events, 0).is_err());
    }
    #[test]
    fn no_unrelated_directories() {
        let root = Path::new("/target/differential/suites/m06/batch/v6-public");
        assert!(sessions(root, "evidência /other", false).is_err());
        assert!(sessions(root, "", true).is_err());
    }
    #[test]
    fn setup_needs_commit_without_spawn() {
        let mut trace = vec![json!({"event":"user.setup","monotonic_ns":1})];
        assert!(phase(&trace, 1, 3).is_err());
        trace.push(json!({"event":"user.login.committed","monotonic_ns":2}));
        assert_eq!(phase(&trace, 1, 3).unwrap(), "setup");
        trace.push(json!({"event":"activity.spawn","monotonic_ns":3}));
        assert!(phase(&trace, 1, 3).is_err());
    }
}
