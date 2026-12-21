//! ART registration attempts in the approved owned historical fixtures.
use super::*;
use std::collections::BTreeMap;

const BASELINE: &str = "20261221-094927-8e4e2faa11";
const BINDER: &str = "/system/lib64/libaether_framework_binder.so";
const SERVER: &str = "/system/lib64/libandroid_servers.so";
const FIELDS: [(&str, &str, &str); 9] = [
    ("attempts", "tentativas JNI", "tentativas"),
    ("unique_methods", "métodos JNI únicos", "métodos"),
    ("repeat_attempts", "tentativas JNI repetidas", "tentativas"),
    ("repeated_methods", "métodos JNI repetidos", "métodos"),
    (
        "multi_context_methods",
        "métodos JNI em múltiplos contextos",
        "métodos",
    ),
    ("classes", "classes JNI", "classes"),
    ("jni_on_load_calls", "chamadas JNI_OnLoad", "chamadas"),
    (
        "jni_on_load_successes",
        "retornos JNI_OnLoad bem-sucedidos",
        "retornos",
    ),
    ("unregisters", "UnregisterNatives", "chamadas"),
];

fn count(value: &Value, key: &str) -> io::Result<u64> {
    value[key].as_u64().ok_or(BAD.into())
}

fn positive_sum(value: &Value) -> io::Result<u64> {
    value
        .as_object()
        .ok_or(BAD)?
        .values()
        .try_fold(0u64, |sum, value| {
            sum.checked_add(value.as_u64().filter(|n| *n > 0).ok_or(BAD)?)
                .ok_or(BAD.into())
        })
}

fn validate(summary: &Value, detail: &Value) -> io::Result<()> {
    for (field, _, _) in FIELDS {
        if count(summary, field)? != count(detail, field)? {
            return Err(BAD.into());
        }
    }
    let methods = detail["method_attempts"].as_object().ok_or(BAD)?;
    let contexts = detail["method_contexts"].as_object().ok_or(BAD)?;
    let classes = detail["class_attempts"].as_object().ok_or(BAD)?;
    let attempts = count(detail, "attempts")?;
    let unique = count(detail, "unique_methods")?;
    let calls = count(detail, "jni_on_load_calls")?;
    if unique == 0
        || calls == 0
        || calls != count(detail, "jni_on_load_successes")?
        || methods.len() as u64 != unique
        || contexts.len() != methods.len()
        || classes.len() as u64 != count(detail, "classes")?
        || !classes.contains_key("android.os.Binder")
        || !classes.contains_key("android.os.MessageQueue")
        || attempts.checked_sub(unique) != Some(count(detail, "repeat_attempts")?)
        || positive_sum(&detail["method_attempts"])? != attempts
        || positive_sum(&detail["class_attempts"])? != attempts
        || positive_sum(&detail["context_attempts"])? != attempts
    {
        return Err(BAD.into());
    }
    let mut repeated = 0;
    let mut multiple = 0;
    let mut context_counts = BTreeMap::<&str, u64>::new();
    for (method, attempts) in methods {
        let row = contexts.get(method).ok_or(BAD)?;
        if positive_sum(row)? != attempts.as_u64().ok_or(BAD)? {
            return Err(BAD.into());
        }
        repeated += u64::from(attempts.as_u64().ok_or(BAD)? > 1);
        let contexts = row.as_object().ok_or(BAD)?;
        multiple += u64::from(contexts.len() > 1);
        for (name, attempts) in contexts {
            let total = context_counts.entry(name).or_default();
            *total = total
                .checked_add(attempts.as_u64().ok_or(BAD)?)
                .ok_or(BAD)?;
        }
    }
    if repeated != count(detail, "repeated_methods")?
        || multiple != count(detail, "multi_context_methods")?
        || detail["context_attempts"] != json!(context_counts)
    {
        return Err(BAD.into());
    }
    Ok(())
}

fn detail(dir: &Path, summary: &Value) -> io::Result<Value> {
    let result: Value = serde_json::from_str(&text(&dir.join("jni-inventory.json"))?)?;
    for role in ["managed", "activity-probe"] {
        validate(&summary["jni_inventory"][role], &result[role])?;
    }
    Ok(result)
}

