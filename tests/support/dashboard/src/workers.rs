//! Replay process lifetimes in one visual generation. Peaks are per process,
//! never a sum of unrelated observations.
use super::*;
use std::collections::BTreeMap;

fn unsigned(v: &Value) -> io::Result<u64> {
    v.as_u64().ok_or_else(|| BAD.into())
}

pub(super) fn cpu(start: &Value, end: &Value) -> io::Result<u64> {
    let n = start["timebase"][0]
        .as_u64()
        .filter(|&x| x > 0)
        .ok_or(BAD)?;
    let d = start["timebase"][1]
        .as_u64()
        .filter(|&x| x > 0)
        .ok_or(BAD)?;
    if start["pid"] != end["pid"]
        || start["start_ticks"].as_u64().is_none()
        || start["start_ticks"] != end["start_ticks"]
        || start["timebase"] != end["timebase"]
    {
        return Err(BAD.into());
    }
    let delta = |key: &str| end[key].as_u64()?.checked_sub(start[key].as_u64()?);
    let ticks = delta("user_ticks")
        .ok_or(BAD)?
        .checked_add(delta("system_ticks").ok_or(BAD)?)
        .ok_or(BAD)?;
    u64::try_from(u128::from(ticks) * u128::from(n) / u128::from(d)).map_err(|_| BAD.into())
}

fn describe(name: &str, rows: &[&Value], origin: u64, extended: bool) -> io::Result<Value> {
    let first = rows[0];
    let last = rows.last().ok_or(BAD)?;
    if !last["event"]
        .as_str()
        .is_some_and(|s| s.ends_with(".reaped"))
        || !last["returncode"].is_i64()
    {
        return Err(BAD.into());
    }
    let mut prev = origin;
    let mut samples = Vec::new();
    for &row in rows {
        let now = unsigned(&row["monotonic_ns"])?;
        if now < prev {
            return Err(BAD.into());
        }
        prev = now;
        if row.get("start_ticks").is_some() {
            samples.push(row);
        }
    }
    let mut out = json!({"role":name,"samples":samples.len(),"spawn_ns":unsigned(&first["monotonic_ns"])?-origin,"reap_ns":prev-origin,
       "forced":last["event"].as_str().unwrap().contains(".kill_requested.")});
    let Some(&start) = samples.first() else {
        return Ok(out);
    };
    let end = *samples.last().ok_or(BAD)?;
    unsigned(&start["start_ticks"])?;
    let scale = start["timebase"].as_array().ok_or(BAD)?;
    let [n, d] = scale.as_slice() else {
        return Err(BAD.into());
    };
    let (n, d) = (unsigned(n)?, unsigned(d)?);
    if n == 0
        || d == 0
        || samples.iter().any(|row| {
            row["start_ticks"] != start["start_ticks"] || row["timebase"] != start["timebase"]
        })
    {
        return Err(BAD.into());
    }
    for field in ["footprint_bytes", "resident_bytes", "threads"]
        .into_iter()
        .chain(extended.then_some("wired_bytes"))
    {
        if let Some(max) = samples
            .iter()
            .filter_map(|r| r.get(field))
            .map(unsigned)
            .collect::<io::Result<Vec<_>>>()?
            .into_iter()
            .max()
        {
            out[field] = json!(max);
        }
    }
    if samples.len() < 2 {
        return Ok(out);
    }
    out["wall_ns"] = json!(unsigned(&end["monotonic_ns"])? - unsigned(&start["monotonic_ns"])?);
    let delta = |field: &str| -> io::Result<Option<u64>> {
        let mut prev = None;
        for v in samples.iter().filter_map(|row| row.get(field)) {
            let current = unsigned(v)?;
            if prev.is_some_and(|t| current < t) {
                return Err(BAD.into());
            }
            prev = Some(current);
        }
        Ok(start[field]
            .as_u64()
            .zip(end[field].as_u64())
            .map(|(a, b)| b - a))
    };
    if let (Some(_), Some(_)) = (delta("user_ticks")?, delta("system_ticks")?) {
        out["cpu_ns"] = json!(cpu(start, end)?);
    }
    for key in ["idle_wakeups", "disk_read", "disk_write"] {
        if let Some(value) = delta(key)? {
            out[key] = json!(value);
        }
    }
    if extended {
        for key in [
            "interrupt_wakeups",
            "pageins",
            "mach_calls",
            "unix_calls",
            "switches",
            "faults",
            "energy_nj",
        ] {
            if let Ok(Some(value)) = delta(key) {
                out[key] = json!(value);
            }
        }
    }
    Ok(out)
}

pub(super) fn replay(events: &[Value], summary: &Value) -> io::Result<Vec<Value>> {
    replay_fields(events, summary, false)
}

