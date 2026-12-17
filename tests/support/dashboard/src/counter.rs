//! Counter evidence is scoped to the selected run, outside historical series.
use crate::{journal::Run, sources::Row};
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
fn render(batch: &str, label: &str, data: &Value) -> Row {
    let metrics = &data["metrics"];
    let detail = &data["storage_detail"];
    let mut lines = vec![
        format!("{batch} · n=1 · uptime do host"),
        format!("Preparo → conexão visual  {}", ms(&data["total_ns"])),
        format!(
            "Preparo → primeiro recibo Metal  {}",
            ms(&data["presentation_ns"])
        ),
        format!("SystemServer → ofertas  {}", ms(&data["offers_ns"])),
        format!("Espera de áudio  {}", ms(&detail["audio_wait_ns"])),
        format!(
            "Espera de armazenamento  {}",
            ms(&detail["storage_wait_ns"])
        ),
        "Sessão visual · amostras por processo".into(),
    ];
    if label == "temporário" {
        lines.insert(
            3,
            format!("Instalação e preparos prévios  {}", ms(&data["prefix_ns"])),
        );
    }
    for (label, key) in [
        ("Iniciados", "started"),
        ("Recolhidos", "reaped"),
        ("Forçados", "forced"),
        ("Com duas ou mais amostras", "sampled_workers"),
        ("CPU acumulada entre amostras (ms)", "sampled_cpu_ms"),
        ("Despertares entre amostras", "sampled_idle_wakeups"),
        ("Maior footprint individual (MiB)", "largest_worker_mib"),
        ("Máximo de threads por processo", "largest_worker_threads"),
        ("Apresentações", "presentations"),
        ("Descartes de drawable", "drops"),
    ] {
        let value = if matches!(key, "sampled_cpu_ms" | "sampled_idle_wakeups")
            && !metrics["sampled_workers"].as_u64().is_some_and(|n| n > 0)
        {
            "—".into()
        } else {
            number(&metrics[key])
        };
        lines.push(format!("{label}  {value}"));
    }
    lines.push("Fonte · activation.jsonl, preview.stdout e resumo do caso".into());
    if let Some(workers) = data["workers"].as_array() {
        lines.push("Processos · origem no preparo visual · máximos individuais em bytes".into());
        for worker in workers {
            let role = worker["role"].as_str().unwrap_or("—");
            let value = |key: &str| number(&worker[key]);
            lines.push(format!(
                "{} · n={} · início {} · coleta {}",
                role,
                value("samples"),
                ms(&worker["spawn_ns"]),
                ms(&worker["reap_ns"])
            ));
            lines.push(format!(
                "  Footprint {} · residente {} · threads {}",
                value("footprint_bytes"),
                value("resident_bytes"),
                value("threads")
            ));
            lines.push(format!(
                "  Intervalo {} · CPU {} · despertares {}",
                ms(&worker["wall_ns"]),
                ms(&worker["cpu_ns"]),
                value("idle_wakeups")
            ));
            lines.push(format!(
                "  Leitura {} B · escrita {} B",
                value("disk_read"),
                value("disk_write")
            ));
        }
    } else {
        lines.push("Atribuição por processo indisponível".into());
    }
    Row {
        key: "counter-sample".into(),
        ..Row::new(
            format!("Counter · {label} · Metal"),
            ms(&data["presentation_ns"]),
            lines.join("\n"),
        )
    }
}
pub fn rows(run: &Run) -> Vec<Row> {
    let mut rows = Vec::new();
    if !run.name.starts_with("suites/m06/") {
        return rows;
    }
    for (case, label) in [("v6-public", "instalado"), ("v6-temporary", "temporário")] {
        let Some(row) = run.cases.iter().find(|r| r["name"] == case) else {
            continue;
        };
        let status = match (run.exit, row["status"].as_str()) {
            (None, _) => "sem encerramento",
            (_, Some("APPROVED")) if run.tail.invalid == 0 => {
                if let Ok(data) = aether_dashboard::sample(&run.path(), case) {
                    rows.push(render(&run.name, label, &data));
                    continue;
                }
                "sem evidência íntegra"
            }
            (_, Some("FAILED")) => "falhou",
            (_, Some("BLOCKED")) => "bloqueado",
            _ => "sem medição",
        };
        rows.push(Row::new(
            format!("Counter · {label}"),
            status,
            "Lote selecionado · sem tempo confirmado",
        ));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn missing_is_not_zero_or_attachment() {
        let row = render(
            "m06",
            "teste",
            &json!({"total_ns":123000000,"metrics":{"drops":0,"started":"/private/test"}}),
        );
        assert_eq!(row.state, "—");
        assert!(row.detail.contains("123.000 ms"));
        assert!(row.detail.contains("Descartes de drawable  0"));
        assert!(row.detail.contains("Iniciados  —"));
        assert!(!row.detail.contains("/private"));
    }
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
    }
}
