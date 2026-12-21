//! Read completed visual evidence by batch, case and generation. No live queries.
use super::*;
use serde_json::Number;

pub const SCHEMA: u32 = 1;

/// Values retain the producer's units. Missing/invalid measurements are None.
#[derive(Debug)]
pub struct Metric {
    pub name: &'static str,
    pub value: Option<Number>,
    pub unit: &'static str,
    pub source: &'static str,
    pub interval: &'static str,
    pub population: &'static str,
}

#[derive(Debug)]
pub struct Observation {
    pub schema: u32,
    pub batch: String,
    pub case: String,
    pub generation: String,
    pub regime: Option<String>,
    pub batch_exit: i64,
    pub metrics: Vec<Metric>,
    pub workers: Option<Vec<Value>>,
}

pub const CASES: &[(&str, &str, &str)] = &[
    ("v6-public", "Counter · instalado", "public.json"),
    ("v6-temporary", "Counter · temporário", "temporary.json"),
    ("v6-hello", "Hello · fixture", "summary.json"),
    ("v6-counter", "Counter · fixture", "summary.json"),
    ("v6-layout", "Layout · fixture", "summary.json"),
    ("v6-input", "Input · fixture", "summary.json"),
    ("counter-q", "Counter · Q dirigido", "receipt-summary.json"),
];

fn numeric(v: &Value) -> Option<Number> {
    v.as_number()
        .filter(|n| n.as_f64().is_some_and(|x| x.is_finite() && x >= 0.))
        .cloned()
}

fn difference(trace: &[Value], a: &str, b: &str) -> Option<u64> {
    marker(trace, b).ok()?.checked_sub(marker(trace, a).ok()?)
}

fn complete(events: &[Value], case: &str) -> io::Result<i64> {
    let last = events.last().ok_or(BAD)?;
    if last["done"] != true
        || events.iter().filter(|e| e["done"] == true).count() != 1
        || !events
            .iter()
            .rev()
            .find(|e| e["name"] == case)
            .is_some_and(|v| v["status"] == "APPROVED")
    {
        return Err(BAD.into());
    }
    last["exit"].as_i64().ok_or(BAD.into())
}

fn regime(path: &Path) -> Option<String> {
    let row: Value = serde_json::from_str(&text(&path.join("regime.json")).ok()?).ok()?;
    let name = row["regime"].as_str()?;
    matches!(name, "systemserver" | "hybrid" | "quickcore").then(|| name.to_owned())
}

