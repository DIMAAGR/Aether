//! Read the compact result of the approved owned historical R6b fixture.
use super::*;
use std::collections::BTreeMap;

fn count(summary: &Value, key: &str) -> io::Result<u64> {
    summary[key].as_u64().ok_or(BAD.into())
}

fn binder_metrics(summary: &Value, case: &str) -> io::Result<Vec<Metric>> {
    let calls = count(summary, "calls")?;
    let keys = count(summary, "keys")?;
    let absent = count(summary, "absent")?;
    let absent_keys = count(summary, "absent_keys")?;
    let outgoing = count(summary, "app_to_system")?;
    let incoming = count(summary, "system_to_app")?;
    let callbacks = count(summary, "application_thread_callbacks")?;
    let pairs = summary
        .get("denial_wire_pairs")
        .map(|value| value.as_u64().ok_or(BAD))
        .transpose()?;
    let expected_pairs = match case {
        "drain-count" | "jni-inventory" | "jni-startreg" => None,
        "denials-wire" => Some(6),
        "appops-wire" => Some(8),
        _ => return Err(BAD.into()),
    };
    if keys == 0
        || keys > calls
        || absent_keys > absent
        || (absent == 0) != (absent_keys == 0)
        || outgoing == 0
        || incoming == 0
        || callbacks == 0
        || callbacks > incoming
        || outgoing.checked_add(incoming).is_none_or(|sum| sum > calls)
        || pairs != expected_pairs
    {
        return Err(BAD.into());
    }
    let mut metrics = Vec::new();
    for (name, value, unit, population) in [
        ("chamadas Binder", calls, "chamadas", "autoridade da sessão"),
        (
            "chaves Binder",
            keys,
            "chaves",
            "remetente/destino/interface/código/oneway",
        ),
        (
            "consultas sem Binder",
            absent,
            "consultas",
            "Service Manager",
        ),
        ("chaves sem Binder", absent_keys, "chaves", "remetente/nome"),
        (
            "app → SystemServer",
            outgoing,
            "chamadas",
            "ActivityProbe próprio",
        ),
        (
            "SystemServer → app",
            incoming,
            "chamadas",
            "ActivityProbe próprio",
        ),
        (
            "callbacks IApplicationThread",
            callbacks,
            "chamadas",
            "ActivityProbe próprio",
        ),
    ] {
        metrics.push(Metric {
            name,
            value: Some(Number::from(value)),
            unit,
            source: "summary.json · contador Binder completo",
            interval: "sessão inteira",
            population,
        });
    }
    metrics.push(Metric {
        name: "pares wire verificados",
        value: pairs.map(Number::from),
        unit: "pares",
        source: "summary.json · R6b",
        interval: "consultas próprias em resume",
        population: "ActivityProbe próprio",
    });
    Ok(metrics)
}

fn row<'a>(trace: &'a [Value], event: &str) -> io::Result<(usize, &'a Value)> {
    let mut matches = trace
        .iter()
        .enumerate()
        .filter(|(_, r)| r["event"] == event);
    let first = matches.next().ok_or(BAD)?;
    if matches.next().is_some() || first.1["monotonic_ns"].as_u64().is_none() {
        return Err(BAD.into());
    }
    Ok(first)
}