fn compare(before: &Value, after: &Value, report: &Value) -> io::Result<()> {
    let old = &before["managed"];
    let new = &after["managed"];
    let old_methods = old["method_attempts"].as_object().ok_or(BAD)?;
    let new_methods = new["method_attempts"].as_object().ok_or(BAD)?;
    if before["activity-probe"] != after["activity-probe"]
        || old_methods.keys().ne(new_methods.keys())
    {
        return Err(BAD.into());
    }
    let mut removed = 0;
    for name in old_methods.keys() {
        let old_contexts = &old["method_contexts"][name];
        let new_contexts = &new["method_contexts"][name];
        match (old_contexts.get(SERVER), new_contexts.get(SERVER)) {
            (Some(_), None) if new_contexts.get(BINDER).is_some() => removed += 1,
            (Some(_), None) | (None, Some(_)) => return Err(BAD.into()),
            _ => {}
        }
    }
    let earlier = count(old, "attempts")?;
    let later = count(new, "attempts")?;
    let reduction = earlier.checked_sub(later).filter(|n| *n > 0).ok_or(BAD)?;
    let old_multi = count(old, "multi_context_methods")?;
    let new_multi = count(new, "multi_context_methods")?;
    if removed == 0
        || old_multi <= new_multi
        || count(old, "jni_on_load_calls")?.checked_sub(count(new, "jni_on_load_calls")?) != Some(3)
    {
        return Err(BAD.into());
    }
    let expected = json!({
        "removed_server_context_methods": removed,
        "removed_repeat_attempts": reduction,
        "before_attempts": earlier,
        "after_attempts": later,
        "before_multi_context_methods": old_multi,
        "after_multi_context_methods": new_multi,
        "managed_unique_methods": count(new, "unique_methods")?,
        "app_unique_methods": count(&after["activity-probe"], "unique_methods")?,
    });
    if *report != expected {
        return Err(BAD.into());
    }
    Ok(())
}