fn metrics(
    trace: &[Value],
    summary: &Value,
    workers: Option<&[Value]>,
    preview: Option<&str>,
    first: Option<u64>,
) -> Vec<Metric> {
    let mut result = Vec::new();
    let mut push = |name, value: Option<Number>, unit, source, interval, population| {
        result.push(Metric {
            name,
            value,
            unit,
            source,
            interval,
            population,
        });
    };
    const ACTIVATION: &str = "activation.jsonl";
    const SUMMARY: &str = "summary do caso";
    const PREVIEW: &str = "preview.stdout";
    const LIFETIME: &str = "vida visual";
    const SAMPLES: &str = "amostras por processo";
    const PAIRS: &str = "processos com par válido";
    const NS: &str = "ns";
    for (name, a, b) in [
        (
            "serviços até ofertas",
            "managed.spawn",
            "package.offers.observed",
        ),
        (
            "shell → aquisição Binder",
            "shell.spawn",
            "package.binder.acquired",
        ),
        (
            "espera de áudio",
            "audio.start.wait",
            "audio.start.observed",
        ),
        (
            "espera de armazenamento",
            "storage.dispatch.wait",
            "storage.dispatch.observed",
        ),
        (
            "app spawn → attach visual",
            "activity.spawn",
            "core.visual.attached",
        ),
        (
            "retirada",
            "session.stop.requested",
            "session.readiness.withdrawn",
        ),
    ] {
        push(
            name,
            difference(trace, a, b).map(Number::from),
            NS,
            ACTIVATION,
            "entre marcas host",
            "1 sessão visual",
        );
    }
    push(
        "preparo → conexão visual",
        marker(trace, "core.visual.attached")
            .ok()
            .and_then(|t| t.checked_sub(first?))
            .map(Number::from),
        NS,
        ACTIVATION,
        "desde 1º preparo host",
        "1 rota",
    );
    push(
        "preparo → Metal",
        preview
            .and_then(|s| receipt(s, trace, first?))
            .map(Number::from),
        NS,
        PREVIEW,
        "desde 1º preparo host",
        "1 rota",
    );
    push(
        "preparos prévios",
        marker(trace, "session.prepare")
            .ok()
            .and_then(|t| t.checked_sub(first?))
            .map(Number::from),
        NS,
        ACTIVATION,
        "preparo inicial → visual",
        "1 rota",
    );
    push(
        "primeira observação",
        numeric(&summary["first_observed_s"]),
        "s",
        SUMMARY,
        "polling",
        "1 fixture",
    );

    let count = |key: &str| {
        workers.map(|rows| {
            rows.iter()
                .filter(|row| row[key].as_u64().is_some())
                .count() as u64
        })
    };
    let maximum = |key: &str| {
        workers?
            .iter()
            .filter_map(|w| w[key].as_u64())
            .max()
            .map(Number::from)
    };
    let sum = |key: &str| {
        let mut values = workers?.iter().filter_map(|w| w[key].as_u64());
        let first = values.next()?;
        values.try_fold(first, u64::checked_add).map(Number::from)
    };
    push(
        "processos iniciados e recolhidos",
        workers.map(|w| Number::from(w.len() as u64)),
        "processos",
        ACTIVATION,
        LIFETIME,
        "supervisor",
    );
    push(
        "processos forçados",
        workers.map(|w| Number::from(w.iter().filter(|r| r["forced"] == true).count() as u64)),
        "processos",
        ACTIVATION,
        LIFETIME,
        "supervisor",
    );
    push(
        "processos com par",
        count("wall_ns").map(Number::from),
        "processos",
        ACTIVATION,
        LIFETIME,
        SAMPLES,
    );
    for (name, key, unit) in [
        ("footprint individual máximo", "footprint_bytes", "B"),
        ("residente individual máximo", "resident_bytes", "B"),
        ("threads individuais máximas", "threads", "threads"),
        ("memória wired individual máxima", "wired_bytes", "B"),
    ] {
        push(name, maximum(key), unit, ACTIVATION, LIFETIME, SAMPLES);
    }
    for (name, key, unit) in [
        ("CPU observada", "cpu_ns", NS),
        ("despertares observados", "idle_wakeups", "eventos"),
        ("I/O leitura observada", "disk_read", "B"),
        ("I/O escrita observada", "disk_write", "B"),
        ("pageins observadas", "pageins", "eventos"),
        ("faltas de página", "faults", "eventos"),
        ("despertares de interrupção", "interrupt_wakeups", "eventos"),
        ("trocas de contexto", "switches", "eventos"),
        ("chamadas Mach", "mach_calls", "eventos"),
        ("chamadas Unix", "unix_calls", "eventos"),
    ] {
        push(
            name,
            sum(key),
            unit,
            ACTIVATION,
            "primeira → última amostra por processo",
            PAIRS,
        );
    }
    // Counters in older summaries defaulted to zero even without sample coverage.
    // Only use preview counters with a complete, linked transcript.
    let preview = preview.filter(|s| s.ends_with("revoked\n"));
    let receipts = preview.and_then(|s| {
        let lower = marker(trace, "worker.preview.started").ok()?;
        let upper = marker(trace, "visual.preview.closed").ok()?;
        let mut ids = BTreeSet::new();
        let mut times = Vec::new();
        for line in s.lines().filter(|l| l.starts_with("presented=")) {
            let (id, time) = line.strip_prefix("presented=")?.split_once(" time=")?;
            let id = id.parse::<u64>().ok()?;
            let time = time.parse::<f64>().ok()?;
            if !time.is_finite() || time <= 0. || !ids.insert(id) {
                return None;
            }
            let ns = (time * 1e9).round() as u64;
            if !(lower..=upper).contains(&ns) || times.last().is_some_and(|prev| *prev > ns) {
                return None;
            }
            times.push(ns);
        }
        Some(times)
    });
    push(
        "apresentações",
        receipts.as_ref().map(|ts| Number::from(ts.len() as u64)),
        "recibos",
        PREVIEW,
        LIFETIME,
        "janela visual",
    );
    push(
        "intervalo entre primeiro e último recibo",
        receipts
            .as_ref()
            .filter(|ts| ts.len() > 1)
            .and_then(|ts| Some(Number::from(ts.last()?.checked_sub(*ts.first()?)?))),
        NS,
        PREVIEW,
        "1º → último Metal",
        "recibos observados",
    );
    push(
        "descartes de drawable",
        preview.map(|s| {
            Number::from(
                s.lines()
                    .filter(|l| l.starts_with("drawable dropped"))
                    .count() as u64,
            )
        }),
        "eventos",
        PREVIEW,
        LIFETIME,
        "janela visual",
    );
    for (name, section, key, unit) in [
        ("frames confirmados", "frame_history", "frames", "frames"),
        ("buffers observados", "frame_history", "buffers", "buffers"),
        ("frames descartados", "frame_history", "dropped", "frames"),
        ("buffers liberados", "frame_history", "released", "buffers"),
        (
            "alocações gráficas",
            "ownership",
            "allocations",
            "alocações",
        ),
        ("conclusões GPU", "ownership", "gpu_completions", "eventos"),
    ] {
        push(
            name,
            numeric(&summary[section][key]),
            unit,
            SUMMARY,
            LIFETIME,
            "fixture visual auditada",
        );
    }
    for (name, unit) in [
        ("memória comum", "B"),
        ("memória incremental", "B"),
        ("memória privada", "B"),
        ("memória compartilhada", "B"),
        ("memória virtual", "B"),
        ("memória comprimida", "B"),
        ("memória GPU", "B"),
        ("FDs", "descritores"),
        ("entrada por trecho", NS),
        ("cadência sustentada", "FPS"),
        ("cópias", "eventos"),
        ("IPC / Binder transações", "eventos"),
        ("ART CPU", NS),
        ("GPU utilização", "%"),
    ] {
        push(name, None, unit, "sem coleta vinculada", "—", "—");
    }
    result
}

