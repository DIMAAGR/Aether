//! Strict, offline replay of a single installed Counter session. Does not
//! participate in admission or issue a verdict for the differential suite.
use super::*;

const CALLS: [u32; 6] = [169, 11, 114, 11, 169, 140];
const DESCRIPTOR: u32 = 1598968902;

fn number(s: &str) -> io::Result<u32> {
    s.parse().map_err(|_| BAD.into())
}

fn proxy_trace(shell: &str, pid: u64) -> io::Result<bool> {
    let native = shell.lines().any(|s| s.starts_with("shell reply "));
    if native == shell.contains("libaether_framework_binder.so")
        || shell.contains("libaether_framework_queue.so")
    {
        return Err(BAD.into());
    }
    let mut calls = Vec::new();
    for line in shell.lines() {
        if let Some(pair) = line.strip_prefix("shell reply ") {
            let (handle, code) = pair
                .strip_prefix("handle=")
                .and_then(|s| s.split_once(" code="))
                .ok_or(BAD)?;
            let id = number(handle)?;
            if id == 0 {
                return Err(BAD.into());
            }
            calls.push((u64::from(id), number(code)?));
        } else if let Some((prefix, rest)) = line.split_once("Java code calling transact on ") {
            if native || prefix.split_whitespace().nth(2) != Some(&pid.to_string()) {
                return Err(BAD.into());
            }
            let (address, code) = rest.split_once(" with code ").ok_or(BAD)?;
            let (addr, _) = address.split_once(" in Java object ").ok_or(BAD)?;
            let id =
                u64::from_str_radix(addr.strip_prefix("0x").ok_or(BAD)?, 16).map_err(|_| BAD)?;
            if id == 0 {
                return Err(BAD.into());
            }
            calls.push((id, number(code)?));
        }
    }
    let (descriptors, ops) = calls
        .split_at_checked(if native { 2 } else { 0 })
        .ok_or(BAD)?;
    let [pm, _, am, _, _, _] = ops else {
        return Err(BAD.into());
    };
    let (pm, am) = (pm.0, am.0);
    if pm == am
        || (native && descriptors != [(pm, DESCRIPTOR), (am, DESCRIPTOR)])
        || ops
            .iter()
            .copied()
            .ne([pm, pm, am, pm, pm, am].into_iter().zip(CALLS))
    {
        return Err(BAD.into());
    }
    Ok(native)
}

fn authority(trace: &str, pid: u64) -> io::Result<u32> {
    let mut rows = Vec::new();
    let expect = format!("pid={pid}");
    for line in trace.lines().filter(|l| {
        l.contains(" role=shell ")
            && (l.starts_with("binder-interest ") || l.starts_with("binder-first "))
    }) {
        let mut parts = line.split_ascii_whitespace();
        let kind = parts.next().ok_or(BAD)?;
        if parts.nth(1) != Some(expect.as_str()) || parts.next() != Some("role=shell") {
            return Err(BAD.into());
        }
        let name = parts
            .next()
            .and_then(|s| s.strip_prefix("name="))
            .ok_or(BAD)?;
        let code = number(
            parts
                .next()
                .and_then(|s| s.strip_prefix("code="))
                .ok_or(BAD)?,
        )?;
        rows.push((kind, name, code));
    }
    let method = rows.first().ok_or(BAD)?.2;
    if !matches!(method, 1 | 2)
        || rows
            != [
                ("binder-interest", "package", method),
                ("binder-first", "package", DESCRIPTOR),
                ("binder-interest", "activity", method),
                ("binder-first", "activity", DESCRIPTOR),
                ("binder-first", "package", 169),
                ("binder-first", "package", 11),
                ("binder-first", "activity", 114),
                ("binder-first", "activity", 140),
            ]
    {
        return Err(BAD.into());
    }
    Ok(method)
}

fn order(events: &[Value], names: &[&str]) -> io::Result<()> {
    let mut previous = 0;
    for name in names {
        let now = marker(events, name)?;
        if now < previous {
            return Err(BAD.into());
        }
        previous = now;
    }
    Ok(())
}

fn row<'a>(events: &'a [Value], name: &str) -> io::Result<&'a Value> {
    marker(events, name)?;
    events.iter().find(|e| e["event"] == name).ok_or(BAD.into())
}