pub(super) fn replay_fields(
    events: &[Value],
    summary: &Value,
    extended: bool,
) -> io::Result<Vec<Value>> {
    let origin = marker(events, "session.prepare")?;
    let mut roles = BTreeSet::new();
    let mut workers = BTreeMap::<u64, (&str, Vec<&Value>)>::new();
    let mut reaped = BTreeSet::new();
    for row in events {
        let event = row["event"].as_str().ok_or(BAD)?;
        let worker = event.strip_prefix("worker.");
        if worker.is_none() && row.get("pid").is_none() {
            continue;
        }
        let pid = unsigned(&row["pid"])?;
        if pid == 0 || reaped.contains(&pid) {
            return Err(BAD.into());
        }
        if let Some(name) = worker.and_then(|s| s.strip_suffix(".started"))
            && (name.len() > 64
                || !name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                || !roles.insert(name)
                || workers.insert(pid, (name, Vec::new())).is_some())
        {
            return Err(BAD.into());
        }
        let (name, rows) = workers.get_mut(&pid).ok_or(BAD)?;
        if let Some(kind) = worker {
            if kind.split_once('.').map(|p| p.0) != Some(*name) {
                return Err(BAD.into());
            }
            if event.ends_with(".reaped") {
                reaped.insert(pid);
            }
        }
        rows.push(row);
    }
    if workers.is_empty() || reaped.len() != workers.len() {
        return Err(BAD.into());
    }
    let mut result = workers
        .into_values()
        .map(|(name, rows)| describe(name, &rows, origin, extended))
        .collect::<io::Result<Vec<_>>>()?;
    result.sort_by_key(|v| v["spawn_ns"].as_u64());
    for (key, count) in [
        ("started", result.len()),
        ("reaped", reaped.len()),
        (
            "sampled_workers",
            result.iter().filter(|r| r.get("wall_ns").is_some()).count(),
        ),
        (
            "forced",
            result.iter().filter(|r| r["forced"] == true).count(),
        ),
    ] {
        if let Some(value) = summary.get(key)
            && unsigned(value)? != count as u64
        {
            return Err(BAD.into());
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Vec<Value> {
        vec![
            json!({"event":"session.prepare","monotonic_ns":10}),
            json!({"event":"worker.app.started","pid":1,"monotonic_ns":11,"start_ticks":33,"timebase":[125,3],"user_ticks":1,"system_ticks":2,"idle_wakeups":0,"footprint_bytes":42}),
            json!({"event":"app.ready","pid":1,"monotonic_ns":20,"start_ticks":33,"timebase":[125,3],"user_ticks":4,"system_ticks":5,"idle_wakeups":0,"footprint_bytes":9}),
            json!({"event":"worker.app.exit.reaped","pid":1,"monotonic_ns":23,"returncode":0}),
        ]
    }
    #[test]
    fn energy_requires_paired_valid_monotone_samples() {
        let mut f = fixture();
        let mut row = replay_fields(&f, &json!({}), true).unwrap();
        assert!(row[0].get("energy_nj").is_none());
        f[1]["energy_nj"] = json!(10);
        row = replay_fields(&f, &json!({}), true).unwrap();
        assert!(row[0].get("energy_nj").is_none());
        f[2]["energy_nj"] = json!(10);
        row = replay_fields(&f, &json!({}), true).unwrap();
        assert_eq!(row[0]["energy_nj"], 0);
        f[2]["energy_nj"] = json!(50);
        row = replay_fields(&f, &json!({}), true).unwrap();
        assert_eq!(row[0]["energy_nj"], 40);
        let mut middle = f[2].clone();
        middle["monotonic_ns"] = json!(15);
        middle["energy_nj"] = json!(60);
        middle["user_ticks"] = json!(2);
        middle["system_ticks"] = json!(3);
        f.insert(2, middle);
        for invalid in [json!(50), json!(-1), json!("50")] {
            f[3]["energy_nj"] = invalid;
            row = replay_fields(&f, &json!({}), true).unwrap();
            assert!(row[0].get("energy_nj").is_none());
            assert!(row[0].get("cpu_ns").is_some());
        }
    }

    #[test]
    fn limits_deltas_to_paired_samples() {
        let mut f = fixture();
        let rows = replay(&f, &json!({"started":1,"sampled_workers":1})).unwrap();
        let row = &rows[0];
        assert_eq!(row["wall_ns"], 9);
        assert_eq!(row["cpu_ns"], 250);
        assert_eq!(row["idle_wakeups"], 0);
        assert_eq!(row["footprint_bytes"], 42);
        assert!(row.get("disk_read").is_none());
        f.remove(2);
        let single = replay(&f, &json!({})).unwrap();
        assert!(single[0].get("cpu_ns").is_none());
        assert_eq!(single[0]["footprint_bytes"], 42);
    }
    #[test]
    fn reject_ambiguous_generation_or_sample() {
        for (field, bad) in [
            ("monotonic_ns", json!(10)),
            ("start_ticks", json!(34)),
            ("timebase", json!([1, 0])),
            ("user_ticks", json!(0)),
            ("pid", json!(2)),
            ("event", json!("worker.other.ready")),
        ] {
            let mut f = fixture();
            f[2][field] = bad;
            assert!(replay(&f, &json!({})).is_err(), "{field}");
        }
        for (pid, name) in [(1, "new"), (2, "app")] {
            let mut f = fixture();
            f.insert(
                2,
                json!({"event":format!("worker.{name}.started"),"pid":pid,"monotonic_ns":12}),
            );
            assert!(replay(&f, &json!({})).is_err());
        }
        let mut f = fixture();
        assert!(replay(&f, &json!({"reaped":2})).is_err());
        f.push(f[2].clone());
        assert!(replay(&f, &json!({})).is_err());
        f.truncate(3);
        assert!(replay(&f, &json!({})).is_err());
    }
}
