//! Read-only projection of stage JSONL and Core telemetry v2. No runtime imports.
use crate::limited_file::{FileVersion, regular};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{self, Read},
    path::Path,
};

pub const MAX_INPUT: u64 = crate::trace_wire::MAX_TRACE_BYTES;
const ROW_LIMIT: usize = 65_536;
const INVALID: io::ErrorKind = io::ErrorKind::InvalidData;

fn number(v: &Value) -> io::Result<u64> {
    v.as_u64()
        .or_else(|| v.as_str()?.parse().ok())
        .ok_or(INVALID.into())
}
fn optional(v: &Value) -> io::Result<Option<u64>> {
    if v.is_null() {
        Ok(None)
    } else {
        number(v).map(Some)
    }
}
fn label(v: &Value) -> io::Result<&str> {
    v.as_str()
        .filter(|s| !s.is_empty() && s.len() <= 1024 && !s.chars().any(char::is_control))
        .ok_or(INVALID.into())
}
fn detail(v: &Value) -> io::Result<Option<&str>> {
    if v.is_null() {
        Ok(None)
    } else {
        label(v).map(Some)
    }
}

pub fn read(path: &Path) -> io::Result<Value> {
    let (file, meta) = regular(path)?;
    if meta.len() > MAX_INPUT {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    let mut raw = String::new();
    (&file).take(MAX_INPUT + 1).read_to_string(&mut raw)?;
    if raw.len() as u64 != meta.len()
        || FileVersion::of(&meta) != FileVersion::of(&file.metadata()?)
    {
        return Err(io::ErrorKind::Interrupted.into());
    }
    let first = raw.lines().find(|s| !s.trim().is_empty()).ok_or(INVALID)?;
    if first.len() < 65536 && serde_json::from_str::<Value>(first).is_ok_and(|r| r["v"] == 1) {
        stages(&raw)
    } else {
        profile(serde_json::from_str(&raw).map_err(|_| INVALID)?)
    }
}

struct Stage {
    pid: u64,
    id: u64,
    parent: u64,
    start: u64,
    end: u64,
    name: String,
    bytes: u64,
    cpu: u64,
}

fn stages(input: &str) -> io::Result<Value> {
    let mut data = Vec::new();
    let mut by_id = HashMap::new();
    for line in input.lines().filter(|l| !l.trim().is_empty()) {
        if line.len() > 65536 || data.len() >= ROW_LIMIT {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        let v: Value = serde_json::from_str(line).map_err(|_| INVALID)?;
        if v["v"] != 1 {
            return Err(INVALID.into());
        }
        let name = label(&v["stage"])?;
        // This record maps monotonic time to the real-time clock. It is not a duration.
        if name == "clock.realtime" {
            continue;
        }
        let start = number(&v["start_ns"])?;
        let end = start.checked_add(number(&v["wall_ns"])?).ok_or(INVALID)?;
        let (pid, id) = (number(&v["pid"])?, number(&v["id"])?);
        if id == 0 || by_id.insert((pid, id), data.len()).is_some() {
            return Err(INVALID.into());
        }
        data.push(Stage {
            pid,
            id,
            parent: number(&v["parent"])?,
            start,
            end,
            name: name.into(),
            bytes: number(&v["bytes"])?,
            cpu: number(&v["cpu_ns"])?,
        });
    }
    let start = data.iter().map(|r| r.start).min().ok_or(INVALID)?;
    let end = data.iter().map(|r| r.end).max().ok_or(INVALID)?;
    let mut children = vec![Vec::new(); data.len()];
    let mut partial = false;
    for r in &data {
        if r.parent == 0 {
            continue;
        }
        if let Some(&index) = by_id.get(&(r.pid, r.parent)) {
            let p = &data[index];
            if p.id != r.id && p.start <= r.start && r.end <= p.end {
                children[index].push((r.start, r.end));
                continue;
            }
        }
        partial = true;
    }
    let mut rows = Vec::with_capacity(data.len());
    for (r, mut intervals) in data.into_iter().zip(children) {
        // Merge overlapping direct children before subtracting from the parent.
        intervals.sort_unstable();
        let (mut last, mut own) = (r.start, r.end - r.start);
        for (lo, hi) in intervals {
            own -= hi.saturating_sub(last.max(lo));
            last = last.max(hi);
        }
        rows.push(json!({"name":r.name,"pid":r.pid,"span":r.id,
            "parent":(r.parent!=0).then_some(r.parent),"offset":r.start-start,
            "duration":r.end-r.start,"own":(!partial).then_some(own),"cpu":r.cpu,"bytes":r.bytes}));
    }
    rows.sort_by_key(|row| row["offset"].as_u64());
    Ok(json!({"kind":"stages","duration":end-start,"partial":partial,"rows":rows}))
}

fn profile(mut v: Value) -> io::Result<Value> {
    if v["v"] != 2 || v["methods"].is_array() == v["events"].is_array() {
        return Err(INVALID.into());
    }
    let methods = v["methods"].is_array();
    let kind = if methods { "methods" } else { "events" };
    let pid = number(&v["pid"])?;
    let mut loss = 0u64;
    for k in ["full", "invalid", "depth", "disconnected"] {
        loss = loss.checked_add(number(&v["loss"][k])?).ok_or(INVALID)?;
    }
    let partial =
        v["closed"] != true || v["fragmented"] != false || v["expired"] == true || loss > 0;
    let input = v[kind].as_array_mut().ok_or(INVALID)?;
    if input.len() > ROW_LIMIT {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    if input.is_empty() {
        return Err(INVALID.into());
    }
    let mut rows = Vec::with_capacity(input.len());
    let mut first = u64::MAX;
    let mut last = 0;
    for r in input.drain(..) {
        let mut row = json!({"name":label(&r["name"])?,"module":detail(&r["module"])?,
            "file":detail(&r["file"])?,"line":optional(&r["line"])?,"pid":pid,
            "bytes":number(&r["bytes"])?,"own":optional(&r["exclusive_ns"])?});
        if methods {
            for (key, wire) in [
                ("duration", "total_ns"),
                ("calls", "calls"),
                ("errors", "errors"),
                ("max", "max_ns"),
            ] {
                row[key] = number(&r[wire])?.into();
            }
        } else {
            let start = number(&r["start_ns"])?;
            let end = number(&r["end_ns"])?;
            let elapsed = end.checked_sub(start).ok_or(INVALID)?;
            if optional(&r["inclusive_ns"])?.is_some_and(|n| n != elapsed) {
                return Err(INVALID.into());
            }
            first = first.min(start);
            last = last.max(end);
            row["offset"] = start.into();
            row["duration"] = elapsed.into();
            row["outcome"] = label(&r["outcome"])?.into();
            for k in ["span", "trace", "thread"] {
                row[k] = number(&r[k])?.into();
            }
            for (key, wire) in [
                ("parent", "parent"),
                ("cpu", "cpu_ns"),
                ("wait", "wait_ns"),
                ("allocations", "allocations"),
                ("critical", "critical_ns"),
            ] {
                row[key] = optional(&r[wire])?.into();
            }
        }
        rows.push(row);
    }
    if !methods {
        for row in &mut rows {
            row["offset"] = (number(&row["offset"])? - first).into();
        }
        rows.sort_by_key(|row| row["offset"].as_u64());
    }
    Ok(
        json!({"kind":kind,"duration":last.checked_sub(first),"loss":loss,
        "discarded":optional(&v["discarded"])?,"partial":partial,"rows":rows,
        "mode":detail(&v["mode"])?,"process":detail(&v["process"])?,"session":detail(&v["session"])?,
        "generation":optional(&v["generation"])?,"filtered":!v["selection"].is_null()}),
    )
}