/// Validate per-process samples and both proxy traces for one direct run.
pub fn launch_sample(path: &Path) -> io::Result<Value> {
    if !path.symlink_metadata()?.is_dir() {
        return Err(BAD.into());
    }
    let path = path.canonicalize()?;
    let name = path.file_name().and_then(|s| s.to_str()).ok_or(BAD)?;
    if !name
        .strip_prefix("activity-")
        .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err(BAD.into());
    }
    let events = journal(&path.join("activation.jsonl"))?;
    order(
        &events,
        &[
            "session.prepare",
            "package.offers.observed",
            "worker.installer.started",
            "shell.spawn",
            "package.binder.acquired",
            "user.unlock.observed",
            "worker.installer.before_unlock",
            "core.visual.dispatch",
            "worker.installer.before_dispatch",
            "shell.wait.end",
            "activity.spawn",
            "core.visual.attached",
            "core.visual.finish",
            "core.visual.destroyed",
            "visual.preview.closed",
            "session.stop.requested",
            "session.readiness.withdrawn",
        ],
    )?;
    if events.last().ok_or(BAD)?["event"] != "session.readiness.withdrawn" {
        return Err(BAD.into());
    }
    let workers = workers::replay(&events, &json!({"forced":0}))?;
    let start = row(&events, "worker.installer.started")?;
    let pid = start["pid"].as_u64().ok_or(BAD)?;
    let app = row(&events, "worker.activity-probe.started")?["pid"]
        .as_u64()
        .ok_or(BAD)?;
    for key in [
        "activity.spawn",
        "core.visual.attached",
        "core.visual.finish",
        "core.visual.destroyed",
    ] {
        if row(&events, key)?["pid"] != app {
            return Err(BAD.into());
        }
    }
    if row(&events, "shell.spawn")?["pid"] != pid {
        return Err(BAD.into());
    }
    for role in ["installer", "preview", "authority"] {
        if !events.iter().any(|e| {
            e["event"].as_str().is_some_and(|s| {
                s.starts_with(&format!("worker.{role}.")) && s.ends_with(".reaped")
            }) && e["returncode"] == 0
        }) {
            return Err(BAD.into());
        }
    }
    let read = |file: &str| text(&path.join(file));
    let native = proxy_trace(&read("installer.stderr")?, pid)?;
    let lookup = authority(&read("authority.stderr")?, pid)?;
    let managed = read("managed.stdout")?;
    let finish = format!("visual: finish accepted pid={app}");
    if managed
        .lines()
        .filter(|s| s.starts_with("visual: finish accepted "))
        .ne([finish.as_str()])
    {
        return Err(BAD.into());
    }
    let output = read("installer.stdout")?;
    if output.lines().filter(|s|s.starts_with("ActivityManager accepted ")).ne(["ActivityManager accepted dev.aether.probes.counter/dev.aether.visualprobes.CounterActivity"]){return Err(BAD.into());}
    let preview = read("preview.stdout")?;
    if !preview.ends_with("revoked\n") {
        return Err(BAD.into());
    }
    let origin = marker(&events, "session.prepare")?;
    let metal = receipt(&preview, &events, origin).ok_or(BAD)?;
    let unlock = row(&events, "worker.installer.before_unlock")?;
    let dispatch = row(&events, "worker.installer.before_dispatch")?;
    Ok(
        json!({"session":name,"native":native,"lookup":lookup,"client_pid":pid,"codes":CALLS,
        "cpu_unlock_ns":workers::cpu(start,unlock)?,"cpu_dispatch_ns":workers::cpu(start,dispatch)?,
        "dispatch_bytes":dispatch["footprint_bytes"].as_u64().ok_or(BAD)?,
        "start_ns":marker(&events,"worker.installer.started")?-origin,
        "metal_ns":metal,"reaped":workers.len(),"app_pid":app,
        "presentations":preview.lines().filter(|s|s.starts_with("presented=")).count(),
        "drops":preview.matches("drawable dropped").count()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_missing_recheck_or_changed_proxy() {
        let valid = [
            (1, DESCRIPTOR),
            (2, DESCRIPTOR),
            (1, 169),
            (1, 11),
            (2, 114),
            (1, 11),
            (1, 169),
            (2, 140),
        ]
        .into_iter()
        .map(|(id, c)| format!("shell reply handle={id} code={c}\n"))
        .collect::<String>();
        assert!(proxy_trace(&valid, 9).unwrap());
        for bad in [
            valid.replacen("shell reply handle=1 code=169\n", "", 1),
            valid.replacen("handle=1 code=11", "handle=3 code=11", 1),
            valid.replace("handle=2", "handle=1"),
            valid.replace("code=140", "code=114"),
            format!("{valid}libaether_framework_binder.so"),
        ] {
            assert!(proxy_trace(&bad, 9).is_err());
        }
        let mut java = String::from("libaether_framework_binder.so\n");
        for (handle, c) in [1, 1, 2, 1, 1, 2].into_iter().zip(CALLS) {
            java += &format!(
                "date time 9 9 V JavaBinder: Java code calling transact on 0x{handle} in Java object 0x3 with code {c}\n"
            );
        }
        assert!(!proxy_trace(&java, 9).unwrap());
        assert!(proxy_trace(&java, 8).is_err());
    }

    #[test]
    fn reject_early_or_duplicated_dispatch_and_reused_pid() {
        let mut rows = vec![
            json!({"event":"U","monotonic_ns":3}),
            json!({"event":"D","monotonic_ns":4}),
        ];
        assert!(order(&rows, &["U", "D"]).is_ok());
        assert!(order(&rows, &["D", "U"]).is_err());
        rows.push(rows[1].clone());
        assert!(order(&rows, &["U", "D"]).is_err());
        let a = json!({"pid":1,"start_ticks":3,"user_ticks":1,"system_ticks":2,"timebase":[125,3]});
        let mut b = a.clone();
        b["user_ticks"] = json!(4);
        assert_eq!(workers::cpu(&a, &b).unwrap(), 125);
        for field in ["pid", "start_ticks", "timebase", "user_ticks"] {
            let mut changed = b.clone();
            changed[field] = json!(0);
            assert!(workers::cpu(&a, &changed).is_err());
        }
    }
}
