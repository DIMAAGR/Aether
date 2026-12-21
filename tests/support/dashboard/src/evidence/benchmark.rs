//! The historical build-92 sample is projected by the Python benchmark oracle.
//! Bind its typed measurements to the exact records and archived source case.
use super::*;

const SOURCE: &str = "20261221-022731-1429cf12cc";
const SOURCE_CASE: &str = "priority-after";
const VERSION: &str = "0.10.15 (build 92)";
const DIGEST: &str = "8a715f36392b91502477741b3cb3558f9d9ad53ab56c3250954d1d40ab1e32f2";
const PHASES: [&str; 9] = [
    "preparation_ns",
    "services_ns",
    "spawn_ns",
    "process_to_attach_ns",
    "attach_to_bind_ns",
    "bind_to_finish_attach_ns",
    "activity_dispatch_ns",
    "activity_to_frame_ns",
    "frame_to_metal_ns",
];
const MAXIMA: [&str; 2] = ["max_processes", "max_threads"];
const MEMORY: [&str; 7] = [
    "peak_bytes",
    "idle_bytes",
    "shared_bytes",
    "peak_processes",
    "peak_threads",
    "idle_processes",
    "idle_threads",
];
const FD_KEYS: [&str; 5] = [
    "max_fds",
    "peak_fds",
    "idle_fds",
    "complete_fd_samples",
    "total_fd_samples",
];
const HOST_FIELDS: [(&str, &str, &str, &str); 9] = [
    (
        "total_bytes",
        "memória host antes",
        "memória host depois",
        "B",
    ),
    (
        "free_non_speculative_bytes",
        "livre não especulativa antes",
        "livre não especulativa depois",
        "B",
    ),
    (
        "compressor_bytes",
        "compressor físico antes",
        "compressor físico depois",
        "B",
    ),
    (
        "uncompressed_in_compressor_bytes",
        "equivalente lógico antes",
        "equivalente lógico depois",
        "B",
    ),
    (
        "swap_used_bytes",
        "swap usado antes",
        "swap usado depois",
        "B",
    ),
    (
        "compressions_pages",
        "compressions antes",
        "compressions depois",
        "páginas",
    ),
    (
        "decompressions_pages",
        "decompressions antes",
        "decompressions depois",
        "páginas",
    ),
    (
        "swapins_pages",
        "swapins antes",
        "swapins depois",
        "páginas",
    ),
    (
        "swapouts_pages",
        "swapouts antes",
        "swapouts depois",
        "páginas",
    ),
];

fn optional_keys() -> impl Iterator<Item = String> {
    FD_KEYS
        .into_iter()
        .map(str::to_owned)
        .chain(["before", "after"].into_iter().flat_map(|phase| {
            HOST_FIELDS
                .into_iter()
                .map(move |(key, _, _, _)| format!("host_{phase}_{key}"))
        }))
}

fn field(metrics: &Value, key: &str, optional: bool) -> io::Result<Option<u64>> {
    let value = metrics.get(key).ok_or(BAD)?;
    if optional && value.is_null() {
        Ok(None)
    } else {
        value.as_u64().map(Some).ok_or(BAD.into())
    }
}

fn record(prefix: &str, metrics: &Value, keys: &[&str]) -> io::Result<String> {
    let mut row = prefix.to_owned();
    for key in keys {
        row.push(' ');
        row.push_str(
            &field(metrics, key, *key == "shared_bytes")?
                .map(|n| n.to_string())
                .unwrap_or_else(|| "na".into()),
        );
    }
    Ok(row)
}