fn trace_metrics(trace: &[Value], summary: &Value) -> io::Result<(Vec<Metric>, Vec<Value>, u64)> {
    let app = count(summary, "pid")?;
    let total = count(summary, "workers")?;
    let (_, app_start) = row(trace, "worker.activity-probe.started")?;
    let (_, managed_start) = row(trace, "worker.managed.started")?;
    let (_, authority_start) = row(trace, "worker.authority.started")?;
    let managed = count(managed_start, "pid")?;
    let authority = count(authority_start, "pid")?;
    if app_start["pid"] != app || app == 0 || managed == 0 || authority == 0 || total != 42 {
        return Err(BAD.into());
    }
    let mut ordered = Vec::new();
    for event in [
        "activity.destroy.observed",
        "user.login.committed",
        "session.shutdown.requested",
        "session.drain.completed",
        "session.stop.requested",
        "session.readiness.withdrawn",
    ] {
        ordered.push(row(trace, event)?);
    }
    if ordered.windows(2).any(|rows| {
        rows[0].0 >= rows[1].0
            || rows[0].1["monotonic_ns"].as_u64() > rows[1].1["monotonic_ns"].as_u64()
    }) || ordered[0].1["pid"] != app
        || ordered[2..5].iter().any(|(_, r)| r["pid"] != managed)
        || trace.iter().any(|r| {
            r["event"]
                .as_str()
                .is_some_and(|s| s.starts_with("control.shutdown.interrupt"))
        })
    {
        return Err(BAD.into());
    }
    let mut statuses = BTreeMap::<i64, u64>::new();
    for r in trace
        .iter()
        .filter(|r| r["event"].as_str().is_some_and(|s| s.ends_with(".reaped")))
    {
        if !r["event"]
            .as_str()
            .unwrap()
            .ends_with(".already_exited.reaped")
        {
            return Err(BAD.into());
        }
        let status = r["returncode"].as_i64().ok_or(BAD)?;
        if r["pid"] == authority && status != 0 {
            return Err(BAD.into());
        }
        *statuses.entry(status).or_default() += 1;
    }
    let required = BTreeMap::from([(-15, 12), (0, 25), (1, 5)]);
    if statuses != required || summary["statuses"] != json!(required) {
        return Err(BAD.into());
    }
    let workers = workers::replay_fields(
        trace,
        &json!({"started":total,"reaped":total,"forced":0}),
        true,
    )?;
    let mut metrics = process_metrics(Some(&workers), "sessão headless");
    for (name, first, last) in [
        (
            "shutdown → drenagem",
            "session.shutdown.requested",
            "session.drain.completed",
        ),
        (
            "parada → retirada",
            "session.stop.requested",
            "session.readiness.withdrawn",
        ),
    ] {
        metrics.push(Metric {
            name,
            value: Some(Number::from(difference(trace, first, last).ok_or(BAD)?)),
            unit: "ns",
            source: "activation.jsonl",
            interval: "entre marcas host",
            population: "1 SystemServer histórico próprio",
        });
    }
    Ok((metrics, workers, marker(trace, "session.prepare")?))
}

