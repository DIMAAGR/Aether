#[allow(unused_imports)]
use super::*;

#[cfg(test)]
#[allow(dead_code)]
fn sample(code: i32, text: &str) -> Observation {
    Observation::parse(&Output {
        status: exit_status(code),
        stdout: text.as_bytes().to_vec(),
        stderr: vec![],
    })
}
#[allow(dead_code)]
fn case(id: &str) -> Case {
    load_cases().into_iter().find(|c| c.id == id).unwrap()
}
#[allow(dead_code)]
const REPORT: &str = "mapeamento: 16384 bytes em 0xa000\n  +0x00000..+0x04000 r-x\nretorno: 42\nmapeamentos liberados: 16384 bytes, nenhuma região restante no intervalo\n";

#[test]
fn valid_report_ignores_aslr_and_relocation_values() {
    let other = REPORT.replace("0xa000", "0xf000\n  +0x00008 = base + 0x400 = 0xf400");
    assert_eq!(
        classify(&case("probe_42"), &sample(0, REPORT), &sample(0, &other)).0,
        Class::Equivalent
    );
}
#[test]
fn missing_or_malformed_regions_cannot_match() {
    for line in [
        "",
        "  +0x00000..+0x04000 x-r",
        "  +0x00001..+0x04000 r-x",
        "  +0x04000..+0x00000 r-x",
        "  +0x00000..+0x05000 r-x",
    ] {
        let o = sample(0, &REPORT.replace("  +0x00000..+0x04000 r-x", line));
        assert_eq!(classify(&case("probe_42"), &o, &o).0, Class::Insufficient);
    }
}
#[test]
fn kernel_release_is_positive_evidence() {
    let o = sample(
        0,
        REPORT
            .lines()
            .take(3)
            .collect::<Vec<_>>()
            .join("\n")
            .as_str(),
    );
    assert_eq!(classify(&case("probe_42"), &o, &o).0, Class::Insufficient);
}
#[test]
fn independent_oracle_and_permissions() {
    let o = sample(0, REPORT);
    let wrong = sample(0, &REPORT.replace("retorno: 42", "retorno: 7"));
    assert_eq!(
        classify(&case("probe_42"), &wrong, &wrong).0,
        Class::Divergent
    );
    assert_eq!(
        classify(
            &case("probe_42"),
            &o,
            &sample(0, &REPORT.replace("r-x", "r--"))
        )
        .0,
        Class::Divergent
    );
}
#[test]
fn same_exit_different_rejections() {
    let a = sample(3, "erro: formato: arquivo truncado");
    assert_eq!(
        classify(
            &case("truncated"),
            &a,
            &sample(3, "erro: dlopen: invalid phdr offset/size")
        )
        .0,
        Class::Equivalent
    );
    assert_eq!(
        classify(&case("truncated"), &a, &sample(3, "erro: símbolo: ausente")).0,
        Class::Divergent
    );
    let alignment = sample(3, "erro: alinhamento: p_align 0x1000 menor que 16 KiB");
    let hash_table = sample(
        3,
        "erro: dlopen: dlopen failed: empty/missing DT_HASH/DT_GNU_HASH",
    );
    assert!(observed_4k_rejections(&alignment, &hash_table));
    assert_eq!(
        classify(&case("elf_4k"), &alignment, &hash_table).0,
        Class::Divergent
    );
    assert!(!observed_4k_rejections(&a, &hash_table));
    assert!(!observed_4k_rejections(&alignment, &a));
}
#[test]
fn requires_the_identified_bytes() {
    let h = "a".repeat(64);
    assert!(report_hash_matches(&format!("sha256: {h}"), Some(&h), None));
    for report in ["", "sha256: wrong"] {
        assert!(!report_hash_matches(report, Some(&h), None));
    }
    assert!(!report_hash_matches(&format!("sha256: {h}"), None, None));
    assert!(!report_hash_matches(
        &format!("sha256: {h}"),
        Some(&h),
        Some(&h)
    ));
    let apk = "b".repeat(64);
    let report = format!("sha256 do APK: {apk}\nsha256: {h}");
    assert!(report_hash_matches(&report, Some(&h), Some(&apk)));
    assert!(!report_hash_matches(&report, Some(&apk), Some(&h)));
}
#[test]
fn historical_abs64_rejection_is_a_regression() {
    let android = sample(0, &REPORT.replace("retorno: 42", "retorno: 7"));
    let a = sample(3, "erro: fora do recorte: R_AARCH64_ABS64");
    let c = case("reloc_abs");
    assert_eq!(classify(&c, &a, &android).0, Class::Divergent);
    assert_eq!(classify(&c, &android, &android).0, Class::Equivalent);
}
#[test]
fn unavailable_reference_is_not_executed() {
    let r = run_case(
        case("probe_42"),
        &Err("offline".into()),
        &root().join("target"),
    );
    assert_eq!(r.class, Class::NotExecuted);
    assert!(r.android.is_none());
}