pub(super) fn metrics(batch: &Path, case: &str, summary: &Value) -> io::Result<Vec<Metric>> {
    let inventory = detail(&batch.join(case), summary)?;
    let mut result = Vec::new();
    // Separate metric names keep the two VM populations distinct in the UI.
    let app_names = [
        "app · tentativas JNI",
        "app · métodos JNI únicos",
        "app · tentativas JNI repetidas",
        "app · métodos JNI repetidos",
        "app · métodos JNI em múltiplos contextos",
        "app · classes JNI",
        "app · chamadas JNI_OnLoad",
        "app · retornos JNI_OnLoad bem-sucedidos",
        "app · UnregisterNatives",
    ];
    for (index, (field, name, unit)) in FIELDS.into_iter().enumerate() {
        for (role, name, population) in [
            ("managed", name, "SystemServer histórico próprio"),
            ("activity-probe", app_names[index], "ActivityProbe próprio"),
        ] {
            result.push(Metric {
                name,
                value: Some(Number::from(count(&inventory[role], field)?)),
                unit,
                source: "jni-inventory.json · ART VLOG (tentativas/contextos)",
                interval: "sessão inteira",
                population,
            });
        }
    }
    if case == "jni-inventory" {
        if summary.get("jni_startreg_comparison").is_some() {
            return Err(BAD.into());
        }
        return Ok(result);
    }
    let baseline = batch.parent().ok_or(BAD)?.join(BASELINE);
    if baseline == batch {
        return Err(BAD.into());
    }
    // Use the same status, trace and custody checks as a standalone inventory.
    observation(&baseline, "jni-inventory")?;
    let baseline_dir = baseline.join("jni-inventory");
    let baseline_summary: Value = serde_json::from_str(&text(&baseline_dir.join("summary.json"))?)?;
    let previous = detail(&baseline_dir, &baseline_summary)?;
    let report = &summary["jni_startreg_comparison"];
    compare(&previous, &inventory, report)?;
    for (key, name, unit) in [
        (
            "before_attempts",
            "tentativas JNI na referência",
            "tentativas",
        ),
        (
            "removed_repeat_attempts",
            "tentativas JNI repetidas retiradas",
            "tentativas",
        ),
        (
            "removed_server_context_methods",
            "métodos sem contexto servers redundante",
            "métodos",
        ),
        (
            "before_multi_context_methods",
            "métodos em múltiplos contextos na referência",
            "métodos",
        ),
    ] {
        result.push(Metric {
            name,
            value: Some(Number::from(count(report, key)?)),
            unit,
            source: "jni_startreg_comparison · 20261221-094927-8e4e2faa11/jni-inventory",
            interval: "duas sessões próprias aprovadas",
            population: "SystemServer histórico próprio",
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inventory(repeated: bool) -> Value {
        let binder = "void android.os.Binder.init()";
        let queue = "void android.os.MessageQueue.init()";
        let attempts = if repeated { 3 } else { 2 };
        let calls = if repeated { 4 } else { 1 };
        let mut value = json!({
            "attempts":attempts,"unique_methods":2,"repeat_attempts":attempts-2,
            "repeated_methods":attempts-2,"multi_context_methods":attempts-2,"classes":2,
            "jni_on_load_calls":calls,"jni_on_load_successes":calls,"unregisters":0,
            "method_attempts":{binder:attempts-1,queue:1},
            "method_contexts":{binder:{BINDER:1},queue:{BINDER:1}},
            "class_attempts":{"android.os.Binder":attempts-1,"android.os.MessageQueue":1},
            "context_attempts":{BINDER:2},
        });
        if repeated {
            value["method_contexts"][binder][SERVER] = json!(1);
            value["context_attempts"][SERVER] = json!(1);
        }
        value
    }

    #[test]
    fn inventory_requires_coherent_counts_and_contexts() {
        for repeated in [false, true] {
            let original = inventory(repeated);
            validate(&original, &original).unwrap();
            let mut wrong = original.clone();
            wrong["attempts"] = json!(4);
            assert!(validate(&wrong, &original).is_err());
            wrong = original.clone();
            wrong["unregisters"] = Value::Null;
            assert!(validate(&wrong, &original).is_err());
            wrong = original.clone();
            wrong["method_contexts"]["void android.os.Binder.init()"][BINDER] = json!(0);
            assert!(validate(&wrong, &wrong).is_err());
            wrong = original.clone();
            wrong["context_attempts"] = json!({"invented-context": original["attempts"]});
            assert!(validate(&wrong, &wrong).is_err());
            wrong = original.clone();
            wrong["method_attempts"] = json!({});
            assert!(validate(&wrong, &wrong).is_err());
        }
    }

    #[test]
    fn compare_binds_population_and_report() {
        let old = json!({"managed":inventory(true),"activity-probe":inventory(false)});
        let new = json!({"managed":inventory(false),"activity-probe":inventory(false)});
        let report = json!({"removed_server_context_methods":1,"removed_repeat_attempts":1,
            "before_attempts":3,"after_attempts":2,"before_multi_context_methods":1,
            "after_multi_context_methods":0,"managed_unique_methods":2,"app_unique_methods":2});
        compare(&old, &new, &report).unwrap();
        let mut wrong = new.clone();
        wrong["activity-probe"]["unregisters"] = json!(1);
        assert!(compare(&old, &wrong, &report).is_err());
        wrong = new.clone();
        wrong["managed"]["method_attempts"] =
            json!({"void android.os.Binder.other()":1,"void android.os.MessageQueue.init()":1});
        assert!(compare(&old, &wrong, &report).is_err());
        wrong = new.clone();
        wrong["managed"]["method_contexts"]["void android.os.Binder.init()"] =
            json!({"outside JNI_OnLoad":1});
        assert!(compare(&old, &wrong, &report).is_err());
        let mut wrong_report = report.clone();
        wrong_report["removed_repeat_attempts"] = json!(2);
        assert!(compare(&old, &new, &wrong_report).is_err());
    }
}