fn validate_records(stdout: &str, metrics: &Value) -> io::Result<()> {
    if metrics.as_object().is_none_or(|m| {
        m.len()
            != PHASES.len()
                + MAXIMA.len()
                + MEMORY.len()
                + FD_KEYS.len()
                + 2 * HOST_FIELDS.len()
                + 2
    }) || optional_keys().any(|k| metrics.get(&k).is_none_or(|v| !v.is_null()))
        || stdout
            .lines()
            .any(|l| l.starts_with("bench fds") || l.starts_with("bench host"))
    {
        return Err(BAD.into());
    }
    let start = field(metrics, "startup_ns", false)?.ok_or(BAD)?;
    let shutdown = field(metrics, "shutdown_ns", false)?.ok_or(BAD)?;
    let expected = [
        record("bench phases_ns", metrics, &PHASES)?,
        record("bench maxima", metrics, &MAXIMA)?,
        record("bench memory", metrics, &MEMORY)?,
        format!("bench startup_ns={start} shutdown_ns={shutdown}"),
    ];
    let lines: Vec<_> = stdout.lines().collect();
    if lines.len() < expected.len() || lines[lines.len() - expected.len()..] != expected {
        return Err(BAD.into());
    }
    Ok(())
}

fn measurements(values: &Value) -> Vec<Metric> {
    // Every value is either verified against the original records or an
    // explicitly unavailable field of the historical producer schema.
    let timing_names = [
        "preparação",
        "serviços até spawn",
        "criação do processo",
        "processo e ART até attach",
        "attach até bind",
        "vínculo até finishAttach",
        "despacho da Activity",
        "Activity até quadro recebido",
        "quadro até Metal",
    ];
    let mut result = Vec::new();
    let mut add = |key: &str, name, unit, interval, population| {
        result.push(Metric {
            name,
            value: numeric(&values[key]),
            unit,
            source: "priority-after/stdout.log",
            interval,
            population,
        })
    };
    add(
        "startup_ns",
        "CLI até Metal",
        "ns",
        "abertura",
        "1 sessão Q",
    );
    add(
        "shutdown_ns",
        "retirada após coleta",
        "ns",
        "retirada",
        "1 sessão Q",
    );
    for (key, name) in PHASES.into_iter().zip(timing_names) {
        add(key, name, "ns", "fase de abertura", "1 sessão Q");
    }
    for (key, name, unit, interval) in [
        ("peak_bytes", "pico físico observado", "B", "pico físico"),
        ("idle_bytes", "físico em repouso", "B", "repouso"),
        ("shared_bytes", "compartilhada estimada", "B", "repouso"),
        (
            "peak_processes",
            "processos no pico físico",
            "processos",
            "pico físico",
        ),
        (
            "peak_threads",
            "threads no pico físico",
            "threads",
            "pico físico",
        ),
        (
            "idle_processes",
            "processos em repouso",
            "processos",
            "repouso",
        ),
        ("idle_threads", "threads em repouso", "threads", "repouso"),
        (
            "max_processes",
            "máximo independente de processos",
            "processos",
            "abertura → retirada",
        ),
        (
            "max_threads",
            "máximo independente de threads",
            "threads",
            "abertura → retirada",
        ),
        (
            "max_fds",
            "máximo independente de FDs",
            "FDs",
            "abertura → retirada",
        ),
        ("peak_fds", "FDs no pico físico", "FDs", "pico físico"),
        ("idle_fds", "FDs em repouso", "FDs", "repouso"),
        (
            "complete_fd_samples",
            "amostras completas de FDs",
            "amostras",
            "abertura → retirada",
        ),
        (
            "total_fd_samples",
            "amostras totais de FDs",
            "amostras",
            "abertura → retirada",
        ),
    ] {
        add(key, name, unit, interval, "árvore da CLI");
    }
    for (key, before, after, unit) in HOST_FIELDS {
        add(
            &format!("host_before_{key}"),
            before,
            unit,
            "antes",
            "host global",
        );
        add(
            &format!("host_after_{key}"),
            after,
            unit,
            "depois",
            "host global",
        );
    }
    result
}