#[test]
fn import_requires_evidence_for_both_mappings() {
    let main = REPORT.replace("retorno: 42", "retorno: 17");
    let provider = REPORT
        .lines()
        .map(|l| format!("provedor | {l}"))
        .collect::<Vec<_>>()
        .join("\n");
    let c = case("import_pos");
    let good = sample(0, &format!("{main}{provider}"));
    assert_eq!(classify(&c, &good, &good).0, Class::Equivalent);
    for missing in ["", "provedor | mapeamento: 16384 bytes"] {
        assert_eq!(
            classify(&c, &sample(0, &format!("{main}{missing}")), &good).0,
            Class::Insufficient
        );
    }
}

#[test]
fn abi_requires_exact_callback_even_when_final_result_matches() {
    let c = case("abi_stack_signed");
    let base = REPORT.replace("retorno: 42", "retorno: -4861");
    let trace = "abi: callback(-2432) = -4861\n";
    let good = sample(0, &format!("{trace}{base}"));
    assert_eq!(classify(&c, &good, &good).0, Class::Equivalent);
    for altered in [
        String::new(),
        trace.repeat(2),
        trace.replace("-2432", "30336"),
        trace.replace("-4861", "60675"),
    ] {
        let bad = sample(0, &format!("{altered}{base}"));
        assert_ne!(classify(&c, &bad, &bad).0, Class::Equivalent);
        assert_ne!(classify(&c, &good, &bad).0, Class::Equivalent);
    }
}

#[test]
fn process_entry_requires_identity_cleanup_and_android_exit() {
    let case = case("entry_arg1");
    let lock = include_str!("../fixtures/process-entry/sha256.lock");
    let hash = lock
        .lines()
        .find(|l| l.ends_with("  aether-interp"))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap();
    let report = format!(
        "processo: intérprete sha256 {hash}\nprocesso: PIE mapeado, W^X verificado\nprocesso: intérprete mapeado, W^X verificado\nprocesso: pilha mapeado, W^X verificado\nprocesso: três reservas liberadas e conferidas\nretorno: 40\n"
    );
    let android = sample(0, "processo: término confirmado por waitpid\nretorno: 40");
    assert_eq!(
        classify(&case, &sample(0, &report), &android).0,
        Class::Equivalent
    );
    for missing in [
        "sha256",
        "PIE mapeado",
        "intérprete mapeado",
        "pilha mapeado",
        "três reservas",
    ] {
        assert_eq!(
            classify(
                &case,
                &sample(0, &report.replace(missing, "ausente")),
                &android
            )
            .0,
            Class::Insufficient
        );
    }
    assert_eq!(
        classify(&case, &sample(0, &report), &sample(0, "retorno: 40")).0,
        Class::Insufficient
    );
}

#[test]
fn missing_interpreter_requires_errno_and_path() {
    let case = case("entry_missing");
    let mac = sample(
        3,
        "erro: intérprete ausente: /data/local/tmp/aether-diff/absent-interp",
    );
    for errno in [2, 13] {
        let android = sample(
            3,
            &format!("processo: término confirmado por waitpid\nerro: execve errno={errno}"),
        );
        assert_eq!(
            classify(&case, &mac, &android).0,
            if errno == 2 {
                Class::Equivalent
            } else {
                Class::Divergent
            }
        );
    }
}