pub(super) fn observation(
    batch: &Path,
    id: &str,
    case: &str,
    exit: i64,
    events: &[Value],
    summary: &Value,
) -> io::Result<Observation> {
    let dir = batch.join(case);
    let component = match case {
        "drain-count" => "AET-157",
        "denials-wire" | "appops-wire" => "AET-169",
        "jni-inventory" | "jni-startreg" => "AET-156",
        _ => return Err(BAD.into()),
    };
    // A previous startReg case passed before an independent legacy resource case failed.
    // Show that individual observation with the original nonzero batch exit.
    let partial_jni = case == "jni-startreg"
        && exit == 1
        && events.iter().any(|r| {
            r["name"].as_str().is_some_and(|name| name != case)
                && matches!(r["status"].as_str(), Some("FAILED" | "BLOCKED"))
        });
    if (exit != 0 && !partial_jni)
        || text(&dir.join("exit.txt"))?.trim() != "0"
        || !events
            .iter()
            .rev()
            .find(|r| r["name"] == case)
            .is_some_and(|r| r["component"] == component)
    {
        return Err(BAD.into());
    }
    let recovery: Value = serde_json::from_str(&text(&dir.join("recovery-input.json"))?)?;
    let origin = recovery["source"]
        .as_str()
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        .ok_or(BAD)?;
    let valid_hash = |key: &str| {
        recovery[key].as_str().is_some_and(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        })
    };
    if origin == id
        || recovery["custody_equal"] != true
        || !valid_hash("input_head_sha256")
        || !valid_hash("output_head_sha256")
    {
        return Err(BAD.into());
    }
    let trace = journal(&dir.join("logs/activation.jsonl"))?;
    let (mut metrics, workers, start) = trace_metrics(&trace, summary)?;
    metrics.extend(binder_metrics(summary, case)?);
    if matches!(case, "jni-inventory" | "jni-startreg") {
        let (_, managed) = row(&trace, "worker.managed.started")?;
        metrics.extend(super::jni::metrics(
            batch,
            case,
            summary,
            count(managed, "pid")?,
        )?);
    }
    Ok(Observation {
        schema: SCHEMA,
        batch: id.to_owned(),
        origin_batch: Some(origin.to_owned()),
        case: case.to_owned(),
        generation: format!("{case}/logs@{start}"),
        regime: Some("systemserver".into()),
        batch_exit: exit,
        benchmark: None,
        metrics,
        workers: Some(workers),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Vec<Value>, Value) {
        let mut rows = vec![json!({"event":"session.prepare","monotonic_ns":1})];
        let role = |pid| match pid {
            1 => "activity-probe".to_owned(),
            2 => "managed".to_owned(),
            3 => "authority".to_owned(),
            _ => format!("aux-{pid}"),
        };
        for pid in 1..=42 {
            let mut value = json!({"event":format!("worker.{}.started",role(pid)),"pid":pid,"monotonic_ns":pid+1});
            if pid == 1 {
                value["start_ticks"] = json!(10);
                value["timebase"] = json!([125, 3]);
                value["user_ticks"] = json!(5);
                value["system_ticks"] = json!(6);
                value["energy_nj"] = json!(0);
            }
            rows.push(value);
        }
        rows.push(json!({"event":"worker.activity-probe.before_stop","pid":1,"monotonic_ns":44,
                         "start_ticks":10,"timebase":[125,3],"user_ticks":5,"system_ticks":6,"energy_nj":0}));
        rows.extend([
            json!({"event":"activity.destroy.observed","pid":1,"monotonic_ns":45}),
            json!({"event":"user.login.committed","monotonic_ns":46}),
            json!({"event":"session.shutdown.requested","pid":2,"monotonic_ns":47}),
            json!({"event":"session.drain.completed","pid":2,"monotonic_ns":48}),
            json!({"event":"session.stop.requested","pid":2,"monotonic_ns":49}),
            json!({"event":"session.readiness.withdrawn","monotonic_ns":50}),
        ]);
        for pid in 1..=42 {
            let status = if pid <= 25 {
                0
            } else if pid <= 30 {
                1
            } else {
                -15
            };
            rows.push(
                json!({"event":format!("worker.{}.already_exited.reaped",role(pid)),
                             "pid":pid,"monotonic_ns":50+pid,"returncode":status}),
            );
        }
        let summary = json!({"pid":1,"workers":42,"statuses":{"0":25,"1":5,"-15":12},
            "calls":100,"keys":10,"absent":0,"absent_keys":0,"app_to_system":10,"system_to_app":7,
            "application_thread_callbacks":7});
        (rows, summary)
    }

    #[test]
    fn binder_counts_and_absent_wire_are_distinct() {
        let (_, mut summary) = fixture();
        let metrics = binder_metrics(&summary, "drain-count").unwrap();
        let value = |name| {
            metrics
                .iter()
                .find(|m| m.name == name)
                .unwrap()
                .value
                .as_ref()
                .and_then(Number::as_u64)
        };
        assert_eq!(value("consultas sem Binder"), Some(0));
        assert_eq!(value("pares wire verificados"), None);
        assert!(binder_metrics(&summary, "appops-wire").is_err());
        summary["denial_wire_pairs"] = json!(8);
        assert!(binder_metrics(&summary, "appops-wire").is_ok());
        assert!(binder_metrics(&summary, "drain-count").is_err());
        assert!(binder_metrics(&summary, "denials-wire").is_err());
        summary["application_thread_callbacks"] = json!(8);
        assert!(binder_metrics(&summary, "appops-wire").is_err());
    }

    #[test]
    fn independent_trace_rejects_wrong_pid_order_or_exit() {
        let (trace, summary) = fixture();
        let (metrics, workers, start) = trace_metrics(&trace, &summary).unwrap();
        assert_eq!(workers.len(), 42);
        assert_eq!(start, 1);
        let value = |name| {
            metrics
                .iter()
                .find(|m| m.name == name)
                .unwrap()
                .value
                .as_ref()
                .and_then(Number::as_u64)
        };
        assert_eq!(value("CPU observada"), Some(0));
        assert_eq!(value("energia atribuída observada"), Some(0));
        assert_eq!(value("footprint individual máximo"), None);
        assert_eq!(value("shutdown → drenagem"), Some(1));
        let mut wrong = summary.clone();
        wrong["pid"] = json!(9);
        assert!(trace_metrics(&trace, &wrong).is_err());
        wrong = summary.clone();
        wrong["statuses"]["1"] = json!(4);
        assert!(trace_metrics(&trace, &wrong).is_err());
        let mut wrong = trace.clone();
        wrong.swap(46, 47);
        assert!(trace_metrics(&wrong, &summary).is_err());
        assert!(trace_metrics(&trace[..trace.len() - 1], &summary).is_err());
        let mut wrong = trace.clone();
        wrong.last_mut().unwrap()["returncode"] = json!(-9);
        assert!(trace_metrics(&wrong, &summary).is_err());
    }

    #[test]
    fn completed_batch_binds_origin_and_case() {
        let base =
            std::env::temp_dir().join(format!("aether-drain-observation-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let batch = base.canonicalize().unwrap().join("batch-a");
        let case = batch.join("drain-count");
        fs::create_dir_all(case.join("logs")).unwrap();
        let (trace, summary) = fixture();
        let lines = trace
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        fs::write(case.join("logs/activation.jsonl"), lines).unwrap();
        fs::write(case.join("summary.json"), summary.to_string()).unwrap();
        fs::write(case.join("exit.txt"), "0\n").unwrap();
        let recovery = json!({"source":"source-a","custody_equal":true,
            "input_head_sha256":"a".repeat(64),"output_head_sha256":"b".repeat(64)});
        fs::write(case.join("recovery-input.json"), recovery.to_string()).unwrap();
        let events = batch.join("events.jsonl");
        let approved = json!({"name":"drain-count","status":"APPROVED","component":"AET-157"});
        let done = json!({"done":true,"exit":0});
        let write_events =
            |first: &Value, last: &Value| fs::write(&events, format!("{first}\n{last}\n")).unwrap();
        write_events(&approved, &done);
        let read = || super::super::observation(&batch, "drain-count");
        let data = read().unwrap();
        assert_eq!(data.origin_batch.as_deref(), Some("source-a"));
        assert_eq!(data.generation, "drain-count/logs@1");
        assert_eq!(data.case, "drain-count");
        assert_eq!(data.regime.as_deref(), Some("systemserver"));
        fs::write(&events, format!("{approved}\n")).unwrap();
        assert!(read().is_err());
        write_events(&approved, &json!({"done":true,"exit":1}));
        assert!(read().is_err());
        write_events(
            &json!({"name":"drain-count","status":"APPROVED","component":"AET-169"}),
            &done,
        );
        assert!(read().is_err());
        write_events(&approved, &done);
        let mut wrong = recovery.clone();
        wrong["custody_equal"] = json!(false);
        fs::write(case.join("recovery-input.json"), wrong.to_string()).unwrap();
        assert!(read().is_err());
        fs::write(case.join("recovery-input.json"), recovery.to_string()).unwrap();
        fs::write(case.join("exit.txt"), "1\n").unwrap();
        assert!(read().is_err());
        assert!(super::super::observation(&batch, "appops-wire").is_err());
        fs::remove_dir_all(base).unwrap();
    }
}