/// The directed Counter route has its own compact lifecycle journal and
/// a receipt summary emitted only after the content and ownership oracle.
fn counter_q(
    batch: &Path,
    id: &str,
    exit: i64,
    events: &[Value],
    summary: &Value,
    path: &Path,
) -> io::Result<Observation> {
    let dir = path.parent().ok_or(BAD)?;
    let argv: Value = serde_json::from_str(&text(&dir.join("argv.json"))?)?;
    let argv = argv.as_array().ok_or(BAD)?;
    let expected = json!([
        "run",
        "dev.aether.probes.counter",
        "--regime",
        "quickcore",
        "-l",
        "--hold",
        "25"
    ]);
    if batch
        .parent()
        .and_then(Path::file_name)
        .and_then(|n| n.to_str())
        != Some("aet-169")
        || !events
            .iter()
            .rev()
            .find(|e| e["name"] == "counter-q")
            .is_some_and(|e| e["component"] == "AET-169")
        || argv.get(1..) != expected.as_array().map(Vec::as_slice)
        || regime(path).as_deref() != Some("quickcore")
        || summary["clicks"] != 40
        || summary["counts"] != 41
    {
        return Err(BAD.into());
    }
    let pid = summary["app_pid"].as_u64().filter(|p| *p > 0).ok_or(BAD)?;
    let cli = text(&dir.join("cli.pid"))?
        .trim()
        .parse::<u64>()
        .map_err(|_| BAD)?;
    let trace = journal(&path.join("activation.jsonl"))?;
    let [spawn, reap, collected] = trace.as_slice() else {
        return Err(BAD.into());
    };
    let start = marker(&trace, "activity.spawn")?;
    let stop = marker(&trace, "activity.reaped")?;
    if cli == 0
        || cli == pid
        || spawn["event"] != "activity.spawn"
        || spawn["pid"] != pid
        || reap["event"] != "activity.reaped"
        || reap["pid"] != pid
        || collected["event"] != "session.core.collected"
        || stop < start
        || marker(&trace, "session.core.collected")? < stop
    {
        return Err(BAD.into());
    }

    let mut data = metrics(&trace, &Value::Null, None, None, None);
    for (name, value, unit, source, interval) in [
        (
            "cliques confirmados",
            40,
            "cliques",
            "receipt-summary.json",
            "roteiro dirigido",
        ),
        (
            "contagens verificadas",
            41,
            "recibos",
            "receipt-summary.json",
            "roteiro dirigido",
        ),
        (
            "vida da Activity",
            stop - start,
            "ns",
            "activation.jsonl",
            "spawn → reap",
        ),
    ] {
        data.push(Metric {
            name,
            value: Some(Number::from(value)),
            unit,
            source,
            interval,
            population: "1 Activity Counter Q",
        });
    }
    Ok(Observation {
        schema: SCHEMA,
        batch: id.to_owned(),
        case: "counter-q".into(),
        generation: path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or(BAD)?
            .to_owned(),
        regime: Some("quickcore".into()),
        batch_exit: exit,
        metrics: data,
        workers: None,
    })
}