pub(super) fn observation(
    batch: &Path,
    id: &str,
    exit: i64,
    events: &[Value],
    summary: &Value,
) -> io::Result<Observation> {
    let parent = batch.parent().ok_or(BAD)?;
    let origin = parent.join(SOURCE);
    if exit != 0
        || parent.file_name().and_then(|n| n.to_str()) != Some("aet-169")
        || origin.canonicalize()? != origin
        || summary["source"] != SOURCE
        || summary["source_case"] != SOURCE_CASE
        || summary["source_exit"] != 1
        || summary["regime"] != "quickcore"
        || summary["version"] != VERSION
        || summary["pressure"] != "Normal"
        || summary["power"] != "lowpowermode=0"
        || summary["binary_sha256"] != DIGEST
        || !events
            .iter()
            .rev()
            .find(|e| e["name"] == "priority-bench-replay")
            .is_some_and(|e| e["component"] == "AET-147")
    {
        return Err(BAD.into());
    }
    let original = journal(&origin.join("events.jsonl"))?;
    if complete(&original, SOURCE_CASE)? != 1
        || !original
            .iter()
            .rev()
            .find(|e| e["name"] == "priority-before")
            .is_some_and(|e| e["status"] == "FAILED")
        || !original
            .iter()
            .rev()
            .find(|e| e["name"] == SOURCE_CASE)
            .is_some_and(|e| e["component"] == "AET-169")
    {
        return Err(BAD.into());
    }
    let case = origin.join(SOURCE_CASE);
    let argv: Value = serde_json::from_str(&text(&case.join("argv.json"))?)?;
    let expected = json!([
        "run",
        "org.fossify.math",
        "--regime",
        "quickcore",
        "--bench",
        "-l"
    ]);
    let app = summary["app_pid"].as_u64().filter(|p| *p > 0).ok_or(BAD)?;
    let cli = summary["cli_pid"]
        .as_u64()
        .filter(|p| *p > 0 && *p != app)
        .ok_or(BAD)?;
    if argv.as_array().and_then(|a| a.get(1..)) != expected.as_array().map(Vec::as_slice)
        || text(&case.join("exit.txt"))?.trim() != "0"
        || text(&case.join("version.exit"))?.trim() != "0"
        || text(&case.join("version.stdout"))?.trim() != format!("aether {VERSION}")
        || text(&case.join("binary.sha256"))?.trim() != DIGEST
        || text(&case.join("cli.pid"))?.trim() != cli.to_string()
    {
        return Err(BAD.into());
    }
    let stdout = text(&case.join("stdout.log"))?;
    let header = format!(
        "bench · quickcore · {VERSION} · PID {app} · pressão inicial Normal · energia ao fim lowpowermode=0"
    );
    let headers: Vec<_> = stdout
        .lines()
        .filter(|l| l.starts_with("bench · "))
        .collect();
    if headers != [header] {
        return Err(BAD.into());
    }
    let paths = sessions(&case, &stdout, false)?;
    let path = &paths[0];
    let generation = path.file_name().and_then(|n| n.to_str()).ok_or(BAD)?;
    if summary["session"] != generation || regime(path).as_deref() != Some("quickcore") {
        return Err(BAD.into());
    }
    let trace = journal(&path.join("activation.jsonl"))?;
    let [spawn, reap, collected] = trace.as_slice() else {
        return Err(BAD.into());
    };
    if spawn["event"] != "activity.spawn"
        || reap["event"] != "activity.reaped"
        || collected["event"] != "session.core.collected"
        || spawn["pid"] != app
        || reap["pid"] != app
        || marker(&trace, "activity.reaped")? < marker(&trace, "activity.spawn")?
        || marker(&trace, "session.core.collected")? < marker(&trace, "activity.reaped")?
    {
        return Err(BAD.into());
    }
    let preview = text(&path.join("preview.stdout"))?;
    let lifecycle: Vec<_> = preview
        .lines()
        .filter(|l| l.starts_with("bench idle ") || matches!(*l, "close sent" | "revoked"))
        .collect();
    if lifecycle != ["bench idle completed", "close sent", "revoked"]
        || !preview.ends_with("revoked\n")
        || preview
            .lines()
            .filter(|l| l.starts_with("startup pid="))
            .count()
            != 1
        || !preview
            .lines()
            .any(|l| l.starts_with(&format!("startup pid={app} frame=")))
        || !preview.lines().any(|l| l.starts_with("presented="))
    {
        return Err(BAD.into());
    }
    validate_records(&stdout, &summary["metrics"])?;
    Ok(Observation {
        schema: SCHEMA,
        batch: id.into(),
        origin_batch: Some(SOURCE.into()),
        case: "priority-bench-replay".into(),
        generation: generation.into(),
        regime: Some("quickcore".into()),
        batch_exit: exit,
        benchmark: Some(BenchmarkContext {
            version: VERSION,
            pressure: "Normal",
            power: "lowpowermode=0",
            source_exit: 1,
        }),
        metrics: measurements(&summary["metrics"]),
        workers: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(generation: &str) -> Value {
        let mut values = json!({
            "startup_ns":700, "shutdown_ns":110, "peak_bytes":600, "idle_bytes":500,
            "shared_bytes":0, "peak_processes":4, "peak_threads":8, "idle_processes":2,
            "idle_threads":5, "max_processes":4, "max_threads":9,
            "preparation_ns":0, "services_ns":10, "spawn_ns":20, "process_to_attach_ns":30,
            "attach_to_bind_ns":40, "bind_to_finish_attach_ns":50, "activity_dispatch_ns":60,
            "activity_to_frame_ns":70, "frame_to_metal_ns":420
        });
        for key in optional_keys() {
            values[&key] = Value::Null;
        }
        json!({"source":SOURCE,"source_case":SOURCE_CASE,"source_exit":1,"session":generation,
            "app_pid":7,"cli_pid":6,"regime":"quickcore","version":VERSION,"pressure":"Normal",
            "power":"lowpowermode=0","binary_sha256":DIGEST,"metrics":values})
    }

    const RECORDS: &str = "bench phases_ns 0 10 20 30 40 50 60 70 420\nbench maxima 4 9\nbench memory 600 500 0 4 8 2 5\nbench startup_ns=700 shutdown_ns=110\n";

    #[test]
    fn historical_records_reject_changed_or_fabricated_values() {
        let sample = summary("unused");
        let values = &sample["metrics"];
        validate_records(RECORDS, values).unwrap();
        let measured = measurements(values);
        assert_eq!(measured.len(), 43);
        assert_eq!(
            measured
                .iter()
                .find(|m| m.name == "compartilhada estimada")
                .unwrap()
                .value,
            Some(Number::from(0))
        );
        assert!(
            measured
                .iter()
                .find(|m| m.name == "compressor físico depois")
                .unwrap()
                .value
                .is_none()
        );
        for (key, value) in [
            ("startup_ns", json!(701)),
            ("shared_bytes", Value::Null),
            ("host_after_swap_used_bytes", json!(0)),
            ("peak_fds", json!(0)),
            ("other", json!(1)),
        ] {
            let mut corrupted = values.clone();
            corrupted[key] = value;
            assert!(validate_records(RECORDS, &corrupted).is_err());
        }
        let mut missing = values.clone();
        missing
            .as_object_mut()
            .unwrap()
            .remove("host_before_compressor_bytes");
        assert!(validate_records(RECORDS, &missing).is_err());
        assert!(validate_records(&format!("bench host before na\n{RECORDS}"), values).is_err());
    }

    #[test]
    fn historical_replay_is_bound_to_source_and_generation() {
        let base = std::env::temp_dir().join(format!(
            "aether-priority-replay-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&base).unwrap();
        let base = base.canonicalize().unwrap();
        let parent = base.join("suites/aet-169");
        let origin = parent.join(SOURCE);
        let case = origin.join(SOURCE_CASE);
        let generation = "activity-0123456789abcdef0123456789abcdef";
        let session = case.join(generation);
        fs::create_dir_all(&session).unwrap();
        let replay = parent.join("20261221-072339-078f47bb29");
        let replay_case = replay.join("priority-bench-replay");
        fs::create_dir_all(&replay_case).unwrap();
        let source_events = "{\"name\":\"priority-before\",\"status\":\"FAILED\"}\n{\"name\":\"priority-after\",\"status\":\"APPROVED\",\"component\":\"AET-169\"}\n{\"done\":true,\"exit\":1}\n";
        fs::write(origin.join("events.jsonl"), source_events).unwrap();
        fs::write(replay.join("events.jsonl"), "{\"name\":\"priority-bench-replay\",\"status\":\"APPROVED\",\"component\":\"AET-147\"}\n{\"done\":true,\"exit\":0}\n").unwrap();
        fs::write(
            case.join("argv.json"),
            json!([
                "aether",
                "run",
                "org.fossify.math",
                "--regime",
                "quickcore",
                "--bench",
                "-l"
            ])
            .to_string(),
        )
        .unwrap();
        for (name, value) in [
            ("exit.txt", "0"),
            ("version.exit", "0"),
            ("version.stdout", "aether 0.10.15 (build 92)"),
            ("cli.pid", "6"),
            ("binary.sha256", DIGEST),
        ] {
            fs::write(case.join(name), value).unwrap();
        }
        fs::write(case.join("stdout.log"), format!("evidência {}\nbench · quickcore · {VERSION} · PID 7 · pressão inicial Normal · energia ao fim lowpowermode=0\n{RECORDS}", base.join(generation).display())).unwrap();
        fs::write(session.join("regime.json"), "{\"regime\":\"quickcore\"}").unwrap();
        fs::write(session.join("activation.jsonl"), "{\"event\":\"activity.spawn\",\"pid\":7,\"monotonic_ns\":10}\n{\"event\":\"activity.reaped\",\"pid\":7,\"monotonic_ns\":20}\n{\"event\":\"session.core.collected\",\"monotonic_ns\":21}\n").unwrap();
        fs::write(session.join("preview.stdout"), "startup pid=7 frame=1 received=12 presented=13\npresented=1 time=0.000000013\nbench idle completed\nclose sent\nrevoked\n").unwrap();
        let valid = summary(generation);
        let summary_path = replay_case.join("summary.json");
        let observe = || super::super::observation(&replay, "priority-bench-replay");
        fs::write(&summary_path, valid.to_string()).unwrap();
        let data = observe().unwrap();
        assert_eq!(data.batch_exit, 0);
        assert_eq!(data.benchmark.unwrap().source_exit, 1);
        for (key, value) in [
            ("app_pid", json!(8)),
            ("session", json!("foreign")),
            ("source_exit", json!(0)),
            ("version", json!("other")),
        ] {
            let mut wrong = valid.clone();
            wrong[key] = value;
            fs::write(&summary_path, wrong.to_string()).unwrap();
            assert!(observe().is_err());
        }
        fs::write(&summary_path, valid.to_string()).unwrap();
        fs::write(
            origin.join("events.jsonl"),
            source_events.replace("APPROVED", "FAILED"),
        )
        .unwrap();
        assert!(observe().is_err());
        fs::write(origin.join("events.jsonl"), source_events).unwrap();
        fs::write(case.join("exit.txt"), "3").unwrap();
        assert!(observe().is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    #[ignore = "requires the pinned historical benchmark replay"]
    fn replay_directed_benchmark() {
        let batch = PathBuf::from(std::env::var_os("AETHER_BENCH_EVIDENCE").unwrap());
        let data = super::super::observation(&batch, "priority-bench-replay").unwrap();
        let context = data.benchmark.unwrap();
        assert_eq!(context.version, VERSION);
        assert_eq!(context.source_exit, 1);
        let metric = |name| {
            data.metrics
                .iter()
                .find(|m| m.name == name)
                .unwrap()
                .value
                .clone()
        };
        assert_eq!(metric("CLI até Metal"), Some(Number::from(2387090584u64)));
        assert_eq!(
            metric("pico físico observado"),
            Some(Number::from(303585208u64))
        );
        assert_eq!(metric("máximo independente de FDs"), None);
        assert_eq!(metric("swap usado depois"), None);
    }
}
