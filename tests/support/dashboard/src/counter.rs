//! Selected-batch observations are independent of historical series.
use crate::{journal::Run, sources::Row};
use aether_dashboard::evidence::{CASES, Observation, observation};
use serde_json::Value;

fn number(v: &Value) -> String {
    if let Some(n) = v.as_u64() {
        return n.to_string();
    }
    v.as_f64()
        .filter(|n| n.is_finite() && *n >= 0.)
        .map(|n| format!("{n:.2}"))
        .unwrap_or_else(|| "—".into())
}

fn ms(v: &Value) -> String {
    v.as_u64()
        .map(|n| format!("{:.3} ms", n as f64 / 1e6))
        .unwrap_or_else(|| "—".into())
}

fn render(label: &str, data: &Observation) -> Vec<Row> {
    let mut context = format!(
        "{} · {}\nGeração {}\nRegime {} · lote exit {}\nContrato v{}",
        data.batch,
        data.case,
        data.generation,
        data.regime.as_deref().unwrap_or("—"),
        data.batch_exit,
        data.schema
    );
    if let Some(benchmark) = &data.benchmark {
        context.push_str(&format!(
            " · n=1 rota\n{} · pressão inicial {} · energia final {} · lote fonte exit {}",
            benchmark.version, benchmark.pressure, benchmark.power, benchmark.source_exit
        ));
    } else {
        context.push_str(" · build/pressão não confirmados · n=1 rota");
    }
    if let Some(origin) = &data.origin_batch {
        context.push_str(&format!("\nLote fonte {origin}"));
    }
    let mut rows = Vec::new();
    for metric in &data.metrics {
        let value = metric
            .value
            .as_ref()
            .map(|n| {
                if metric.unit == "ns" {
                    format!("{:.3} ms", n.as_f64().unwrap_or_default() / 1e6)
                } else {
                    format!("{n} {}", metric.unit)
                }
            })
            .unwrap_or_else(|| "—".into());
        rows.push(Row {
            key: format!("{}:{}", data.case, metric.name),
            ..Row::new(
                format!("{label} · {}", metric.name),
                value,
                format!(
                    "{context}\nFonte {}\nUnidade {} · intervalo {}\nPopulação {}",
                    metric.source, metric.unit, metric.interval, metric.population
                ),
            )
        });
    }
    if let Some(workers) = &data.workers {
        for worker in workers {
            let role = worker["role"].as_str().unwrap_or("—");
            let value = |key: &str| number(&worker[key]);
            rows.push(Row {
                key: format!("{}:worker:{role}",data.case),
                ..Row::new(format!("{label} · processo {role}"),format!("{} amostras",value("samples")),
                format!("{context}\nFonte activation.jsonl · máximos individuais em bytes\nInício {} · coleta {}\nFootprint {} B · residente {} B · threads {}\nIntervalo {} · CPU {} · despertares {}\nLeitura {} B · escrita {} B",
                ms(&worker["spawn_ns"]),ms(&worker["reap_ns"]),value("footprint_bytes"),value("resident_bytes"),value("threads"),ms(&worker["wall_ns"]),ms(&worker["cpu_ns"]),value("idle_wakeups"),value("disk_read"),value("disk_write")))
            });
        }
    }
    rows
}

pub fn rows(run: &Run) -> Vec<Row> {
    let mut rows = Vec::new();
    for &(case, label, _) in CASES {
        let suite = if matches!(
            case,
            "counter-q"
                | "counter-q-transport"
                | "priority-bench-replay"
                | "drain-count"
                | "denials-wire"
                | "appops-wire"
                | "jni-inventory"
                | "jni-startreg"
        ) {
            "suites/aet-169/"
        } else {
            "suites/m06/"
        };
        if !run.name.starts_with(suite) {
            continue;
        }
        let Some(row) = run.cases.iter().find(|r| r["name"] == case) else {
            continue;
        };
        let status = match (run.exit, row["status"].as_str()) {
            (None, _) => "sem encerramento",
            (_, Some("APPROVED")) if run.tail.invalid == 0 => {
                if let Ok(data) = observation(&run.path(), case) {
                    rows.extend(render(label, &data));
                    continue;
                }
                "sem evidência íntegra"
            }
            (_, Some("FAILED")) => "falhou",
            (_, Some("BLOCKED")) => "bloqueado",
            _ => "sem medição",
        };
        rows.push(Row {
            key: case.into(),
            ..Row::new(
                label,
                status,
                format!("{} · {case} · sem tempo confirmado", run.name),
            )
        });
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn interrupted_or_changed_run() {
        let mut run = Run {
            name: "suites/m06/test".into(),
            cases: vec![json!({"name":"v6-public","status":"APPROVED"})],
            ..Default::default()
        };
        assert_eq!(rows(&run)[0].state, "sem encerramento");
        run.name = "suites/m05/test".into();
        assert!(rows(&run).is_empty());
        run.name = "suites/aet-169/test".into();
        assert!(rows(&run).is_empty());
        run.cases = vec![json!({"name":"counter-q","status":"APPROVED"})];
        assert_eq!(rows(&run)[0].state, "sem encerramento");
        run.name = "suites/m06/test".into();
        assert!(rows(&run).is_empty());
        run.name = "suites/aet-169/test".into();
        run.cases = vec![json!({"name":"counter-q-transport","status":"APPROVED"})];
        assert_eq!(rows(&run)[0].state, "sem encerramento");
        for case in [
            "drain-count",
            "denials-wire",
            "appops-wire",
            "jni-inventory",
            "jni-startreg",
        ] {
            run.cases = vec![json!({"name":case,"status":"APPROVED"})];
            assert_eq!(rows(&run)[0].state, "sem encerramento");
            run.name = "suites/m06/test".into();
            assert!(rows(&run).is_empty());
            run.name = "suites/aet-169/test".into();
        }
    }
}