/// The legacy report remains stable. This view accepts older summaries and
/// retains independent partial measurements with their own provenance.
pub fn observation(batch: &Path, case: &str) -> io::Result<Observation> {
    let (_, _, filename) = CASES.iter().find(|(name, _, _)| *name == case).ok_or(BAD)?;
    let batch = batch.canonicalize()?;
    let id = batch
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        .ok_or(BAD)?;
    let events = journal(&batch.join("events.jsonl"))?;
    let exit = complete(&events, case)?;
    let dir = batch.join(case);
    let temporary = case == "v6-temporary";
    let summary: Value = serde_json::from_str(&text(&dir.join(filename))?)?;
    if *filename == "summary.json" {
        if summary["exit"] != 0
            || summary["content"] != "verified"
            || summary["name"] != case.trim_start_matches("v6-")
        {
            return Err(BAD.into());
        }
    } else if text(&dir.join("exit.txt"))?.trim() != "0" {
        return Err(BAD.into());
    }
    let paths = sessions(&dir, &text(&dir.join("stdout.log"))?, temporary)?;
    if !linked(&summary, &paths, temporary) {
        return Err(BAD.into());
    }
    if case == "counter-q" {
        return counter_q(&batch, id, exit, &events, &summary, &paths[0]);
    }
    let mut first = None;
    let mut prior = None;
    for (i, path) in paths.iter().enumerate() {
        let trace = journal(&path.join("activation.jsonl"))?;
        let at = marker(&trace, "session.prepare")?;
        if prior.is_some_and(|t| t >= at) {
            return Err(BAD.into());
        }
        prior = Some(at);
        let first = *first.get_or_insert(at);
        if phase(&trace, i, paths.len())? != "visual" {
            continue;
        }
        // The summary records the owning Activity on versions which expose it.
        let pids: Vec<_> = trace
            .iter()
            .filter(|row| row["event"] == "worker.activity-probe.started")
            .map(|row| &row["pid"])
            .collect();
        if let Some(pid) = summary.get("activity_pid")
            && (pids.as_slice() != [pid] || !pid.is_u64())
        {
            return Err(BAD.into());
        }
        if let Some(expected) = summary["metrics"].get("activity_pids")
            && *expected != json!(pids)
        {
            return Err(BAD.into());
        }
        let preview = text(&path.join("preview.stdout")).ok();
        let workers = workers::replay_fields(&trace, &summary["metrics"], true).ok();
        return Ok(Observation {
            schema: SCHEMA,
            batch: id.to_owned(),
            case: case.to_owned(),
            generation: path
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or(BAD)?
                .to_owned(),
            regime: regime(path),
            batch_exit: exit,
            metrics: metrics(
                &trace,
                &summary,
                workers.as_deref(),
                preview.as_deref(),
                Some(first),
            ),
            workers,
        });
    }
    Err(BAD.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn absent_and_zero_have_distinct_values() {
        let summary = json!({"frame_history":{"frames":0,"buffers":-1},"ownership":{"gpu_completions":"0"},"metrics":{"sampled_cpu_ms":0}});
        let workers = vec![json!({"footprint_bytes":0,"samples":1})];
        let data = metrics(&[], &summary, Some(&workers), None, Some(0));
        let value = |name| {
            data.iter()
                .find(|m| m.name == name)
                .unwrap()
                .value
                .as_ref()
                .and_then(Number::as_u64)
        };
        assert_eq!(value("frames confirmados"), Some(0));
        assert_eq!(value("footprint individual máximo"), Some(0));
        for name in [
            "buffers observados",
            "conclusões GPU",
            "CPU observada",
            "memória compartilhada",
            "apresentações",
        ] {
            assert_eq!(value(name), None);
        }
    }
    #[test]
    fn replay_rejects_foreign_generation_and_keeps_partial_fields() {
        let base = std::env::temp_dir().join(format!("aether-observation-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let base = base.canonicalize().unwrap();
        let batch = base.join("suites/m06/batch-a");
        let case = batch.join("v6-counter");
        let generation = "activity-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let folder = case.join(generation);
        fs::create_dir_all(&folder).unwrap();
        let write = |path: &Path, value: &Value| fs::write(path, value.to_string()).unwrap();
        let events = batch.join("events.jsonl");
        fs::write(
            &events,
            "{\"name\":\"v6-counter\",\"status\":\"APPROVED\"}\n{\"done\":true,\"exit\":0}\n",
        )
        .unwrap();
        fs::write(
            case.join("stdout.log"),
            format!("evidência {}\n", base.join(generation).display()),
        )
        .unwrap();
        let summary = case.join("summary.json");
        let mut row = json!({"name":"counter","session":generation,"content":"verified","exit":0,"activity_pid":10,"frame_history":{"dropped":0}});
        write(&summary, &row);
        fs::write(folder.join("activation.jsonl"),"{\"event\":\"session.prepare\",\"monotonic_ns\":10}\n{\"event\":\"worker.activity-probe.started\",\"pid\":10,\"monotonic_ns\":20}\n").unwrap();
        let data = observation(&batch, "v6-counter").unwrap();
        assert_eq!(data.generation, generation);
        assert!(data.workers.is_none());
        assert!(data.regime.is_none());
        let value = |name| {
            data.metrics
                .iter()
                .find(|m| m.name == name)
                .unwrap()
                .value
                .as_ref()
                .and_then(Number::as_u64)
        };
        assert_eq!(value("frames descartados"), Some(0));
        assert_eq!(value("CPU observada"), None);
        row["activity_pid"] = json!(11);
        write(&summary, &row);
        assert!(observation(&batch, "v6-counter").is_err());
        row["activity_pid"] = json!(10);
        row["session"] = json!("activity-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        write(&summary, &row);
        assert!(observation(&batch, "v6-counter").is_err());
        row["session"] = json!(generation);
        write(&summary, &row);
        fs::write(
            &events,
            "{\"name\":\"v6-counter\",\"status\":\"APPROVED\"}\n",
        )
        .unwrap();
        assert!(observation(&batch, "v6-counter").is_err());
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn directed_counter_requires_approved_bound_generation_and_owner() {
        let base = std::env::temp_dir().join(format!("aether-counter-q-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let base = base.canonicalize().unwrap();
        let batch = base.join("suites/aet-169/batch-a");
        let case = batch.join("counter-q");
        let generation = "activity-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let folder = case.join(generation);
        fs::create_dir_all(&folder).unwrap();
        let write = |path: &Path, value: &Value| fs::write(path, value.to_string()).unwrap();
        let events = batch.join("events.jsonl");
        let approved = json!({"name":"counter-q","component":"AET-169","status":"APPROVED"});
        let done = json!({"done":true,"exit":0});
        fs::write(&events, format!("{approved}\n{done}\n")).unwrap();
        fs::write(
            case.join("stdout.log"),
            format!("evidência {}\n", base.join(generation).display()),
        )
        .unwrap();
        fs::write(case.join("exit.txt"), "0\n").unwrap();
        fs::write(case.join("cli.pid"), "9\n").unwrap();
        let argv = json!([
            "aether",
            "run",
            "dev.aether.probes.counter",
            "--regime",
            "quickcore",
            "-l",
            "--hold",
            "25"
        ]);
        write(&case.join("argv.json"), &argv);
        let summary = case.join("receipt-summary.json");
        let mut row = json!({"session":generation,"app_pid":10,"clicks":40,"counts":41});
        write(&summary, &row);
        let regime_path = folder.join("regime.json");
        write(&regime_path, &json!({"regime":"quickcore"}));
        let activation = folder.join("activation.jsonl");
        fs::write(
            &activation,
            concat!(
                "{\"event\":\"activity.spawn\",\"pid\":10,\"monotonic_ns\":20}\n",
                "{\"event\":\"activity.reaped\",\"pid\":10,\"monotonic_ns\":50}\n",
                "{\"event\":\"session.core.collected\",\"monotonic_ns\":60}\n"
            ),
        )
        .unwrap();
        let observe = || observation(&batch, "counter-q");
        let data = observe().unwrap();
        let value = |name| {
            data.metrics
                .iter()
                .find(|m| m.name == name)
                .unwrap()
                .value
                .as_ref()
                .and_then(Number::as_u64)
        };
        assert_eq!(value("cliques confirmados"), Some(40));
        assert_eq!(value("contagens verificadas"), Some(41));
        assert_eq!(value("vida da Activity"), Some(30));
        for name in [
            "CPU observada",
            "footprint individual máximo",
            "apresentações",
            "preparo → Metal",
        ] {
            assert_eq!(value(name), None);
        }
        assert!(data.workers.is_none());
        row["app_pid"] = json!(11);
        write(&summary, &row);
        assert!(observe().is_err());
        row["app_pid"] = json!(10);
        row["session"] = json!("activity-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        write(&summary, &row);
        assert!(observe().is_err());
        row["session"] = json!(generation);
        write(&summary, &row);
        write(&regime_path, &json!({"regime":"hybrid"}));
        assert!(observe().is_err());
        write(&regime_path, &json!({"regime":"quickcore"}));
        write(
            &case.join("argv.json"),
            &json!(["aether", "run", "unrelated"]),
        );
        assert!(observe().is_err());
        write(&case.join("argv.json"), &argv);
        fs::write(case.join("exit.txt"), "1\n").unwrap();
        assert!(observe().is_err());
        fs::write(case.join("exit.txt"), "0\n").unwrap();
        let foreign = json!({"name":"counter-q","component":"AET-170","status":"APPROVED"});
        fs::write(&events, format!("{foreign}\n{done}\n")).unwrap();
        assert!(observe().is_err());
        fs::write(&events, format!("{approved}\n")).unwrap();
        assert!(observe().is_err());
        fs::write(&events, format!("{approved}\n{done}\n")).unwrap();
        fs::remove_file(summary).unwrap();
        assert!(observe().is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    #[ignore = "requires the pinned Counter Q evidence"]
    fn replay_directed_counter_q() {
        let batch = PathBuf::from(std::env::var_os("AETHER_COUNTER_EVIDENCE").unwrap());
        let data = observation(&batch, "counter-q").unwrap();
        assert_eq!(data.regime.as_deref(), Some("quickcore"));
        assert_eq!(
            data.metrics
                .iter()
                .find(|m| m.name == "cliques confirmados")
                .unwrap()
                .value,
            Some(Number::from(40))
        );
        assert!(data.workers.is_none());
    }

    #[test]
    fn completion_requires_one_final_record_and_approved_case() {
        let mut events = vec![json!({"name":"v6-counter","status":"APPROVED"})];
        assert!(complete(&events, "v6-counter").is_err());
        events.push(json!({"done":true,"exit":1}));
        assert_eq!(complete(&events, "v6-counter").unwrap(), 1);
        assert!(complete(&events, "v6-input").is_err());
        events.push(json!({"done":true,"exit":0}));
        assert!(complete(&events, "v6-counter").is_err());
    }
}