#[test]
fn prepared_bionic_images_are_insufficient_without_live_observation() {
    let case = case("entry_bionic");
    let mac = sample(
        3,
        concat!(
            "processo: intérprete sha256 3f3047ad0ce58675d3a106b1a5d67840e71f4c1a193f7062ec40ea740f349790\n",
            "processo: 664 acessos TLS adaptados na carga\nprocesso: PIE mapeado, W^X verificado\n",
            "processo: intérprete mapeado, W^X verificado\nprocesso: pilha mapeado, W^X verificado\n",
            "processo: três reservas liberadas e conferidas\nerro: bootstrap Bionic pendente: entrada preparada para observação"
        ),
    );
    let android = sample(0, "processo: término confirmado por waitpid\nretorno: 40");
    assert_eq!(classify(&case, &mac, &android).0, Class::Insufficient);
}

#[test]
fn lifecycle_requires_the_android_finalizer_order() {
    let c = case("lifecycle_order");
    let provider: String = REPORT
        .lines()
        .map(|l| format!("provedor | {l}\n"))
        .collect();
    let base = format!(
        "{}{provider}",
        REPORT.replace("retorno: 42", "retorno: 123")
    );
    let trace = "ciclo: finalizador 4\nciclo: finalizador 5\nciclo: finalizador 6\n";
    let good = sample(0, &format!("{base}{trace}"));
    assert_eq!(classify(&c, &good, &good).0, Class::Equivalent);
    for altered in [
        String::new(),
        trace.replace("4\nciclo: finalizador 5", "5\nciclo: finalizador 4"),
    ] {
        let bad = sample(0, &format!("{base}{altered}"));
        assert_ne!(classify(&c, &bad, &good).0, Class::Equivalent);
    }
    let rejected = case("lifecycle_missing_library");
    let android = sample(
        3,
        "erro: dlopen: library \"libaether_provider.so\" not found\n",
    );
    let aether = sample(
        3,
        "erro: dependência: DT_NEEDED libaether_provider.so: No such file\n",
    );
    assert_eq!(classify(&rejected, &aether, &android).0, Class::Equivalent);
    let initialized = sample(
        3,
        "inicializadores: 2\nerro: dependência: DT_NEEDED libaether_provider.so: No such file\n",
    );
    assert_eq!(
        classify(&rejected, &initialized, &android).0,
        Class::Divergent
    );
}

#[test]
fn memory_scripts_compare_every_step_and_only_the_last_may_be_known() {
    let c = case("memory_fixed");
    let steps = "memoria: r mmap endereco\nmemoria: x mprotect erro 12\nmemoria: p1 protecao r--\n";
    let good = sample(0, &format!("{steps}retorno: 0\n"));
    assert_eq!(classify(&c, &good, &good).0, Class::Equivalent);
    let other = sample(0, &format!("{}retorno: 0\n", steps.replace("r--", "rw-")));
    assert_eq!(classify(&c, &other, &good).0, Class::Divergent);
    let short = sample(0, "memoria: r mmap endereco\nretorno: 0\n");
    assert_eq!(classify(&c, &short, &good).0, Class::Insufficient);

    let wx = case("memory_exec_mprotect");
    let prefix = "memoria: a mmap endereco\nmemoria: pa protecao rw-\n";
    let android = sample(0, &format!("{prefix}memoria: x mprotect 0\nretorno: 0\n"));
    let aether = sample(
        0,
        &format!("{prefix}memoria: x mprotect erro 13\nretorno: -13\n"),
    );
    assert_eq!(classify(&wx, &aether, &android).0, Class::Known);
    let earlier = sample(
        0,
        &format!(
            "{}memoria: x mprotect erro 13\nretorno: -13\n",
            prefix.replace("rw-", "r--")
        ),
    );
    assert_eq!(classify(&wx, &earlier, &android).0, Class::Divergent);
}
